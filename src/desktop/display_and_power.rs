#![allow(unsafe_code)]

use super::WindowGeometry;
use super::http_codec::escape_json;
#[cfg(all(not(test), any(target_os = "linux", target_os = "windows")))]
use crate::ffi_dl::DynLib;
use std::collections::HashMap;
#[cfg(all(
    not(test),
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
use std::env;
#[cfg(all(not(test), target_os = "linux"))]
use std::ffi::{CStr, c_char};
#[cfg(all(not(test), any(target_os = "linux", target_os = "windows")))]
use std::ffi::{c_int, c_void};
use std::fmt::Write as _;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::process::Child;
#[cfg(all(not(test), any(target_os = "linux", target_os = "macos")))]
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

/// Physical display geometry, work area, and scale factor reported by the OS.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: u32,
    pub work_height: u32,
    pub scale_factor: f64,
    pub primary: bool,
}

impl MonitorInfo {
    #[must_use]
    pub fn default_primary() -> Self {
        Self {
            id: String::from("primary"),
            name: String::from("Primary Display"),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            work_x: 0,
            work_y: 0,
            work_width: 1920,
            work_height: 1080,
            scale_factor: 1.0,
            primary: true,
        }
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            r#"{{"id":"{}","name":"{}","x":{},"y":{},"width":{},"height":{},"workX":{},"workY":{},"workWidth":{},"workHeight":{},"scaleFactor":{},"primary":{}}}"#,
            escape_json(&self.id),
            escape_json(&self.name),
            self.x,
            self.y,
            self.width,
            self.height,
            self.work_x,
            self.work_y,
            self.work_width,
            self.work_height,
            self.scale_factor,
            self.primary,
        )
    }
}

/// Encodes a slice of [`MonitorInfo`] structs as a JSON array.
#[must_use]
pub fn encode_monitors_json(monitors: &[MonitorInfo]) -> String {
    let mut out = String::from("[");
    for (idx, mon) in monitors.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", mon.to_json());
    }
    out.push(']');
    out
}

#[cfg(all(not(test), target_os = "linux"))]
fn probe_linux_monitors() -> Vec<MonitorInfo> {
    #[repr(C)]
    #[derive(Default)]
    struct GdkRectangle {
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
    }

    type DisplayDefaultFn = unsafe extern "C" fn() -> *mut c_void;
    type DisplayMonitorsFn = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
    type ListNItemsFn = unsafe extern "C" fn(*mut c_void) -> u32;
    type ListGetItemFn = unsafe extern "C" fn(*mut c_void, u32) -> *mut c_void;
    type MonitorGeomFn = unsafe extern "C" fn(*mut c_void, *mut GdkRectangle);
    type MonitorScaleFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type MonitorConnectorFn = unsafe extern "C" fn(*mut c_void) -> *const c_char;
    type ObjectUnrefFn = unsafe extern "C" fn(*mut c_void);

    if env::var_os("WAYLAND_DISPLAY").is_none() && env::var_os("DISPLAY").is_none() {
        return Vec::new();
    }
    unsafe {
        let Some(gtk) = DynLib::open(c"libgtk-4.so.1") else {
            return Vec::new();
        };
        let Some(gio) = DynLib::open(c"libgio-2.0.so.0") else {
            return Vec::new();
        };
        let (
            Some(get_default),
            Some(get_monitors),
            Some(n_items),
            Some(get_item),
            Some(get_geom),
            Some(get_scale),
            Some(get_conn),
            Some(unref),
        ) = (
            gtk.sym::<DisplayDefaultFn>(c"gdk_display_get_default"),
            gtk.sym::<DisplayMonitorsFn>(c"gdk_display_get_monitors"),
            gio.sym::<ListNItemsFn>(c"g_list_model_get_n_items"),
            gio.sym::<ListGetItemFn>(c"g_list_model_get_item"),
            gtk.sym::<MonitorGeomFn>(c"gdk_monitor_get_geometry"),
            gtk.sym::<MonitorScaleFn>(c"gdk_monitor_get_scale_factor"),
            gtk.sym::<MonitorConnectorFn>(c"gdk_monitor_get_connector"),
            gio.sym::<ObjectUnrefFn>(c"g_object_unref"),
        )
        else {
            return Vec::new();
        };

        let display = get_default();
        if display.is_null() {
            return Vec::new();
        }
        let list = get_monitors(display);
        if list.is_null() {
            return Vec::new();
        }
        let count = n_items(list);
        let mut out = Vec::with_capacity(count as usize);
        for idx in 0..count {
            let mon = get_item(list, idx);
            if mon.is_null() {
                continue;
            }
            let mut rect = GdkRectangle::default();
            get_geom(mon, &raw mut rect);
            let scale = f64::from(get_scale(mon).max(1));
            let conn_ptr = get_conn(mon);
            let name = if conn_ptr.is_null() {
                format!("Monitor {}", idx + 1)
            } else {
                CStr::from_ptr(conn_ptr).to_string_lossy().into_owned()
            };
            unref(mon);
            let w = u32::try_from(rect.width.max(320)).unwrap_or(1920);
            let h = u32::try_from(rect.height.max(240)).unwrap_or(1080);
            out.push(MonitorInfo {
                id: format!("monitor-{idx}"),
                name,
                x: rect.x,
                y: rect.y,
                width: w,
                height: h,
                work_x: rect.x,
                work_y: rect.y,
                work_width: w,
                work_height: h,
                scale_factor: scale,
                primary: idx == 0,
            });
        }
        out
    }
}

#[cfg(all(not(test), target_os = "windows"))]
fn probe_windows_monitors() -> Vec<MonitorInfo> {
    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    type GetSystemMetricsFn = unsafe extern "C" fn(c_int) -> c_int;
    type SystemParametersInfoWFn = unsafe extern "C" fn(u32, u32, *mut c_void, u32) -> c_int;

    unsafe {
        let Some(user32) = DynLib::open(c"user32.dll") else {
            return Vec::new();
        };
        let (Some(get_metrics), Some(sys_params)) = (
            user32.sym::<GetSystemMetricsFn>(c"GetSystemMetrics"),
            user32.sym::<SystemParametersInfoWFn>(c"SystemParametersInfoW"),
        ) else {
            return Vec::new();
        };
        let sw = u32::try_from(get_metrics(0).max(320)).unwrap_or(1920);
        let sh = u32::try_from(get_metrics(1).max(240)).unwrap_or(1080);
        let mut rect = Rect::default();
        let ok = sys_params(0x0030, 0, (&raw mut rect).cast(), 0) != 0;
        let (wx, wy, ww, wh) = if ok && rect.right > rect.left && rect.bottom > rect.top {
            (
                rect.left,
                rect.top,
                u32::try_from(rect.right - rect.left).unwrap_or(sw),
                u32::try_from(rect.bottom - rect.top).unwrap_or(sh),
            )
        } else {
            (0, 0, sw, sh)
        };
        vec![MonitorInfo {
            id: String::from("monitor-0"),
            name: String::from("Primary Display"),
            x: 0,
            y: 0,
            width: sw,
            height: sh,
            work_x: wx,
            work_y: wy,
            work_width: ww,
            work_height: wh,
            scale_factor: 1.0,
            primary: true,
        }]
    }
}

/// Enumerates connected OS monitors (falling back to a synthetic primary display in headless/test mode).
#[must_use]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    #[cfg(all(not(test), target_os = "linux"))]
    {
        let found = probe_linux_monitors();
        if !found.is_empty() {
            return found;
        }
    }
    #[cfg(all(not(test), target_os = "windows"))]
    {
        let found = probe_windows_monitors();
        if !found.is_empty() {
            return found;
        }
    }
    vec![MonitorInfo::default_primary()]
}

fn rect_intersection_at_least(ax: i32, ay: i32, aw: i32, ah: i32, mon: &MonitorInfo) -> bool {
    let mw = i32::try_from(mon.work_width).unwrap_or(i32::MAX);
    let mh = i32::try_from(mon.work_height).unwrap_or(i32::MAX);
    let left = ax.max(mon.work_x);
    let top = ay.max(mon.work_y);
    let right = ax.saturating_add(aw).min(mon.work_x.saturating_add(mw));
    let bottom = ay.saturating_add(ah).min(mon.work_y.saturating_add(mh));
    right.saturating_sub(left) >= 64 && bottom.saturating_sub(top) >= 48
}

/// Clamps and recovers off-screen persisted window coordinates back onto an active monitor work area.
#[must_use]
pub fn clamp_window_geometry_to_monitors(
    geom: &WindowGeometry,
    monitors: &[MonitorInfo],
) -> WindowGeometry {
    let Some(primary) = monitors
        .iter()
        .find(|m| m.primary)
        .or_else(|| monitors.first())
    else {
        return geom.clone();
    };
    let width = geom.width.clamp(160, primary.work_width.max(160));
    let height = geom.height.clamp(120, primary.work_height.max(120));

    let (x, y) = match (geom.x, geom.y) {
        (Some(px), Some(py)) => {
            let iw = i32::try_from(width).unwrap_or(1020);
            let ih = i32::try_from(height).unwrap_or(720);
            let visible_on_any = monitors
                .iter()
                .any(|mon| rect_intersection_at_least(px, py, iw, ih, mon));
            if visible_on_any {
                (Some(px), Some(py))
            } else {
                let offset_x =
                    i32::try_from(primary.work_width.saturating_sub(width) / 2).unwrap_or(0);
                let offset_y =
                    i32::try_from(primary.work_height.saturating_sub(height) / 2).unwrap_or(0);
                (
                    Some(primary.work_x.saturating_add(offset_x)),
                    Some(primary.work_y.saturating_add(offset_y)),
                )
            }
        }
        other => other,
    };

    WindowGeometry {
        width,
        height,
        x,
        y,
        maximized: geom.maximized,
    }
}

/// Power wake-lock scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeLockKind {
    Display,
    System,
}

impl WakeLockKind {
    #[must_use]
    pub fn from_str_lossy(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("system") {
            Self::System
        } else {
            Self::Display
        }
    }
}

struct ActiveWakeLock {
    #[allow(dead_code)]
    kind: WakeLockKind,
    #[allow(dead_code)]
    reason: String,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    child: Option<Child>,
}

/// Manages OS idle/display wake locks with automatic cleanup on `release` or `Drop`.
pub struct WakeLockManager {
    next_id: AtomicU64,
    locks: HashMap<u64, ActiveWakeLock>,
}

impl Default for WakeLockManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WakeLockManager {
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            locks: HashMap::new(),
        }
    }

    /// Acquires a wake lock and returns its handle ID.
    pub fn acquire(&mut self, app_id: &str, kind: WakeLockKind, reason: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let clean_reason = if reason.trim().is_empty() {
            "Application activity"
        } else {
            reason.trim()
        };

        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let child = {
            #[cfg(not(test))]
            {
                if env::var_os("NG_DESKTOP_WAKELOCK_MEMORY").is_none() {
                    spawn_os_inhibitor(app_id, kind, clean_reason)
                } else {
                    None
                }
            }
            #[cfg(test)]
            {
                let _ = (app_id, kind);
                None
            }
        };

        #[cfg(target_os = "windows")]
        {
            let _ = app_id;
            #[cfg(not(test))]
            if env::var_os("NG_DESKTOP_WAKELOCK_MEMORY").is_none() {
                set_windows_execution_state(true, kind == WakeLockKind::Display);
            }
        }

        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let _ = app_id;

        self.locks.insert(
            id,
            ActiveWakeLock {
                kind,
                reason: clean_reason.to_string(),
                #[cfg(any(target_os = "linux", target_os = "macos"))]
                child,
            },
        );
        id
    }

    /// Releases a previously acquired wake lock.
    pub fn release(&mut self, id: u64) -> bool {
        let Some(mut lock) = self.locks.remove(&id) else {
            return false;
        };
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Some(mut child) = lock.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        #[cfg(target_os = "windows")]
        {
            let _ = &mut lock;
            #[cfg(not(test))]
            if self.locks.is_empty() && env::var_os("NG_DESKTOP_WAKELOCK_MEMORY").is_none() {
                set_windows_execution_state(false, false);
            }
        }
        true
    }

    #[must_use]
    pub fn active_count(&self) -> usize {
        self.locks.len()
    }
}

impl Drop for WakeLockManager {
    fn drop(&mut self) {
        let ids: Vec<u64> = self.locks.keys().copied().collect();
        for id in ids {
            let _ = self.release(id);
        }
    }
}

#[cfg(all(not(test), target_os = "linux"))]
fn spawn_os_inhibitor(app_id: &str, kind: WakeLockKind, reason: &str) -> Option<Child> {
    let what = match kind {
        WakeLockKind::Display => "idle:sleep",
        WakeLockKind::System => "sleep",
    };
    Command::new("systemd-inhibit")
        .args([
            &format!("--what={what}"),
            &format!("--who={app_id}"),
            &format!("--why={reason}"),
            "sleep",
            "86400",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

#[cfg(all(not(test), target_os = "macos"))]
fn spawn_os_inhibitor(_app_id: &str, kind: WakeLockKind, _reason: &str) -> Option<Child> {
    let flag = match kind {
        WakeLockKind::Display => "-d",
        WakeLockKind::System => "-i",
    };
    Command::new("caffeinate")
        .arg(flag)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

#[cfg(all(not(test), target_os = "windows"))]
fn set_windows_execution_state(active: bool, keep_display: bool) {
    type SetThreadExecutionStateFn = unsafe extern "C" fn(u32) -> u32;
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
    unsafe {
        let Some(k32) = DynLib::open(c"kernel32.dll") else {
            return;
        };
        let Some(set_state) = k32.sym::<SetThreadExecutionStateFn>(c"SetThreadExecutionState")
        else {
            return;
        };
        let flags = if active {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED | if keep_display { ES_DISPLAY_REQUIRED } else { 0 }
        } else {
            ES_CONTINUOUS
        };
        let _ = set_state(flags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_offscreen_window_back_to_primary_monitor_work_area() {
        let monitors = vec![MonitorInfo {
            id: String::from("primary"),
            name: String::from("Main"),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            work_x: 0,
            work_y: 32,
            work_width: 1920,
            work_height: 1048,
            scale_factor: 1.0,
            primary: true,
        }];
        let offscreen = WindowGeometry {
            width: 3000,
            height: 2000,
            x: Some(4500),
            y: Some(-2000),
            maximized: false,
        };
        let recovered = clamp_window_geometry_to_monitors(&offscreen, &monitors);
        assert_eq!(recovered.width, 1920);
        assert_eq!(recovered.height, 1048);
        assert_eq!(recovered.x, Some(0));
        assert_eq!(recovered.y, Some(32));
    }

    #[test]
    fn preserves_window_visible_on_secondary_monitor() {
        let monitors = vec![
            MonitorInfo::default_primary(),
            MonitorInfo {
                id: String::from("secondary"),
                name: String::from("HDMI-1"),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
                work_x: 1920,
                work_y: 0,
                work_width: 2560,
                work_height: 1440,
                scale_factor: 1.5,
                primary: false,
            },
        ];
        let on_second = WindowGeometry {
            width: 1000,
            height: 700,
            x: Some(2100),
            y: Some(120),
            maximized: false,
        };
        let kept = clamp_window_geometry_to_monitors(&on_second, &monitors);
        assert_eq!(kept, on_second);
    }

    #[test]
    fn acquires_tracks_and_releases_wake_locks() {
        let mut mgr = WakeLockManager::new();
        assert_eq!(mgr.active_count(), 0);
        let id1 = mgr.acquire("ng-test", WakeLockKind::Display, "Video playback");
        let id2 = mgr.acquire("ng-test", WakeLockKind::System, "Sync");
        assert_eq!(mgr.active_count(), 2);
        assert!(mgr.release(id1));
        assert!(!mgr.release(id1));
        assert_eq!(mgr.active_count(), 1);
        assert!(mgr.release(id2));
        assert_eq!(mgr.active_count(), 0);
    }
}
