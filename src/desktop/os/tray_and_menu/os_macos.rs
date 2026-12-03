#![allow(unsafe_code)]

use super::{
    NativeMenuTrayEvent, OsTrayMenuBackend, OsTrayMenuDriver, build_macos_menu_descriptors,
};
use crate::desktop::{AppMenuItem, TrayState};
use crate::ffi_dl::DynLib;
use std::ffi::{CStr, CString, c_char, c_double, c_void};
use std::ptr;

type ObjcGetClassFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type SelRegisterNameFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type MsgSendPtrFn = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
type MsgSendDoublePtrFn = unsafe extern "C" fn(*mut c_void, *mut c_void, c_double) -> *mut c_void;
type MsgSendPtrArgFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void;
type MsgSendVoidPtrArgFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);

/// macOS `AppKit` (`NSStatusBar` / `NSStatusItem` / `NSMenu`) tray & menu driver.
pub(super) struct MacOsAppKitMenuDriver {
    _appkit: DynLib,
    msg_send_raw: *mut c_void,
    get_class: ObjcGetClassFn,
    sel_register: SelRegisterNameFn,
    status_item: *mut c_void,
    app_menu: *mut c_void,
}

// SAFETY: AppKit handles are owned exclusively behind `HostBridge`'s `Mutex<NativeTrayMenuController>`.
unsafe impl Send for MacOsAppKitMenuDriver {}

impl MacOsAppKitMenuDriver {
    pub(super) fn try_new(_app_id: &str) -> Option<Self> {
        unsafe {
            let objc = DynLib::open(c"/usr/lib/libobjc.A.dylib")?;
            let appkit = DynLib::open(c"/System/Library/Frameworks/AppKit.framework/AppKit")?;
            let get_class: ObjcGetClassFn = objc.sym(c"objc_getClass")?;
            let sel_register: SelRegisterNameFn = objc.sym(c"sel_registerName")?;
            let msg_send_raw: *mut c_void = objc.sym::<*mut c_void>(c"objc_msgSend")?;

            let ns_menu_cls = get_class(c"NSMenu".as_ptr());
            if ns_menu_cls.is_null() {
                return None;
            }
            Some(Self {
                _appkit: appkit,
                msg_send_raw,
                get_class,
                sel_register,
                status_item: ptr::null_mut(),
                app_menu: ptr::null_mut(),
            })
        }
    }

    unsafe fn sel(&self, name: &CStr) -> *mut c_void {
        unsafe { (self.sel_register)(name.as_ptr()) }
    }

    unsafe fn ns_string(&self, text: &str) -> *mut c_void {
        unsafe {
            let cls = (self.get_class)(c"NSString".as_ptr());
            let sel = self.sel(c"stringWithUTF8String:");
            let send: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void =
                std::mem::transmute(self.msg_send_raw);
            let cstr = CString::new(text).unwrap_or_default();
            send(cls, sel, cstr.as_ptr())
        }
    }

    unsafe fn build_nsmenu(&self, items: &[AppMenuItem]) -> *mut c_void {
        unsafe {
            let ns_menu_cls = (self.get_class)(c"NSMenu".as_ptr());
            let ns_item_cls = (self.get_class)(c"NSMenuItem".as_ptr());
            let alloc_sel = self.sel(c"alloc");
            let init_sel = self.sel(c"init");
            let add_item_sel = self.sel(c"addItem:");
            let sep_sel = self.sel(c"separatorItem");

            let send0: MsgSendPtrFn = std::mem::transmute(self.msg_send_raw);
            let send1: MsgSendVoidPtrArgFn = std::mem::transmute(self.msg_send_raw);
            let send_init_item: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
            ) -> *mut c_void = std::mem::transmute(self.msg_send_raw);
            let init_item_sel = self.sel(c"initWithTitle:action:keyEquivalent:");

            let menu = send0(send0(ns_menu_cls, alloc_sel), init_sel);
            for desc in build_macos_menu_descriptors(items) {
                let item = if desc.is_separator {
                    send0(ns_item_cls, sep_sel)
                } else {
                    let title = self.ns_string(&desc.title);
                    let key_eq = self.ns_string(&desc.key_equivalent);
                    send_init_item(
                        send0(ns_item_cls, alloc_sel),
                        init_item_sel,
                        title,
                        ptr::null_mut(),
                        key_eq,
                    )
                };
                if !item.is_null() {
                    send1(menu, add_item_sel, item);
                }
            }
            menu
        }
    }
}

impl OsTrayMenuDriver for MacOsAppKitMenuDriver {
    fn backend(&self) -> OsTrayMenuBackend {
        OsTrayMenuBackend::MacOsAppKit
    }

    fn sync_app_menu(&mut self, items: &[AppMenuItem]) -> Result<(), String> {
        unsafe {
            self.app_menu = self.build_nsmenu(items);
        }
        Ok(())
    }

    fn sync_tray(&mut self, state: &TrayState) -> Result<(), String> {
        unsafe {
            let bar_cls = (self.get_class)(c"NSStatusBar".as_ptr());
            let send0: MsgSendPtrFn = std::mem::transmute(self.msg_send_raw);
            let system_bar = send0(bar_cls, self.sel(c"systemStatusBar"));
            if system_bar.is_null() {
                return Err(String::from("NSStatusBar.systemStatusBar unavailable"));
            }

            if !state.visible {
                if !self.status_item.is_null() {
                    let remove_send: MsgSendVoidPtrArgFn = std::mem::transmute(self.msg_send_raw);
                    remove_send(system_bar, self.sel(c"removeStatusItem:"), self.status_item);
                    self.status_item = ptr::null_mut();
                }
                return Ok(());
            }

            if self.status_item.is_null() {
                let create_send: MsgSendDoublePtrFn = std::mem::transmute(self.msg_send_raw);
                // NSVariableStatusItemLength = -1.0
                self.status_item =
                    create_send(system_bar, self.sel(c"statusItemWithLength:"), -1.0);
            }
            if !self.status_item.is_null() {
                let menu = self.build_nsmenu(&state.menu_items);
                let set_menu: MsgSendPtrArgFn = std::mem::transmute(self.msg_send_raw);
                let _ = set_menu(self.status_item, self.sel(c"setMenu:"), menu);
            }
        }
        Ok(())
    }

    fn poll_events(&mut self) -> Vec<NativeMenuTrayEvent> {
        Vec::new()
    }

    fn shutdown(&mut self) {
        if !self.status_item.is_null() {
            unsafe {
                let bar_cls = (self.get_class)(c"NSStatusBar".as_ptr());
                let send0: MsgSendPtrFn = std::mem::transmute(self.msg_send_raw);
                let system_bar = send0(bar_cls, self.sel(c"systemStatusBar"));
                if !system_bar.is_null() {
                    let remove_send: MsgSendVoidPtrArgFn = std::mem::transmute(self.msg_send_raw);
                    remove_send(system_bar, self.sel(c"removeStatusItem:"), self.status_item);
                }
            }
            self.status_item = ptr::null_mut();
        }
        self.app_menu = ptr::null_mut();
    }
}
