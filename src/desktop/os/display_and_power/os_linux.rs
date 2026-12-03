#![allow(unsafe_code)]

use super::MonitorInfo;
use crate::ffi_dl::DynLib;
use std::env;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::process::{Child, Command, Stdio};

pub(super) fn probe_monitors() -> Vec<MonitorInfo> {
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

pub(super) fn spawn_inhibitor(app_id: &str, what: &str, reason: &str) -> Option<Child> {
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
