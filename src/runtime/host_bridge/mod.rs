mod actions;
mod desktop_ui;
mod io_pool;
mod net_and_data;

use std::path::{Component, Path};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::config::AppPermissions;
use crate::desktop::compute_pool::NativeComputePool;
use crate::desktop::display_and_power::WakeLockManager;
use crate::desktop::fs_watcher::NativeFsManager;
use crate::desktop::http_codec::{escape_json, extract_json_string};
use crate::desktop::http_native::NativeHttpEngine;
use crate::desktop::sqlite_sys::NativeSqliteDatabase;
use crate::desktop::system_env::NativeSystemEnv;
use crate::desktop::websocket::NativeWebSocketManager;
use crate::desktop::{
    DesktopServices, LaunchActivation, NativeClipboardDndController,
    NativeGlobalShortcutController, NativeMenuTrayEvent, NativeNotificationController,
    NativeSecureStorage, NativeTrayMenuController, NotificationEvent, SingleInstanceGuard,
    TrayMenuDriverSnapshot, detect_live_os_theme, read_os_clipboard, serialize_activation_json,
};

use super::server_worker::NativeServerWorker;
use actions::{HostAction, HostCapability};
use desktop_ui::DesktopUiState;
use io_pool::IoWorkerPool;
pub use io_pool::{CondvarWaker, EventLoopWaker};

pub(crate) type ServerResolveSlot = Arc<(Mutex<Option<(u64, String)>>, Condvar)>;

/// Asynchronous completion payload emitted by a background host operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAsyncCompletion {
    pub callback_id: u64,
    pub payload_json: String,
}

/// Host-level OS event pushed automatically from Rust to Angular (`__host__`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostEvent {
    pub event_name: String,
    pub payload_json: String,
}

/// Thread-safe native desktop service multiplexer exposed to embedded JavaScript runtimes.
pub struct HostBridge {
    app_id: String,
    permissions: AppPermissions,
    http_engine: Arc<Mutex<NativeHttpEngine>>,
    sqlite: Mutex<NativeSqliteDatabase>,
    fs_manager: Mutex<NativeFsManager>,
    compute: NativeComputePool,
    system_env: Mutex<NativeSystemEnv>,
    secure_storage: Mutex<NativeSecureStorage>,
    ui_state: Mutex<DesktopUiState>,
    async_completions: Arc<Mutex<Vec<HostAsyncCompletion>>>,
    pending_host_events: Arc<Mutex<Vec<HostEvent>>>,
    server_worker: Mutex<Option<Arc<NativeServerWorker>>>,
    server_resolve: Mutex<Option<ServerResolveSlot>>,
    io_pool: IoWorkerPool,
    waker: Arc<CondvarWaker>,
    websockets: Mutex<NativeWebSocketManager>,
    wake_locks: Mutex<WakeLockManager>,
    tray_menu: Mutex<NativeTrayMenuController>,
    clipboard_dnd: Mutex<NativeClipboardDndController>,
    single_instance: Mutex<Option<SingleInstanceGuard>>,
    global_shortcuts: Mutex<NativeGlobalShortcutController>,
    notifications: Mutex<NativeNotificationController>,
    next_stream_id: AtomicU64,
}

impl HostBridge {
    /// Creates a new `HostBridge` configured from the active `DesktopServices`.
    #[must_use]
    pub fn new(desktop: &DesktopServices) -> Self {
        let app_id = desktop.app_id().to_string();
        let permissions = desktop.permissions().clone();
        let http_engine = desktop.shared_http_engine();
        if let Ok(mut guard) = http_engine.lock() {
            guard.set_permissions(permissions.clone());
        }
        Self {
            permissions,
            http_engine,
            sqlite: Mutex::new(NativeSqliteDatabase::new_in_memory()),
            fs_manager: Mutex::new(NativeFsManager::new(&app_id)),
            compute: NativeComputePool::new(),
            system_env: Mutex::new(NativeSystemEnv::detect_for_app(&app_id)),
            secure_storage: Mutex::new(NativeSecureStorage::new(&app_id)),
            ui_state: Mutex::new(DesktopUiState {
                window_geometry: desktop.window_geometry().clone(),
                app_menu: desktop.app_menu().to_vec(),
                tray_state: desktop.tray_state().clone(),
                shortcuts: desktop.shortcuts().to_vec(),
                confirm_dialogs: desktop.confirm_dialogs().to_vec(),
                next_confirm_response: None,
                clipboard: desktop.clipboard().to_string(),
                clipboard_watch_enabled: false,
                last_os_theme: desktop.theme(),
                last_os_poll: None,
            }),
            async_completions: Arc::new(Mutex::new(Vec::new())),
            pending_host_events: Arc::new(Mutex::new(Vec::new())),
            server_worker: Mutex::new(None),
            server_resolve: Mutex::new(None),
            io_pool: IoWorkerPool::new(),
            waker: Arc::new(CondvarWaker::new()),
            websockets: Mutex::new(NativeWebSocketManager::new()),
            wake_locks: Mutex::new(WakeLockManager::new()),
            tray_menu: Mutex::new(NativeTrayMenuController::new_auto(&app_id)),
            clipboard_dnd: Mutex::new(NativeClipboardDndController::new_auto()),
            single_instance: Mutex::new(None),
            global_shortcuts: Mutex::new(NativeGlobalShortcutController::new_auto()),
            notifications: Mutex::new(NativeNotificationController::new_auto(&app_id)),
            next_stream_id: AtomicU64::new(1),
            app_id,
        }
    }

    /// Attaches an isolated backend `NativeServerWorker` to handle local `/api/*` requests.
    pub fn attach_server_worker(&self, worker: Arc<NativeServerWorker>) {
        if let Ok(mut guard) = self.server_worker.lock() {
            *guard = Some(worker);
        }
    }

    /// Hot-reloads the attached `NativeServerWorker` with a newly compiled `server.bundle.js`.
    pub fn reload_server_worker(&self, bundle_js: &str) -> Result<bool, String> {
        let worker_opt = self.server_worker.lock().ok().and_then(|g| g.clone());
        if let Some(worker) = worker_opt {
            worker.reload(bundle_js)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn attach_server_resolve(&self, slot: ServerResolveSlot) {
        if let Ok(mut guard) = self.server_resolve.lock() {
            *guard = Some(slot);
        }
    }

    /// Returns `true` when an isolated backend `NativeServerWorker` is attached.
    #[must_use]
    pub fn has_server_worker(&self) -> bool {
        self.server_worker.lock().is_ok_and(|guard| guard.is_some())
    }

    /// Dispatches a JSON service invocation from JS and returns a JSON response string.
    #[must_use]
    pub fn handle_service_call(&self, req_json: &str) -> String {
        let action_raw = extract_json_string(req_json, "action").unwrap_or_default();
        let Some(parsed) = HostAction::parse(&action_raw) else {
            return Self::err_json("Unsupported host service action");
        };
        if let Some(cap) = parsed.required_capability() {
            let allowed = match cap {
                HostCapability::Sqlite => self.permissions.sqlite,
                HostCapability::FilesystemXdg => self.permissions.filesystem_xdg,
                HostCapability::Clipboard => self.permissions.clipboard,
                HostCapability::SecureStorage => self.permissions.secure_storage,
                HostCapability::Notifications => self.permissions.notifications,
            };
            if !self.has_permission(allowed) {
                return Self::err_json(HostAction::denied_message(cap));
            }
        }
        match parsed {
            HostAction::HttpAsync => self.handle_http_async(req_json),
            HostAction::HttpCancel => self.handle_http_cancel(req_json),
            HostAction::HttpStreamStart => self.handle_http_stream_start(req_json),
            HostAction::HttpStreamCancel => self.handle_http_stream_cancel(req_json),
            HostAction::HttpSync => self.handle_http_sync(req_json),
            HostAction::HttpBatchAsync => self.handle_http_batch_async(req_json),
            HostAction::DownloadImageAsync => self.handle_download_image_async(req_json),
            HostAction::WsConnect => self.handle_ws_connect(req_json),
            HostAction::WsSend => self.handle_ws_send(req_json),
            HostAction::WsClose => self.handle_ws_close(req_json),
            HostAction::ServerResolve => self.handle_server_resolve(req_json),
            HostAction::SqliteExecute | HostAction::SqliteQuery | HostAction::SqliteOpen => {
                self.handle_sqlite(&action_raw, req_json)
            }
            HostAction::FsResolvePath
            | HostAction::FsReadText
            | HostAction::FsWriteText
            | HostAction::FsWatchFile
            | HostAction::FsPollChangedFiles => self.handle_filesystem(&action_raw, req_json),
            HostAction::ComputeFuzzyFilter | HostAction::ComputeHash => {
                self.handle_compute(&action_raw, req_json)
            }
            HostAction::SystemEnv => self.handle_system_env(req_json),
            HostAction::LogError => self.handle_log_error(req_json),
            HostAction::WindowGetGeometry => self.handle_window_get_geometry(),
            HostAction::WindowSetGeometry => self.handle_window_set_geometry(req_json),
            HostAction::MenuGetItems => self.handle_menu_get_items(),
            HostAction::MenuSetItems => self.handle_menu_set_items(req_json),
            HostAction::TrayGetState => self.handle_tray_get_state(),
            HostAction::TraySetState => self.handle_tray_set_state(req_json),
            HostAction::ShortcutRegister => self.handle_shortcut_register(req_json),
            HostAction::ShortcutUnregister => self.handle_shortcut_unregister(req_json),
            HostAction::ShortcutList => self.handle_shortcut_list(),
            HostAction::DialogConfirm => self.handle_dialog_confirm(req_json),
            HostAction::DialogConfirmSetNext => self.handle_dialog_confirm_set_next(req_json),
            HostAction::ClipboardGet => self.handle_clipboard_get(),
            HostAction::ClipboardSet => self.handle_clipboard_set(req_json),
            HostAction::ClipboardWatch => self.handle_clipboard_watch(req_json),
            HostAction::ClipboardReadImage => self.handle_clipboard_read_image(),
            HostAction::ClipboardWriteImage => self.handle_clipboard_write_image(req_json),
            HostAction::ClipboardReadFiles => self.handle_clipboard_read_files(),
            HostAction::ClipboardWriteFiles => self.handle_clipboard_write_files(req_json),
            HostAction::DragStart => self.handle_drag_start(req_json),
            HostAction::MenuTriggerAction => self.handle_menu_trigger_action(req_json),
            HostAction::TrayTriggerAction => self.handle_tray_trigger_action(req_json),
            HostAction::SecretGet => self.handle_secret_get(req_json),
            HostAction::SecretSet => self.handle_secret_set(req_json),
            HostAction::SecretDelete => self.handle_secret_delete(req_json),
            HostAction::PowerGetStatus => self.handle_power_get_status(),
            HostAction::MonitorsList => Self::handle_monitors_list(),
            HostAction::WakeLockAcquire => self.handle_wake_lock_acquire(req_json),
            HostAction::WakeLockRelease => self.handle_wake_lock_release(req_json),
            HostAction::WakeLockStatus => self.handle_wake_lock_status(),
            HostAction::GlobalShortcutRegister => self.handle_global_shortcut_register(req_json),
            HostAction::GlobalShortcutUnregister => {
                self.handle_global_shortcut_unregister(req_json)
            }
            HostAction::GlobalShortcutList => self.handle_global_shortcut_list(),
            HostAction::NotificationSend => self.handle_notification_send(req_json),
            HostAction::NotificationDismiss => self.handle_notification_dismiss(req_json),
            HostAction::NotificationTriggerAction => {
                self.handle_notification_trigger_action(req_json)
            }
        }
    }

    /// Returns the shared [`CondvarWaker`] signaled when async I/O or host events arrive.
    #[must_use]
    pub fn waker(&self) -> Arc<CondvarWaker> {
        Arc::clone(&self.waker)
    }

    /// Queues a host-level OS event for automatic push to Angular on the next tick.
    pub fn push_host_event(&self, event_name: &str, payload_json: String) {
        if let Ok(mut queue) = self.pending_host_events.lock() {
            queue.push(HostEvent {
                event_name: event_name.to_string(),
                payload_json,
            });
        }
        self.waker.wake();
    }

    /// Drains physical OS tray/menu activations into the host event queue.
    pub fn poll_tray_menu_events(&self) -> usize {
        let events = self
            .tray_menu
            .lock()
            .map_or_else(|_| Vec::new(), |mut ctrl| ctrl.poll_events());
        let count = events.len();
        for ev in events {
            match ev {
                NativeMenuTrayEvent::MenuAction(action_id) => {
                    self.push_host_event(
                        "menu-action",
                        format!(r#"{{"actionId":"{}"}}"#, escape_json(&action_id)),
                    );
                }
                NativeMenuTrayEvent::TrayAction(action_id) => {
                    self.push_host_event(
                        "tray-action",
                        format!(r#"{{"actionId":"{}"}}"#, escape_json(&action_id)),
                    );
                }
            }
        }
        count
    }

    /// Returns a snapshot of the physical OS tray/menu driver state.
    #[must_use]
    pub fn tray_menu_snapshot(&self) -> TrayMenuDriverSnapshot {
        self.tray_menu.lock().map_or_else(
            |_| TrayMenuDriverSnapshot {
                backend: crate::desktop::OsTrayMenuBackend::HeadlessStub,
                tray_attached: false,
                menu_item_count: 0,
                tray_item_count: 0,
                sync_count: 0,
            },
            |ctrl| ctrl.snapshot(),
        )
    }

    /// Injects a synthetic tray/menu activation event (primarily for deterministic E2E tests).
    pub fn inject_tray_menu_event(&self, event: NativeMenuTrayEvent) {
        if let Ok(mut ctrl) = self.tray_menu.lock() {
            ctrl.inject_event(event);
        }
        self.waker.wake();
    }

    /// Attaches the primary-instance lock guard so incoming secondary launches are polled and
    /// pushed to Angular as `second-instance`, `open-url`, and `open-file` events.
    pub fn attach_single_instance(&self, guard: SingleInstanceGuard) {
        if let Ok(mut slot) = self.single_instance.lock() {
            *slot = Some(guard);
        }
    }

    /// Emits `second-instance` (when `is_second_instance` is true), `open-url`, and `open-file`
    /// host events for a [`LaunchActivation`].
    pub fn emit_launch_activation(&self, activation: &LaunchActivation, is_second_instance: bool) {
        if is_second_instance {
            self.push_host_event("second-instance", serialize_activation_json(activation));
        }
        for url in &activation.urls {
            self.push_host_event("open-url", format!(r#"{{"url":"{}"}}"#, escape_json(url)));
        }
        for path in &activation.files {
            self.push_host_event(
                "open-file",
                format!(r#"{{"path":"{}"}}"#, escape_json(path)),
            );
        }
    }

    /// Drains pending secondary-instance activations into the host event queue.
    pub fn poll_single_instance_events(&self) -> usize {
        let activations = self.single_instance.lock().map_or_else(
            |_| Vec::new(),
            |guard| {
                guard
                    .as_ref()
                    .map_or_else(Vec::new, SingleInstanceGuard::poll_activations)
            },
        );
        let count = activations.len();
        for activation in activations {
            self.emit_launch_activation(&activation, true);
        }
        count
    }

    /// Drains global shortcut activations and actionable notification events into `__host__`.
    pub fn poll_shortcuts_and_notifications(&self) -> usize {
        let mut count = 0;
        let shortcut_events = self
            .global_shortcuts
            .lock()
            .map_or_else(|_| Vec::new(), |mut ctrl| ctrl.poll_activations());
        for ev in shortcut_events {
            count += 1;
            self.push_host_event(
                "global-shortcut",
                format!(
                    r#"{{"accelerator":"{}","actionId":"{}"}}"#,
                    escape_json(&ev.accelerator),
                    escape_json(&ev.action_id),
                ),
            );
        }

        let notif_events = self
            .notifications
            .lock()
            .map_or_else(|_| Vec::new(), |mut ctrl| ctrl.poll_events());
        for ev in notif_events {
            count += 1;
            match ev {
                NotificationEvent::Action {
                    notification_id,
                    action_id,
                    reply_text,
                } => {
                    let reply_json = reply_text.map_or_else(
                        || String::from("null"),
                        |text| format!(r#""{}""#, escape_json(&text)),
                    );
                    self.push_host_event(
                        "notification-action",
                        format!(
                            r#"{{"notificationId":"{}","actionId":"{}","replyText":{reply_json}}}"#,
                            escape_json(&notification_id),
                            escape_json(&action_id),
                        ),
                    );
                }
                NotificationEvent::Closed {
                    notification_id,
                    reason,
                } => {
                    self.push_host_event(
                        "notification-closed",
                        format!(
                            r#"{{"notificationId":"{}","reason":"{}"}}"#,
                            escape_json(&notification_id),
                            escape_json(&reason),
                        ),
                    );
                }
            }
        }
        count
    }

    /// Drains queued host events, kernel filesystem changes, and throttled OS state deltas.
    #[must_use]
    pub fn drain_host_events(&self) -> Vec<HostEvent> {
        let _ = self.poll_tray_menu_events();
        let _ = self.poll_single_instance_events();
        let _ = self.poll_shortcuts_and_notifications();
        let mut out = self
            .pending_host_events
            .lock()
            .map_or_else(|_| Vec::new(), |mut queue| std::mem::take(&mut *queue));

        let fs_changed = self.poll_fs_changed_paths();
        if !fs_changed.is_empty() {
            let encoded: Vec<String> = fs_changed
                .iter()
                .map(|p| format!(r#""{}""#, escape_json(p)))
                .collect();
            out.push(HostEvent {
                event_name: String::from("fs-changed"),
                payload_json: format!("[{}]", encoded.join(",")),
            });
        }

        let (should_poll_os, clipboard_watch_enabled) = {
            let Ok(mut state) = self.ui_state.lock() else {
                return out;
            };
            let now = Instant::now();
            let due = state
                .last_os_poll
                .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(500));
            if due {
                state.last_os_poll = Some(now);
            }
            (due, state.clipboard_watch_enabled)
        };

        if should_poll_os {
            if let Ok(mut env_guard) = self.system_env.lock() {
                if let Some((online, metered)) = env_guard.probe_live_network_status() {
                    out.push(HostEvent {
                        event_name: String::from("network-changed"),
                        payload_json: format!(r#"{{"online":{online},"metered":{metered}}}"#),
                    });
                }
                if let Some(ps) = env_guard.probe_live_power_status() {
                    let pct = ps
                        .battery_percent
                        .map_or_else(|| String::from("null"), |p| p.to_string());
                    out.push(HostEvent {
                        event_name: String::from("power-changed"),
                        payload_json: format!(
                            r#"{{"onBattery":{},"batteryPercent":{pct},"charging":{}}}"#,
                            ps.on_battery, ps.charging
                        ),
                    });
                }
            }

            let live_theme = detect_live_os_theme();
            if let Ok(mut state) = self.ui_state.lock()
                && live_theme != state.last_os_theme
            {
                state.last_os_theme = live_theme;
                out.push(HostEvent {
                    event_name: String::from("theme-changed"),
                    payload_json: format!(r#"{{"theme":"{}"}}"#, live_theme.as_str()),
                });
            }

            if clipboard_watch_enabled
                && self.has_permission(self.permissions.clipboard)
                && let Some(os_text) = read_os_clipboard()
                && let Ok(mut state) = self.ui_state.lock()
                && os_text != state.clipboard
            {
                state.clipboard.clone_from(&os_text);
                out.push(HostEvent {
                    event_name: String::from("clipboard-changed"),
                    payload_json: format!(r#"{{"text":"{}"}}"#, escape_json(&os_text)),
                });
            }
        }

        out
    }

    /// Drains all completed background host callbacks queued since the previous tick.
    #[must_use]
    pub fn drain_async_completions(&self) -> Vec<HostAsyncCompletion> {
        self.async_completions
            .lock()
            .map_or_else(|_| Vec::new(), |mut queue| std::mem::take(&mut *queue))
    }

    const fn has_permission(&self, granted: bool) -> bool {
        granted || self.permissions.full_system_access
    }

    #[must_use]
    pub(crate) const fn allows_network(&self) -> bool {
        self.has_permission(self.permissions.network)
    }

    #[must_use]
    pub(super) const fn permissions(&self) -> &AppPermissions {
        &self.permissions
    }

    #[must_use]
    pub(super) fn http_engine(&self) -> Arc<Mutex<NativeHttpEngine>> {
        Arc::clone(&self.http_engine)
    }

    #[must_use]
    pub(crate) const fn allows_filesystem_drop(&self) -> bool {
        self.has_permission(self.permissions.filesystem_drop)
    }

    fn push_completion(
        queue: &Arc<Mutex<Vec<HostAsyncCompletion>>>,
        callback_id: u64,
        payload_json: String,
    ) {
        if let Ok(mut guard) = queue.lock() {
            guard.push(HostAsyncCompletion {
                callback_id,
                payload_json,
            });
        }
    }

    fn err_json(message: &str) -> String {
        format!(r#"{{"ok":false,"error":"{}"}}"#, escape_json(message))
    }

    fn has_parent_dir(path: &str) -> bool {
        Path::new(path)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    }
}

#[cfg(test)]
mod tests {
    use super::HostBridge;
    use crate::config::AppPermissions;
    use crate::desktop::DesktopServices;
    use crate::desktop::http_codec::extract_json_string;
    use std::fs;
    use std::path::PathBuf;
    use std::process;

    #[test]
    fn host_bridge_supports_sqlite_compute_fs_and_system_env() {
        let app_id = format!("ng-host-bridge-test-{}", process::id());
        let desktop =
            DesktopServices::with_app_config(&app_id, AppPermissions::allow_all_sandboxed());
        let bridge = HostBridge::new(&desktop);

        let create_res = bridge.handle_service_call(
            r#"{"action":"sqliteExecute","sql":"CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT);"}"#,
        );
        assert!(create_res.contains(r#""ok":true"#));
        let ins_res = bridge.handle_service_call(
            r#"{"action":"sqliteExecute","sql":"INSERT INTO notes (id, title) VALUES (1, 'hello');"}"#,
        );
        assert!(ins_res.contains(r#""ok":true"#));
        let query_res = bridge.handle_service_call(
            r#"{"action":"sqliteQuery","sql":"SELECT id, title FROM notes;"}"#,
        );
        assert!(query_res.contains(r#""ok":true"#));
        assert!(query_res.contains(r#""rows":"#));
        if cfg!(target_os = "linux") {
            assert!(query_res.contains("hello"));
        }

        let fuzzy_res = bridge.handle_service_call(
            r#"{"action":"computeFuzzyFilter","items":["alpha","beta","alpaca"],"query":"alp","limit":2}"#,
        );
        assert!(fuzzy_res.contains(r#""value":"alpha""#));
        assert!(fuzzy_res.contains(r#""value":"alpaca""#));

        let hash_res = bridge.handle_service_call(r#"{"action":"computeHash","input":"ng"}"#);
        assert!(hash_res.contains(r#""ok":true"#));

        let path_res = bridge.handle_service_call(
            r#"{"action":"fsResolvePath","kind":"cache","relPath":"host-test.txt"}"#,
        );
        let resolved_path = extract_json_string(&path_res, "path").expect("resolved XDG path");
        let write_req = format!(
            r#"{{"action":"fsWriteText","path":"{}","content":"saved-content"}}"#,
            resolved_path.replace('\\', "\\\\")
        );
        assert!(
            bridge
                .handle_service_call(&write_req)
                .contains(r#""ok":true"#)
        );
        let read_req = format!(
            r#"{{"action":"fsReadText","path":"{}"}}"#,
            resolved_path.replace('\\', "\\\\")
        );
        assert!(
            bridge
                .handle_service_call(&read_req)
                .contains("saved-content")
        );
        let _ = fs::remove_file(&resolved_path);
        if let Some(parent) = PathBuf::from(&resolved_path).parent() {
            let _ = fs::remove_dir_all(parent);
        }

        let env_res = bridge.handle_service_call(r#"{"action":"systemEnv"}"#);
        assert!(env_res.contains(r#""ok":true"#));
        assert!(env_res.contains(&app_id));

        let outside_read =
            bridge.handle_service_call(r#"{"action":"fsReadText","path":"/etc/passwd"}"#);
        assert!(
            outside_read.contains("outside XDG sandbox"),
            "{outside_read}"
        );
        let outside_write = bridge.handle_service_call(
            r#"{"action":"fsWriteText","path":"/etc/ng_native_forbidden.txt","content":"nope"}"#,
        );
        assert!(
            outside_write.contains("outside XDG sandbox"),
            "{outside_write}"
        );
        let outside_watch =
            bridge.handle_service_call(r#"{"action":"fsWatchFile","path":"/etc/passwd"}"#);
        assert!(
            outside_watch.contains("outside XDG sandbox"),
            "{outside_watch}"
        );
    }

    #[test]
    fn host_bridge_enforces_network_permission_and_hits_image_cache() {
        let app_id = format!("ng-host-bridge-net-{}", process::id());
        let denied_desktop = DesktopServices::with_app_config(&app_id, AppPermissions::minimal());
        let denied_bridge = HostBridge::new(&denied_desktop);

        let denied = denied_bridge.handle_service_call(
            r#"{"action":"httpAsync","callbackId":7,"method":"GET","url":"https://example.test/api"}"#,
        );
        assert!(denied.contains(r#""denied":true"#));
        let completions = denied_bridge.drain_async_completions();
        assert_eq!(completions.len(), 1);
        assert_eq!(completions[0].callback_id, 7);
        assert!(completions[0].payload_json.contains(r#""status":403"#));

        let url = format!("https://cdn.example.test/avatar-{}.png", process::id());
        let env_desktop =
            DesktopServices::with_app_config(&app_id, AppPermissions::allow_all_sandboxed());
        let bridge = HostBridge::new(&env_desktop);
        let resolve_req = format!(r#"{{"action":"systemEnv","src":"{url}","width":64}}"#);
        let env_res = bridge.handle_service_call(&resolve_req);
        let img_with_query =
            extract_json_string(&env_res, "resolvedImage").expect("resolved image");
        let clean_path = img_with_query.split('?').next().expect("clean cache path");
        let cache_file = PathBuf::from(clean_path);
        if let Some(parent) = cache_file.parent() {
            fs::create_dir_all(parent).expect("create test cache parent dir");
        }
        fs::write(&cache_file, b"PNG_BYTES").expect("seed cached image");

        // Even when cached on disk, minimal() must deny downloadImageAsync before probing disk.
        let denied_img_payload =
            format!(r#"{{"action":"downloadImageAsync","callbackId":9,"url":"{url}","width":64}}"#);
        let denied_img_reply = denied_bridge.handle_service_call(&denied_img_payload);
        assert!(
            denied_img_reply.contains(r#""denied":true"#),
            "{denied_img_reply}"
        );
        let img_completions = denied_bridge.drain_async_completions();
        assert_eq!(img_completions.len(), 1);
        assert!(
            img_completions[0]
                .payload_json
                .contains("Permission denied")
        );

        let download_payload =
            format!(r#"{{"action":"downloadImageAsync","callbackId":8,"url":"{url}","width":64}}"#);
        let download_reply = bridge.handle_service_call(&download_payload);
        assert!(download_reply.contains(r#""ok":true"#));
        assert!(download_reply.contains(r#""cached":true"#));
        assert_eq!(bridge.drain_async_completions(), Vec::new());

        let _ = fs::remove_file(&cache_file);
        if let Some(parent) = cache_file.parent().and_then(|p| p.parent()) {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn host_bridge_supports_window_geometry_menus_tray_and_shortcuts() {
        let app_id = format!("ng-host-bridge-ui-{}", process::id());
        let desktop =
            DesktopServices::with_app_config(&app_id, AppPermissions::allow_all_sandboxed());
        let bridge = HostBridge::new(&desktop);

        let set_geom = bridge.handle_service_call(
            r#"{"action":"windowSetGeometry","width":1240,"height":820,"x":40,"y":60,"maximized":true}"#,
        );
        assert!(set_geom.contains(r#""width":1240"#));
        assert!(set_geom.contains(r#""maximized":true"#));
        let get_geom = bridge.handle_service_call(r#"{"action":"windowGetGeometry"}"#);
        assert!(get_geom.contains(r#""width":1240"#));

        let menu_res = bridge.handle_service_call(
            r#"{"action":"menuSetItems","items":[{"id":"refresh","label":"Refresh","accelerator":"<Control>r","enabled":true}]}"#,
        );
        assert!(menu_res.contains(r#""id":"refresh""#));
        let menu_get = bridge.handle_service_call(r#"{"action":"menuGetItems"}"#);
        assert!(menu_get.contains(r#""accelerator":"<Control>r""#));

        let tray_res = bridge.handle_service_call(
            r#"{"action":"traySetState","visible":true,"icon":"app-tray","tooltip":"Running","menuItems":[{"id":"quit","label":"Quit","enabled":true}]}"#,
        );
        assert!(tray_res.contains(r#""visible":true"#));
        assert!(tray_res.contains(r#""tooltip":"Running""#));
        assert!(
            bridge
                .handle_service_call(r#"{"action":"trayGetState"}"#)
                .contains("app-tray")
        );

        let sc_reg = bridge.handle_service_call(
            r#"{"action":"shortcutRegister","accelerator":"<Control>f","actionId":"search"}"#,
        );
        assert!(sc_reg.contains(r#""actionId":"search""#));
        let sc_unreg = bridge
            .handle_service_call(r#"{"action":"shortcutUnregister","accelerator":"<Control>f"}"#);
        assert!(sc_unreg.contains(r#""shortcuts":[]"#));

        let cfg_res = bridge.handle_service_call(
            r#"{"action":"fsResolvePath","kind":"config","relPath":"window-state.json"}"#,
        );
        if let Some(path) = extract_json_string(&cfg_res, "path") {
            let p = PathBuf::from(path);
            let _ = fs::remove_file(&p);
            if let Some(parent) = p.parent() {
                let _ = fs::remove_dir_all(parent);
            }
        }
    }

    #[test]
    fn host_bridge_supports_confirm_dialogs() {
        let desktop = DesktopServices::new();
        let bridge = HostBridge::new(&desktop);

        let default_yes = bridge.handle_service_call(
            r#"{"action":"dialogConfirm","title":"Close","message":"Save first?","defaultConfirmed":true}"#,
        );
        assert!(default_yes.contains(r#""confirmed":true"#));

        let set_no =
            bridge.handle_service_call(r#"{"action":"dialogConfirmSetNext","confirmed":false}"#);
        assert!(set_no.contains(r#""ok":true"#));

        let overridden = bridge.handle_service_call(
            r#"{"action":"dialogConfirm","title":"Overwrite","message":"Replace?","defaultConfirmed":true}"#,
        );
        assert!(overridden.contains(r#""confirmed":false"#));
    }

    #[test]
    fn host_bridge_poll_fs_changed_paths_drains_watched_file_changes() {
        let app_id = format!("ng-host-bridge-fswatch-{}", process::id());
        let desktop =
            DesktopServices::with_app_config(&app_id, AppPermissions::allow_all_sandboxed());
        let bridge = HostBridge::new(&desktop);

        let path_res = bridge.handle_service_call(
            r#"{"action":"fsResolvePath","kind":"data","relPath":"watched/demo.txt"}"#,
        );
        let file_path = extract_json_string(&path_res, "path").expect("resolved data path");
        let p = PathBuf::from(&file_path);

        let write_req = format!(
            r#"{{"action":"fsWriteText","path":"{}","content":"v1"}}"#,
            super::escape_json(&file_path)
        );
        assert!(
            bridge
                .handle_service_call(&write_req)
                .contains(r#""ok":true"#)
        );

        let watch_req = format!(
            r#"{{"action":"fsWatchFile","path":"{}"}}"#,
            super::escape_json(&file_path)
        );
        assert!(
            bridge
                .handle_service_call(&watch_req)
                .contains(r#""ok":true"#)
        );
        assert_eq!(bridge.poll_fs_changed_paths(), Vec::<String>::new());

        fs::write(&p, "v2-updated-externally").expect("modify watched file externally");
        let changed = bridge.poll_fs_changed_paths();
        assert_eq!(changed, vec![file_path]);
        assert_eq!(bridge.poll_fs_changed_paths(), Vec::<String>::new());

        drop(bridge);
        if let Some(parent) = p.parent().and_then(|d| d.parent()) {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn host_bridge_pushes_clipboard_menu_and_tray_host_events() {
        let desktop = DesktopServices::with_app_config(
            "ng-host-events-test",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&desktop);

        let clip_set =
            bridge.handle_service_call(r#"{"action":"clipboardSet","text":"hello native"}"#);
        assert!(clip_set.contains(r#""ok":true"#));
        let clip_get = bridge.handle_service_call(r#"{"action":"clipboardGet"}"#);
        assert!(clip_get.contains(r#""text":"hello native""#));
        let clip_watch =
            bridge.handle_service_call(r#"{"action":"clipboardWatch","enabled":false}"#);
        assert!(clip_watch.contains(r#""watching":false"#));

        let menu_res =
            bridge.handle_service_call(r#"{"action":"menuTriggerAction","actionId":"file.save"}"#);
        assert!(menu_res.contains(r#""ok":true"#));
        let tray_res =
            bridge.handle_service_call(r#"{"action":"trayTriggerAction","actionId":"tray.open"}"#);
        assert!(tray_res.contains(r#""ok":true"#));

        let events = bridge.drain_host_events();
        assert!(events.iter().any(|ev| {
            ev.event_name == "clipboard-changed" && ev.payload_json.contains("hello native")
        }));
        assert!(
            events.iter().any(|ev| {
                ev.event_name == "menu-action" && ev.payload_json.contains("file.save")
            })
        );
        assert!(
            events.iter().any(|ev| {
                ev.event_name == "tray-action" && ev.payload_json.contains("tray.open")
            })
        );
    }

    #[test]
    fn host_bridge_enforces_scoped_network_hosts_and_fs_allow_paths() {
        let shared_dir =
            std::env::temp_dir().join(format!("ng-host-bridge-scoped-fs-{}", process::id()));
        fs::create_dir_all(&shared_dir).expect("create scoped shared dir");
        let allowed_file = shared_dir.join("note.txt");

        let mut perms = AppPermissions::allow_all_sandboxed();
        perms.network_allow_hosts = vec![String::from("api.github.com")];
        perms.fs_allow_paths = vec![shared_dir.to_string_lossy().into_owned()];

        let desktop = DesktopServices::with_app_config("ng-host-scoped-test", perms);
        let bridge = HostBridge::new(&desktop);

        let sync_denied = bridge.handle_service_call(
            r#"{"action":"httpSync","method":"GET","url":"https://evil.example/steal"}"#,
        );
        assert!(sync_denied.contains(r#""status":403"#), "{sync_denied}");

        let async_denied = bridge.handle_service_call(
            r#"{"action":"httpAsync","callbackId":11,"method":"GET","url":"https://evil.example/steal"}"#,
        );
        assert!(async_denied.contains(r#""denied":true"#), "{async_denied}");
        let completions = bridge.drain_async_completions();
        assert_eq!(completions.len(), 1);
        assert!(completions[0].payload_json.contains(r#""status":403"#));

        let write_req = format!(
            r#"{{"action":"fsWriteText","path":"{}","content":"scoped ok"}}"#,
            super::escape_json(&allowed_file.to_string_lossy())
        );
        assert!(
            bridge
                .handle_service_call(&write_req)
                .contains(r#""ok":true"#)
        );
        let read_req = format!(
            r#"{{"action":"fsReadText","path":"{}"}}"#,
            super::escape_json(&allowed_file.to_string_lossy())
        );
        assert!(
            bridge
                .handle_service_call(&read_req)
                .contains(r#""content":"scoped ok""#)
        );

        let traversal_req = format!(
            r#"{{"action":"fsReadText","path":"{}/../etc/passwd"}}"#,
            super::escape_json(&shared_dir.to_string_lossy())
        );
        assert!(
            bridge
                .handle_service_call(&traversal_req)
                .contains("Path traversal")
        );

        let _ = fs::remove_dir_all(&shared_dir);
    }

    #[test]
    fn host_bridge_enforces_secure_storage_permission_and_exposes_power_status() {
        let minimal_desktop =
            DesktopServices::with_app_config("ng-secret-denied", AppPermissions::minimal());
        let denied_bridge = HostBridge::new(&minimal_desktop);
        assert!(
            denied_bridge
                .handle_service_call(r#"{"action":"secretSet","key":"k","value":"v"}"#)
                .contains("Permission denied: secure-storage")
        );
        assert!(
            denied_bridge
                .handle_service_call(r#"{"action":"secretGet","key":"k"}"#)
                .contains("Permission denied: secure-storage")
        );

        let allowed_desktop = DesktopServices::with_app_config(
            "ng-secret-allowed",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&allowed_desktop);
        assert!(
            bridge
                .handle_service_call(r#"{"action":"secretSet","key":"jwt","value":"s3cr3t"}"#)
                .contains(r#""ok":true"#)
        );
        assert!(
            bridge
                .handle_service_call(r#"{"action":"secretGet","key":"jwt"}"#)
                .contains(r#""value":"s3cr3t""#)
        );
        assert!(
            bridge
                .handle_service_call(r#"{"action":"secretDelete","key":"jwt"}"#)
                .contains(r#""deleted":true"#)
        );
        assert!(
            bridge
                .handle_service_call(r#"{"action":"secretGet","key":"jwt"}"#)
                .contains(r#""value":null"#)
        );
        for bad_req in [
            r#"{"action":"secretGet","key":"--help"}"#,
            r#"{"action":"secretGet","key":" --help"}"#,
            r#"{"action":"secretSet","key":"--collection=session","value":"sentinel-marker"}"#,
            r#"{"action":"secretDelete","key":"-a"}"#,
        ] {
            let res = bridge.handle_service_call(bad_req);
            assert!(
                res.contains(r#""ok":false"#),
                "expected error for {bad_req}, got {res}"
            );
        }
        let power = bridge.handle_service_call(r#"{"action":"powerGetStatus"}"#);
        assert!(power.contains(r#""onBattery":"#), "{power}");
    }

    #[test]
    fn enforces_permissions_and_cancellation_for_streaming_and_websockets() {
        let denied_desktop =
            DesktopServices::with_app_config("ng-stream-denied", AppPermissions::minimal());
        let denied_bridge = HostBridge::new(&denied_desktop);
        assert!(
            denied_bridge
                .handle_service_call(
                    r#"{"action":"httpStreamStart","url":"https://example.com/events"}"#
                )
                .contains("Permission denied: network")
        );
        assert!(
            denied_bridge
                .handle_service_call(r#"{"action":"wsConnect","url":"ws://127.0.0.1:9000/ws"}"#)
                .contains("Permission denied: network")
        );

        let allowed_desktop = DesktopServices::with_app_config(
            "ng-stream-allowed",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&allowed_desktop);
        let cancel_missing =
            bridge.handle_service_call(r#"{"action":"httpCancel","callbackId":9999}"#);
        assert!(cancel_missing.contains(r#""cancelled":false"#));
        let ws_close_missing =
            bridge.handle_service_call(r#"{"action":"wsClose","socketId":9999}"#);
        assert!(ws_close_missing.contains(r#""closed":false"#));

        let monitors = bridge.handle_service_call(r#"{"action":"monitorsList"}"#);
        assert!(
            monitors.contains(r#""ok":true"#) && monitors.contains(r#""monitors":["Workspace" "#)
                || monitors.contains(r#""monitors":[{"#),
            "{monitors}"
        );
        let acq = bridge.handle_service_call(
            r#"{"action":"wakeLockAcquire","kind":"display","reason":"test"}"#,
        );
        assert!(
            acq.contains(r#""ok":true"#) && acq.contains(r#""lockId":1"#),
            "{acq}"
        );
        let status = bridge.handle_service_call(r#"{"action":"wakeLockStatus"}"#);
        assert!(status.contains(r#""activeCount":1"#), "{status}");
        let rel = bridge.handle_service_call(r#"{"action":"wakeLockRelease","lockId":1}"#);
        assert!(rel.contains(r#""released":true"#), "{rel}");
        let status_after = bridge.handle_service_call(r#"{"action":"wakeLockStatus"}"#);
        assert!(
            status_after.contains(r#""activeCount":0"#),
            "{status_after}"
        );
    }

    #[test]
    fn tray_menu_controller_syncs_and_routes_native_activations() {
        let desktop = DesktopServices::with_app_config(
            "ng-tray-menu-test",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&desktop);

        let menu_res = bridge.handle_service_call(
            r#"{"action":"menuSetItems","items":[{"id":"file.open","label":"Open","accelerator":"<Control>o","enabled":true}]}"#,
        );
        assert!(menu_res.contains(r#""ok":true"#), "{menu_res}");
        assert!(menu_res.contains(r#""syncCount":1"#), "{menu_res}");

        // Identical menu call skips redundant FFI sync via Flyweight guard
        let menu_res2 = bridge.handle_service_call(
            r#"{"action":"menuSetItems","items":[{"id":"file.open","label":"Open","accelerator":"<Control>o","enabled":true}]}"#,
        );
        assert!(menu_res2.contains(r#""syncCount":1"#), "{menu_res2}");

        let tray_res = bridge.handle_service_call(
            r#"{"action":"traySetState","visible":true,"icon":"app-tray","tooltip":"Active","menuItems":[{"id":"tray.disabled","label":"Disabled","enabled":false},{"id":"tray.show","label":"Show","enabled":true}]}"#,
        );
        assert!(tray_res.contains(r#""attached":true"#), "{tray_res}");

        let snap = bridge.tray_menu_snapshot();
        assert!(snap.tray_attached);
        assert_eq!(snap.menu_item_count, 1);
        assert_eq!(snap.tray_item_count, 2);
        assert_eq!(snap.sync_count, 2);

        let denied = bridge
            .handle_service_call(r#"{"action":"trayTriggerAction","actionId":"tray.disabled"}"#);
        assert!(denied.contains("Tray action is disabled"), "{denied}");

        bridge.inject_tray_menu_event(crate::desktop::NativeMenuTrayEvent::MenuAction(
            String::from("file.open"),
        ));
        bridge.inject_tray_menu_event(crate::desktop::NativeMenuTrayEvent::TrayAction(
            String::from("tray.show"),
        ));

        let events = bridge.drain_host_events();
        assert!(
            events
                .iter()
                .any(|e| e.event_name == "menu-action" && e.payload_json.contains("file.open"))
        );
        assert!(
            events
                .iter()
                .any(|e| e.event_name == "tray-action" && e.payload_json.contains("tray.show"))
        );
    }

    #[test]
    fn clipboard_image_files_and_outgoing_drag_enforce_permissions_and_roundtrip() {
        let denied_desktop =
            DesktopServices::with_app_config("ng-clip-denied", AppPermissions::minimal());
        let denied_bridge = HostBridge::new(&denied_desktop);
        assert!(
            denied_bridge
                .handle_service_call(r#"{"action":"clipboardReadImage"}"#)
                .contains("Permission denied: clipboard")
        );
        assert!(
            denied_bridge
                .handle_service_call(r#"{"action":"dragStart","kind":"files","files":["/tmp/a"]}"#)
                .contains("Permission denied: filesystem-xdg")
        );

        let desktop = DesktopServices::with_app_config(
            "ng-clip-allowed",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&desktop);

        let bad_png = bridge
            .handle_service_call(r#"{"action":"clipboardWriteImage","pngBase64":"bm90LXBuZw=="}"#);
        assert!(bad_png.contains("Invalid PNG"), "{bad_png}");

        let png_b64 = crate::desktop::clipboard_and_dnd::encode_base64(&[
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A,
        ]);
        let write_img = bridge.handle_service_call(&format!(
            r#"{{"action":"clipboardWriteImage","pngBase64":"{png_b64}"}}"#
        ));
        assert!(write_img.contains(r#""ok":true"#), "{write_img}");
        let read_img = bridge.handle_service_call(r#"{"action":"clipboardReadImage"}"#);
        assert!(read_img.contains(&png_b64), "{read_img}");

        let write_files = bridge.handle_service_call(
            r#"{"action":"clipboardWriteFiles","files":["/tmp/report.pdf","/tmp/chart.png"]}"#,
        );
        assert!(write_files.contains(r#""count":2"#), "{write_files}");
        let read_files = bridge.handle_service_call(r#"{"action":"clipboardReadFiles"}"#);
        assert!(
            read_files.contains("/tmp/report.pdf") && read_files.contains("/tmp/chart.png"),
            "{read_files}"
        );

        let drag = bridge.handle_service_call(
            r#"{"action":"dragStart","kind":"files","files":["/tmp/report.pdf"],"mimeType":"text/uri-list"}"#,
        );
        assert!(
            drag.contains(r#""started":true"#) && drag.contains(r#""itemCount":1"#),
            "{drag}"
        );
        let events = bridge.drain_host_events();
        assert!(
            events
                .iter()
                .any(|e| e.event_name == "drag-started" && e.payload_json.contains("files"))
        );
    }

    #[test]
    fn emit_launch_activation_queues_second_instance_open_url_and_open_file_events() {
        let desktop = DesktopServices::with_app_config(
            "ng-si-bridge-test",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&desktop);
        let act = crate::desktop::classify_launch_args(
            &[
                String::from("myapp://pokemon/150"),
                String::from("/tmp/deck.ngb"),
            ],
            "/tmp",
        );

        bridge.emit_launch_activation(&act, true);
        let events = bridge.drain_host_events();
        assert!(
            events.iter().any(|e| e.event_name == "second-instance"
                && e.payload_json.contains("myapp://pokemon/150"))
        );
        assert!(
            events
                .iter()
                .any(|e| e.event_name == "open-url"
                    && e.payload_json.contains("myapp://pokemon/150"))
        );
        assert!(
            events
                .iter()
                .any(|e| e.event_name == "open-file" && e.payload_json.contains("/tmp/deck.ngb"))
        );
    }

    #[test]
    fn global_shortcuts_and_actionable_notifications_enforce_permissions_and_push_events() {
        let denied_desktop =
            DesktopServices::with_app_config("ng-notif-denied", AppPermissions::minimal());
        let denied_bridge = HostBridge::new(&denied_desktop);
        assert!(
            denied_bridge
                .handle_service_call(
                    r#"{"action":"notificationSend","title":"Hi","body":"Denied"}"#,
                )
                .contains("Permission denied: notifications")
        );

        let desktop = DesktopServices::with_app_config(
            "ng-notif-allowed",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&desktop);

        let reg = bridge.handle_service_call(
            r#"{"action":"globalShortcutRegister","accelerator":"CommandOrControl+Shift+K","actionId":"quick-capture"}"#,
        );
        assert!(reg.contains("quick-capture"), "{reg}");
        bridge
            .global_shortcuts
            .lock()
            .unwrap()
            .inject_activation("CommandOrControl+Shift+K")
            .unwrap();

        let sent = bridge.handle_service_call(
            r#"{"action":"notificationSend","title":"New Reply","body":"Ping","urgency":"critical","actions":[{"id":"open","label":"Open"}],"replyPlaceholder":"Reply..."}"#,
        );
        assert!(sent.contains("notif-1"), "{sent}");

        let triggered = bridge.handle_service_call(
            r#"{"action":"notificationTriggerAction","id":"notif-1","actionId":"reply","replyText":"On it!"}"#,
        );
        assert!(triggered.contains(r#""ok":true"#), "{triggered}");

        let events = bridge.drain_host_events();
        assert!(
            events
                .iter()
                .any(|e| e.event_name == "global-shortcut"
                    && e.payload_json.contains("quick-capture"))
        );
        assert!(events.iter().any(|e| {
            e.event_name == "notification-action" && e.payload_json.contains("On it!")
        }));

        let dismissed =
            bridge.handle_service_call(r#"{"action":"notificationDismiss","id":"notif-1"}"#);
        assert!(dismissed.contains(r#""dismissed":true"#), "{dismissed}");
        let close_events = bridge.drain_host_events();
        assert!(close_events.iter().any(|e| {
            e.event_name == "notification-closed" && e.payload_json.contains("dismissed")
        }));
    }
}
