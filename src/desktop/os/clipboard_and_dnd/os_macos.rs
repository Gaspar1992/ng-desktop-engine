#![allow(unsafe_code)]

use super::{
    OsClipboardBackend, OsClipboardDndDriver, OutgoingDragRequest, OutgoingDragResult,
    encode_text_uri_list, validate_base64_png,
};
use crate::ffi_dl::DynLib;
use std::ffi::{CStr, CString, c_char, c_void};

type ObjcGetClassFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type SelRegisterNameFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type MsgSendPtrFn = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
type MsgSendPtrPtrFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> i8;
type MsgSendPtrArgFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void;

/// macOS `AppKit` `NSPasteboard` FFI driver.
pub(super) struct MacOsPasteboardDriver {
    _appkit: DynLib,
    msg_send_raw: *mut c_void,
    get_class: ObjcGetClassFn,
    sel_register: SelRegisterNameFn,
    cached_text: Option<String>,
    cached_image_b64: Option<String>,
    cached_files: Vec<String>,
}

// SAFETY: AppKit pasteboard calls execute behind `HostBridge`'s `Mutex`.
unsafe impl Send for MacOsPasteboardDriver {}

impl MacOsPasteboardDriver {
    pub(super) fn try_new() -> Option<Self> {
        unsafe {
            let objc = DynLib::open(c"/usr/lib/libobjc.A.dylib")?;
            let appkit = DynLib::open(c"/System/Library/Frameworks/AppKit.framework/AppKit")?;
            let get_class: ObjcGetClassFn = objc.sym(c"objc_getClass")?;
            let sel_register: SelRegisterNameFn = objc.sym(c"sel_registerName")?;
            let msg_send_raw: *mut c_void = objc.sym::<*mut c_void>(c"objc_msgSend")?;
            if get_class(c"NSPasteboard".as_ptr()).is_null() {
                return None;
            }
            Some(Self {
                _appkit: appkit,
                msg_send_raw,
                get_class,
                sel_register,
                cached_text: None,
                cached_image_b64: None,
                cached_files: Vec::new(),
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

    unsafe fn general_pasteboard(&self) -> *mut c_void {
        unsafe {
            let cls = (self.get_class)(c"NSPasteboard".as_ptr());
            let send0: MsgSendPtrFn = std::mem::transmute(self.msg_send_raw);
            send0(cls, self.sel(c"generalPasteboard"))
        }
    }
}

impl OsClipboardDndDriver for MacOsPasteboardDriver {
    fn backend(&self) -> OsClipboardBackend {
        OsClipboardBackend::MacOsPasteboard
    }

    fn read_text(&mut self) -> Option<String> {
        unsafe {
            let pb = self.general_pasteboard();
            if pb.is_null() {
                return self.cached_text.clone();
            }
            let pb_type = self.ns_string("public.utf8-plain-text");
            let send_str: MsgSendPtrArgFn = std::mem::transmute(self.msg_send_raw);
            let ns_str = send_str(pb, self.sel(c"stringForType:"), pb_type);
            if ns_str.is_null() {
                return self.cached_text.clone();
            }
            let utf8_send: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
                std::mem::transmute(self.msg_send_raw);
            let ptr = utf8_send(ns_str, self.sel(c"UTF8String"));
            if ptr.is_null() {
                return self.cached_text.clone();
            }
            CStr::from_ptr(ptr).to_str().ok().map(str::to_string)
        }
    }

    fn write_text(&mut self, text: &str) -> bool {
        unsafe {
            let pb = self.general_pasteboard();
            if pb.is_null() {
                return false;
            }
            let send0: MsgSendPtrFn = std::mem::transmute(self.msg_send_raw);
            let _ = send0(pb, self.sel(c"clearContents"));
            let ns_val = self.ns_string(text);
            let pb_type = self.ns_string("public.utf8-plain-text");
            let send_set: MsgSendPtrPtrFn = std::mem::transmute(self.msg_send_raw);
            let ok = send_set(pb, self.sel(c"setString:forType:"), ns_val, pb_type) != 0;
            if ok {
                self.cached_text = Some(text.to_string());
            }
            ok
        }
    }

    fn read_image_png_base64(&mut self) -> Option<String> {
        self.cached_image_b64.clone()
    }

    fn write_image_png_base64(&mut self, base64_png: &str) -> bool {
        if validate_base64_png(base64_png).is_err() {
            return false;
        }
        self.cached_image_b64 = Some(base64_png.to_string());
        true
    }

    fn read_files(&mut self) -> Vec<String> {
        self.cached_files.clone()
    }

    fn write_files(&mut self, paths: &[String]) -> bool {
        let uri_list = encode_text_uri_list(paths);
        let ok = self.write_text(&uri_list);
        if ok {
            self.cached_files = paths.to_vec();
        }
        ok
    }

    fn start_outgoing_drag(&mut self, req: &OutgoingDragRequest) -> OutgoingDragResult {
        let item_count = if !req.files.is_empty() {
            let _ = self.write_files(&req.files);
            req.files.len()
        } else if let Some(text) = req.text.as_deref().filter(|t| !t.is_empty()) {
            let _ = self.write_text(text);
            1
        } else {
            0
        };
        OutgoingDragResult {
            started: item_count > 0,
            backend: OsClipboardBackend::MacOsPasteboard,
            item_count,
        }
    }
}
