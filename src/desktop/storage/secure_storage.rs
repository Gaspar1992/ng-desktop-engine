use std::collections::HashMap;
#[cfg(not(test))]
use std::env;

/// Scoped OS keychain / secret storage with in-memory fallback for headless or restricted environments.
#[derive(Debug, Clone)]
pub struct NativeSecureStorage {
    app_id: String,
    memory_store: HashMap<String, String>,
}

impl NativeSecureStorage {
    #[must_use]
    pub fn new(app_id: &str) -> Self {
        let sanitized = Self::validate_identifier(app_id, "App ID")
            .unwrap_or_else(|_| String::from("ng-desktop-app"));
        Self {
            app_id: sanitized,
            memory_store: HashMap::new(),
        }
    }

    fn is_allowed_identifier_char(ch: char) -> bool {
        ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | ':' | '/' | '-')
    }

    fn validate_identifier(raw: &str, label: &str) -> Result<String, String> {
        let clean = raw.trim();
        if clean.is_empty() {
            return Err(format!("{label} must not be empty"));
        }
        if clean.len() > 256 {
            return Err(format!("{label} exceeds 256 bytes"));
        }
        if clean.chars().any(char::is_control) {
            return Err(format!("{label} must not contain control characters"));
        }
        if clean.starts_with('-') {
            return Err(format!("{label} must not start with '-'"));
        }
        if !clean.chars().all(Self::is_allowed_identifier_char) {
            return Err(format!(
                "{label} contains invalid characters (allowed: A-Z, a-z, 0-9, '.', '_', ':', '/', '-')"
            ));
        }
        Ok(clean.to_string())
    }

    fn validate_key(key: &str) -> Result<String, String> {
        Self::validate_identifier(key, "Secret key")
    }

    #[cfg(not(test))]
    fn use_os_keychain() -> bool {
        let memory_override = env::var_os("NG_DESKTOP_KEYCHAIN_MEMORY").is_some();
        #[cfg(target_os = "linux")]
        {
            !memory_override
                && (env::var_os("WAYLAND_DISPLAY").is_some() || env::var_os("DISPLAY").is_some())
        }
        #[cfg(target_os = "macos")]
        {
            !memory_override
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = memory_override;
            false
        }
    }

    #[cfg(test)]
    const fn use_os_keychain() -> bool {
        false
    }

    pub fn get(&mut self, key: &str) -> Result<Option<String>, String> {
        let clean = Self::validate_key(key)?;
        if let Some(cached) = self.memory_store.get(&clean) {
            return Ok(Some(cached.clone()));
        }
        if Self::use_os_keychain()
            && let Some(secret) = os_keychain_get(&self.app_id, &clean)
        {
            self.memory_store.insert(clean, secret.clone());
            return Ok(Some(secret));
        }
        Ok(None)
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let clean = Self::validate_key(key)?;
        if Self::use_os_keychain() {
            let _ = os_keychain_set(&self.app_id, &clean, value);
        }
        self.memory_store.insert(clean, value.to_string());
        Ok(())
    }

    pub fn delete(&mut self, key: &str) -> Result<bool, String> {
        let clean = Self::validate_key(key)?;
        let mem_deleted = self.memory_store.remove(&clean).is_some();
        let os_deleted = Self::use_os_keychain() && os_keychain_delete(&self.app_id, &clean);
        Ok(mem_deleted || os_deleted)
    }
}

#[cfg(any(all(not(test), target_os = "linux"), test))]
fn linux_lookup_args<'a>(app_id: &'a str, key: &'a str) -> [&'a str; 6] {
    ["lookup", "--", "application", app_id, "key", key]
}

#[cfg(any(all(not(test), target_os = "linux"), test))]
fn linux_store_args<'a>(label: &'a str, app_id: &'a str, key: &'a str) -> [&'a str; 8] {
    [
        "store",
        "--label",
        label,
        "--",
        "application",
        app_id,
        "key",
        key,
    ]
}

#[cfg(any(all(not(test), target_os = "linux"), test))]
fn linux_clear_args<'a>(app_id: &'a str, key: &'a str) -> [&'a str; 6] {
    ["clear", "--", "application", app_id, "key", key]
}

#[cfg(any(all(not(test), target_os = "macos"), test))]
fn escape_security_interactive_arg(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => escaped.push_str(r"\\"),
            '"' => escaped.push_str(r#"\""#),
            '\n' => escaped.push_str(r"\n"),
            '\r' => escaped.push_str(r"\r"),
            '\0' => {}
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(any(all(not(test), target_os = "macos"), test))]
fn macos_add_generic_password_stdin(app_id: &str, key: &str, value: &str) -> String {
    format!(
        "add-generic-password -U -a \"{}\" -s \"{}\" -w \"{}\"\n",
        escape_security_interactive_arg(key),
        escape_security_interactive_arg(app_id),
        escape_security_interactive_arg(value),
    )
}

#[cfg(not(test))]
fn os_keychain_get(app_id: &str, key: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("secret-tool")
            .args(linux_lookup_args(app_id, key))
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let val = String::from_utf8(output.stdout).ok()?;
        Some(val.trim_end_matches(['\r', '\n']).to_string())
    }
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("security")
            .args(["find-generic-password", "-a", key, "-s", app_id, "-w"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let val = String::from_utf8(output.stdout).ok()?;
        Some(val.trim_end_matches(['\r', '\n']).to_string())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (app_id, key);
        None
    }
}

#[cfg(not(test))]
fn os_keychain_set(app_id: &str, key: &str, value: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let label = format!("{app_id}: {key}");
        let Ok(mut child) = Command::new("secret-tool")
            .args(linux_store_args(&label, app_id, key))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(value.as_bytes());
        }
        child.wait().is_ok_and(|s| s.success())
    }
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let cmd_line = macos_add_generic_password_stdin(app_id, key, value);
        let Ok(mut child) = Command::new("security")
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take()
            && stdin.write_all(cmd_line.as_bytes()).is_err()
        {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        child.wait().is_ok_and(|s| s.success())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (app_id, key, value);
        false
    }
}

#[cfg(not(test))]
fn os_keychain_delete(app_id: &str, key: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("secret-tool")
            .args(linux_clear_args(app_id, key))
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("security")
            .args(["delete-generic-password", "-a", key, "-s", app_id])
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (app_id, key);
        false
    }
}

#[cfg(test)]
fn os_keychain_get(_app_id: &str, _key: &str) -> Option<String> {
    None
}

#[cfg(test)]
fn os_keychain_set(_app_id: &str, _key: &str, _value: &str) -> bool {
    false
}

#[cfg(test)]
fn os_keychain_delete(_app_id: &str, _key: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::{
        NativeSecureStorage, escape_security_interactive_arg, linux_clear_args, linux_lookup_args,
        linux_store_args, macos_add_generic_password_stdin,
    };

    #[test]
    fn validates_keys_and_roundtrips_secrets() {
        let mut store = NativeSecureStorage::new("ng-secure-test");
        assert!(store.set("", "val").is_err());
        assert!(store.set("bad\nkey", "val").is_err());
        assert!(store.set(&"a".repeat(257), "val").is_err());
        assert!(store.set("space key", "val").is_err());
        assert!(store.set("bad\"key", "val").is_err());

        for valid_key in ["api_token", "oauth:my-service", "user.profile/v2-key"] {
            assert_eq!(store.get(valid_key).unwrap(), None);
            store.set(valid_key, "tok_12345").unwrap();
            assert_eq!(
                store.get(valid_key).unwrap(),
                Some(String::from("tok_12345"))
            );
            assert!(store.delete(valid_key).unwrap());
            assert!(!store.delete(valid_key).unwrap());
            assert_eq!(store.get(valid_key).unwrap(), None);
        }
    }

    #[test]
    fn rejects_leading_dash_keys_across_get_set_and_delete() {
        let mut store = NativeSecureStorage::new("ng-secure-test");
        for bad_key in [
            "--help",
            "--collection=session",
            "-a",
            " --help",
            "\t-v",
            "   --collection=login  ",
        ] {
            assert!(
                store.get(bad_key).is_err(),
                "get should reject leading-dash key {bad_key:?}"
            );
            assert!(
                store.set(bad_key, "sentinel-marker").is_err(),
                "set should reject leading-dash key {bad_key:?}"
            );
            assert!(
                store.delete(bad_key).is_err(),
                "delete should reject leading-dash key {bad_key:?}"
            );
        }
    }

    #[test]
    fn sanitizes_unsafe_app_ids() {
        assert_eq!(
            NativeSecureStorage::new("com.example.my-app").app_id,
            "com.example.my-app"
        );
        for invalid in ["", "   ", "--help", " -x", "bad\napp", "has space"] {
            assert_eq!(
                NativeSecureStorage::new(invalid).app_id,
                "ng-desktop-app",
                "invalid app_id {invalid:?} should fall back to default"
            );
        }
    }

    #[test]
    fn linux_secret_tool_args_include_end_of_options_delimiter() {
        assert_eq!(
            linux_lookup_args("my-app", "api_token"),
            ["lookup", "--", "application", "my-app", "key", "api_token"]
        );
        assert_eq!(
            linux_store_args("my-app: api_token", "my-app", "api_token"),
            [
                "store",
                "--label",
                "my-app: api_token",
                "--",
                "application",
                "my-app",
                "key",
                "api_token",
            ]
        );
        assert_eq!(
            linux_clear_args("my-app", "api_token"),
            ["clear", "--", "application", "my-app", "key", "api_token"]
        );
    }

    #[test]
    fn macos_security_interactive_command_escapes_special_characters() {
        assert_eq!(
            escape_security_interactive_arg("a\"b\\c\nd\re\0f"),
            r#"a\"b\\c\nd\ref"#
        );
        let cmd = macos_add_generic_password_stdin(
            "com.example.app",
            "oauth:my-service",
            "sec\"ret\\line1\nline2",
        );
        assert_eq!(
            cmd,
            "add-generic-password -U -a \"oauth:my-service\" -s \"com.example.app\" -w \"sec\\\"ret\\\\line1\\nline2\"\n"
        );
        // Ensure exactly one trailing newline so no extra interactive command can be injected.
        assert_eq!(cmd.matches('\n').count(), 1);
    }
}
