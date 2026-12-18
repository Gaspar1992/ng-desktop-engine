#![cfg_attr(target_os = "windows", allow(unsafe_code))]

#[cfg(target_os = "windows")]
use crate::ffi_dl::DynLib;
use std::env;
use std::path::{Path, PathBuf};

/// Normalizes a POSIX/GLib locale string (e.g. `es_ES.UTF-8`) into a BCP-47 tag (`es-ES`).
pub(crate) fn normalize_bcp47_locale(raw: &str) -> Option<String> {
    let base = raw.split(['.', '@']).next()?.trim();
    if base.is_empty() || base.eq_ignore_ascii_case("C") || base.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    Some(base.replace('_', "-"))
}

fn probe_os_locale_and_timezone() -> (Option<String>, Option<String>) {
    let locale = sys_locale::get_locale().and_then(|raw| normalize_bcp47_locale(&raw));
    let timezone = iana_time_zone::get_timezone()
        .ok()
        .map(|tz| tz.trim().to_string())
        .filter(|tz| !tz.is_empty());
    (locale, timezone)
}

#[cfg(target_os = "linux")]
#[allow(clippy::unnecessary_wraps)]
fn probe_os_network_monitor() -> Option<(bool, bool)> {
    use gtk4::gio::prelude::NetworkMonitorExt;

    let monitor = gtk4::gio::NetworkMonitor::default();
    Some((monitor.is_network_available(), monitor.is_network_metered()))
}

#[cfg(target_os = "windows")]
fn probe_os_network_monitor() -> Option<(bool, bool)> {
    type InternetGetConnectedStateFn = unsafe extern "system" fn(*mut u32, u32) -> i32;

    unsafe {
        let wininet = DynLib::open(c"wininet.dll")?;
        let get_state: InternetGetConnectedStateFn = wininet.sym(c"InternetGetConnectedState")?;
        let mut flags: u32 = 0;
        let online = get_state(&raw mut flags, 0) != 0;
        Some((online, false))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn probe_os_network_monitor() -> Option<(bool, bool)> {
    None
}

fn fnv1a_hash64(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn extract_image_extension(url: &str) -> &'static str {
    let clean = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    for (ext, label) in [
        (".png", "png"),
        (".jpg", "jpg"),
        (".jpeg", "jpeg"),
        (".webp", "webp"),
        (".svg", "svg"),
        (".ico", "ico"),
    ] {
        if clean.ends_with(ext) {
            return label;
        }
    }
    "img"
}

/// Cross-platform OS provider for network status, system locale, and timezone probing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsSystemEnvBackend {
    /// Linux `GNetworkMonitor` (`libgio-2.0.so.0`) + `GLib` (`libglib-2.0.so.0`).
    LinuxGioGlib,
    /// Windows `WinRT` (`NetworkInformation` + `Windows.Globalization`).
    WindowsWinRt,
    /// macOS `Network.framework` (`NWPathMonitor`) + `Foundation` (`NSLocale`).
    MacOsFoundation,
}

impl OsSystemEnvBackend {
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::WindowsWinRt
        } else if cfg!(target_os = "macos") {
            Self::MacOsFoundation
        } else {
            Self::LinuxGioGlib
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxGioGlib => "linux-gio-glib",
            Self::WindowsWinRt => "windows-winrt",
            Self::MacOsFoundation => "macos-foundation",
        }
    }
}

/// Snapshot of OS battery / AC power state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PowerStatus {
    pub on_battery: bool,
    pub battery_percent: Option<u8>,
    pub charging: bool,
}

/// Probes OS power supply state (`BAT*` under Linux `/sys/class/power_supply`).
#[must_use]
pub fn probe_os_power_status() -> PowerStatus {
    #[cfg(target_os = "linux")]
    {
        let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
            return PowerStatus::default();
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if !name.to_string_lossy().starts_with("BAT") {
                continue;
            }
            let dir = entry.path();
            let capacity = std::fs::read_to_string(dir.join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .map(|v| v.min(100));
            let status_raw = std::fs::read_to_string(dir.join("status"))
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let on_battery = status_raw == "discharging";
            let charging = status_raw == "charging";
            return PowerStatus {
                on_battery,
                battery_percent: capacity,
                charging,
            };
        }
        PowerStatus::default()
    }
    #[cfg(not(target_os = "linux"))]
    {
        PowerStatus::default()
    }
}

/// Operating System environment probe (`GNetworkMonitor`, `GLib` locale/timezone,
/// XDG image asset cache resolution, power status, and structured system error logging).
#[derive(Debug, Clone)]
pub struct NativeSystemEnv {
    backend: OsSystemEnvBackend,
    locale: String,
    timezone: String,
    online: bool,
    metered: bool,
    power_status: PowerStatus,
    cache_dir: PathBuf,
    error_logs: Vec<String>,
}

impl Default for NativeSystemEnv {
    fn default() -> Self {
        Self::detect()
    }
}

impl NativeSystemEnv {
    pub fn detect() -> Self {
        Self::detect_for_app("ng-desktop-app")
    }

    pub fn detect_for_app(app_id: &str) -> Self {
        let trimmed = app_id.trim();
        let clean_app_id = if trimmed.is_empty() {
            "ng-desktop-app"
        } else {
            trimmed
        };

        let (os_locale, os_tz) = probe_os_locale_and_timezone();
        let locale = os_locale
            .or_else(|| {
                env::var("LC_ALL")
                    .ok()
                    .and_then(|v| normalize_bcp47_locale(&v))
            })
            .or_else(|| {
                env::var("LANG")
                    .ok()
                    .and_then(|v| normalize_bcp47_locale(&v))
            })
            .unwrap_or_else(|| String::from("en-US"));

        let timezone = os_tz
            .or_else(|| env::var("TZ").ok().filter(|v| !v.trim().is_empty()))
            .unwrap_or_else(|| String::from("UTC"));

        let (online, metered) = probe_os_network_monitor().unwrap_or((true, false));
        let power_status = probe_os_power_status();

        let cache_dir = env::var("XDG_CACHE_HOME")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map_or_else(
                || env::temp_dir().join("ng-desktop-cache").join(clean_app_id),
                |xdg| PathBuf::from(xdg).join(clean_app_id),
            );

        Self {
            backend: OsSystemEnvBackend::current(),
            locale,
            timezone,
            online,
            metered,
            power_status,
            cache_dir,
            error_logs: Vec::new(),
        }
    }

    pub const fn backend(&self) -> OsSystemEnvBackend {
        self.backend
    }

    pub fn refresh_network(&mut self) {
        if let Some((online, metered)) = probe_os_network_monitor() {
            self.online = online;
            self.metered = metered;
        }
    }

    /// Probes the OS network monitor and returns `Some((online, metered))` only when state changed.
    pub fn probe_live_network_status(&mut self) -> Option<(bool, bool)> {
        let (online, metered) = probe_os_network_monitor()?;
        if online != self.online || metered != self.metered {
            self.online = online;
            self.metered = metered;
            Some((online, metered))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn power_status(&self) -> PowerStatus {
        self.power_status
    }

    /// Probes the OS power supply and returns `Some(status)` only when state changed.
    pub fn probe_live_power_status(&mut self) -> Option<PowerStatus> {
        let next = probe_os_power_status();
        if next == self.power_status {
            None
        } else {
            self.power_status = next;
            Some(next)
        }
    }

    pub const fn set_network_status(&mut self, online: bool, metered: bool) {
        self.online = online;
        self.metered = metered;
    }

    pub const fn is_online(&self) -> bool {
        self.online
    }

    pub const fn is_metered(&self) -> bool {
        self.metered
    }

    pub const fn connectivity(&self) -> &'static str {
        if !self.online {
            "offline"
        } else if self.metered {
            "limited"
        } else {
            "full"
        }
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn timezone(&self) -> &str {
        &self.timezone
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn log_error(&mut self, message: &str) {
        self.error_logs.push(String::from(message));
    }

    pub fn error_logs(&self) -> &[String] {
        &self.error_logs
    }

    /// Maps remote image URLs onto deterministic local OS cache paths under `cache_dir/images`.
    pub fn resolve_image_asset(&self, src: &str, width: Option<u32>) -> String {
        let trimmed = src.trim();
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            let hash = fnv1a_hash64(trimmed);
            let ext = extract_image_extension(trimmed);
            let width_suffix = width.map_or_else(String::new, |w| format!("?w={w}"));
            let images_path = self
                .cache_dir
                .join("images")
                .join(format!("img_{hash:016x}.{ext}"));
            return format!("{}{width_suffix}", images_path.display());
        }

        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{NativeSystemEnv, normalize_bcp47_locale};

    #[test]
    fn normalizes_locales_and_resolves_cached_image_assets() {
        assert_eq!(
            normalize_bcp47_locale("es_ES.UTF-8").as_deref(),
            Some("es-ES")
        );
        assert_eq!(normalize_bcp47_locale("C.UTF-8"), None);

        let mut env = NativeSystemEnv::detect();
        assert_ne!(env.locale(), "");
        assert_ne!(env.timezone(), "");

        let app_env = NativeSystemEnv::detect_for_app("acme-studio");
        assert!(app_env.cache_dir().ends_with("acme-studio"));

        let resolved_png =
            env.resolve_image_asset("https://cdn.example.com/assets/avatar.png", Some(180));
        let normalized_png = resolved_png.replace('\\', "/");
        assert!(normalized_png.contains("/images/img_"));
        assert!(normalized_png.ends_with(".png?w=180"));

        let resolved_generic =
            env.resolve_image_asset("https://cdn.example.com/hero.webp", Some(320));
        let normalized_generic = resolved_generic.replace('\\', "/");
        assert!(normalized_generic.contains("/images/img_"));
        assert!(normalized_generic.ends_with(".webp?w=320"));

        env.set_network_status(false, true);
        assert_eq!(env.connectivity(), "offline");
        env.set_network_status(true, true);
        assert_eq!(env.connectivity(), "limited");

        env.log_error("Disk write warning");
        assert_eq!(env.error_logs(), ["Disk write warning"]);
    }
}
