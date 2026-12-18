#![cfg_attr(target_os = "windows", allow(unsafe_code))]

#[cfg(target_os = "windows")]
use super::windows_winui::WinUiControlBinding;
#[cfg(target_os = "windows")]
use crate::engine::{EventMask, coalesce_frame_events};
use crate::engine::{EventPayload, NativeEvent, NodeId};
#[cfg(target_os = "windows")]
use std::collections::HashMap;
#[cfg(target_os = "windows")]
use std::sync::{Mutex, OnceLock};
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HMODULE, HWND, LPARAM, LRESULT, WPARAM,
};
#[cfg(target_os = "windows")]
use windows::Win32::Graphics::Dwm::{
    DWMWA_SYSTEMBACKDROP_TYPE as DWM_ATTR_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE as DWM_ATTR_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE as DWM_ATTR_WINDOW_CORNER_PREFERENCE, DWMWINDOWATTRIBUTE,
    DwmSetWindowAttribute,
};
#[cfg(target_os = "windows")]
const DWM_ATTR_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(19);
#[cfg(target_os = "windows")]
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(target_os = "windows")]
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BS_AUTOCHECKBOX, CB_GETCURSEL, CBS_DROPDOWNLIST, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, GetWindowTextLengthW, GetWindowTextW,
    IsWindow, MSG, MoveWindow, PM_REMOVE, PeekMessageW, RegisterClassExW, SHOW_WINDOW_CMD,
    SIZE_MAXIMIZED, SendMessageW, SetWindowTextW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_KEYDOWN, WM_KEYUP,
    WM_KILLFOCUS, WM_MOUSEWHEEL, WM_SETFOCUS, WM_SIZE, WNDCLASSEXW, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_POPUPWINDOW, WS_VISIBLE,
};
#[cfg(target_os = "windows")]
use windows::core::PCWSTR;

const BN_CLICKED: u16 = 0;
const EN_CHANGE: u16 = 0x0300;
const CBN_SELCHANGE: u16 = 1;

/// Translates a Win32 `WM_COMMAND` notification into a typed engine `NativeEvent`.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn translate_win32_control_command(
    node: NodeId,
    win32_class: &str,
    xaml_class: &str,
    notify_code: u16,
    text_value: &str,
    is_checked: bool,
    selected_index: i32,
) -> Option<NativeEvent> {
    match (win32_class, notify_code) {
        ("BUTTON", BN_CLICKED) => {
            if matches!(
                xaml_class,
                "Microsoft.UI.Xaml.Controls.CheckBox" | "Microsoft.UI.Xaml.Controls.ToggleSwitch"
            ) {
                Some(NativeEvent {
                    node,
                    event_name: String::from("toggled"),
                    payload: EventPayload::Bool(is_checked),
                })
            } else {
                Some(NativeEvent {
                    node,
                    event_name: String::from("clicked"),
                    payload: EventPayload::None,
                })
            }
        }
        ("EDIT", EN_CHANGE) => Some(NativeEvent {
            node,
            event_name: String::from("input"),
            payload: EventPayload::Text(text_value.to_string()),
        }),
        ("COMBOBOX", CBN_SELCHANGE) => Some(NativeEvent {
            node,
            event_name: String::from("changed"),
            payload: EventPayload::Int(i64::from(selected_index)),
        }),
        _ => None,
    }
}

/// Opaque Win32 `HWND` integer handle isolated behind the FFI boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Win32Handle(pub(super) usize);

#[must_use]
pub fn is_headless_env() -> bool {
    std::env::var("NG_DESKTOP_HEADLESS").is_ok_and(|raw| {
        matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        )
    })
}

#[must_use]
pub fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[must_use]
pub fn decode_win32_size(lparam: isize) -> (i32, i32) {
    let bits = usize::from_ne_bytes(lparam.to_ne_bytes());
    let lo = u16::try_from(bits & 0xFFFF).unwrap_or(0);
    let hi = u16::try_from((bits >> 16) & 0xFFFF).unwrap_or(0);
    (
        i32::from(i16::from_ne_bytes(lo.to_ne_bytes())),
        i32::from(i16::from_ne_bytes(hi.to_ne_bytes())),
    )
}

#[must_use]
pub fn decode_win32_wheel_delta(wparam: usize) -> f64 {
    let hi = u16::try_from((wparam >> 16) & 0xFFFF).unwrap_or(0);
    let signed = i16::from_ne_bytes(hi.to_ne_bytes());
    f64::from(signed) / 120.0
}

#[must_use]
pub fn win32_show_cmd(visible: bool) -> i32 {
    if !visible {
        return 0; // SW_HIDE
    }
    let in_ci = std::env::var("CI").is_ok_and(|raw| {
        let trimmed = raw.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    });
    if in_ci { 4 } else { 5 } // SW_SHOWNOACTIVATE vs SW_SHOW
}

pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWCP_DEFAULT: i32 = 0;
pub const DWMWCP_DONOTROUND: i32 = 1;
pub const DWMWCP_ROUND: i32 = 2;
pub const DWMWCP_ROUNDSMALL: i32 = 3;

pub const DWMSBT_AUTO: i32 = 0;
pub const DWMSBT_NONE: i32 = 1;
pub const DWMSBT_MAINWINDOW: i32 = 2;
pub const DWMSBT_TRANSIENTWINDOW: i32 = 3;
pub const DWMSBT_TABBEDWINDOW: i32 = 4;

/// Resolves Windows 11 `DWMWA_WINDOW_CORNER_PREFERENCE` from inline CSS `border-radius`.
#[must_use]
pub fn resolve_dwm_corner_preference(style_css: &str) -> i32 {
    for decl in style_css.split(';') {
        let Some((key, val)) = decl.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("border-radius") {
            let trimmed = val.trim();
            let numeric = trimmed.strip_suffix("px").map_or(trimmed, str::trim);
            if let Ok(radius) = numeric.parse::<f64>()
                && radius.is_finite()
                && radius >= 0.0
            {
                if radius == 0.0 {
                    return DWMWCP_DONOTROUND;
                }
                if radius <= 5.0 {
                    return DWMWCP_ROUNDSMALL;
                }
                return DWMWCP_ROUND;
            }
        }
    }
    DWMWCP_DEFAULT
}

/// Resolves Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE` from a declarative backdrop name.
#[must_use]
pub fn resolve_dwm_backdrop_type(backdrop: &str) -> i32 {
    match backdrop.trim().to_ascii_lowercase().as_str() {
        "mica" | "mainwindow" => DWMSBT_MAINWINDOW,
        "acrylic" | "transient" => DWMSBT_TRANSIENTWINDOW,
        "tabbed" | "mica-alt" => DWMSBT_TABBEDWINDOW,
        "none" => DWMSBT_NONE,
        _ => DWMSBT_AUTO,
    }
}

#[cfg(target_os = "windows")]
const BST_CHECKED: isize = 1;
#[cfg(target_os = "windows")]
const NG_WIN32_CLASS_NAME: &str = "NgDesktopWindowClass";

#[cfg(target_os = "windows")]
#[derive(Debug, Clone)]
struct Win32WindowRecord {
    node: NodeId,
    win32_class: &'static str,
    xaml_class: &'static str,
    event_mask: EventMask,
    prevent_close: bool,
    suppress_change: bool,
}

#[cfg(target_os = "windows")]
static WIN32_CLASS_REGISTERED: OnceLock<bool> = OnceLock::new();
#[cfg(target_os = "windows")]
static WIN32_HWND_MAP: OnceLock<Mutex<HashMap<usize, Win32WindowRecord>>> = OnceLock::new();
#[cfg(target_os = "windows")]
static WIN32_EVENTS: OnceLock<Mutex<Vec<NativeEvent>>> = OnceLock::new();

#[cfg(target_os = "windows")]
fn hwnd_map() -> &'static Mutex<HashMap<usize, Win32WindowRecord>> {
    WIN32_HWND_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(target_os = "windows")]
fn event_queue() -> &'static Mutex<Vec<NativeEvent>> {
    WIN32_EVENTS.get_or_init(|| Mutex::new(Vec::new()))
}

#[cfg(target_os = "windows")]
fn push_win32_event(event: NativeEvent) {
    let mut guard = event_queue()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.push(event);
}

#[cfg(target_os = "windows")]
fn record_snapshot(hwnd_key: usize) -> Option<Win32WindowRecord> {
    let guard = hwnd_map()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.get(&hwnd_key).cloned()
}

#[cfg(target_os = "windows")]
fn handle_to_hwnd(handle: Win32Handle) -> HWND {
    HWND(handle.0 as *mut core::ffi::c_void)
}

#[cfg(target_os = "windows")]
fn read_hwnd_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let cap = usize::try_from(len).unwrap_or(0) + 1;
    let mut buf = vec![0u16; cap];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
    let used = usize::try_from(copied.max(0)).unwrap_or(0).min(buf.len());
    String::from_utf16_lossy(&buf[..used])
}

#[cfg(target_os = "windows")]
fn handle_wm_command(wparam: WPARAM, lparam: LPARAM) {
    let child_key = usize::from_ne_bytes(lparam.0.to_ne_bytes());
    let Some(child) = record_snapshot(child_key) else {
        return;
    };
    if child.suppress_change {
        return;
    }
    let notify = u16::try_from((wparam.0 >> 16) & 0xFFFF).unwrap_or(0);
    let child_hwnd = handle_to_hwnd(Win32Handle(child_key));
    let text_value = if child.win32_class == "EDIT" && notify == EN_CHANGE {
        read_hwnd_text(child_hwnd)
    } else {
        String::new()
    };
    let is_checked = if child.win32_class == "BUTTON" && notify == BN_CLICKED {
        unsafe { SendMessageW(child_hwnd, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))) }.0
            == BST_CHECKED
    } else {
        false
    };
    let selected_index = if child.win32_class == "COMBOBOX" && notify == CBN_SELCHANGE {
        i32::try_from(
            unsafe { SendMessageW(child_hwnd, CB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))) }.0,
        )
        .unwrap_or(-1)
    } else {
        -1
    };

    if let Some(ev) = translate_win32_control_command(
        child.node,
        child.win32_class,
        child.xaml_class,
        notify,
        &text_value,
        is_checked,
        selected_index,
    ) {
        push_win32_event(ev);
    }
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn ng_win32_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let key = hwnd.0 as usize;
    if msg == WM_DESTROY {
        hwnd_map()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&key);
        return LRESULT(0);
    }

    if msg == WM_COMMAND {
        handle_wm_command(wparam, lparam);
    } else if let Some(rec) = record_snapshot(key) {
        match msg {
            WM_CLOSE => {
                if rec.prevent_close || rec.event_mask.contains(EventMask::CLOSE_REQUEST) {
                    push_win32_event(NativeEvent {
                        node: rec.node,
                        event_name: String::from("close-request"),
                        payload: EventPayload::Text(format!(
                            r#"{{"preventable":{}}}"#,
                            rec.prevent_close
                        )),
                    });
                }
                if rec.prevent_close {
                    return LRESULT(0);
                }
            }
            WM_SIZE if rec.event_mask.contains(EventMask::WINDOW_STATE) => {
                let (w, h) = decode_win32_size(lparam.0);
                let maximized = wparam.0 == SIZE_MAXIMIZED as usize;
                push_win32_event(NativeEvent {
                    node: rec.node,
                    event_name: String::from("resize"),
                    payload: EventPayload::Text(format!(
                        r#"{{"width":{w},"height":{h},"maximized":{maximized}}}"#
                    )),
                });
            }
            WM_SETFOCUS | WM_KILLFOCUS if rec.event_mask.contains(EventMask::FOCUS) => {
                let active = msg == WM_SETFOCUS;
                push_win32_event(NativeEvent {
                    node: rec.node,
                    event_name: String::from(if active { "focus" } else { "blur" }),
                    payload: EventPayload::Bool(active),
                });
            }
            WM_MOUSEWHEEL if rec.event_mask.contains(EventMask::WHEEL) => {
                let delta = decode_win32_wheel_delta(wparam.0);
                push_win32_event(NativeEvent {
                    node: rec.node,
                    event_name: String::from("wheel"),
                    payload: EventPayload::Text(format!(r#"{{"deltaX":0,"deltaY":{delta}}}"#)),
                });
            }
            WM_CONTEXTMENU if rec.event_mask.contains(EventMask::CONTEXT_MENU) => {
                let (x, y) = decode_win32_size(lparam.0);
                push_win32_event(NativeEvent {
                    node: rec.node,
                    event_name: String::from("contextmenu"),
                    payload: EventPayload::Text(format!(r#"{{"x":{x},"y":{y},"button":3}}"#)),
                });
            }
            WM_KEYDOWN | WM_KEYUP if rec.event_mask.contains(EventMask::KEYBOARD) => {
                let name = if msg == WM_KEYDOWN {
                    "keydown"
                } else {
                    "keyup"
                };
                push_win32_event(NativeEvent {
                    node: rec.node,
                    event_name: String::from(name),
                    payload: EventPayload::Text(format!(r#"{{"keyval":{}}}"#, wparam.0)),
                });
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Official `windows` crate Win32 driver for live Windows windows and controls.
#[cfg(target_os = "windows")]
pub(super) struct Win32Sys {
    h_instance: HMODULE,
}

#[cfg(target_os = "windows")]
impl Win32Sys {
    pub(super) fn try_load() -> Option<Self> {
        let h_instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?;
        if !Self::ensure_class_and_probe(h_instance) {
            return None;
        }
        Some(Self { h_instance })
    }

    fn ensure_class_and_probe(h_instance: HMODULE) -> bool {
        let class_ok = *WIN32_CLASS_REGISTERED.get_or_init(|| {
            let class_w = to_wide_null(NG_WIN32_CLASS_NAME);
            let wc = WNDCLASSEXW {
                cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(80),
                lpfnWndProc: Some(ng_win32_wndproc),
                hInstance: h_instance.into(),
                lpszClassName: PCWSTR::from_raw(class_w.as_ptr()),
                ..Default::default()
            };
            let atom = unsafe { RegisterClassExW(&raw const wc) };
            if atom == 0 {
                let err = unsafe { GetLastError() };
                if err != ERROR_CLASS_ALREADY_EXISTS {
                    eprintln!(
                        "[Win32Sys] RegisterClassExW failed (error={err:?}); using headless mode"
                    );
                    return false;
                }
            }
            true
        });
        if !class_ok {
            return false;
        }

        // Probe whether this Windows session allows real HWND creation (Session 0 CI runners may deny GUI).
        let class_w = to_wide_null(NG_WIN32_CLASS_NAME);
        let title_w = to_wide_null("NgDesktop Probe");
        let Ok(probe_hwnd) = (unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR::from_raw(class_w.as_ptr()),
                PCWSTR::from_raw(title_w.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                64,
                64,
                None,
                None,
                Some(h_instance.into()),
                None,
            )
        }) else {
            let err = unsafe { GetLastError() };
            eprintln!(
                "[Win32Sys] CreateWindowExW probe failed (error={err:?}); falling back to headless mode"
            );
            return false;
        };
        let _ = unsafe { DestroyWindow(probe_hwnd) };
        true
    }

    pub(super) fn create_toplevel(
        &self,
        node: NodeId,
        title: &str,
        is_dialog: bool,
        mask: EventMask,
        prevent_close: bool,
    ) -> Option<Win32Handle> {
        let class_w = to_wide_null(NG_WIN32_CLASS_NAME);
        let title_w = to_wide_null(title);
        let (style, width, height) = if is_dialog {
            (WS_POPUPWINDOW | WS_CAPTION | WS_CLIPCHILDREN, 460, 280)
        } else {
            (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 1020, 720)
        };
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR::from_raw(class_w.as_ptr()),
                PCWSTR::from_raw(title_w.as_ptr()),
                style,
                40,
                40,
                width,
                height,
                None,
                None,
                Some(self.h_instance.into()),
                None,
            )
        }
        .ok()?;
        let handle = Win32Handle(hwnd.0 as usize);
        hwnd_map()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                handle.0,
                Win32WindowRecord {
                    node,
                    win32_class: if is_dialog { "Dialog" } else { "Window" },
                    xaml_class: if is_dialog {
                        "Microsoft.UI.Xaml.Controls.ContentDialog"
                    } else {
                        "Microsoft.UI.Xaml.Window"
                    },
                    event_mask: mask,
                    prevent_close,
                    suppress_change: false,
                },
            );
        if crate::platforms::GpuRendererPreference::from_env().prefers_hardware_acceleration() {
            self.apply_dwm_theme(handle, false);
        }
        Some(handle)
    }

    #[allow(clippy::unused_self)]
    pub(super) fn apply_dwm_theme(&self, handle: Win32Handle, dark: bool) {
        let dark_val = i32::from(dark);
        let hwnd = handle_to_hwnd(handle);
        let dword_size = u32::try_from(size_of::<i32>()).unwrap_or(4);
        unsafe {
            let hr = DwmSetWindowAttribute(
                hwnd,
                DWM_ATTR_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark_val).cast(),
                dword_size,
            );
            if hr.is_err() {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWM_ATTR_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1,
                    (&raw const dark_val).cast(),
                    dword_size,
                );
            }
            if crate::platforms::GpuRendererPreference::from_env().prefers_hardware_acceleration() {
                let backdrop = DWMSBT_MAINWINDOW;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWM_ATTR_SYSTEMBACKDROP_TYPE,
                    (&raw const backdrop).cast(),
                    dword_size,
                );
            }
        }
    }

    pub(super) fn create_child_control(
        &self,
        parent: Win32Handle,
        node: NodeId,
        binding: &WinUiControlBinding,
        text: &str,
    ) -> Option<Win32Handle> {
        let is_container = matches!(
            binding.xaml_class,
            "Microsoft.UI.Xaml.Controls.StackPanel"
                | "Microsoft.UI.Xaml.Controls.Grid"
                | "Microsoft.UI.Xaml.Controls.ScrollViewer"
                | "Microsoft.UI.Xaml.Controls.SplitView"
                | "Microsoft.UI.Xaml.Controls.NavigationView"
                | "Microsoft.UI.Xaml.Controls.Expander"
                | "Microsoft.UI.Xaml.Controls.ItemsRepeater"
                | "Microsoft.UI.Xaml.Controls.ListView"
                | "Microsoft.UI.Xaml.Controls.TitleBar"
        );
        let native_class = match binding.win32_class {
            _ if is_container => NG_WIN32_CLASS_NAME,
            "BUTTON" | "EDIT" | "COMBOBOX" | "STATIC" => binding.win32_class,
            _ => NG_WIN32_CLASS_NAME,
        };
        let mut style = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN;
        if binding.xaml_class == "Microsoft.UI.Xaml.Controls.CheckBox"
            || binding.xaml_class == "Microsoft.UI.Xaml.Controls.ToggleSwitch"
        {
            style |= WINDOW_STYLE(u32::try_from(BS_AUTOCHECKBOX).unwrap_or(0x3));
        } else if native_class == "EDIT" {
            style |= WINDOW_STYLE(u32::try_from(ES_AUTOHSCROLL).unwrap_or(0x80));
        } else if native_class == "COMBOBOX" {
            style |= WINDOW_STYLE(u32::try_from(CBS_DROPDOWNLIST).unwrap_or(0x3));
        }

        let class_w = to_wide_null(native_class);
        let text_w = to_wide_null(text);
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR::from_raw(class_w.as_ptr()),
                PCWSTR::from_raw(text_w.as_ptr()),
                style,
                12,
                12,
                280,
                32,
                Some(handle_to_hwnd(parent)),
                None,
                Some(self.h_instance.into()),
                None,
            )
        }
        .ok()?;
        let handle = Win32Handle(hwnd.0 as usize);
        hwnd_map()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                handle.0,
                Win32WindowRecord {
                    node,
                    win32_class: binding.win32_class,
                    xaml_class: binding.xaml_class,
                    event_mask: binding.event_mask,
                    prevent_close: false,
                    suppress_change: false,
                },
            );
        Some(handle)
    }

    #[allow(clippy::unused_self)]
    pub(super) fn set_text(&self, handle: Win32Handle, text: &str) {
        {
            let mut guard = hwnd_map()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(rec) = guard.get_mut(&handle.0) {
                rec.suppress_change = true;
            }
        }
        let text_w = to_wide_null(text);
        let _ =
            unsafe { SetWindowTextW(handle_to_hwnd(handle), PCWSTR::from_raw(text_w.as_ptr())) };
        let mut guard = hwnd_map()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(rec) = guard.get_mut(&handle.0) {
            rec.suppress_change = false;
        }
    }

    #[allow(clippy::unused_self)]
    pub(super) fn set_visible(&self, handle: Win32Handle, visible: bool) {
        let _ = unsafe {
            ShowWindow(
                handle_to_hwnd(handle),
                SHOW_WINDOW_CMD(win32_show_cmd(visible)),
            )
        };
    }

    #[allow(clippy::unused_self)]
    pub(super) fn set_enabled(&self, handle: Win32Handle, enabled: bool) {
        let _ = unsafe { EnableWindow(handle_to_hwnd(handle), enabled) };
    }

    #[allow(clippy::unused_self)]
    pub(super) fn set_bounds(&self, handle: Win32Handle, x: i32, y: i32, w: i32, h: i32) {
        let _ = unsafe { MoveWindow(handle_to_hwnd(handle), x, y, w.max(40), h.max(24), true) };
    }

    pub(super) fn set_event_mask(handle: Win32Handle, mask: EventMask) {
        let mut guard = hwnd_map()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(rec) = guard.get_mut(&handle.0) {
            rec.event_mask = rec.event_mask.union(mask);
        }
    }

    pub(super) fn set_prevent_close(handle: Win32Handle, prevent: bool) {
        let mut guard = hwnd_map()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(rec) = guard.get_mut(&handle.0) {
            rec.prevent_close = prevent;
            if prevent {
                rec.event_mask = rec.event_mask.union(EventMask::CLOSE_REQUEST);
            }
        }
    }

    #[allow(clippy::unused_self)]
    pub(super) fn is_window_alive(&self, handle: Win32Handle) -> bool {
        unsafe { IsWindow(Some(handle_to_hwnd(handle))) }.as_bool()
    }

    pub(super) fn destroy_window(&self, handle: Win32Handle) {
        {
            let mut guard = hwnd_map()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.remove(&handle.0);
        }
        let _ = unsafe { DestroyWindow(handle_to_hwnd(handle)) };
        let mut guard = hwnd_map()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|&hwnd_key, _| self.is_window_alive(Win32Handle(hwnd_key)));
    }

    #[allow(clippy::unused_self)]
    pub(super) fn pump_messages(&self) -> Vec<NativeEvent> {
        let mut msg = MSG::default();
        for _ in 0..256 {
            let has_msg = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool();
            if !has_msg {
                break;
            }
            let _ = unsafe { TranslateMessage(&raw const msg) };
            let _ = unsafe { DispatchMessageW(&raw const msg) };
        }
        let mut guard = event_queue()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        coalesce_frame_events(std::mem::take(&mut *guard))
    }

    #[allow(clippy::unused_self)]
    pub(super) fn apply_dwm_composition_attrs(
        &self,
        handle: Win32Handle,
        corner_pref: Option<i32>,
        backdrop: Option<i32>,
    ) {
        if !crate::platforms::GpuRendererPreference::from_env().prefers_hardware_acceleration() {
            return;
        }
        let hwnd = handle_to_hwnd(handle);
        let dword_size = u32::try_from(size_of::<i32>()).unwrap_or(4);
        if let Some(corner) = corner_pref {
            let val: i32 = corner;
            let _ = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWM_ATTR_WINDOW_CORNER_PREFERENCE,
                    (&raw const val).cast(),
                    dword_size,
                )
            };
        }
        if let Some(backdrop_val) = backdrop {
            let val: i32 = backdrop_val;
            let _ = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWM_ATTR_SYSTEMBACKDROP_TYPE,
                    (&raw const val).cast(),
                    dword_size,
                )
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_wide_strings_and_decodes_win32_lparam_and_wheel() {
        let wide = to_wide_null("NgNative");
        assert_eq!(wide.last(), Some(&0));
        assert_eq!(wide.len(), 9);

        let packed_size = isize::try_from((0x02D0_usize << 16) | 0x0500_usize).unwrap();
        assert_eq!(decode_win32_size(packed_size), (1280, 720));

        let wheel_up = usize::from(120_u16) << 16;
        assert!((decode_win32_wheel_delta(wheel_up) - 1.0).abs() < f64::EPSILON);

        let wheel_down = usize::from(u16::from_ne_bytes((-240_i16).to_ne_bytes())) << 16;
        assert!((decode_win32_wheel_delta(wheel_down) + 2.0).abs() < f64::EPSILON);

        assert_eq!(win32_show_cmd(false), 0);
        assert!(matches!(win32_show_cmd(true), 4 | 5));
    }

    #[test]
    fn resolves_dwm_corner_preference_and_backdrop_types() {
        assert_eq!(
            resolve_dwm_corner_preference("border-radius: 0px"),
            DWMWCP_DONOTROUND
        );
        assert_eq!(
            resolve_dwm_corner_preference("border-radius: 4px"),
            DWMWCP_ROUNDSMALL
        );
        assert_eq!(
            resolve_dwm_corner_preference("border-radius: 12px"),
            DWMWCP_ROUND
        );
        assert_eq!(resolve_dwm_corner_preference("color: red"), DWMWCP_DEFAULT);

        assert_eq!(resolve_dwm_backdrop_type("mica"), DWMSBT_MAINWINDOW);
        assert_eq!(resolve_dwm_backdrop_type("acrylic"), DWMSBT_TRANSIENTWINDOW);
        assert_eq!(resolve_dwm_backdrop_type("mica-alt"), DWMSBT_TABBEDWINDOW);
        assert_eq!(resolve_dwm_backdrop_type("none"), DWMSBT_NONE);
        assert_eq!(resolve_dwm_backdrop_type("auto"), DWMSBT_AUTO);
    }
}
