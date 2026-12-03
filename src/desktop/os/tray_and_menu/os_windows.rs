#![allow(unsafe_code)]

use super::{
    NativeMenuTrayEvent, OsTrayMenuBackend, OsTrayMenuDriver, build_win32_menu_command_map,
};
use crate::desktop::{AppMenuItem, TrayState};
use crate::ffi_dl::DynLib;
use std::ffi::{c_int, c_uint, c_void};
use std::ptr;

const NIM_ADD: u32 = 0x0000_0000;
const NIM_MODIFY: u32 = 0x0000_0001;
const NIM_DELETE: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;
const MF_STRING: u32 = 0x0000_0000;
const MF_SEPARATOR: u32 = 0x0000_0800;
const MF_GRAYED: u32 = 0x0000_0001;

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    h_wnd: *mut c_void,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: *mut c_void,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: [u8; 16],
    h_balloon_icon: *mut c_void,
}

type ShellNotifyIconWFn = unsafe extern "system" fn(u32, *mut NotifyIconDataW) -> c_int;
type CreatePopupMenuFn = unsafe extern "system" fn() -> *mut c_void;
type AppendMenuWFn = unsafe extern "system" fn(*mut c_void, c_uint, usize, *const u16) -> c_int;
type DestroyMenuFn = unsafe extern "system" fn(*mut c_void) -> c_int;

/// Windows Win32 `Shell_NotifyIconW` + `HMENU` system tray & menu driver.
pub(super) struct WindowsShellTrayMenuDriver {
    _shell32: DynLib,
    _user32: DynLib,
    shell_notify_icon_w: ShellNotifyIconWFn,
    create_popup_menu: CreatePopupMenuFn,
    append_menu_w: AppendMenuWFn,
    destroy_menu: DestroyMenuFn,
    app_hmenu: *mut c_void,
    tray_hmenu: *mut c_void,
    tray_attached: bool,
}

// SAFETY: Win32 HMENU handles are owned exclusively behind `HostBridge`'s `Mutex`.
unsafe impl Send for WindowsShellTrayMenuDriver {}

impl WindowsShellTrayMenuDriver {
    pub(super) fn try_new(_app_id: &str) -> Option<Self> {
        unsafe {
            let shell32 = DynLib::open(c"shell32.dll")?;
            let user32 = DynLib::open(c"user32.dll")?;
            let shell_notify_icon_w: ShellNotifyIconWFn = shell32.sym(c"Shell_NotifyIconW")?;
            let create_popup_menu: CreatePopupMenuFn = user32.sym(c"CreatePopupMenu")?;
            let append_menu_w: AppendMenuWFn = user32.sym(c"AppendMenuW")?;
            let destroy_menu: DestroyMenuFn = user32.sym(c"DestroyMenu")?;
            Some(Self {
                _shell32: shell32,
                _user32: user32,
                shell_notify_icon_w,
                create_popup_menu,
                append_menu_w,
                destroy_menu,
                app_hmenu: ptr::null_mut(),
                tray_hmenu: ptr::null_mut(),
                tray_attached: false,
            })
        }
    }

    fn build_hmenu(&self, items: &[AppMenuItem]) -> *mut c_void {
        unsafe {
            let hmenu = (self.create_popup_menu)();
            if hmenu.is_null() {
                return ptr::null_mut();
            }
            for entry in build_win32_menu_command_map(items) {
                if entry.is_separator {
                    let _ = (self.append_menu_w)(hmenu, MF_SEPARATOR, 0, ptr::null());
                } else {
                    let flags = if entry.enabled {
                        MF_STRING
                    } else {
                        MF_STRING | MF_GRAYED
                    };
                    let mut wide: Vec<u16> = entry.label.encode_utf16().collect();
                    wide.push(0);
                    let _ = (self.append_menu_w)(
                        hmenu,
                        flags,
                        usize::from(entry.command_id),
                        wide.as_ptr(),
                    );
                }
            }
            hmenu
        }
    }

    fn make_nid(tooltip: &str) -> NotifyIconDataW {
        let mut nid = NotifyIconDataW {
            cb_size: u32::try_from(std::mem::size_of::<NotifyIconDataW>()).unwrap_or(0),
            h_wnd: ptr::null_mut(),
            u_id: 1,
            u_flags: NIF_TIP,
            u_callback_message: 0,
            h_icon: ptr::null_mut(),
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_timeout_or_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
            guid_item: [0; 16],
            h_balloon_icon: ptr::null_mut(),
        };
        for (slot, code_unit) in nid.sz_tip[..127].iter_mut().zip(tooltip.encode_utf16()) {
            *slot = code_unit;
        }
        nid
    }
}

impl OsTrayMenuDriver for WindowsShellTrayMenuDriver {
    fn backend(&self) -> OsTrayMenuBackend {
        OsTrayMenuBackend::WindowsShellNotify
    }

    fn sync_app_menu(&mut self, items: &[AppMenuItem]) -> Result<(), String> {
        let next = self.build_hmenu(items);
        if !self.app_hmenu.is_null() {
            unsafe {
                let _ = (self.destroy_menu)(self.app_hmenu);
            }
        }
        self.app_hmenu = next;
        Ok(())
    }

    fn sync_tray(&mut self, state: &TrayState) -> Result<(), String> {
        if !self.tray_hmenu.is_null() {
            unsafe {
                let _ = (self.destroy_menu)(self.tray_hmenu);
            }
            self.tray_hmenu = ptr::null_mut();
        }

        let mut nid = Self::make_nid(&state.tooltip);
        if state.visible {
            self.tray_hmenu = self.build_hmenu(&state.menu_items);
            let msg = if self.tray_attached {
                NIM_MODIFY
            } else {
                NIM_ADD
            };
            unsafe {
                let _ = (self.shell_notify_icon_w)(msg, &raw mut nid);
            }
            self.tray_attached = true;
        } else if self.tray_attached {
            unsafe {
                let _ = (self.shell_notify_icon_w)(NIM_DELETE, &raw mut nid);
            }
            self.tray_attached = false;
        }
        Ok(())
    }

    fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent> {
        Vec::new()
    }

    fn shutdown(&mut self) {
        unsafe {
            if self.tray_attached {
                let mut nid = Self::make_nid("");
                let _ = (self.shell_notify_icon_w)(NIM_DELETE, &raw mut nid);
                self.tray_attached = false;
            }
            if !self.app_hmenu.is_null() {
                let _ = (self.destroy_menu)(self.app_hmenu);
                self.app_hmenu = ptr::null_mut();
            }
            if !self.tray_hmenu.is_null() {
                let _ = (self.destroy_menu)(self.tray_hmenu);
                self.tray_hmenu = ptr::null_mut();
            }
        }
    }
}
