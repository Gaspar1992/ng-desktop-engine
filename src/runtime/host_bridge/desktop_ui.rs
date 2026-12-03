use crate::desktop::clipboard_and_dnd::{OutgoingDragRequest, validate_base64_png};
use crate::desktop::display_and_power::{
    WakeLockKind, clamp_window_geometry_to_monitors, encode_monitors_json, enumerate_monitors,
};
use crate::desktop::fs_watcher::XdgDirKind;
use crate::desktop::http_codec::{
    escape_json, extract_json_bool, extract_json_i64, extract_json_object_array,
    extract_json_raw_value, extract_json_string, extract_json_string_array, extract_json_u64,
};
use crate::desktop::{
    AppMenuItem, ConfirmDialogRequest, DesktopTheme, NotificationActionButton, NotificationUrgency,
    RichNotificationRequest, ShortcutBinding, TrayState, WindowGeometry, read_os_clipboard,
    write_os_clipboard,
};
use std::time::Instant;

use super::{EventLoopWaker, HostBridge};

#[derive(Debug, Clone)]
pub(super) struct DesktopUiState {
    pub(super) window_geometry: WindowGeometry,
    pub(super) app_menu: Vec<AppMenuItem>,
    pub(super) tray_state: TrayState,
    pub(super) shortcuts: Vec<ShortcutBinding>,
    pub(super) confirm_dialogs: Vec<ConfirmDialogRequest>,
    pub(super) next_confirm_response: Option<bool>,
    pub(super) clipboard: String,
    pub(super) clipboard_watch_enabled: bool,
    pub(super) last_os_theme: DesktopTheme,
    pub(super) last_os_poll: Option<Instant>,
}

impl HostBridge {
    fn encode_geometry_json(geom: &WindowGeometry, include_ok: bool) -> String {
        let x_json = geom
            .x
            .map_or_else(|| String::from("null"), |v| v.to_string());
        let y_json = geom
            .y
            .map_or_else(|| String::from("null"), |v| v.to_string());
        let ok_prefix = if include_ok { r#""ok":true,"# } else { "" };
        format!(
            r#"{{{ok_prefix}"width":{},"height":{},"x":{x_json},"y":{y_json},"maximized":{}}}"#,
            geom.width, geom.height, geom.maximized
        )
    }

    fn apply_geometry_patch(base: &WindowGeometry, patch_json: &str) -> WindowGeometry {
        let width = extract_json_u64(patch_json, "width")
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v >= 160)
            .unwrap_or(base.width);
        let height = extract_json_u64(patch_json, "height")
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v >= 120)
            .unwrap_or(base.height);
        let x = extract_json_i64(patch_json, "x")
            .and_then(|v| i32::try_from(v).ok())
            .or(base.x);
        let y = extract_json_i64(patch_json, "y")
            .and_then(|v| i32::try_from(v).ok())
            .or(base.y);
        let maximized = extract_json_bool(patch_json, "maximized").unwrap_or(base.maximized);
        WindowGeometry {
            width,
            height,
            x,
            y,
            maximized,
        }
    }

    fn parse_menu_items(req_json: &str, key: &str) -> Vec<AppMenuItem> {
        extract_json_object_array(req_json, key)
            .into_iter()
            .filter_map(|obj| {
                let id = extract_json_string(&obj, "id")?;
                let label = extract_json_string(&obj, "label").unwrap_or_else(|| id.clone());
                let accelerator =
                    extract_json_string(&obj, "accelerator").filter(|s| !s.trim().is_empty());
                let enabled = extract_json_bool(&obj, "enabled").unwrap_or(true);
                Some(AppMenuItem {
                    id,
                    label,
                    accelerator,
                    enabled,
                })
            })
            .collect()
    }

    fn encode_menu_items(items: &[AppMenuItem]) -> String {
        let encoded: Vec<String> = items
            .iter()
            .map(|item| {
                let acc_json = item.accelerator.as_ref().map_or_else(
                    || String::from("null"),
                    |acc| format!(r#""{}""#, escape_json(acc)),
                );
                format!(
                    r#"{{"id":"{}","label":"{}","accelerator":{acc_json},"enabled":{}}}"#,
                    escape_json(&item.id),
                    escape_json(&item.label),
                    item.enabled
                )
            })
            .collect();
        format!("[{}]", encoded.join(","))
    }

    fn encode_shortcuts(shortcuts: &[ShortcutBinding]) -> String {
        let encoded: Vec<String> = shortcuts
            .iter()
            .map(|s| {
                format!(
                    r#"{{"accelerator":"{}","actionId":"{}"}}"#,
                    escape_json(&s.accelerator),
                    escape_json(&s.action_id)
                )
            })
            .collect();
        format!("[{}]", encoded.join(","))
    }

    pub(super) fn handle_window_get_geometry(&self) -> String {
        let disk_json = if self.has_permission(self.permissions.filesystem_xdg)
            && let Ok(fs_mgr) = self.fs_manager.lock()
            && let Ok(path) = fs_mgr.resolve_xdg_path(XdgDirKind::Config, "window-state.json")
        {
            fs_mgr.read_text(&path).ok()
        } else {
            None
        };
        let Ok(mut state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        if let Some(raw) = disk_json {
            let patched = Self::apply_geometry_patch(&state.window_geometry, &raw);
            state.window_geometry =
                clamp_window_geometry_to_monitors(&patched, &enumerate_monitors());
        }
        Self::encode_geometry_json(&state.window_geometry, true)
    }

    pub(super) fn handle_window_set_geometry(&self, req_json: &str) -> String {
        let updated = {
            let Ok(mut state) = self.ui_state.lock() else {
                return Self::err_json("Desktop UI mutex poisoned");
            };
            let next = Self::apply_geometry_patch(&state.window_geometry, req_json);
            state.window_geometry = next.clone();
            next
        };
        if self.has_permission(self.permissions.filesystem_xdg)
            && let Ok(mut fs_mgr) = self.fs_manager.lock()
            && let Ok(path) = fs_mgr.resolve_xdg_path(XdgDirKind::Config, "window-state.json")
        {
            let serialized = Self::encode_geometry_json(&updated, false);
            let _ = fs_mgr.write_text_atomic(&path, &serialized);
        }
        Self::encode_geometry_json(&updated, true)
    }

    pub(super) fn handle_menu_get_items(&self) -> String {
        let Ok(state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        format!(
            r#"{{"ok":true,"items":{}}}"#,
            Self::encode_menu_items(&state.app_menu)
        )
    }

    pub(super) fn handle_menu_set_items(&self, req_json: &str) -> String {
        let items = Self::parse_menu_items(req_json, "items");
        let encoded_items = {
            let Ok(mut state) = self.ui_state.lock() else {
                return Self::err_json("Desktop UI mutex poisoned");
            };
            state.app_menu.clone_from(&items);
            Self::encode_menu_items(&state.app_menu)
        };
        let snap = self
            .tray_menu
            .lock()
            .map(|mut ctrl| ctrl.sync_app_menu(&items))
            .ok();
        snap.map_or_else(
            || format!(r#"{{"ok":true,"items":{encoded_items}}}"#),
            |s| {
                format!(
                    r#"{{"ok":true,"items":{encoded_items},"driver":"{}","syncCount":{}}}"#,
                    s.backend.as_str(),
                    s.sync_count
                )
            },
        )
    }

    pub(super) fn handle_tray_get_state(&self) -> String {
        let Ok(state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        Self::encode_tray_json(&state.tray_state, None)
    }

    pub(super) fn handle_tray_set_state(&self, req_json: &str) -> String {
        let next_tray = {
            let Ok(mut state) = self.ui_state.lock() else {
                return Self::err_json("Desktop UI mutex poisoned");
            };
            if let Some(visible) = extract_json_bool(req_json, "visible") {
                state.tray_state.visible = visible;
            }
            if let Some(icon) = extract_json_string(req_json, "icon") {
                state.tray_state.icon = icon;
            }
            if let Some(tooltip) = extract_json_string(req_json, "tooltip") {
                state.tray_state.tooltip = tooltip;
            }
            if extract_json_raw_value(req_json, "menuItems").is_some() {
                state.tray_state.menu_items = Self::parse_menu_items(req_json, "menuItems");
            }
            state.tray_state.clone()
        };
        let snap = self
            .tray_menu
            .lock()
            .map(|mut ctrl| ctrl.sync_tray(&next_tray))
            .ok();
        Self::encode_tray_json(&next_tray, snap.as_ref())
    }

    fn encode_tray_json(
        tray: &TrayState,
        snap: Option<&crate::desktop::TrayMenuDriverSnapshot>,
    ) -> String {
        let meta = snap.map_or_else(String::new, |s| {
            format!(
                r#","driver":"{}","attached":{}"#,
                s.backend.as_str(),
                s.tray_attached
            )
        });
        format!(
            r#"{{"ok":true,"visible":{},"icon":"{}","tooltip":"{}","menuItems":{}{meta}}}"#,
            tray.visible,
            escape_json(&tray.icon),
            escape_json(&tray.tooltip),
            Self::encode_menu_items(&tray.menu_items)
        )
    }

    pub(super) fn handle_shortcut_register(&self, req_json: &str) -> String {
        let acc = extract_json_string(req_json, "accelerator").unwrap_or_default();
        let action_id = extract_json_string(req_json, "actionId").unwrap_or_default();
        if acc.trim().is_empty() || action_id.trim().is_empty() {
            return Self::err_json("Missing accelerator or actionId");
        }
        let Ok(mut state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        if let Some(existing) = state
            .shortcuts
            .iter_mut()
            .find(|item| item.accelerator == acc.trim())
        {
            existing.action_id = action_id.trim().to_string();
        } else {
            state.shortcuts.push(ShortcutBinding {
                accelerator: acc.trim().to_string(),
                action_id: action_id.trim().to_string(),
            });
        }
        format!(
            r#"{{"ok":true,"shortcuts":{}}}"#,
            Self::encode_shortcuts(&state.shortcuts)
        )
    }

    pub(super) fn handle_shortcut_unregister(&self, req_json: &str) -> String {
        let acc = extract_json_string(req_json, "accelerator").unwrap_or_default();
        let Ok(mut state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        state
            .shortcuts
            .retain(|item| item.accelerator != acc.trim());
        format!(
            r#"{{"ok":true,"shortcuts":{}}}"#,
            Self::encode_shortcuts(&state.shortcuts)
        )
    }

    pub(super) fn handle_shortcut_list(&self) -> String {
        let Ok(state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        format!(
            r#"{{"ok":true,"shortcuts":{}}}"#,
            Self::encode_shortcuts(&state.shortcuts)
        )
    }

    pub(super) fn handle_dialog_confirm(&self, req_json: &str) -> String {
        let title =
            extract_json_string(req_json, "title").unwrap_or_else(|| String::from("Confirm"));
        let message = extract_json_string(req_json, "message").unwrap_or_default();
        let confirm_label =
            extract_json_string(req_json, "confirmLabel").unwrap_or_else(|| String::from("OK"));
        let cancel_label =
            extract_json_string(req_json, "cancelLabel").unwrap_or_else(|| String::from("Cancel"));
        let default_confirmed = extract_json_bool(req_json, "defaultConfirmed").unwrap_or(true);
        let Ok(mut state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        let confirmed = state
            .next_confirm_response
            .take()
            .unwrap_or(default_confirmed);
        state.confirm_dialogs.push(ConfirmDialogRequest {
            title,
            message,
            confirm_label,
            cancel_label,
            default_confirmed,
            confirmed,
        });
        format!(r#"{{"ok":true,"confirmed":{confirmed}}}"#)
    }

    pub(super) fn handle_dialog_confirm_set_next(&self, req_json: &str) -> String {
        let confirmed = extract_json_bool(req_json, "confirmed").unwrap_or(true);
        let Ok(mut state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        state.next_confirm_response = Some(confirmed);
        format!(r#"{{"ok":true,"confirmed":{confirmed}}}"#)
    }

    pub(super) fn handle_clipboard_get(&self) -> String {
        if !self.has_permission(self.permissions.clipboard) {
            return Self::err_json("Permission denied: clipboard");
        }
        let (ffi_text, driver) = self
            .clipboard_dnd
            .lock()
            .map_or((None, "headless-memory"), |mut ctrl| {
                (ctrl.read_text(), ctrl.backend().as_str())
            });
        let os_text = ffi_text.or_else(read_os_clipboard);
        let Ok(mut state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        if let Some(text) = os_text {
            state.clipboard = text;
        }
        format!(
            r#"{{"ok":true,"text":"{}","driver":"{driver}"}}"#,
            escape_json(&state.clipboard)
        )
    }

    pub(super) fn handle_clipboard_set(&self, req_json: &str) -> String {
        if !self.has_permission(self.permissions.clipboard) {
            return Self::err_json("Permission denied: clipboard");
        }
        let text = extract_json_string(req_json, "text").unwrap_or_default();
        let driver = self
            .clipboard_dnd
            .lock()
            .map_or("headless-memory", |mut ctrl| {
                let _ = ctrl.write_text(&text);
                ctrl.backend().as_str()
            });
        let _ = write_os_clipboard(&text);
        let changed = {
            let Ok(mut state) = self.ui_state.lock() else {
                return Self::err_json("Desktop UI mutex poisoned");
            };
            let did_change = state.clipboard != text;
            state.clipboard.clone_from(&text);
            did_change
        };
        if changed {
            self.push_host_event(
                "clipboard-changed",
                format!(r#"{{"text":"{}"}}"#, escape_json(&text)),
            );
        }
        format!(
            r#"{{"ok":true,"text":"{}","driver":"{driver}"}}"#,
            escape_json(&text)
        )
    }

    pub(super) fn handle_clipboard_watch(&self, req_json: &str) -> String {
        if !self.has_permission(self.permissions.clipboard) {
            return Self::err_json("Permission denied: clipboard");
        }
        let enabled = extract_json_bool(req_json, "enabled").unwrap_or(true);
        let Ok(mut state) = self.ui_state.lock() else {
            return Self::err_json("Desktop UI mutex poisoned");
        };
        state.clipboard_watch_enabled = enabled;
        format!(r#"{{"ok":true,"watching":{enabled}}}"#)
    }

    pub(super) fn handle_clipboard_read_image(&self) -> String {
        if !self.has_permission(self.permissions.clipboard) {
            return Self::err_json("Permission denied: clipboard");
        }
        let Ok(mut ctrl) = self.clipboard_dnd.lock() else {
            return Self::err_json("Clipboard mutex poisoned");
        };
        let driver = ctrl.backend().as_str();
        ctrl.read_image_png_base64().map_or_else(
            || format!(r#"{{"ok":true,"pngBase64":null,"driver":"{driver}"}}"#),
            |b64| {
                format!(
                    r#"{{"ok":true,"pngBase64":"{}","driver":"{driver}"}}"#,
                    escape_json(&b64)
                )
            },
        )
    }

    pub(super) fn handle_clipboard_write_image(&self, req_json: &str) -> String {
        if !self.has_permission(self.permissions.clipboard) {
            return Self::err_json("Permission denied: clipboard");
        }
        let raw = extract_json_string(req_json, "pngBase64").unwrap_or_default();
        if let Err(err) = validate_base64_png(&raw) {
            return Self::err_json(&err);
        }
        let Ok(mut ctrl) = self.clipboard_dnd.lock() else {
            return Self::err_json("Clipboard mutex poisoned");
        };
        let wrote = ctrl.write_image_png_base64(&raw);
        let driver = ctrl.backend().as_str();
        format!(r#"{{"ok":{wrote},"driver":"{driver}"}}"#)
    }

    pub(super) fn handle_clipboard_read_files(&self) -> String {
        if !self.has_permission(self.permissions.clipboard) {
            return Self::err_json("Permission denied: clipboard");
        }
        let Ok(mut ctrl) = self.clipboard_dnd.lock() else {
            return Self::err_json("Clipboard mutex poisoned");
        };
        let files = ctrl.read_files();
        let driver = ctrl.backend().as_str();
        let encoded: Vec<String> = files
            .iter()
            .map(|p| format!(r#""{}""#, escape_json(p)))
            .collect();
        format!(
            r#"{{"ok":true,"files":[{}],"driver":"{driver}"}}"#,
            encoded.join(",")
        )
    }

    pub(super) fn handle_clipboard_write_files(&self, req_json: &str) -> String {
        if !self.has_permission(self.permissions.clipboard) {
            return Self::err_json("Permission denied: clipboard");
        }
        let files = extract_json_string_array(req_json, "files");
        if files.is_empty() {
            return Self::err_json("Missing files array");
        }
        let Ok(mut ctrl) = self.clipboard_dnd.lock() else {
            return Self::err_json("Clipboard mutex poisoned");
        };
        let wrote = ctrl.write_files(&files);
        let driver = ctrl.backend().as_str();
        format!(
            r#"{{"ok":{wrote},"count":{},"driver":"{driver}"}}"#,
            files.len()
        )
    }

    pub(super) fn handle_drag_start(&self, req_json: &str) -> String {
        let kind = extract_json_string(req_json, "kind").unwrap_or_else(|| String::from("text"));
        let text = extract_json_string(req_json, "text");
        let files = extract_json_string_array(req_json, "files");
        let mime_type = extract_json_string(req_json, "mimeType");
        let drag_icon = extract_json_string(req_json, "dragIcon");

        if !files.is_empty() && !self.has_permission(self.permissions.filesystem_xdg) {
            return Self::err_json("Permission denied: filesystem-xdg");
        }

        let res = {
            let Ok(mut ctrl) = self.clipboard_dnd.lock() else {
                return Self::err_json("Clipboard/DnD mutex poisoned");
            };
            ctrl.start_outgoing_drag(&OutgoingDragRequest {
                kind: kind.clone(),
                text,
                files,
                mime_type,
                drag_icon,
            })
        };
        if !res.started {
            return Self::err_json("Outgoing drag requires non-empty text or files");
        }
        self.push_host_event(
            "drag-started",
            format!(
                r#"{{"kind":"{}","itemCount":{},"driver":"{}"}}"#,
                escape_json(&kind),
                res.item_count,
                res.backend.as_str()
            ),
        );
        format!(
            r#"{{"ok":true,"started":true,"itemCount":{},"driver":"{}"}}"#,
            res.item_count,
            res.backend.as_str()
        )
    }

    pub(super) fn handle_menu_trigger_action(&self, req_json: &str) -> String {
        let action_id = extract_json_string(req_json, "actionId").unwrap_or_default();
        let clean = action_id.trim();
        if clean.is_empty() {
            return Self::err_json("Missing actionId");
        }
        {
            let Ok(state) = self.ui_state.lock() else {
                return Self::err_json("Desktop UI mutex poisoned");
            };
            if let Some(item) = state.app_menu.iter().find(|item| item.id == clean)
                && !item.enabled
            {
                return Self::err_json("Menu action is disabled");
            }
        }
        self.push_host_event(
            "menu-action",
            format!(r#"{{"actionId":"{}"}}"#, escape_json(clean)),
        );
        format!(r#"{{"ok":true,"actionId":"{}"}}"#, escape_json(clean))
    }

    pub(super) fn handle_tray_trigger_action(&self, req_json: &str) -> String {
        let action_id = extract_json_string(req_json, "actionId").unwrap_or_default();
        let clean = action_id.trim();
        if clean.is_empty() {
            return Self::err_json("Missing actionId");
        }
        {
            let Ok(state) = self.ui_state.lock() else {
                return Self::err_json("Desktop UI mutex poisoned");
            };
            if let Some(item) = state
                .tray_state
                .menu_items
                .iter()
                .find(|item| item.id == clean)
                && !item.enabled
            {
                return Self::err_json("Tray action is disabled");
            }
        }
        self.push_host_event(
            "tray-action",
            format!(r#"{{"actionId":"{}"}}"#, escape_json(clean)),
        );
        format!(r#"{{"ok":true,"actionId":"{}"}}"#, escape_json(clean))
    }

    pub(super) fn handle_secret_get(&self, req_json: &str) -> String {
        if !self.has_permission(self.permissions.secure_storage) {
            return Self::err_json("Permission denied: secure-storage");
        }
        let key = extract_json_string(req_json, "key").unwrap_or_default();
        let Ok(mut store) = self.secure_storage.lock() else {
            return Self::err_json("Secure storage mutex poisoned");
        };
        match store.get(&key) {
            Ok(Some(val)) => format!(r#"{{"ok":true,"value":"{}"}}"#, escape_json(&val)),
            Ok(None) => String::from(r#"{"ok":true,"value":null}"#),
            Err(e) => Self::err_json(&e),
        }
    }

    pub(super) fn handle_secret_set(&self, req_json: &str) -> String {
        if !self.has_permission(self.permissions.secure_storage) {
            return Self::err_json("Permission denied: secure-storage");
        }
        let key = extract_json_string(req_json, "key").unwrap_or_default();
        let value = extract_json_string(req_json, "value").unwrap_or_default();
        let Ok(mut store) = self.secure_storage.lock() else {
            return Self::err_json("Secure storage mutex poisoned");
        };
        match store.set(&key, &value) {
            Ok(()) => String::from(r#"{"ok":true}"#),
            Err(e) => Self::err_json(&e),
        }
    }

    pub(super) fn handle_secret_delete(&self, req_json: &str) -> String {
        if !self.has_permission(self.permissions.secure_storage) {
            return Self::err_json("Permission denied: secure-storage");
        }
        let key = extract_json_string(req_json, "key").unwrap_or_default();
        let Ok(mut store) = self.secure_storage.lock() else {
            return Self::err_json("Secure storage mutex poisoned");
        };
        match store.delete(&key) {
            Ok(deleted) => format!(r#"{{"ok":true,"deleted":{deleted}}}"#),
            Err(e) => Self::err_json(&e),
        }
    }

    pub(super) fn handle_power_get_status(&self) -> String {
        let Ok(env_guard) = self.system_env.lock() else {
            return Self::err_json("SystemEnv mutex poisoned");
        };
        let ps = env_guard.power_status();
        let pct = ps
            .battery_percent
            .map_or_else(|| String::from("null"), |p| p.to_string());
        format!(
            r#"{{"ok":true,"onBattery":{},"batteryPercent":{pct},"charging":{}}}"#,
            ps.on_battery, ps.charging
        )
    }

    pub(super) fn handle_monitors_list() -> String {
        let monitors = enumerate_monitors();
        format!(
            r#"{{"ok":true,"monitors":{}}}"#,
            encode_monitors_json(&monitors)
        )
    }

    pub(super) fn handle_wake_lock_acquire(&self, req_json: &str) -> String {
        let kind_raw =
            extract_json_string(req_json, "kind").unwrap_or_else(|| String::from("display"));
        let reason = extract_json_string(req_json, "reason")
            .unwrap_or_else(|| String::from("Application activity"));
        let kind = WakeLockKind::from_str_lossy(&kind_raw);
        let Ok(mut locks) = self.wake_locks.lock() else {
            return Self::err_json("WakeLock mutex poisoned");
        };
        let lock_id = locks.acquire(&self.app_id, kind, &reason);
        let active_count = locks.active_count();
        format!(r#"{{"ok":true,"lockId":{lock_id},"activeCount":{active_count}}}"#)
    }

    pub(super) fn handle_wake_lock_release(&self, req_json: &str) -> String {
        let Some(lock_id) = extract_json_u64(req_json, "lockId") else {
            return Self::err_json("Missing lockId for wakeLockRelease");
        };
        let Ok(mut locks) = self.wake_locks.lock() else {
            return Self::err_json("WakeLock mutex poisoned");
        };
        let released = locks.release(lock_id);
        let active_count = locks.active_count();
        format!(r#"{{"ok":true,"released":{released},"activeCount":{active_count}}}"#)
    }

    pub(super) fn handle_wake_lock_status(&self) -> String {
        let Ok(locks) = self.wake_locks.lock() else {
            return Self::err_json("WakeLock mutex poisoned");
        };
        format!(r#"{{"ok":true,"activeCount":{}}}"#, locks.active_count())
    }

    fn encode_global_shortcuts(shortcuts: &[crate::desktop::GlobalShortcutBinding]) -> String {
        let entries: Vec<String> = shortcuts
            .iter()
            .map(|item| {
                format!(
                    r#"{{"accelerator":"{}","actionId":"{}"}}"#,
                    escape_json(&item.accelerator),
                    escape_json(&item.action_id),
                )
            })
            .collect();
        format!("[{}]", entries.join(","))
    }

    pub(super) fn handle_global_shortcut_register(&self, req_json: &str) -> String {
        let acc = extract_json_string(req_json, "accelerator").unwrap_or_default();
        let action_id = extract_json_string(req_json, "actionId").unwrap_or_default();
        let Ok(mut ctrl) = self.global_shortcuts.lock() else {
            return Self::err_json("GlobalShortcut mutex poisoned");
        };
        match ctrl.register(&acc, &action_id) {
            Ok(list) => format!(
                r#"{{"ok":true,"shortcuts":{},"driver":"{}"}}"#,
                Self::encode_global_shortcuts(&list),
                ctrl.backend().as_str(),
            ),
            Err(err) => Self::err_json(&err),
        }
    }

    pub(super) fn handle_global_shortcut_unregister(&self, req_json: &str) -> String {
        let acc = extract_json_string(req_json, "accelerator").unwrap_or_default();
        let Ok(mut ctrl) = self.global_shortcuts.lock() else {
            return Self::err_json("GlobalShortcut mutex poisoned");
        };
        let list = ctrl.unregister(&acc);
        format!(
            r#"{{"ok":true,"shortcuts":{},"driver":"{}"}}"#,
            Self::encode_global_shortcuts(&list),
            ctrl.backend().as_str(),
        )
    }

    pub(super) fn handle_global_shortcut_list(&self) -> String {
        let Ok(ctrl) = self.global_shortcuts.lock() else {
            return Self::err_json("GlobalShortcut mutex poisoned");
        };
        format!(
            r#"{{"ok":true,"shortcuts":{},"driver":"{}"}}"#,
            Self::encode_global_shortcuts(&ctrl.list()),
            ctrl.backend().as_str(),
        )
    }

    pub(super) fn handle_notification_send(&self, req_json: &str) -> String {
        let id = extract_json_string(req_json, "id").unwrap_or_default();
        let title = extract_json_string(req_json, "title").unwrap_or_default();
        let body = extract_json_string(req_json, "body").unwrap_or_default();
        let icon = extract_json_string(req_json, "icon").unwrap_or_default();
        let urgency_raw =
            extract_json_string(req_json, "urgency").unwrap_or_else(|| String::from("normal"));
        let reply_placeholder =
            extract_json_string(req_json, "replyPlaceholder").filter(|s| !s.trim().is_empty());
        let actions = extract_json_object_array(req_json, "actions")
            .into_iter()
            .filter_map(|raw_obj| {
                let btn_id = extract_json_string(&raw_obj, "id").unwrap_or_default();
                let label = extract_json_string(&raw_obj, "label").unwrap_or_default();
                if btn_id.trim().is_empty() || label.trim().is_empty() {
                    None
                } else {
                    Some(NotificationActionButton { id: btn_id, label })
                }
            })
            .collect();

        let Ok(mut ctrl) = self.notifications.lock() else {
            return Self::err_json("Notification mutex poisoned");
        };
        let req = RichNotificationRequest {
            id,
            title,
            body,
            icon,
            urgency: NotificationUrgency::from_str_lossy(&urgency_raw),
            actions,
            reply_placeholder,
        };
        match ctrl.send(req) {
            Ok(assigned_id) => format!(
                r#"{{"ok":true,"id":"{}","driver":"{}"}}"#,
                escape_json(&assigned_id),
                ctrl.backend().as_str(),
            ),
            Err(err) => Self::err_json(&err),
        }
    }

    pub(super) fn handle_notification_dismiss(&self, req_json: &str) -> String {
        let id = extract_json_string(req_json, "id").unwrap_or_default();
        let Ok(mut ctrl) = self.notifications.lock() else {
            return Self::err_json("Notification mutex poisoned");
        };
        let dismissed = ctrl.dismiss(&id);
        self.waker.wake();
        format!(r#"{{"ok":true,"dismissed":{dismissed}}}"#)
    }

    pub(super) fn handle_notification_trigger_action(&self, req_json: &str) -> String {
        let id = extract_json_string(req_json, "id").unwrap_or_default();
        let action_id = extract_json_string(req_json, "actionId").unwrap_or_default();
        let reply_text = extract_json_string(req_json, "replyText");
        let Ok(mut ctrl) = self.notifications.lock() else {
            return Self::err_json("Notification mutex poisoned");
        };
        match ctrl.trigger_action(&id, &action_id, reply_text) {
            Ok(()) => {
                self.waker.wake();
                String::from(r#"{"ok":true}"#)
            }
            Err(err) => Self::err_json(&err),
        }
    }
}
