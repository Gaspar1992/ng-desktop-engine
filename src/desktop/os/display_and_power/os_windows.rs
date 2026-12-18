#![allow(unsafe_code)]

use super::MonitorInfo;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
    SetThreadExecutionState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

pub(super) fn probe_monitors() -> Vec<MonitorInfo> {
    let sw = u32::try_from(unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(320)).unwrap_or(1920);
    let sh = u32::try_from(unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(240)).unwrap_or(1080);
    let mut rect = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut rect).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .is_ok();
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

pub(super) fn set_execution_state(active: bool, keep_display: bool) {
    let flags = if active {
        ES_CONTINUOUS
            | ES_SYSTEM_REQUIRED
            | if keep_display {
                ES_DISPLAY_REQUIRED
            } else {
                EXECUTION_STATE::default()
            }
    } else {
        ES_CONTINUOUS
    };
    let _ = unsafe { SetThreadExecutionState(flags) };
}
