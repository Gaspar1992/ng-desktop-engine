//! Cross-OS single-instance process lock, launch argument classification, and
//! second-instance IPC forwarding (Unix domain socket on Unix, localhost loopback TCP on Windows).

use crate::desktop::http_codec::escape_json;
use crate::desktop::json::{JsonValue, parse_json};
use std::env;
use std::path::PathBuf;

/// Normalized activation payload captured at startup or forwarded from a secondary launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchActivation {
    pub args: Vec<String>,
    pub urls: Vec<String>,
    pub files: Vec<String>,
    pub cwd: String,
}

fn is_valid_uri_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
}

fn decode_file_uri_path(raw: &str) -> String {
    let without_scheme = raw
        .strip_prefix("file://localhost")
        .or_else(|| raw.strip_prefix("file://"))
        .unwrap_or(raw);

    let bytes = without_scheme.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'%'
            && idx + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (
                (bytes[idx + 1] as char).to_digit(16),
                (bytes[idx + 2] as char).to_digit(16),
            )
            && let Ok(byte) = u8::try_from((hi << 4) | lo)
        {
            out.push(byte);
            idx += 3;
            continue;
        }
        out.push(bytes[idx]);
        idx += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Classifies raw process CLI arguments into deep-link URLs (`<scheme>://...`) and file paths,
/// skipping `--...` and `-...` option flags.
#[must_use]
pub fn classify_launch_args(args: &[String], cwd: &str) -> LaunchActivation {
    let mut positional = Vec::new();
    let mut urls = Vec::new();
    let mut files = Vec::new();

    for arg in args {
        let trimmed = arg.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') {
            continue;
        }
        positional.push(trimmed.to_string());

        if let Some((scheme, _rest)) = trimmed.split_once("://")
            && is_valid_uri_scheme(scheme)
        {
            if scheme.eq_ignore_ascii_case("file") {
                let decoded = decode_file_uri_path(trimmed);
                if !decoded.is_empty() {
                    files.push(decoded);
                }
            } else {
                urls.push(trimmed.to_string());
            }
        } else {
            files.push(trimmed.to_string());
        }
    }

    LaunchActivation {
        args: positional,
        urls,
        files,
        cwd: cwd.to_string(),
    }
}

fn format_json_string_array(items: &[String]) -> String {
    let encoded: Vec<String> = items
        .iter()
        .map(|item| format!(r#""{}""#, escape_json(item)))
        .collect();
    format!("[{}]", encoded.join(","))
}

/// Serializes a [`LaunchActivation`] to a single-line JSON string.
#[must_use]
pub fn serialize_activation_json(activation: &LaunchActivation) -> String {
    format!(
        r#"{{"args":{},"urls":{},"files":{},"cwd":"{}"}}"#,
        format_json_string_array(&activation.args),
        format_json_string_array(&activation.urls),
        format_json_string_array(&activation.files),
        escape_json(&activation.cwd),
    )
}

fn extract_string_array(obj: &JsonValue, key: &str) -> Vec<String> {
    let Some(JsonValue::Array(items)) = obj.get(key) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

/// Parses a JSON [`LaunchActivation`] payload produced by [`serialize_activation_json`].
#[must_use]
pub fn parse_activation_json(raw: &str) -> Option<LaunchActivation> {
    let parsed = parse_json(raw.trim()).ok()?;
    let args = extract_string_array(&parsed, "args");
    let urls = extract_string_array(&parsed, "urls");
    let files = extract_string_array(&parsed, "files");
    let cwd = parsed
        .get("cwd")
        .and_then(JsonValue::as_str)
        .unwrap_or_default()
        .to_string();
    Some(LaunchActivation {
        args,
        urls,
        files,
        cwd,
    })
}

/// Outcome of attempting to acquire the application's single-instance lock.
#[derive(Debug)]
pub enum SingleInstanceOutcome {
    Primary(SingleInstanceGuard),
    ForwardedToPrimary,
}

/// Sanitizes an application ID for safe filesystem lock/socket naming and returns the default
/// single-instance lock path.
#[must_use]
pub fn default_single_instance_lock_path(app_id: &str) -> PathBuf {
    let sanitized: String = app_id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let safe_id = if sanitized.is_empty() {
        "ng-desktop-app"
    } else if sanitized.len() > 32 {
        &sanitized[..32]
    } else {
        sanitized.as_str()
    };

    #[cfg(unix)]
    let base_dir = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(env::temp_dir);

    #[cfg(not(unix))]
    let base_dir = env::temp_dir();

    #[cfg(unix)]
    let filename = format!("ng-desktop-{safe_id}.sock");
    #[cfg(not(unix))]
    let filename = format!("ng-desktop-{safe_id}.port");

    let candidate = base_dir.join(&filename);
    #[cfg(unix)]
    if candidate.to_string_lossy().len() > 96 {
        return PathBuf::from("/tmp").join(filename);
    }
    candidate
}

#[cfg(unix)]
mod imp {
    use super::{
        LaunchActivation, SingleInstanceOutcome, parse_activation_json, serialize_activation_json,
    };
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    #[derive(Debug)]
    pub struct SingleInstanceGuard {
        lock_path: PathBuf,
        listener: UnixListener,
    }

    impl SingleInstanceGuard {
        #[must_use]
        pub fn poll_activations(&self) -> Vec<LaunchActivation> {
            let mut activations = Vec::new();
            while let Ok((stream, _addr)) = self.listener.accept() {
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok()
                    && let Some(activation) = parse_activation_json(&line)
                {
                    activations.push(activation);
                }
            }
            activations
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.lock_path);
        }
    }

    pub fn acquire_single_instance_at(
        lock_path: &Path,
        activation: &LaunchActivation,
    ) -> Result<SingleInstanceOutcome, String> {
        if let Ok(mut stream) = UnixStream::connect(lock_path) {
            let payload = format!("{}\n", serialize_activation_json(activation));
            stream
                .write_all(payload.as_bytes())
                .and_then(|()| stream.flush())
                .map_err(|err| {
                    format!("Failed to forward activation to primary instance: {err}")
                })?;
            return Ok(SingleInstanceOutcome::ForwardedToPrimary);
        }

        if lock_path.exists() {
            let _ = fs::remove_file(lock_path);
        }
        if let Some(parent) = lock_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create lock dir {}: {err}", parent.display()))?;
        }
        let listener = UnixListener::bind(lock_path)
            .map_err(|err| format!("Failed to bind lock socket {}: {err}", lock_path.display()))?;
        listener
            .set_nonblocking(true)
            .map_err(|err| format!("Failed to set nonblocking on lock socket: {err}"))?;

        Ok(SingleInstanceOutcome::Primary(SingleInstanceGuard {
            lock_path: lock_path.to_path_buf(),
            listener,
        }))
    }
}

#[cfg(windows)]
mod imp {
    use super::{
        LaunchActivation, SingleInstanceOutcome, parse_activation_json, serialize_activation_json,
    };
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};

    #[derive(Debug)]
    pub struct SingleInstanceGuard {
        lock_path: PathBuf,
        listener: TcpListener,
    }

    impl SingleInstanceGuard {
        #[must_use]
        pub fn poll_activations(&self) -> Vec<LaunchActivation> {
            let mut activations = Vec::new();
            while let Ok((stream, _addr)) = self.listener.accept() {
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok()
                    && let Some(activation) = parse_activation_json(&line)
                {
                    activations.push(activation);
                }
            }
            activations
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.lock_path);
        }
    }

    pub fn acquire_single_instance_at(
        lock_path: &Path,
        activation: &LaunchActivation,
    ) -> Result<SingleInstanceOutcome, String> {
        if let Ok(port_str) = fs::read_to_string(lock_path)
            && let Ok(port) = port_str.trim().parse::<u16>()
            && let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port))
        {
            let payload = format!("{}\n", serialize_activation_json(activation));
            stream
                .write_all(payload.as_bytes())
                .and_then(|()| stream.flush())
                .map_err(|err| {
                    format!("Failed to forward activation to primary instance: {err}")
                })?;
            return Ok(SingleInstanceOutcome::ForwardedToPrimary);
        }

        if let Some(parent) = lock_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create lock dir {}: {err}", parent.display()))?;
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .map_err(|err| format!("Failed to bind single-instance loopback listener: {err}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|err| format!("Failed to set nonblocking on loopback listener: {err}"))?;
        let port = listener
            .local_addr()
            .map_err(|err| format!("Failed to read bound loopback port: {err}"))?
            .port();
        fs::write(lock_path, port.to_string()).map_err(|err| {
            format!(
                "Failed to write lock port file {}: {err}",
                lock_path.display()
            )
        })?;

        Ok(SingleInstanceOutcome::Primary(SingleInstanceGuard {
            lock_path: lock_path.to_path_buf(),
            listener,
        }))
    }
}

pub use imp::{SingleInstanceGuard, acquire_single_instance_at};

/// Acquires the default single-instance lock for `app_id`, or forwards `activation` to the
/// existing primary instance.
pub fn acquire_single_instance(
    app_id: &str,
    activation: &LaunchActivation,
) -> Result<SingleInstanceOutcome, String> {
    let lock_path = default_single_instance_lock_path(app_id);
    acquire_single_instance_at(&lock_path, activation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_lock_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        #[cfg(unix)]
        let dir = PathBuf::from("/tmp");
        #[cfg(not(unix))]
        let dir = env::temp_dir();
        dir.join(format!(
            "ngsi-{label}-{}-{}.s",
            std::process::id(),
            nanos % 1_000_000
        ))
    }

    #[test]
    fn classifies_deep_links_file_uris_positional_files_and_skips_flags() {
        let args = vec![
            String::from("--project=demo"),
            String::from("-v"),
            String::from("myapp://pokemon/25?tab=stats"),
            String::from("file:///tmp/my%20notes.md"),
            String::from("/home/user/workspace/readme.txt"),
        ];
        let act = classify_launch_args(&args, "/home/user");
        assert_eq!(act.urls, vec![String::from("myapp://pokemon/25?tab=stats")]);
        assert_eq!(
            act.files,
            vec![
                String::from("/tmp/my notes.md"),
                String::from("/home/user/workspace/readme.txt"),
            ]
        );
        assert_eq!(act.args.len(), 3);
        assert_eq!(act.cwd, "/home/user");

        let json = serialize_activation_json(&act);
        let parsed = parse_activation_json(&json).expect("should round-trip activation JSON");
        assert_eq!(parsed, act);
    }

    #[test]
    fn primary_lock_forwards_secondary_activations_and_cleans_up_on_drop() {
        let lock_path = unique_lock_path("forward");
        let initial = classify_launch_args(&[], "/tmp");

        let primary = match acquire_single_instance_at(&lock_path, &initial)
            .expect("primary should acquire lock")
        {
            SingleInstanceOutcome::Primary(guard) => guard,
            SingleInstanceOutcome::ForwardedToPrimary => panic!("expected primary"),
        };

        let secondary_args = vec![
            String::from("myapp://open/settings"),
            String::from("/tmp/example.json"),
        ];
        let secondary_act = classify_launch_args(&secondary_args, "/var/tmp");
        let second = acquire_single_instance_at(&lock_path, &secondary_act)
            .expect("secondary should forward");
        assert!(matches!(second, SingleInstanceOutcome::ForwardedToPrimary));

        let mut received = Vec::new();
        for _ in 0..10 {
            received.extend(primary.poll_activations());
            if !received.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(received.len(), 1);
        assert_eq!(
            received[0].urls,
            vec![String::from("myapp://open/settings")]
        );
        assert_eq!(received[0].files, vec![String::from("/tmp/example.json")]);
        assert_eq!(received[0].cwd, "/var/tmp");

        drop(primary);
        assert!(!lock_path.exists());

        let next = acquire_single_instance_at(&lock_path, &initial)
            .expect("new primary should acquire after drop");
        assert!(matches!(next, SingleInstanceOutcome::Primary(_)));
        drop(next);
    }

    #[test]
    fn recovers_from_stale_lock_file() {
        let lock_path = unique_lock_path("stale");
        fs::write(&lock_path, "stale-content").expect("write stale lock");

        let initial = classify_launch_args(&[], "/tmp");
        let outcome = acquire_single_instance_at(&lock_path, &initial)
            .expect("should recover from stale lock");
        assert!(matches!(outcome, SingleInstanceOutcome::Primary(_)));
        drop(outcome);
    }
}
