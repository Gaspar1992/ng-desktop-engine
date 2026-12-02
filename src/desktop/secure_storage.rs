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
        let trimmed = app_id.trim();
        Self {
            app_id: if trimmed.is_empty() {
                String::from("ng-desktop-app")
            } else {
                trimmed.to_string()
            },
            memory_store: HashMap::new(),
        }
    }

    fn validate_key(key: &str) -> Result<String, String> {
        let clean = key.trim();
        if clean.is_empty() {
            return Err(String::from("Secret key must not be empty"));
        }
        if clean.len() > 256 {
            return Err(String::from("Secret key exceeds 256 bytes"));
        }
        if clean.chars().any(char::is_control) {
            return Err(String::from(
                "Secret key must not contain control characters",
            ));
        }
        Ok(clean.to_string())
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

#[cfg(not(test))]
fn os_keychain_get(app_id: &str, key: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("secret-tool")
            .args(["lookup", "application", app_id, "key", key])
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
            .args([
                "store",
                "--label",
                &label,
                "application",
                app_id,
                "key",
                key,
            ])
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
        std::process::Command::new("security")
            .args([
                "add-generic-password",
                "-U",
                "-a",
                key,
                "-s",
                app_id,
                "-w",
                value,
            ])
            .status()
            .is_ok_and(|s| s.success())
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
            .args(["clear", "application", app_id, "key", key])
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
    use super::NativeSecureStorage;

    #[test]
    fn validates_keys_and_roundtrips_secrets() {
        let mut store = NativeSecureStorage::new("ng-secure-test");
        assert!(store.set("", "val").is_err());
        assert!(store.set("bad\nkey", "val").is_err());

        assert_eq!(store.get("api_token").unwrap(), None);
        store.set("api_token", "tok_12345").unwrap();
        assert_eq!(
            store.get("api_token").unwrap(),
            Some(String::from("tok_12345"))
        );
        assert!(store.delete("api_token").unwrap());
        assert!(!store.delete("api_token").unwrap());
        assert_eq!(store.get("api_token").unwrap(), None);
    }
}
