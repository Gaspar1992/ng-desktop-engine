#![allow(unsafe_code)]

use super::{
    OsClipboardBackend, OsClipboardDndDriver, OutgoingDragRequest, OutgoingDragResult,
    encode_text_uri_list, validate_base64_png,
};
use crate::ffi_dl::DynLib;
use std::env;
use std::ffi::{CString, c_char, c_void};

type DisplayDefaultFn = unsafe extern "C" fn() -> *mut c_void;
type DisplayGetClipboardFn = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type ClipboardSetTextFn = unsafe extern "C" fn(*mut c_void, *const c_char);
type ContentProviderNewForBytesFn = unsafe extern "C" fn(*const c_char, *mut c_void) -> *mut c_void;
type ClipboardSetContentFn = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32;
type GBytesNewFn = unsafe extern "C" fn(*const c_void, usize) -> *mut c_void;
type GBytesUnrefFn = unsafe extern "C" fn(*mut c_void);
type ObjectUnrefFn = unsafe extern "C" fn(*mut c_void);

/// Linux `GdkClipboard` FFI driver (`libgtk-4.so.1` + `libglib-2.0.so.0`) with local readback cache.
pub(super) struct LinuxGdkClipboardDriver {
    _gtk: DynLib,
    _glib: DynLib,
    clipboard: *mut c_void,
    set_text: ClipboardSetTextFn,
    provider_new_for_bytes: Option<ContentProviderNewForBytesFn>,
    set_content: Option<ClipboardSetContentFn>,
    bytes_new: Option<GBytesNewFn>,
    bytes_unref: Option<GBytesUnrefFn>,
    object_unref: Option<ObjectUnrefFn>,
    cached_text: Option<String>,
    cached_image_b64: Option<String>,
    cached_files: Vec<String>,
}

// SAFETY: GDK clipboard handle is accessed exclusively behind `HostBridge`'s `Mutex`.
unsafe impl Send for LinuxGdkClipboardDriver {}

impl LinuxGdkClipboardDriver {
    pub(super) fn try_new() -> Option<Self> {
        if env::var_os("WAYLAND_DISPLAY").is_none() && env::var_os("DISPLAY").is_none() {
            return None;
        }
        unsafe {
            let gtk = DynLib::open(c"libgtk-4.so.1")?;
            let glib = DynLib::open(c"libglib-2.0.so.0")?;
            let get_default: DisplayDefaultFn = gtk.sym(c"gdk_display_get_default")?;
            let get_clipboard: DisplayGetClipboardFn = gtk.sym(c"gdk_display_get_clipboard")?;
            let set_text: ClipboardSetTextFn = gtk.sym(c"gdk_clipboard_set_text")?;

            let display = get_default();
            if display.is_null() {
                return None;
            }
            let clipboard = get_clipboard(display);
            if clipboard.is_null() {
                return None;
            }

            Some(Self {
                _gtk: gtk,
                _glib: glib,
                clipboard,
                set_text,
                provider_new_for_bytes: gtk.sym(c"gdk_content_provider_new_for_bytes"),
                set_content: gtk.sym(c"gdk_clipboard_set_content"),
                bytes_new: glib.sym(c"g_bytes_new"),
                bytes_unref: glib.sym(c"g_bytes_unref"),
                object_unref: gtk.sym(c"g_object_unref"),
                cached_text: None,
                cached_image_b64: None,
                cached_files: Vec::new(),
            })
        }
    }

    fn set_mime_bytes(&self, mime: &str, data: &[u8]) -> bool {
        let (
            Some(provider_new),
            Some(set_content),
            Some(bytes_new),
            Some(bytes_unref),
            Some(object_unref),
        ) = (
            self.provider_new_for_bytes,
            self.set_content,
            self.bytes_new,
            self.bytes_unref,
            self.object_unref,
        )
        else {
            return false;
        };
        let Ok(c_mime) = CString::new(mime) else {
            return false;
        };
        unsafe {
            let gbytes = bytes_new(data.as_ptr().cast::<c_void>(), data.len());
            if gbytes.is_null() {
                return false;
            }
            let provider = provider_new(c_mime.as_ptr(), gbytes);
            bytes_unref(gbytes);
            if provider.is_null() {
                return false;
            }
            let ok = set_content(self.clipboard, provider) != 0;
            object_unref(provider);
            ok
        }
    }
}

impl OsClipboardDndDriver for LinuxGdkClipboardDriver {
    fn backend(&self) -> OsClipboardBackend {
        OsClipboardBackend::LinuxGdkClipboard
    }

    fn read_text(&mut self) -> Option<String> {
        self.cached_text.clone()
    }

    fn write_text(&mut self, text: &str) -> bool {
        let Ok(c_text) = CString::new(text) else {
            return false;
        };
        unsafe {
            (self.set_text)(self.clipboard, c_text.as_ptr());
        }
        self.cached_text = Some(text.to_string());
        true
    }

    fn read_image_png_base64(&mut self) -> Option<String> {
        self.cached_image_b64.clone()
    }

    fn write_image_png_base64(&mut self, base64_png: &str) -> bool {
        let Ok(bytes) = validate_base64_png(base64_png) else {
            return false;
        };
        let wrote = self.set_mime_bytes("image/png", &bytes);
        if wrote {
            self.cached_image_b64 = Some(base64_png.to_string());
        }
        wrote
    }

    fn read_files(&mut self) -> Vec<String> {
        self.cached_files.clone()
    }

    fn write_files(&mut self, paths: &[String]) -> bool {
        let uri_list = encode_text_uri_list(paths);
        let wrote = self.set_mime_bytes("text/uri-list", uri_list.as_bytes());
        if wrote {
            self.cached_files = paths.to_vec();
        }
        wrote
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
            backend: OsClipboardBackend::LinuxGdkClipboard,
            item_count,
        }
    }
}
