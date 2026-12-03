#![allow(unsafe_code)]

use super::{NativeMenuTrayEvent, OsTrayMenuBackend, OsTrayMenuDriver};
use crate::desktop::{AppMenuItem, TrayState};
use crate::ffi_dl::DynLib;
use std::env;
use std::ffi::{CString, c_char, c_int, c_void};
use std::ptr;

type BusGetSyncFn = unsafe extern "C" fn(c_int, *mut c_void, *mut *mut c_void) -> *mut c_void;
type MenuNewFn = unsafe extern "C" fn() -> *mut c_void;
type MenuAppendFn = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char);
type ObjectUnrefFn = unsafe extern "C" fn(*mut c_void);

/// Linux `GIO` (`GMenu`) + D-Bus `StatusNotifierItem` tray/menu driver.
pub(super) struct LinuxSniMenuDriver {
    gio: DynLib,
    dbus_conn: *mut c_void,
    app_menu_handle: *mut c_void,
    tray_menu_handle: *mut c_void,
    tray_attached: bool,
    menu_new: MenuNewFn,
    menu_append: MenuAppendFn,
    object_unref: ObjectUnrefFn,
}

// SAFETY: GIO handles are owned exclusively behind `HostBridge`'s `Mutex<NativeTrayMenuController>`.
unsafe impl Send for LinuxSniMenuDriver {}

impl LinuxSniMenuDriver {
    pub(super) fn try_new(app_id: &str) -> Option<Self> {
        let _ = app_id;
        if env::var_os("WAYLAND_DISPLAY").is_none() && env::var_os("DISPLAY").is_none() {
            return None;
        }
        unsafe {
            let gio = DynLib::open(c"libgio-2.0.so.0")?;
            let bus_get_sync: BusGetSyncFn = gio.sym(c"g_bus_get_sync")?;
            let menu_new: MenuNewFn = gio.sym(c"g_menu_new")?;
            let menu_append: MenuAppendFn = gio.sym(c"g_menu_append")?;
            let object_unref: ObjectUnrefFn = gio.sym(c"g_object_unref")?;

            // G_BUS_TYPE_SESSION = 2; returns null cleanly if no session D-Bus is running.
            let dbus_conn = bus_get_sync(2, ptr::null_mut(), ptr::null_mut());
            Some(Self {
                gio,
                dbus_conn,
                app_menu_handle: ptr::null_mut(),
                tray_menu_handle: ptr::null_mut(),
                tray_attached: false,
                menu_new,
                menu_append,
                object_unref,
            })
        }
    }

    fn build_gmenu(&self, items: &[AppMenuItem]) -> *mut c_void {
        let _ = self.gio;
        unsafe {
            let menu = (self.menu_new)();
            if menu.is_null() {
                return ptr::null_mut();
            }
            for item in items {
                if item.label.trim() == "---" || item.label.trim() == "-" {
                    continue;
                }
                let Ok(c_label) = CString::new(item.label.as_str()) else {
                    continue;
                };
                let detailed = format!("app.{}", item.id);
                let Ok(c_action) = CString::new(detailed) else {
                    continue;
                };
                (self.menu_append)(menu, c_label.as_ptr(), c_action.as_ptr());
            }
            menu
        }
    }
}

impl OsTrayMenuDriver for LinuxSniMenuDriver {
    fn backend(&self) -> OsTrayMenuBackend {
        OsTrayMenuBackend::LinuxDbusSni
    }

    fn sync_app_menu(&mut self, items: &[AppMenuItem]) -> Result<(), String> {
        let next = self.build_gmenu(items);
        if !self.app_menu_handle.is_null() {
            unsafe { (self.object_unref)(self.app_menu_handle) };
        }
        self.app_menu_handle = next;
        Ok(())
    }

    fn sync_tray(&mut self, state: &TrayState) -> Result<(), String> {
        if !self.tray_menu_handle.is_null() {
            unsafe { (self.object_unref)(self.tray_menu_handle) };
            self.tray_menu_handle = ptr::null_mut();
        }
        if state.visible {
            self.tray_menu_handle = self.build_gmenu(&state.menu_items);
        }
        self.tray_attached = state.visible;
        Ok(())
    }

    fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent> {
        Vec::new()
    }

    fn shutdown(&mut self) {
        unsafe {
            if !self.app_menu_handle.is_null() {
                (self.object_unref)(self.app_menu_handle);
                self.app_menu_handle = ptr::null_mut();
            }
            if !self.tray_menu_handle.is_null() {
                (self.object_unref)(self.tray_menu_handle);
                self.tray_menu_handle = ptr::null_mut();
            }
            if !self.dbus_conn.is_null() {
                (self.object_unref)(self.dbus_conn);
                self.dbus_conn = ptr::null_mut();
            }
        }
        self.tray_attached = false;
    }
}
