#![allow(unsafe_code)]

use crate::desktop::DesktopTheme;
use crate::ffi_dl::DynLib;
use std::env;

/// Cross-platform OS desktop portal & native service driver identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsDesktopPortalBackend {
    /// Linux Freedesktop Portal / `GLib` / `GTK4` (`libgio-2.0.so.0` / `libgtk-4.so.1`).
    LinuxFreedesktopGtk,
    /// macOS Cocoa Portal (`AppKit` `NSPasteboard`, `NSAlert`, `NSOpenPanel`).
    MacOsCocoaPortal,
    /// Windows Win32 Portal (`user32.dll` clipboard/dialogs, `comdlg32.dll`, `advapi32.dll`).
    WindowsWin32Portal,
}

impl OsDesktopPortalBackend {
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::WindowsWin32Portal
        } else if cfg!(target_os = "macos") {
            Self::MacOsCocoaPortal
        } else {
            Self::LinuxFreedesktopGtk
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxFreedesktopGtk => "linux-freedesktop-gtk4",
            Self::MacOsCocoaPortal => "macos-cocoa-portal",
            Self::WindowsWin32Portal => "windows-win32-portal",
        }
    }
}

/// Probes dynamically loaded OS desktop portal frameworks without hard-linking them.
#[must_use]
pub fn probe_os_portal_driver() -> bool {
    #[cfg(target_os = "linux")]
    unsafe {
        DynLib::open(c"libgio-2.0.so.0").is_some() || DynLib::open(c"libgtk-4.so.1").is_some()
    }
    #[cfg(target_os = "macos")]
    unsafe {
        DynLib::open(c"/System/Library/Frameworks/AppKit.framework/AppKit").is_some()
    }
    #[cfg(target_os = "windows")]
    unsafe {
        type OpenClipboardFn = unsafe extern "system" fn(*mut std::ffi::c_void) -> i32;
        type GetOpenFileNameWFn = unsafe extern "system" fn(*mut std::ffi::c_void) -> i32;
        let user32_ok = DynLib::open(c"user32.dll")
            .and_then(|d| d.sym::<OpenClipboardFn>(c"OpenClipboard"))
            .is_some();
        let comdlg_ok = DynLib::open(c"comdlg32.dll")
            .and_then(|d| d.sym::<GetOpenFileNameWFn>(c"GetOpenFileNameW"))
            .is_some();
        user32_ok && comdlg_ok
    }
}

#[cfg(target_os = "windows")]
fn probe_windows_apps_use_light_theme() -> Option<DesktopTheme> {
    use std::ffi::c_void;

    type RegGetValueWFn = unsafe extern "system" fn(
        *mut c_void,
        *const u16,
        *const u16,
        u32,
        *mut u32,
        *mut c_void,
        *mut u32,
    ) -> i32;

    // Sign-extended 32-bit LONG handle per Windows SDK winreg.h: ((HKEY)(ULONG_PTR)((LONG)0x80000001)).
    const HKEY_CURRENT_USER: isize = -0x7fff_ffff;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    fn encode_wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let advapi = DynLib::open(c"advapi32.dll")?;
        let reg_get_value: RegGetValueWFn = advapi.sym(c"RegGetValueW")?;
        let subkey = encode_wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let value_name = encode_wide("AppsUseLightTheme");
        let mut data: u32 = 0;
        let mut size: u32 = u32::try_from(size_of::<u32>()).ok()?;
        let status = reg_get_value(
            HKEY_CURRENT_USER as *mut c_void,
            subkey.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut data).cast::<c_void>(),
            &raw mut size,
        );
        if status == 0 {
            Some(if data != 0 {
                DesktopTheme::Light
            } else {
                DesktopTheme::Dark
            })
        } else {
            None
        }
    }
}

/// Detects the active desktop color scheme across Linux (`GTK_THEME`), Windows Registry
/// (`AppsUseLightTheme`), and macOS (`APPLE_INTERFACE_STYLE`), honoring `NG_DESKTOP_THEME`.
#[must_use]
pub fn detect_os_theme() -> DesktopTheme {
    if let Ok(val) = env::var("NG_DESKTOP_THEME")
        && !val.trim().is_empty()
    {
        return if val.to_ascii_lowercase().contains("light") {
            DesktopTheme::Light
        } else {
            DesktopTheme::Dark
        };
    }

    #[cfg(target_os = "windows")]
    if let Some(theme) = probe_windows_apps_use_light_theme() {
        return theme;
    }

    #[cfg(target_os = "macos")]
    if let Ok(style) = env::var("APPLE_INTERFACE_STYLE") {
        return if style.to_ascii_lowercase().contains("light") {
            DesktopTheme::Light
        } else {
            DesktopTheme::Dark
        };
    }

    env::var("GTK_THEME").map_or(DesktopTheme::Dark, |val| {
        if val.to_ascii_lowercase().contains("light") {
            DesktopTheme::Light
        } else {
            DesktopTheme::Dark
        }
    })
}

/// Probes the live desktop color scheme (including `AdwStyleManager:dark` on Linux).
#[must_use]
pub fn detect_live_os_theme() -> DesktopTheme {
    if let Ok(val) = env::var("NG_DESKTOP_THEME")
        && !val.trim().is_empty()
    {
        return detect_os_theme();
    }

    #[cfg(target_os = "linux")]
    if (env::var_os("WAYLAND_DISPLAY").is_some() || env::var_os("DISPLAY").is_some())
        && let Some(theme) = probe_linux_adwaita_dark()
    {
        return theme;
    }

    detect_os_theme()
}

#[cfg(target_os = "linux")]
fn probe_linux_adwaita_dark() -> Option<DesktopTheme> {
    use std::ffi::{c_int, c_void};

    type GtkIsInitializedFn = unsafe extern "C" fn() -> c_int;
    type AdwDefaultFn = unsafe extern "C" fn() -> *mut c_void;
    type AdwGetDarkFn = unsafe extern "C" fn(*mut c_void) -> c_int;

    unsafe {
        let gtk = DynLib::open(c"libgtk-4.so.1")?;
        let gtk_is_init: GtkIsInitializedFn = gtk.sym(c"gtk_is_initialized")?;
        if gtk_is_init() == 0 {
            return None;
        }
        let adw = DynLib::open(c"libadwaita-1.so.0")?;
        let get_default: AdwDefaultFn = adw.sym(c"adw_style_manager_get_default")?;
        let get_dark: AdwGetDarkFn = adw.sym(c"adw_style_manager_get_dark")?;
        let mgr = get_default();
        if mgr.is_null() {
            return None;
        }
        Some(if get_dark(mgr) != 0 {
            DesktopTheme::Dark
        } else {
            DesktopTheme::Light
        })
    }
}

/// Reads UTF-8 text from the active OS clipboard when a display session is available.
#[must_use]
pub fn read_os_clipboard() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let has_wayland = env::var_os("WAYLAND_DISPLAY").is_some();
        let has_x11 = env::var_os("DISPLAY").is_some();
        if !has_wayland && !has_x11 {
            return None;
        }
        let candidates: &[(&str, &[&str])] = if has_wayland {
            &[
                ("wl-paste", &["--no-newline"]),
                ("xclip", &["-selection", "clipboard", "-o"]),
                ("xsel", &["--clipboard", "--output"]),
            ]
        } else {
            &[
                ("xclip", &["-selection", "clipboard", "-o"]),
                ("xsel", &["--clipboard", "--output"]),
            ]
        };
        for (bin, args) in candidates {
            if let Ok(output) = std::process::Command::new(bin).args(*args).output()
                && output.status.success()
                && let Ok(text) = String::from_utf8(output.stdout)
            {
                return Some(text);
            }
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("pbpaste")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .and_then(|out| String::from_utf8(out.stdout).ok())
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

/// Writes UTF-8 text to the active OS clipboard when a display session is available.
#[must_use]
pub fn write_os_clipboard(text: &str) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let pipe_to = |bin: &str, args: &[&str]| -> bool {
        let Ok(mut child) = Command::new(bin)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        child.wait().is_ok_and(|status| status.success())
    };

    #[cfg(target_os = "linux")]
    {
        let has_wayland = env::var_os("WAYLAND_DISPLAY").is_some();
        let has_x11 = env::var_os("DISPLAY").is_some();
        if !has_wayland && !has_x11 {
            return false;
        }
        let candidates: &[(&str, &[&str])] = if has_wayland {
            &[
                ("wl-copy", &[]),
                ("xclip", &["-selection", "clipboard"]),
                ("xsel", &["--clipboard", "--input"]),
            ]
        } else {
            &[
                ("xclip", &["-selection", "clipboard"]),
                ("xsel", &["--clipboard", "--input"]),
            ]
        };
        candidates.iter().any(|(bin, args)| pipe_to(bin, args))
    }

    #[cfg(target_os = "macos")]
    {
        pipe_to("pbcopy", &[])
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (pipe_to, text);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_current_os_portal_backend_and_theme() {
        let current = OsDesktopPortalBackend::current();
        assert_ne!(current.as_str(), "");
        let _theme = detect_os_theme();
        if cfg!(target_os = "linux") || cfg!(target_os = "macos") || cfg!(target_os = "windows") {
            assert!(probe_os_portal_driver());
        }
    }
}
