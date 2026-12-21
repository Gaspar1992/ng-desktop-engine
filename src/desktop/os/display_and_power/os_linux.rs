use super::MonitorInfo;
use gtk4::gdk;
use gtk4::prelude::{Cast, DisplayExt, ListModelExt, MonitorExt};
use std::env;
use std::process::{Child, Command, Stdio};

pub(super) fn probe_monitors() -> Vec<MonitorInfo> {
    if env::var_os("WAYLAND_DISPLAY").is_none() && env::var_os("DISPLAY").is_none() {
        return Vec::new();
    }
    if !gtk4::is_initialized_main_thread() {
        return Vec::new();
    }
    let Some(display) = gdk::Display::default() else {
        return Vec::new();
    };
    let list = display.monitors();
    let count = list.n_items();
    let mut out = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let Some(mon) = list
            .item(idx)
            .and_then(|obj| obj.downcast::<gdk::Monitor>().ok())
        else {
            continue;
        };
        let rect = mon.geometry();
        let scale = f64::from(mon.scale_factor().max(1));
        let name = mon
            .connector()
            .map_or_else(|| format!("Monitor {}", idx + 1), |s| s.to_string());
        let w = u32::try_from(rect.width().max(320)).unwrap_or(1920);
        let h = u32::try_from(rect.height().max(240)).unwrap_or(1080);
        out.push(MonitorInfo {
            id: format!("monitor-{idx}"),
            name,
            x: rect.x(),
            y: rect.y(),
            width: w,
            height: h,
            work_x: rect.x(),
            work_y: rect.y(),
            work_width: w,
            work_height: h,
            scale_factor: scale,
            primary: idx == 0,
        });
    }
    out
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
