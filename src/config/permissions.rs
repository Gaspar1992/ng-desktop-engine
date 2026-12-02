use crate::desktop::json::{JsonValue, parse_json};

/// Granular OS capability manifest for an Angular Desktop Engine application.
///
/// Generated statically at build time from TypeScript AST imports (`permissions.manifest.json`)
/// or declared explicitly in workspace configuration (`angular.json` / `project.json`), ensuring
/// OS installers only request the minimum permissions required instead of full host access.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct AppPermissions {
    pub network: bool,
    pub sqlite: bool,
    pub filesystem_xdg: bool,
    pub filesystem_dialogs: bool,
    pub filesystem_drop: bool,
    pub clipboard: bool,
    pub notifications: bool,
    pub compute_threads: bool,
    pub secure_storage: bool,
    /// Explicit escape hatch ONLY when an application legitimately requires unrestricted host trust.
    /// Defaults to `false` so installers never warn about requesting all system resources.
    pub full_system_access: bool,
    /// Optional host/port allowlist (e.g. `api.github.com`, `*.example.com`, `127.0.0.1:8080`).
    /// When empty and `network == true`, all HTTP/HTTPS hosts are permitted.
    pub network_allow_hosts: Vec<String>,
    /// Optional extra directory prefixes permitted outside the app's XDG sandbox.
    pub fs_allow_paths: Vec<String>,
}

impl Default for AppPermissions {
    fn default() -> Self {
        Self::minimal()
    }
}

impl AppPermissions {
    /// Returns a zero-privilege permission set where every sensitive OS capability is disabled.
    #[must_use]
    pub const fn minimal() -> Self {
        Self {
            network: false,
            sqlite: false,
            filesystem_xdg: false,
            filesystem_dialogs: false,
            filesystem_drop: false,
            clipboard: false,
            notifications: false,
            compute_threads: false,
            secure_storage: false,
            full_system_access: false,
            network_allow_hosts: Vec::new(),
            fs_allow_paths: Vec::new(),
        }
    }

    /// Returns all sandboxed desktop capabilities enabled while keeping `full_system_access` off.
    #[must_use]
    pub const fn allow_all_sandboxed() -> Self {
        Self {
            network: true,
            sqlite: true,
            filesystem_xdg: true,
            filesystem_dialogs: true,
            filesystem_drop: true,
            clipboard: true,
            notifications: true,
            compute_threads: true,
            secure_storage: true,
            full_system_access: false,
            network_allow_hosts: Vec::new(),
            fs_allow_paths: Vec::new(),
        }
    }

    /// Returns `true` when any filesystem capability (`xdg`, `dialogs`, or `drop`) is granted.
    #[must_use]
    pub const fn has_any_filesystem(&self) -> bool {
        self.filesystem_xdg || self.filesystem_dialogs || self.filesystem_drop
    }

    /// Returns `true` when zero permissions are active.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        !self.network
            && !self.sqlite
            && !self.has_any_filesystem()
            && !self.clipboard
            && !self.notifications
            && !self.compute_threads
            && !self.secure_storage
            && !self.full_system_access
    }

    /// Returns deterministic, human-readable names for all enabled capabilities.
    #[must_use]
    pub fn summary_labels(&self) -> Vec<&'static str> {
        let mut labels = Vec::new();
        let checks = [
            (self.network, "network"),
            (self.sqlite, "sqlite"),
            (self.filesystem_xdg, "filesystem:xdg"),
            (self.filesystem_dialogs, "filesystem:dialogs"),
            (self.filesystem_drop, "filesystem:drop"),
            (self.clipboard, "clipboard"),
            (self.notifications, "notifications"),
            (self.compute_threads, "compute-threads"),
            (self.secure_storage, "secure-storage"),
            (self.full_system_access, "full-system-access"),
        ];
        for (enabled, label) in checks {
            if enabled {
                labels.push(label);
            }
        }
        labels
    }

    /// Returns `true` when `url` is permitted under `network` + `network_allow_hosts`.
    #[must_use]
    pub fn allows_network_url(&self, url: &str) -> bool {
        if self.full_system_access {
            return true;
        }
        if !self.network {
            return false;
        }
        if self.network_allow_hosts.is_empty() {
            return true;
        }
        let trimmed = url.trim();
        if trimmed.starts_with('/') {
            return true;
        }
        let Some(host_with_port) = extract_url_host_port(trimmed) else {
            return false;
        };
        let host_only = host_with_port
            .split(':')
            .next()
            .unwrap_or(host_with_port.as_str());
        self.network_allow_hosts.iter().any(|pattern| {
            let pat = pattern.trim().to_ascii_lowercase();
            if pat.is_empty() {
                return false;
            }
            pat.strip_prefix("*.").map_or_else(
                || host_with_port == pat || host_only == pat,
                |suffix| host_only == suffix || host_only.ends_with(&format!(".{suffix}")),
            )
        })
    }

    /// Returns `true` when `candidate` is inside any configured `fs_allow_paths` prefix.
    #[must_use]
    pub fn allows_fs_path(&self, candidate: &std::path::Path) -> bool {
        if self.full_system_access {
            return true;
        }
        if self.fs_allow_paths.is_empty() {
            return false;
        }
        let resolved_candidate = std::fs::canonicalize(candidate).unwrap_or_else(|_| {
            candidate
                .parent()
                .and_then(|p| std::fs::canonicalize(p).ok())
                .and_then(|p| candidate.file_name().map(|name| p.join(name)))
                .unwrap_or_else(|| candidate.to_path_buf())
        });
        self.fs_allow_paths.iter().any(|allowed| {
            let trimmed = allowed.trim();
            if trimmed.is_empty() {
                return false;
            }
            let base = std::path::Path::new(trimmed);
            let resolved_base = std::fs::canonicalize(base).unwrap_or_else(|_| base.to_path_buf());
            candidate.starts_with(base) || resolved_candidate.starts_with(&resolved_base)
        })
    }

    /// Enables or disables a capability from a canonical token string.
    pub fn apply_token(&mut self, token: &str, value: bool) {
        let normalized = token.trim().to_ascii_lowercase().replace('_', "-");
        match normalized.as_str() {
            "network" | "http" => self.network = value,
            "sqlite" | "database" => self.sqlite = value,
            "filesystem" | "fs" => {
                self.filesystem_xdg = value;
                self.filesystem_dialogs = value;
                self.filesystem_drop = value;
            }
            "filesystem:xdg" | "filesystem-xdg" | "filesystemxdg" | "xdg" => {
                self.filesystem_xdg = value;
            }
            "filesystem:dialogs" | "filesystem-dialogs" | "filesystemdialogs" | "dialogs" => {
                self.filesystem_dialogs = value;
            }
            "filesystem:drop" | "filesystem-drop" | "filesystemdrop" | "drop" => {
                self.filesystem_drop = value;
            }
            "clipboard" => self.clipboard = value,
            "notifications" | "notification" => self.notifications = value,
            "compute-threads" | "computethreads" | "compute" | "threads" => {
                self.compute_threads = value;
            }
            "secure-storage" | "securestorage" | "keychain" => {
                self.secure_storage = value;
            }
            "full-system-access" | "fullsystemaccess" => self.full_system_access = value,
            _ => {}
        }
    }

    /// Parses permissions from a pre-parsed [`JsonValue`] (`permissions` block, `capabilities` block, or flat object).
    #[must_use]
    pub(crate) fn from_json_value(value: &JsonValue) -> Self {
        let mut perms = Self::minimal();
        let perm_block = value.get_object("permissions").unwrap_or(value);
        let cap_obj = perm_block.get_object("capabilities").unwrap_or(perm_block);

        if let Some(val) = cap_obj.get_bool("network") {
            perms.network = val;
        }
        if let Some(val) = cap_obj.get_bool("sqlite") {
            perms.sqlite = val;
        }
        if let Some(val) = cap_obj.get_bool("clipboard") {
            perms.clipboard = val;
        }
        if let Some(val) = cap_obj.get_bool("notifications") {
            perms.notifications = val;
        }
        if let Some(val) = cap_obj
            .get_bool("computeThreads")
            .or_else(|| cap_obj.get_bool("compute_threads"))
        {
            perms.compute_threads = val;
        }
        if let Some(val) = cap_obj
            .get_bool("secureStorage")
            .or_else(|| cap_obj.get_bool("secure_storage"))
        {
            perms.secure_storage = val;
        }
        if let Some(val) = cap_obj
            .get_bool("fullSystemAccess")
            .or_else(|| cap_obj.get_bool("full_system_access"))
        {
            perms.full_system_access = val;
        }

        if let Some(fs_obj) = cap_obj.get_object("filesystem") {
            if let Some(val) = fs_obj.get_bool("xdg") {
                perms.filesystem_xdg = val;
            }
            if let Some(val) = fs_obj.get_bool("dialogs") {
                perms.filesystem_dialogs = val;
            }
            if let Some(val) = fs_obj.get_bool("drop") {
                perms.filesystem_drop = val;
            }
        }
        if let Some(val) = cap_obj
            .get_bool("filesystemXdg")
            .or_else(|| cap_obj.get_bool("filesystem_xdg"))
        {
            perms.filesystem_xdg = val;
        }
        if let Some(val) = cap_obj
            .get_bool("filesystemDialogs")
            .or_else(|| cap_obj.get_bool("filesystem_dialogs"))
        {
            perms.filesystem_dialogs = val;
        }
        if let Some(val) = cap_obj
            .get_bool("filesystemDrop")
            .or_else(|| cap_obj.get_bool("filesystem_drop"))
        {
            perms.filesystem_drop = val;
        }

        if let Some(allow_items) = perm_block.get_array("allow") {
            for item in allow_items {
                if let Some(token) = item.as_str() {
                    perms.apply_token(token, true);
                }
            }
        }
        if let Some(deny_items) = perm_block.get_array("deny") {
            for item in deny_items {
                if let Some(token) = item.as_str() {
                    perms.apply_token(token, false);
                }
            }
        }
        Self::parse_scoped_allowlists(cap_obj, perm_block, &mut perms);

        perms
    }

    fn parse_scoped_allowlists(cap_obj: &JsonValue, perm_block: &JsonValue, perms: &mut Self) {
        if let Some(hosts) = cap_obj
            .get_array("networkAllowHosts")
            .or_else(|| cap_obj.get_array("network_allow_hosts"))
            .or_else(|| perm_block.get_array("networkAllowHosts"))
            .or_else(|| perm_block.get_array("network_allow_hosts"))
        {
            for item in hosts {
                if let Some(host) = item.as_str()
                    && !host.trim().is_empty()
                {
                    perms.network_allow_hosts.push(host.trim().to_string());
                }
            }
        }
        if let Some(paths) = cap_obj
            .get_array("fsAllowPaths")
            .or_else(|| cap_obj.get_array("fs_allow_paths"))
            .or_else(|| perm_block.get_array("fsAllowPaths"))
            .or_else(|| perm_block.get_array("fs_allow_paths"))
        {
            for item in paths {
                if let Some(p) = item.as_str()
                    && !p.trim().is_empty()
                {
                    perms.fs_allow_paths.push(p.trim().to_string());
                }
            }
        }
    }

    /// Parses permissions from a manifest, `angular.json`, `project.json`, or runtime config string.
    #[must_use]
    pub fn from_json_str(content: &str) -> Self {
        parse_json(content).map_or_else(|_| Self::minimal(), |val| Self::from_json_value(&val))
    }

    /// Serializes this permission manifest as formatted JSON (`permissions.manifest.json` schema).
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            concat!(
                "{{\n",
                "  \"schemaVersion\": 1,\n",
                "  \"capabilities\": {{\n",
                "    \"network\": {},\n",
                "    \"sqlite\": {},\n",
                "    \"filesystem\": {{\n",
                "      \"xdg\": {},\n",
                "      \"dialogs\": {},\n",
                "      \"drop\": {}\n",
                "    }},\n",
                "    \"clipboard\": {},\n",
                "    \"notifications\": {},\n",
                "    \"computeThreads\": {},\n",
                "    \"secureStorage\": {},\n",
                "    \"fullSystemAccess\": {}\n",
                "  }}\n",
                "}}"
            ),
            self.network,
            self.sqlite,
            self.filesystem_xdg,
            self.filesystem_dialogs,
            self.filesystem_drop,
            self.clipboard,
            self.notifications,
            self.compute_threads,
            self.secure_storage,
            self.full_system_access
        )
    }
}

fn extract_url_host_port(url: &str) -> Option<String> {
    let rest = ["https://", "http://", "wss://", "ws://"]
        .iter()
        .find_map(|prefix| {
            url.get(..prefix.len())
                .filter(|head| head.eq_ignore_ascii_case(prefix))
                .map(|_| &url[prefix.len()..])
        })?;
    let authority = rest.split(['/', '?', '#']).next()?.trim();
    if authority.is_empty() {
        return None;
    }
    let host_port = authority.rsplit('@').next()?.trim().to_ascii_lowercase();
    if host_port.is_empty() {
        None
    } else {
        Some(host_port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_permissions_default_to_zero_privilege() {
        let perms = AppPermissions::minimal();
        assert!(perms.is_empty());
        assert!(!perms.has_any_filesystem());
        assert!(!perms.full_system_access);
        assert_eq!(perms.summary_labels(), [] as [&str; 0]);
    }

    #[test]
    fn allow_all_sandboxed_keeps_full_system_access_disabled() {
        let perms = AppPermissions::allow_all_sandboxed();
        assert!(perms.network);
        assert!(perms.sqlite);
        assert!(perms.has_any_filesystem());
        assert!(perms.clipboard);
        assert!(perms.notifications);
        assert!(perms.compute_threads);
        assert!(!perms.full_system_access);
    }

    #[test]
    fn parses_nested_manifest_and_allow_deny_overrides_and_roundtrips() {
        let json = r#"{
            "permissions": {
                "capabilities": {
                    "network": true,
                    "sqlite": false,
                    "filesystem": {
                        "xdg": true,
                        "dialogs": true,
                        "drop": false
                    },
                    "clipboard": true,
                    "notifications": false,
                    "computeThreads": true,
                    "fullSystemAccess": false
                },
                "allow": ["notifications", "sqlite"],
                "deny": ["clipboard"]
            }
        }"#;
        let perms = AppPermissions::from_json_str(json);
        assert!(perms.network);
        assert!(perms.sqlite);
        assert!(perms.filesystem_xdg);
        assert!(perms.filesystem_dialogs);
        assert!(!perms.filesystem_drop);
        assert!(!perms.clipboard);
        assert!(perms.notifications);
        assert!(perms.compute_threads);
        assert!(!perms.full_system_access);

        let serialized = perms.to_json();
        let reparsed = AppPermissions::from_json_str(&serialized);
        assert_eq!(reparsed, perms);
    }

    #[test]
    fn returns_minimal_when_angular_json_has_no_permissions_block() {
        let json = r#"{ "projects": { "demo": { "sourceRoot": "src" } } }"#;
        let perms = AppPermissions::from_json_str(json);
        assert_eq!(perms, AppPermissions::minimal());
    }

    #[test]
    fn ignores_permission_like_substrings_inside_unrelated_string_values() {
        let json = r#"{
            "description": "Docs example: {\"network\": true, \"fullSystemAccess\": true}",
            "note": "\"sqlite\": true",
            "permissions": {
                "capabilities": {
                    "clipboard": true
                }
            }
        }"#;
        let perms = AppPermissions::from_json_str(json);
        assert!(perms.clipboard);
        assert!(!perms.network);
        assert!(!perms.sqlite);
        assert!(!perms.full_system_access);
    }

    #[test]
    fn enforces_scoped_network_allow_hosts_and_fs_allow_paths() {
        let json = r#"{
            "permissions": {
                "capabilities": {
                    "network": true,
                    "networkAllowHosts": ["api.github.com", "*.example.org", "127.0.0.1:8080"],
                    "fsAllowPaths": ["/tmp/ng-desktop-shared"]
                }
            }
        }"#;
        let perms = AppPermissions::from_json_str(json);
        assert!(perms.allows_network_url("https://api.github.com/repos/a/b"));
        assert!(perms.allows_network_url("https://cdn.example.org/data.json"));
        assert!(perms.allows_network_url("http://127.0.0.1:8080/health"));
        assert!(perms.allows_network_url("ws://127.0.0.1:8080/ws"));
        assert!(perms.allows_network_url("wss://api.github.com/live"));
        assert!(perms.allows_network_url("/api/pokemon"));
        assert!(!perms.allows_network_url("https://evil.com/steal"));
        assert!(!perms.allows_network_url("ws://evil.com/socket"));
        assert!(!perms.allows_network_url("http://127.0.0.1:9090/admin"));

        assert!(perms.allows_fs_path(std::path::Path::new("/tmp/ng-desktop-shared/notes.md")));
        assert!(!perms.allows_fs_path(std::path::Path::new("/etc/passwd")));
    }
}
