#![allow(unsafe_code)]

use super::MonitorInfo;
use crate::ffi_dl::DynLib;
use std::ffi::{c_int, c_void};

pub(super) fn probe_monitors() -> Vec<MonitorInfo> {
    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    type GetSystemMetricsFn = unsafe extern "system" fn(c_int) -> c_int;
    type SystemParametersInfoWFn = unsafe extern "system" fn(u32, u32, *mut c_void, u32) -> c_int;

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

pub(super) fn set_execution_state(active: bool, keep_display: bool) {
    type SetThreadExecutionStateFn = unsafe extern "system" fn(u32) -> u32;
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
