#[cfg(all(not(test), target_os = "linux"))]
mod os_linux;
#[cfg(all(not(test), target_os = "macos"))]
mod os_macos;
#[cfg(all(not(test), target_os = "windows"))]
mod os_windows;

use crate::desktop::{AppMenuItem, TrayState};
use std::collections::VecDeque;

/// Active OS backend driving physical system tray icons and native application menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsTrayMenuBackend {
    LinuxDbusSni,
    MacOsAppKit,
    WindowsShellNotify,
    HeadlessStub,
}

impl OsTrayMenuBackend {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxDbusSni => "linux-dbus-sni",
            Self::MacOsAppKit => "macos-appkit",
            Self::WindowsShellNotify => "windows-shell-notify",
            Self::HeadlessStub => "headless",
        }
    }
}

/// Native OS activation event emitted by a physical menu bar or system tray menu item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeMenuTrayEvent {
    MenuAction(String),
    TrayAction(String),
}

/// Observable state snapshot of [`NativeTrayMenuController`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenuDriverSnapshot {
    pub backend: OsTrayMenuBackend,
    pub tray_attached: bool,
    pub menu_item_count: usize,
    pub tray_item_count: usize,
    pub sync_count: u64,
}

/// Pluggable OS-specific driver for native app menu bars and system tray icons.
pub trait OsTrayMenuDriver: Send {
    fn backend(&self) -> OsTrayMenuBackend;
    fn sync_app_menu(&mut self, items: &[AppMenuItem]) -> Result<(), String>;
    fn sync_tray(&mut self, state: &TrayState) -> Result<(), String>;
    fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent>;
    fn shutdown(&mut self);
}

/// Deterministic in-memory driver used in headless/CI environments and unit tests.
#[derive(Debug, Default)]
pub struct HeadlessTrayMenuDriver {
    tray_attached: bool,
    menu_items: Vec<AppMenuItem>,
    tray_items: Vec<AppMenuItem>,
    events: VecDeque<NativeMenuTrayEvent>,
}

impl OsTrayMenuDriver for HeadlessTrayMenuDriver {
    fn backend(&self) -> OsTrayMenuBackend {
        OsTrayMenuBackend::HeadlessStub
    }

    fn sync_app_menu(&mut self, items: &[AppMenuItem]) -> Result<(), String> {
        self.menu_items = items.to_vec();
        Ok(())
    }

    fn sync_tray(&mut self, state: &TrayState) -> Result<(), String> {
        self.tray_attached = state.visible;
        self.tray_items.clone_from(&state.menu_items);
        Ok(())
    }

    fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent> {
        self.events.drain(..).collect()
    }

    fn shutdown(&mut self) {
        self.tray_attached = false;
        self.menu_items.clear();
        self.tray_items.clear();
        self.events.clear();
    }
}

/// Coordinates physical OS tray/menu synchronization with Flyweight equality guards so
/// unchanged menus or tray states skip redundant FFI rebuilds.
pub struct NativeTrayMenuController {
    driver: Box<dyn OsTrayMenuDriver>,
    last_menu: Vec<AppMenuItem>,
    last_tray: Option<TrayState>,
    tray_attached: bool,
    sync_count: u64,
    injected_events: VecDeque<NativeMenuTrayEvent>,
}

impl NativeTrayMenuController {
    /// Probes the host OS for a live native tray/menu driver, falling back cleanly to
    /// [`HeadlessTrayMenuDriver`] when running headless or in CI.
    #[must_use]
    pub fn new_auto(app_id: &str) -> Self {
        let driver =
            probe_os_driver(app_id).unwrap_or_else(|| Box::<HeadlessTrayMenuDriver>::default());
        Self::with_driver(driver)
    }

    #[must_use]
    pub fn new_headless() -> Self {
        Self::with_driver(Box::<HeadlessTrayMenuDriver>::default())
    }

    #[must_use]
    pub fn with_driver(driver: Box<dyn OsTrayMenuDriver>) -> Self {
        Self {
            driver,
            last_menu: Vec::new(),
            last_tray: None,
            tray_attached: false,
            sync_count: 0,
            injected_events: VecDeque::new(),
        }
    }

    pub fn sync_app_menu(&mut self, items: &[AppMenuItem]) -> TrayMenuDriverSnapshot {
        if self.last_menu != items && self.driver.sync_app_menu(items).is_ok() {
            self.last_menu = items.to_vec();
            self.sync_count += 1;
        }
        self.snapshot()
    }

    pub fn sync_tray(&mut self, state: &TrayState) -> TrayMenuDriverSnapshot {
        if self.last_tray.as_ref() != Some(state) && self.driver.sync_tray(state).is_ok() {
            self.tray_attached = state.visible;
            self.last_tray = Some(state.clone());
            self.sync_count += 1;
        }
        self.snapshot()
    }

    pub fn inject_event(&mut self, event: NativeMenuTrayEvent) {
        self.injected_events.push_back(event);
    }

    pub fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent> {
        let mut out: Vec<NativeMenuTrayEvent> = self.injected_events.drain(..).collect();
        out.extend(self.driver.poll_events());
        out
    }

    #[must_use]
    pub fn snapshot(&self) -> TrayMenuDriverSnapshot {
        TrayMenuDriverSnapshot {
            backend: self.driver.backend(),
            tray_attached: self.tray_attached,
            menu_item_count: self.last_menu.len(),
            tray_item_count: self.last_tray.as_ref().map_or(0, |t| t.menu_items.len()),
            sync_count: self.sync_count,
        }
    }
}

impl Drop for NativeTrayMenuController {
    fn drop(&mut self) {
        self.driver.shutdown();
        self.tray_attached = false;
    }
}

fn probe_os_driver(app_id: &str) -> Option<Box<dyn OsTrayMenuDriver>> {
    if std::env::var("NG_NATIVE_HEADLESS").ok().as_deref() == Some("1") {
        let _ = app_id;
        return None;
    }
    #[cfg(all(not(test), target_os = "linux"))]
    {
        if let Some(driver) = os_linux::LinuxSniMenuDriver::try_new(app_id) {
            return Some(Box::new(driver));
        }
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        if let Some(driver) = os_macos::MacOsAppKitMenuDriver::try_new(app_id) {
            return Some(Box::new(driver));
        }
    }
    #[cfg(all(not(test), target_os = "windows"))]
    {
        if let Some(driver) = os_windows::WindowsShellTrayMenuDriver::try_new(app_id) {
            return Some(Box::new(driver));
        }
    }
    let _ = app_id;
    None
}

/// D-Bus `com.canonical.dbusmenu` layout entry for Linux `StatusNotifierItem` trays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SniMenuEntry {
    pub id: i32,
    pub action_id: String,
    pub label: String,
    pub enabled: bool,
    pub is_separator: bool,
    pub shortcut: Option<String>,
}

/// Builds a D-Bus `StatusNotifierItem` menu layout from [`AppMenuItem`] definitions.
#[must_use]
pub fn build_sni_dbus_menu_layout(items: &[AppMenuItem]) -> Vec<SniMenuEntry> {
    items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let is_separator = is_separator_item(item);
            SniMenuEntry {
                id: i32::try_from(idx + 1).unwrap_or(i32::MAX),
                action_id: item.id.clone(),
                label: if is_separator {
                    String::new()
                } else {
                    item.label.clone()
                },
                enabled: item.enabled && !is_separator,
                is_separator,
                shortcut: item
                    .accelerator
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|acc| format_accelerator_label(acc, false)),
            }
        })
        .collect()
}

/// Win32 `HMENU` command ID mapping entry (`WM_COMMAND` IDs starting at `0x8000`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win32MenuEntry {
    pub command_id: u16,
    pub action_id: String,
    pub label: String,
    pub enabled: bool,
    pub is_separator: bool,
}

/// Builds deterministic Win32 `HMENU` command IDs (`0x8000 + index`) for `TrackPopupMenu`.
#[must_use]
pub fn build_win32_menu_command_map(items: &[AppMenuItem]) -> Vec<Win32MenuEntry> {
    items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let is_separator = is_separator_item(item);
            let label = if is_separator {
                String::new()
            } else if let Some(acc) = item.accelerator.as_deref().filter(|s| !s.trim().is_empty()) {
                format!("{}\t{}", item.label, format_accelerator_label(acc, false))
            } else {
                item.label.clone()
            };
            Win32MenuEntry {
                command_id: 0x8000_u16.saturating_add(u16::try_from(idx).unwrap_or(u16::MAX)),
                action_id: item.id.clone(),
                label,
                enabled: item.enabled && !is_separator,
                is_separator,
            }
        })
        .collect()
}

/// macOS `NSMenuItem` descriptor (`keyEquivalent` + `NSEventModifierFlags` mask).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacMenuDescriptor {
    pub action_id: String,
    pub title: String,
    pub key_equivalent: String,
    pub modifier_mask: u64,
    pub enabled: bool,
    pub is_separator: bool,
}

/// Builds macOS `NSMenuItem` descriptors with Cocoa `keyEquivalent` and modifier masks.
#[must_use]
pub fn build_macos_menu_descriptors(items: &[AppMenuItem]) -> Vec<MacMenuDescriptor> {
    items
        .iter()
        .map(|item| {
            let is_separator = is_separator_item(item);
            let (key_equivalent, modifier_mask) = item
                .accelerator
                .as_deref()
                .map(parse_macos_key_equivalent)
                .unwrap_or_default();
            MacMenuDescriptor {
                action_id: item.id.clone(),
                title: if is_separator {
                    String::new()
                } else {
                    item.label.clone()
                },
                key_equivalent,
                modifier_mask,
                enabled: item.enabled && !is_separator,
                is_separator,
            }
        })
        .collect()
}

/// Formats GTK-style accelerators (e.g. `<Control><Shift>p`, `<Primary>q`) for display.
#[must_use]
pub fn format_accelerator_label(acc: &str, macos: bool) -> String {
    let mut mods: Vec<&str> = Vec::new();
    let mut rest = acc.trim();
    while rest.starts_with('<') {
        let Some(end) = rest.find('>') else {
            break;
        };
        let token = &rest[1..end];
        rest = &rest[end + 1..];
        match token.to_ascii_lowercase().as_str() {
            "control" | "ctrl" => mods.push(if macos { "⌃" } else { "Ctrl" }),
            "primary" => mods.push(if macos { "⌘" } else { "Ctrl" }),
            "super" | "meta" | "command" | "cmd" => mods.push(if macos { "⌘" } else { "Super" }),
            "shift" => mods.push(if macos { "⇧" } else { "Shift" }),
            "alt" | "option" => mods.push(if macos { "⌥" } else { "Alt" }),
            _ => {}
        }
    }
    let key = rest.trim().to_ascii_uppercase();
    if macos {
        format!("{}{}", mods.join(""), key)
    } else if mods.is_empty() {
        key
    } else {
        format!("{}+{}", mods.join("+"), key)
    }
}

fn parse_macos_key_equivalent(acc: &str) -> (String, u64) {
    // Cocoa NSEventModifierFlags bits: Shift=1<<17, Control=1<<18, Option=1<<19, Command=1<<20
    const SHIFT_MASK: u64 = 1 << 17;
    const CONTROL_MASK: u64 = 1 << 18;
    const OPTION_MASK: u64 = 1 << 19;
    const COMMAND_MASK: u64 = 1 << 20;

    let mut mask = 0_u64;
    let mut rest = acc.trim();
    while rest.starts_with('<') {
        let Some(end) = rest.find('>') else {
            break;
        };
        let token = &rest[1..end];
        rest = &rest[end + 1..];
        match token.to_ascii_lowercase().as_str() {
            "primary" | "super" | "meta" | "command" | "cmd" => mask |= COMMAND_MASK,
            "control" | "ctrl" => mask |= CONTROL_MASK,
            "shift" => mask |= SHIFT_MASK,
            "alt" | "option" => mask |= OPTION_MASK,
            _ => {}
        }
    }
    (rest.trim().to_ascii_lowercase(), mask)
}

fn is_separator_item(item: &AppMenuItem) -> bool {
    let label = item.label.trim();
    label == "---" || label == "-" || item.id.trim() == "---"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_menu() -> Vec<AppMenuItem> {
        vec![
            AppMenuItem {
                id: String::from("file.save"),
                label: String::from("Save"),
                accelerator: Some(String::from("<Control>s")),
                enabled: true,
            },
            AppMenuItem {
                id: String::from("sep-1"),
                label: String::from("---"),
                accelerator: None,
                enabled: true,
            },
            AppMenuItem {
                id: String::from("app.quit"),
                label: String::from("Quit"),
                accelerator: Some(String::from("<Primary><Shift>q")),
                enabled: false,
            },
        ]
    }

    #[test]
    fn flyweight_guard_skips_identical_menu_and_tray_syncs() {
        let mut ctrl = NativeTrayMenuController::new_headless();
        let menu = sample_menu();
        let snap1 = ctrl.sync_app_menu(&menu);
        assert_eq!(snap1.backend, OsTrayMenuBackend::HeadlessStub);
        assert_eq!(snap1.menu_item_count, 3);
        assert_eq!(snap1.sync_count, 1);

        // Identical menu sync is a no-op
        let snap2 = ctrl.sync_app_menu(&menu);
        assert_eq!(snap2.sync_count, 1);

        let tray = TrayState {
            visible: true,
            icon: String::from("tray-icon"),
            tooltip: String::from("NgDesktop"),
            menu_items: menu,
        };
        let snap3 = ctrl.sync_tray(&tray);
        assert!(snap3.tray_attached);
        assert_eq!(snap3.tray_item_count, 3);
        assert_eq!(snap3.sync_count, 2);

        // Identical tray sync is a no-op
        let snap4 = ctrl.sync_tray(&tray);
        assert_eq!(snap4.sync_count, 2);

        // Hiding tray detaches and increments sync_count
        let hidden = TrayState {
            visible: false,
            ..tray
        };
        let snap5 = ctrl.sync_tray(&hidden);
        assert!(!snap5.tray_attached);
        assert_eq!(snap5.sync_count, 3);
    }

    #[test]
    fn inject_event_and_poll_events_drain_in_fifo_order() {
        let mut ctrl = NativeTrayMenuController::new_headless();
        ctrl.inject_event(NativeMenuTrayEvent::MenuAction(String::from("file.save")));
        ctrl.inject_event(NativeMenuTrayEvent::TrayAction(String::from("tray.show")));

        let events = ctrl.poll_events();
        assert_eq!(
            events,
            vec![
                NativeMenuTrayEvent::MenuAction(String::from("file.save")),
                NativeMenuTrayEvent::TrayAction(String::from("tray.show")),
            ]
        );
        assert_eq!(ctrl.poll_events(), Vec::new());
    }

    #[test]
    fn cross_os_menu_descriptors_and_accelerators_build_cleanly() {
        let menu = sample_menu();
        assert_eq!(format_accelerator_label("<Control>s", false), "Ctrl+S");
        assert_eq!(format_accelerator_label("<Primary><Shift>q", true), "⌘⇧Q");

        let sni = build_sni_dbus_menu_layout(&menu);
        assert_eq!(sni.len(), 3);
        assert_eq!(sni[0].id, 1);
        assert_eq!(sni[0].shortcut.as_deref(), Some("Ctrl+S"));
        assert!(sni[1].is_separator);
        assert!(!sni[1].enabled);
        assert!(!sni[2].enabled);

        let win32 = build_win32_menu_command_map(&menu);
        assert_eq!(win32[0].command_id, 0x8000);
        assert_eq!(win32[0].label, "Save\tCtrl+S");
        assert!(win32[1].is_separator);
        assert_eq!(win32[2].command_id, 0x8002);

        let mac = build_macos_menu_descriptors(&menu);
        assert_eq!(mac[0].key_equivalent, "s");
        assert_eq!(mac[0].modifier_mask, 1 << 18);
        assert!(mac[1].is_separator);
        assert_eq!(mac[2].key_equivalent, "q");
        assert_eq!(mac[2].modifier_mask, (1 << 20) | (1 << 17));
    }
}
