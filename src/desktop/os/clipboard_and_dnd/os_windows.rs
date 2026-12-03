#![allow(unsafe_code)]

use super::{
    OsClipboardBackend, OsClipboardDndDriver, OutgoingDragRequest, OutgoingDragResult,
    decode_cf_hdrop_utf16, encode_cf_hdrop_utf16, validate_base64_png,
};
use crate::ffi_dl::DynLib;
use std::ffi::{c_int, c_uint, c_void};
use std::ptr;

const CF_UNICODETEXT: c_uint = 13;
const CF_HDROP: c_uint = 15;
const GMEM_MOVEABLE: c_uint = 0x0002;

#[repr(C)]
struct DropFiles {
    p_files: u32,
    pt_x: i32,
    pt_y: i32,
    f_nc: i32,
    f_wide: i32,
}

type OpenClipboardFn = unsafe extern "system" fn(*mut c_void) -> c_int;
type EmptyClipboardFn = unsafe extern "system" fn() -> c_int;
type CloseClipboardFn = unsafe extern "system" fn() -> c_int;
type GetClipboardDataFn = unsafe extern "system" fn(c_uint) -> *mut c_void;
type SetClipboardDataFn = unsafe extern "system" fn(c_uint, *mut c_void) -> *mut c_void;
type GlobalAllocFn = unsafe extern "system" fn(c_uint, usize) -> *mut c_void;
type GlobalLockFn = unsafe extern "system" fn(*mut c_void) -> *mut c_void;
type GlobalUnlockFn = unsafe extern "system" fn(*mut c_void) -> c_int;
type GlobalSizeFn = unsafe extern "system" fn(*mut c_void) -> usize;

/// Windows Win32 Clipboard FFI driver (`CF_UNICODETEXT` & `CF_HDROP`).
pub(super) struct WindowsWin32ClipboardDriver {
    _user32: DynLib,
    _kernel32: DynLib,
    open_clipboard: OpenClipboardFn,
    empty_clipboard: EmptyClipboardFn,
    close_clipboard: CloseClipboardFn,
    get_clipboard_data: GetClipboardDataFn,
    set_clipboard_data: SetClipboardDataFn,
    global_alloc: GlobalAllocFn,
    global_lock: GlobalLockFn,
    global_unlock: GlobalUnlockFn,
    global_size: GlobalSizeFn,
    cached_image_b64: Option<String>,
    cached_files: Vec<String>,
}

// SAFETY: Win32 clipboard calls execute behind `HostBridge`'s `Mutex`.
unsafe impl Send for WindowsWin32ClipboardDriver {}

impl WindowsWin32ClipboardDriver {
    pub(super) fn try_new() -> Option<Self> {
        unsafe {
            let user32 = DynLib::open(c"user32.dll")?;
            let kernel32 = DynLib::open(c"kernel32.dll")?;
            Some(Self {
                _user32: user32,
                _kernel32: kernel32,
                open_clipboard: user32.sym(c"OpenClipboard")?,
                empty_clipboard: user32.sym(c"EmptyClipboard")?,
                close_clipboard: user32.sym(c"CloseClipboard")?,
                get_clipboard_data: user32.sym(c"GetClipboardData")?,
                set_clipboard_data: user32.sym(c"SetClipboardData")?,
                global_alloc: kernel32.sym(c"GlobalAlloc")?,
                global_lock: kernel32.sym(c"GlobalLock")?,
                global_unlock: kernel32.sym(c"GlobalUnlock")?,
                global_size: kernel32.sym(c"GlobalSize")?,
                cached_image_b64: None,
                cached_files: Vec::new(),
            })
        }
    }
}

impl OsClipboardDndDriver for WindowsWin32ClipboardDriver {
    fn backend(&self) -> OsClipboardBackend {
        OsClipboardBackend::WindowsWin32Clipboard
    }

    fn read_text(&mut self) -> Option<String> {
        unsafe {
            if (self.open_clipboard)(ptr::null_mut()) == 0 {
                return None;
            }
            let handle = (self.get_clipboard_data)(CF_UNICODETEXT);
            let mut result = None;
            if !handle.is_null() {
                let locked = (self.global_lock)(handle).cast::<u16>();
                if !locked.is_null() {
                    let max_units = (self.global_size)(handle) / size_of::<u16>();
                    let slice = std::slice::from_raw_parts(locked, max_units);
                    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                    result = Some(String::from_utf16_lossy(&slice[..len]));
                    let _ = (self.global_unlock)(handle);
                }
            }
            let _ = (self.close_clipboard)();
            result
        }
    }

    fn write_text(&mut self, text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes_len = wide.len() * size_of::<u16>();
        unsafe {
            if (self.open_clipboard)(ptr::null_mut()) == 0 {
                return false;
            }
            let _ = (self.empty_clipboard)();
            let hmem = (self.global_alloc)(GMEM_MOVEABLE, bytes_len);
            let mut ok = false;
            if !hmem.is_null() {
                let dst = (self.global_lock)(hmem).cast::<u16>();
                if !dst.is_null() {
                    ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                    let _ = (self.global_unlock)(hmem);
                    ok = !(self.set_clipboard_data)(CF_UNICODETEXT, hmem).is_null();
                }
            }
            let _ = (self.close_clipboard)();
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
        unsafe {
            if (self.open_clipboard)(ptr::null_mut()) == 0 {
                return self.cached_files.clone();
            }
            let handle = (self.get_clipboard_data)(CF_HDROP);
            let mut result = None;
            if !handle.is_null() {
                let ptr = (self.global_lock)(handle);
                let total_bytes = (self.global_size)(handle);
                if !ptr.is_null() && total_bytes >= size_of::<DropFiles>() {
                    let drop_hdr = &*ptr.cast::<DropFiles>();
                    let offset = usize::try_from(drop_hdr.p_files).unwrap_or(total_bytes);
                    if offset <= total_bytes && drop_hdr.f_wide != 0 {
                        let byte_slice = std::slice::from_raw_parts(
                            ptr.cast::<u8>().add(offset),
                            total_bytes - offset,
                        );
                        let u16_buf: Vec<u16> = byte_slice
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|&pair| u16::from_ne_bytes(pair))
                            .collect();
                        result = Some(decode_cf_hdrop_utf16(&u16_buf));
                    }
                    let _ = (self.global_unlock)(handle);
                }
            }
            let _ = (self.close_clipboard)();
            result.unwrap_or_else(|| self.cached_files.clone())
        }
    }

    fn write_files(&mut self, paths: &[String]) -> bool {
        let wide = encode_cf_hdrop_utf16(paths);
        let hdr_size = size_of::<DropFiles>();
        let total_bytes = hdr_size + wide.len() * size_of::<u16>();
        unsafe {
            if (self.open_clipboard)(ptr::null_mut()) == 0 {
                return false;
            }
            let _ = (self.empty_clipboard)();
            let hmem = (self.global_alloc)(GMEM_MOVEABLE, total_bytes);
            let mut ok = false;
            if !hmem.is_null() {
                let dst = (self.global_lock)(hmem).cast::<u8>();
                if !dst.is_null() {
                    let hdr = DropFiles {
                        p_files: u32::try_from(hdr_size).unwrap_or(20),
                        pt_x: 0,
                        pt_y: 0,
                        f_nc: 0,
                        f_wide: 1,
                    };
                    ptr::write_unaligned(dst.cast::<DropFiles>(), hdr);
                    ptr::copy_nonoverlapping(
                        wide.as_ptr().cast::<u8>(),
                        dst.add(hdr_size),
                        wide.len() * size_of::<u16>(),
                    );
                    let _ = (self.global_unlock)(hmem);
                    ok = !(self.set_clipboard_data)(CF_HDROP, hmem).is_null();
                }
            }
            let _ = (self.close_clipboard)();
            if ok {
                self.cached_files = paths.to_vec();
            }
            ok
        }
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
            backend: OsClipboardBackend::WindowsWin32Clipboard,
            item_count,
        }
    }
}
