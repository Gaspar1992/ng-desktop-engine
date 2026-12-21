//! Native desktop OS integration services (`HTTP`, `SQLite`, `inotify`/`kqueue`/`Win32`
//! file watchers, multi-threaded compute pool, portals, and system environment).

use crate::config::AppPermissions;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub mod json;
pub mod net;
pub mod os;
pub mod storage;

pub use clipboard_and_dnd::{
    NativeClipboardDndController, OsClipboardBackend, OutgoingDragRequest, OutgoingDragResult,
};
pub use net::{http_codec, http_native, http_stream, url, websocket};
pub use os::{
    clipboard_and_dnd, compute_pool, display_and_power, fs_watcher, os_portals,
    shortcuts_and_notifications, single_instance, system_env, tray_and_menu,
};
pub use storage::{secure_storage, sqlite_sys};
pub use tray_and_menu::{
    NativeMenuTrayEvent, NativeTrayMenuController, OsTrayMenuBackend, TrayMenuDriverSnapshot,
};

pub use compute_pool::{ComputeMatch, NativeComputePool};
pub use display_and_power::{
    MonitorInfo, WakeLockKind, WakeLockManager, clamp_window_geometry_to_monitors,
    enumerate_monitors,
};
pub use fs_watcher::{NativeFsManager, OsFileWatcherBackend, XdgDirKind};
pub use http_native::{
    NativeHttpCallKind, NativeHttpConfig, NativeHttpEngine, NativeHttpRequest, NativeHttpResponse,
    OsHttpPlatform,
};
pub use os_portals::{
    OsDesktopPortalBackend, detect_live_os_theme, detect_os_theme, probe_os_portal_driver,
    read_os_clipboard, write_os_clipboard,
};
pub use secure_storage::NativeSecureStorage;
pub use shortcuts_and_notifications::{
    GlobalShortcutActivation, GlobalShortcutBinding, NativeGlobalShortcutController,
    NativeNotificationController, NotificationActionButton, NotificationEvent, NotificationUrgency,
    OsGlobalShortcutBackend, OsNotificationBackend, RichNotificationRequest,
    parse_global_accelerator,
};
pub use single_instance::{
    LaunchActivation, SingleInstanceGuard, SingleInstanceOutcome, acquire_single_instance,
    classify_launch_args, parse_activation_json, serialize_activation_json,
};
pub use sqlite_sys::{NativeSqliteDatabase, OsSqliteBackend};
pub use system_env::{NativeSystemEnv, OsSystemEnvBackend, PowerStatus};

/// Native system color scheme synchronized with GTK4 (`GtkSettings`) / Libadwaita (`AdwStyleManager`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopTheme {
    Dark,
    Light,
}

impl DesktopTheme {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("light") {
            Self::Light
        } else {
            Self::Dark
        }
    }
}

/// Native desktop notification record (`GNotification` / Freedesktop Notification spec).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopNotification {
    pub title: String,
    pub body: String,
    pub icon: Option<String>,
}

/// Native file dialog operation (`GtkFileDialog` open / save).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileDialogKind {
    Open,
    Save,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogRequest {
    pub kind: FileDialogKind,
    pub title: String,
    pub suggested_path: String,
}

/// Native modal confirmation dialog operation (`AdwAlertDialog` / `ContentDialog` / `NSAlert`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmDialogRequest {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub default_confirmed: bool,
    pub confirmed: bool,
}

/// Persistent desktop window geometry & state (`window-state.json` in XDG config).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowGeometry {
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub maximized: bool,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            width: 1020,
            height: 720,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

/// Native application menu bar item (`GMenu` / macOS `NSMenu` / Windows `MenuBar`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppMenuItem {
    pub id: String,
    pub label: String,
    pub accelerator: Option<String>,
    pub enabled: bool,
}

/// Native system tray / status icon configuration (`AppIndicator` / `NSStatusItem` / `NOTIFYICONDATA`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrayState {
    pub visible: bool,
    pub icon: String,
    pub tooltip: String,
    pub menu_items: Vec<AppMenuItem>,
}

/// Registered native window/global keyboard accelerator binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutBinding {
    pub accelerator: String,
    pub action_id: String,
}

/// Cross-platform Desktop OS & Native HTTP service hub for Phase 5 (`@ng-desktop/desktop` & `@ng-desktop/http`).
pub struct DesktopServices {
    app_id: String,
    permissions: AppPermissions,
    theme: DesktopTheme,
    clipboard: String,
    notifications: Vec<DesktopNotification>,
    file_dialogs: Vec<FileDialogRequest>,
    confirm_dialogs: Vec<ConfirmDialogRequest>,
    next_confirm_response: Option<bool>,
    window_geometry: WindowGeometry,
    app_menu: Vec<AppMenuItem>,
    tray_state: TrayState,
    shortcuts: Vec<ShortcutBinding>,
    http_engine: Arc<Mutex<NativeHttpEngine>>,
    sqlite: NativeSqliteDatabase,
    system_env: NativeSystemEnv,
    compute: NativeComputePool,
    fs_manager: NativeFsManager,
}

impl Default for DesktopServices {
    fn default() -> Self {
        Self::new()
    }
}

impl DesktopServices {
    pub fn new() -> Self {
        Self::with_app_config("ng-desktop-app", AppPermissions::allow_all_sandboxed())
    }

    /// Creates a `DesktopServices` instance with an explicit application identifier and capability manifest.
    pub fn with_app_config(app_id: &str, permissions: AppPermissions) -> Self {
        let http_engine = Arc::new(Mutex::new(NativeHttpEngine::with_permissions(
            permissions.clone(),
        )));
        Self::with_app_config_and_http(app_id, permissions, http_engine)
    }

    /// Creates a `DesktopServices` instance sharing an existing warm `NativeHttpEngine` pool.
    pub fn with_http_engine(http_engine: Arc<Mutex<NativeHttpEngine>>) -> Self {
        Self::with_app_config_and_http(
            "ng-desktop-app",
            AppPermissions::allow_all_sandboxed(),
            http_engine,
        )
    }

    /// Creates a `DesktopServices` instance parameterized by app id, sandbox permissions, and HTTP pool.
    pub fn with_app_config_and_http(
        app_id: &str,
        permissions: AppPermissions,
        http_engine: Arc<Mutex<NativeHttpEngine>>,
    ) -> Self {
        if let Ok(mut guard) = http_engine.lock() {
            guard.set_permissions(permissions.clone());
        }
        let detected_theme = detect_os_theme();
        Self {
            app_id: String::from(app_id),
            permissions,
            theme: detected_theme,
            clipboard: String::new(),
            notifications: Vec::new(),
            file_dialogs: Vec::new(),
            confirm_dialogs: Vec::new(),
            next_confirm_response: None,
            window_geometry: WindowGeometry::default(),
            app_menu: Vec::new(),
            tray_state: TrayState::default(),
            shortcuts: Vec::new(),
            http_engine,
            sqlite: NativeSqliteDatabase::new_in_memory(),
            system_env: NativeSystemEnv::detect_for_app(app_id),
            compute: NativeComputePool::new(),
            fs_manager: NativeFsManager::new(app_id),
        }
    }

    #[must_use]
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    #[must_use]
    pub const fn portal_backend(&self) -> OsDesktopPortalBackend {
        OsDesktopPortalBackend::current()
    }

    #[must_use]
    pub fn is_os_portal_available(&self) -> bool {
        let _ = self.app_id();
        probe_os_portal_driver()
    }

    #[must_use]
    pub const fn permissions(&self) -> &AppPermissions {
        &self.permissions
    }

    #[must_use]
    pub const fn check_network_allowed(&self) -> bool {
        self.permissions.network || self.permissions.full_system_access
    }

    #[must_use]
    pub const fn check_sqlite_allowed(&self) -> bool {
        self.permissions.sqlite || self.permissions.full_system_access
    }

    #[must_use]
    pub const fn check_filesystem_xdg_allowed(&self) -> bool {
        self.permissions.filesystem_xdg || self.permissions.full_system_access
    }

    #[must_use]
    pub const fn check_filesystem_dialogs_allowed(&self) -> bool {
        self.permissions.filesystem_dialogs || self.permissions.full_system_access
    }

    #[must_use]
    pub const fn check_clipboard_allowed(&self) -> bool {
        self.permissions.clipboard || self.permissions.full_system_access
    }

    #[must_use]
    pub const fn check_notifications_allowed(&self) -> bool {
        self.permissions.notifications || self.permissions.full_system_access
    }

    #[must_use]
    pub const fn check_compute_allowed(&self) -> bool {
        self.permissions.compute_threads || self.permissions.full_system_access
    }

    pub const fn compute(&self) -> &NativeComputePool {
        &self.compute
    }

    pub const fn fs_manager(&self) -> &NativeFsManager {
        &self.fs_manager
    }

    pub const fn fs_manager_mut(&mut self) -> &mut NativeFsManager {
        &mut self.fs_manager
    }

    pub const fn sqlite(&self) -> &NativeSqliteDatabase {
        &self.sqlite
    }

    pub const fn sqlite_mut(&mut self) -> &mut NativeSqliteDatabase {
        &mut self.sqlite
    }

    pub const fn system_env(&self) -> &NativeSystemEnv {
        &self.system_env
    }

    pub const fn system_env_mut(&mut self) -> &mut NativeSystemEnv {
        &mut self.system_env
    }

    pub fn shared_http_engine(&self) -> Arc<Mutex<NativeHttpEngine>> {
        Arc::clone(&self.http_engine)
    }

    pub const fn theme(&self) -> DesktopTheme {
        self.theme
    }

    pub const fn set_theme(&mut self, theme: DesktopTheme) {
        self.theme = theme;
    }

    pub fn clipboard(&self) -> &str {
        &self.clipboard
    }

    pub fn set_clipboard(&mut self, text: &str) {
        if self.check_clipboard_allowed() {
            text.clone_into(&mut self.clipboard);
        }
    }

    pub fn send_notification(&mut self, title: &str, body: &str, icon: Option<&str>) {
        if self.check_notifications_allowed() {
            self.notifications.push(DesktopNotification {
                title: String::from(title),
                body: String::from(body),
                icon: icon.map(String::from),
            });
        }
    }

    pub fn notifications(&self) -> &[DesktopNotification] {
        &self.notifications
    }

    pub fn open_file_dialog(&mut self, title: &str, default_path: &str) -> String {
        if !self.check_filesystem_dialogs_allowed() {
            return String::new();
        }
        let resolved = if default_path.trim().is_empty() {
            String::from("/home/user/document.txt")
        } else {
            String::from(default_path)
        };
        self.file_dialogs.push(FileDialogRequest {
            kind: FileDialogKind::Open,
            title: String::from(title),
            suggested_path: resolved.clone(),
        });
        resolved
    }

    pub fn save_file_dialog(&mut self, title: &str, suggested_name: &str) -> String {
        if !self.check_filesystem_dialogs_allowed() {
            return String::new();
        }
        let resolved = if suggested_name.trim().is_empty() {
            String::from("/home/user/untitled.txt")
        } else {
            String::from(suggested_name)
        };
        self.file_dialogs.push(FileDialogRequest {
            kind: FileDialogKind::Save,
            title: String::from(title),
            suggested_path: resolved.clone(),
        });
        resolved
    }

    pub fn file_dialogs(&self) -> &[FileDialogRequest] {
        &self.file_dialogs
    }

    pub const fn set_next_confirm_dialog_response(&mut self, confirmed: bool) {
        self.next_confirm_response = Some(confirmed);
    }

    pub fn confirm_dialog(
        &mut self,
        title: &str,
        message: &str,
        confirm_label: &str,
        cancel_label: &str,
        default_confirmed: bool,
    ) -> bool {
        let confirmed = self
            .next_confirm_response
            .take()
            .unwrap_or(default_confirmed);
        let confirm = if confirm_label.trim().is_empty() {
            "OK"
        } else {
            confirm_label
        };
        let cancel = if cancel_label.trim().is_empty() {
            "Cancel"
        } else {
            cancel_label
        };
        self.confirm_dialogs.push(ConfirmDialogRequest {
            title: String::from(title),
            message: String::from(message),
            confirm_label: String::from(confirm),
            cancel_label: String::from(cancel),
            default_confirmed,
            confirmed,
        });
        confirmed
    }

    #[must_use]
    pub fn confirm_dialogs(&self) -> &[ConfirmDialogRequest] {
        &self.confirm_dialogs
    }

    #[must_use]
    pub const fn window_geometry(&self) -> &WindowGeometry {
        &self.window_geometry
    }

    pub const fn set_window_geometry(&mut self, geometry: WindowGeometry) {
        self.window_geometry = geometry;
    }

    #[must_use]
    pub fn app_menu(&self) -> &[AppMenuItem] {
        &self.app_menu
    }

    pub fn set_app_menu(&mut self, items: Vec<AppMenuItem>) {
        self.app_menu = items;
    }

    #[must_use]
    pub const fn tray_state(&self) -> &TrayState {
        &self.tray_state
    }

    pub fn set_tray_state(&mut self, state: TrayState) {
        self.tray_state = state;
    }

    #[must_use]
    pub fn shortcuts(&self) -> &[ShortcutBinding] {
        &self.shortcuts
    }

    pub fn register_shortcut(&mut self, accelerator: &str, action_id: &str) {
        let clean_acc = accelerator.trim();
        let clean_action = action_id.trim();
        if clean_acc.is_empty() || clean_action.is_empty() {
            return;
        }
        if let Some(existing) = self
            .shortcuts
            .iter_mut()
            .find(|item| item.accelerator == clean_acc)
        {
            clean_action.clone_into(&mut existing.action_id);
        } else {
            self.shortcuts.push(ShortcutBinding {
                accelerator: String::from(clean_acc),
                action_id: String::from(clean_action),
            });
        }
    }

    pub fn unregister_shortcut(&mut self, accelerator: &str) -> bool {
        let before = self.shortcuts.len();
        self.shortcuts
            .retain(|item| item.accelerator != accelerator);
        self.shortcuts.len() < before
    }

    pub fn configure_http(&mut self, config: NativeHttpConfig) {
        if let Ok(mut engine) = self.http_engine.lock() {
            engine.set_config(config);
        }
    }

    pub fn http_config(&self) -> NativeHttpConfig {
        self.http_engine
            .lock()
            .map_or_else(|_| NativeHttpConfig::default(), |e| e.config().clone())
    }

    pub fn register_http_endpoint(&mut self, method: &str, url: &str, status: u16, body: &str) {
        if let Ok(mut engine) = self.http_engine.lock() {
            engine.register_http_endpoint(method, url, status, body);
        }
    }

    pub fn execute_http(&mut self, request: &NativeHttpRequest) -> NativeHttpResponse {
        if !self.check_network_allowed() {
            return Self::permission_denied_http_response(request);
        }
        self.http_engine.lock().map_or_else(
            |_| NativeHttpResponse {
                status: 500,
                status_text: String::from("Lock Error"),
                body: String::new(),
                headers: std::collections::HashMap::new(),
                transport: String::from("error"),
                call_kind: request.call_kind,
                cached: false,
            },
            |mut engine| engine.execute_http(request),
        )
    }

    pub fn execute_http_batch(
        &mut self,
        requests: &[NativeHttpRequest],
    ) -> Vec<NativeHttpResponse> {
        if !self.check_network_allowed() {
            return requests
                .iter()
                .map(Self::permission_denied_http_response)
                .collect();
        }
        self.http_engine
            .lock()
            .map_or_else(|_| Vec::new(), |mut engine| engine.execute_batch(requests))
    }

    fn permission_denied_http_response(request: &NativeHttpRequest) -> NativeHttpResponse {
        NativeHttpResponse {
            status: 403,
            status_text: String::from("Forbidden"),
            body: String::from(
                "Permission 'network' denied by application permissions.manifest.json.",
            ),
            headers: std::collections::HashMap::new(),
            transport: String::from("permission-denied"),
            call_kind: request.call_kind,
            cached: false,
        }
    }

    pub fn download_files_parallel(&self, pairs: &[(String, PathBuf)]) -> Vec<bool> {
        self.http_engine.lock().map_or_else(
            |_| vec![false; pairs.len()],
            |engine| engine.download_files_parallel(pairs),
        )
    }

    pub fn http_history(&self) -> Vec<NativeHttpRequest> {
        self.http_engine
            .lock()
            .map_or_else(|_| Vec::new(), |engine| engine.http_history().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manages_desktop_theme_clipboard_notifications_dialogs_and_http_routes() {
        let mut desktop = DesktopServices::new();
        desktop.set_theme(DesktopTheme::Light);
        assert_eq!(desktop.theme().as_str(), "light");

        desktop.set_clipboard("NgNative Clipboard Text");
        assert_eq!(desktop.clipboard(), "NgNative Clipboard Text");

        desktop.send_notification(
            "Build Complete",
            "main.ngb ready",
            Some("sample-desktop-app"),
        );
        assert_eq!(desktop.notifications().len(), 1);
        assert_eq!(desktop.notifications()[0].title, "Build Complete");

        let opened = desktop.open_file_dialog("Open Project", "/tmp/project.json");
        assert_eq!(opened, "/tmp/project.json");
        let saved = desktop.save_file_dialog("Save Export", "/tmp/export.ngb");
        assert_eq!(saved, "/tmp/export.ngb");
        assert_eq!(desktop.file_dialogs().len(), 2);

        assert!(desktop.confirm_dialog("Publish", "Deploy build?", "Deploy", "Cancel", true));
        desktop.set_next_confirm_dialog_response(false);
        assert!(!desktop.confirm_dialog("Reset", "Clear state?", "Reset", "Keep", true));
        assert_eq!(desktop.confirm_dialogs().len(), 2);
        assert!(desktop.confirm_dialogs()[0].confirmed);
        assert!(!desktop.confirm_dialogs()[1].confirmed);

        desktop.register_http_endpoint(
            "GET",
            "https://api.ng-native.dev/status",
            200,
            r#"{"ok":true}"#,
        );
        let res = desktop.execute_http(&NativeHttpRequest::new(
            "GET",
            "https://api.ng-native.dev/status",
        ));
        assert_eq!(res.status, 200);
        assert_eq!(res.body, r#"{"ok":true}"#);
        assert_eq!(desktop.http_history().len(), 1);
    }

    #[test]
    fn enforces_runtime_capability_manifest_and_blocks_denied_network_requests() {
        let mut desktop = DesktopServices::with_app_config("strict-app", AppPermissions::minimal());
        assert_eq!(desktop.app_id(), "strict-app");
        assert!(!desktop.check_network_allowed());
        assert!(!desktop.check_sqlite_allowed());
        assert!(!desktop.check_clipboard_allowed());
        assert!(!desktop.check_notifications_allowed());
        assert!(!desktop.check_filesystem_dialogs_allowed());
        assert!(!desktop.check_filesystem_xdg_allowed());
        assert!(!desktop.check_compute_allowed());

        desktop.set_clipboard("should-not-write");
        assert_eq!(desktop.clipboard(), "");
        desktop.send_notification("Blocked", "Body", None);
        assert_eq!(desktop.notifications().len(), 0);
        assert_eq!(desktop.open_file_dialog("Open", "/tmp/a"), "");

        let req = NativeHttpRequest::new("GET", "https://api.example.test/v2/items/1");
        let blocked = desktop.execute_http(&req);
        assert_eq!(blocked.status, 403);
        assert_eq!(blocked.status_text, "Forbidden");
        assert_eq!(blocked.transport, "permission-denied");
        assert_eq!(desktop.http_history().len(), 0);

        let batch = desktop.execute_http_batch(&[req]);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].status, 403);
    }

    #[test]
    fn manages_window_geometry_menus_tray_and_shortcuts() {
        let mut desktop = DesktopServices::new();
        assert_eq!(desktop.window_geometry(), &WindowGeometry::default());

        let updated_geom = WindowGeometry {
            width: 1280,
            height: 840,
            x: Some(120),
            y: Some(80),
            maximized: true,
        };
        desktop.set_window_geometry(updated_geom.clone());
        assert_eq!(desktop.window_geometry(), &updated_geom);

        desktop.set_app_menu(vec![AppMenuItem {
            id: String::from("refresh"),
            label: String::from("Refresh"),
            accelerator: Some(String::from("<Control>r")),
            enabled: true,
        }]);
        assert_eq!(desktop.app_menu().len(), 1);
        assert_eq!(desktop.app_menu()[0].id, "refresh");

        desktop.set_tray_state(TrayState {
            visible: true,
            icon: String::from("app-icon"),
            tooltip: String::from("Desktop Ready"),
            menu_items: desktop.app_menu().to_vec(),
        });
        assert!(desktop.tray_state().visible);
        assert_eq!(desktop.tray_state().tooltip, "Desktop Ready");

        desktop.register_shortcut("<Control>f", "focus-search");
        desktop.register_shortcut("<Control>f", "search-catalog");
        desktop.register_shortcut("Escape", "close-detail");
        assert_eq!(desktop.shortcuts().len(), 2);
        assert_eq!(desktop.shortcuts()[0].action_id, "search-catalog");
        assert!(desktop.unregister_shortcut("Escape"));
        assert_eq!(desktop.shortcuts().len(), 1);
    }
}
