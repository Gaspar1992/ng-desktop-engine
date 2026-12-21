#![allow(unsafe_code)]

use super::{
    NativeMenuTrayEvent, OsTrayMenuBackend, OsTrayMenuDriver, build_win32_menu_command_map,
};
use crate::desktop::{AppMenuItem, TrayState};
use windows::Win32::UI::Shell::{
    NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_GRAYED, MF_SEPARATOR, MF_STRING,
};
use windows::core::PCWSTR;

/// Windows Win32 `Shell_NotifyIconW` + `HMENU` system tray & menu driver.
pub(super) struct WindowsShellTrayMenuDriver {
    app_hmenu: Option<HMENU>,
    tray_hmenu: Option<HMENU>,
    tray_attached: bool,
}

// SAFETY: Win32 HMENU handles are owned exclusively behind `HostBridge`'s `Mutex`.
unsafe impl Send for WindowsShellTrayMenuDriver {}

impl WindowsShellTrayMenuDriver {
    #[allow(clippy::unnecessary_wraps)]
    pub(super) const fn try_new(_app_id: &str) -> Option<Self> {
        Some(Self {
            app_hmenu: None,
            tray_hmenu: None,
            tray_attached: false,
        })
    }

    fn build_hmenu(items: &[AppMenuItem]) -> Option<HMENU> {
        let hmenu = unsafe { CreatePopupMenu() }.ok()?;
        for entry in build_win32_menu_command_map(items) {
            if entry.is_separator {
                let _ = unsafe { AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null()) };
            } else {
                let flags = if entry.enabled {
                    MF_STRING
                } else {
                    MF_STRING | MF_GRAYED
                };
                let mut wide: Vec<u16> = entry.label.encode_utf16().collect();
                wide.push(0);
                let _ = unsafe {
                    AppendMenuW(
                        hmenu,
                        flags,
                        usize::from(entry.command_id),
                        PCWSTR::from_raw(wide.as_ptr()),
                    )
                };
            }
        }
        Some(hmenu)
    }

    fn make_nid(tooltip: &str) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
            uID: 1,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        for (slot, code_unit) in nid.szTip[..127].iter_mut().zip(tooltip.encode_utf16()) {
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
        let next = Self::build_hmenu(items);
        if let Some(old) = self.app_hmenu.take() {
            let _ = unsafe { DestroyMenu(old) };
        }
        self.app_hmenu = next;
        Ok(())
    }

    fn sync_tray(&mut self, state: &TrayState) -> Result<(), String> {
        if let Some(old) = self.tray_hmenu.take() {
            let _ = unsafe { DestroyMenu(old) };
        }

        let nid = Self::make_nid(&state.tooltip);
        if state.visible {
            self.tray_hmenu = Self::build_hmenu(&state.menu_items);
            let msg = if self.tray_attached {
                NIM_MODIFY
            } else {
                NIM_ADD
            };
            let _ = unsafe { Shell_NotifyIconW(msg, &raw const nid) };
            self.tray_attached = true;
        } else if self.tray_attached {
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const nid) };
            self.tray_attached = false;
        }
        Ok(())
    }

    fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent> {
        Vec::new()
    }

    fn shutdown(&mut self) {
        if self.tray_attached {
            let nid = Self::make_nid("");
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const nid) };
            self.tray_attached = false;
        }
        if let Some(old) = self.app_hmenu.take() {
            let _ = unsafe { DestroyMenu(old) };
        }
        if let Some(old) = self.tray_hmenu.take() {
            let _ = unsafe { DestroyMenu(old) };
        }
    }
}
