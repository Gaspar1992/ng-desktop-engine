use super::{NativeMenuTrayEvent, OsTrayMenuBackend, OsTrayMenuDriver};
use crate::desktop::{AppMenuItem, TrayState};
use gtk4::gio;
use std::env;

/// Linux `GIO` + D-Bus `StatusNotifierItem` tray/menu driver.
pub(super) struct LinuxSniMenuDriver {
    dbus_conn: Option<gio::DBusConnection>,
    app_menu_items: Vec<(String, String)>,
    tray_menu_items: Vec<(String, String)>,
    tray_attached: bool,
}

impl LinuxSniMenuDriver {
    pub(super) fn try_new(app_id: &str) -> Option<Self> {
        let _ = app_id;
        if env::var_os("WAYLAND_DISPLAY").is_none() && env::var_os("DISPLAY").is_none() {
            return None;
        }
        let dbus_conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok();
        Some(Self {
            dbus_conn,
            app_menu_items: Vec::new(),
            tray_menu_items: Vec::new(),
            tray_attached: false,
        })
    }

    fn collect_menu_entries(items: &[AppMenuItem]) -> Vec<(String, String)> {
        items
            .iter()
            .filter(|item| item.label.trim() != "---" && item.label.trim() != "-")
            .map(|item| (item.label.clone(), format!("app.{}", item.id)))
            .collect()
    }
}

impl OsTrayMenuDriver for LinuxSniMenuDriver {
    fn backend(&self) -> OsTrayMenuBackend {
        OsTrayMenuBackend::LinuxDbusSni
    }

    fn sync_app_menu(&mut self, items: &[AppMenuItem]) -> Result<(), String> {
        self.app_menu_items = Self::collect_menu_entries(items);
        Ok(())
    }

    fn sync_tray(&mut self, state: &TrayState) -> Result<(), String> {
        self.tray_menu_items = if state.visible {
            Self::collect_menu_entries(&state.menu_items)
        } else {
            Vec::new()
        };
        self.tray_attached = state.visible;
        Ok(())
    }

    fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent> {
        Vec::new()
    }

    fn shutdown(&mut self) {
        self.app_menu_items.clear();
        self.tray_menu_items.clear();
        self.dbus_conn = None;
        self.tray_attached = false;
    }
}
