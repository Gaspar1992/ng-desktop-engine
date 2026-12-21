use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime};

static ATOMIC_WRITE_SEQ: AtomicU64 = AtomicU64::new(1);

/// Cross-platform OS kernel file-watcher backend identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsFileWatcherBackend {
    /// Linux `inotify` (via `notify`).
    LinuxInotify,
    /// Windows `ReadDirectoryChangesW` (via `notify`).
    WindowsReadDirectoryChanges,
    /// macOS `FSEvents` / `kqueue` (via `notify`).
    MacOsFsEvents,
}

impl OsFileWatcherBackend {
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::WindowsReadDirectoryChanges
        } else if cfg!(target_os = "macos") {
            Self::MacOsFsEvents
        } else {
            Self::LinuxInotify
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxInotify => "linux-inotify",
            Self::WindowsReadDirectoryChanges => "windows-read-directory-changes",
            Self::MacOsFsEvents => "macos-fsevents",
        }
    }
}

/// Standard XDG Base Directory specification category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XdgDirKind {
    Config,
    Data,
    Cache,
}

impl XdgDirKind {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "data" => Self::Data,
            "cache" => Self::Cache,
            _ => Self::Config,
        }
    }
}

struct WatchedFileState {
    last_mtime: Option<SystemTime>,
    last_len: u64,
    pending_atomic_change: bool,
    /// Timestamp of the last surfaced change so duplicate async `notify` events
    /// from the same write/rename burst are suppressed.
    last_reported_at: Option<Instant>,
}

/// Native XDG File System Manager & Non-blocking Kernel File Watcher backed by `notify`.
pub struct NativeFsManager {
    app_id: String,
    backend: OsFileWatcherBackend,
    watched_files: HashMap<PathBuf, WatchedFileState>,
    watched_dirs: HashSet<PathBuf>,
    watcher: Option<RecommendedWatcher>,
    event_rx: Option<Receiver<notify::Result<Event>>>,
}

impl Default for NativeFsManager {
    fn default() -> Self {
        Self::new("ng-native-app")
    }
}

impl NativeFsManager {
    pub fn new(app_id: &str) -> Self {
        let (tx, rx) = mpsc::channel();
        let watcher = notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
        })
        .ok();
        let event_rx = watcher.as_ref().map(|_| rx);
        Self {
            app_id: String::from(app_id),
            backend: OsFileWatcherBackend::current(),
            watched_files: HashMap::new(),
            watched_dirs: HashSet::new(),
            watcher,
            event_rx,
        }
    }

    pub const fn backend(&self) -> OsFileWatcherBackend {
        self.backend
    }

    pub const fn is_kernel_watcher_active(&self) -> bool {
        self.watcher.is_some()
    }

    fn base_xdg_dir(&self, kind: XdgDirKind) -> PathBuf {
        let home = env::var("HOME")
            .or_else(|_| env::var("USERPROFILE"))
            .unwrap_or_else(|_| String::from("/tmp"));
        let root = match kind {
            XdgDirKind::Config => {
                env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"))
            }
            XdgDirKind::Data => {
                env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"))
            }
            XdgDirKind::Cache => {
                env::var("XDG_CACHE_HOME").unwrap_or_else(|_| format!("{home}/.cache"))
            }
        };
        PathBuf::from(root).join(&self.app_id)
    }

    /// Resolves a relative path inside an XDG directory while rejecting path traversal (`..`) and root/prefix components.
    pub fn resolve_xdg_path(&self, kind: XdgDirKind, rel_path: &str) -> Result<PathBuf, String> {
        let trimmed = rel_path.trim().trim_start_matches(['/', '\\']);
        if trimmed.is_empty() {
            return Err(String::from("Relative path cannot be empty"));
        }
        let candidate = Path::new(trimmed);
        for comp in candidate.components() {
            if matches!(
                comp,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            ) {
                return Err(format!(
                    "Path traversal rejected in XDG relative path: '{rel_path}'"
                ));
            }
        }
        Ok(self.base_xdg_dir(kind).join(candidate))
    }

    /// Returns `true` when `candidate` resolves inside one of the app's XDG Config/Data/Cache sandboxes.
    #[must_use]
    pub fn is_within_xdg_sandbox(&self, candidate: &Path) -> bool {
        let Some(norm_candidate) = Self::normalize_for_sandbox(candidate) else {
            return false;
        };
        [XdgDirKind::Config, XdgDirKind::Data, XdgDirKind::Cache]
            .into_iter()
            .any(|kind| {
                Self::normalize_for_sandbox(&self.base_xdg_dir(kind))
                    .is_some_and(|base| norm_candidate.starts_with(&base))
            })
    }

    fn normalize_for_sandbox(path: &Path) -> Option<PathBuf> {
        let abs = if path.is_absolute() {
            path.to_path_buf()
        } else {
            env::current_dir().ok()?.join(path)
        };
        let mut clean = PathBuf::new();
        for comp in abs.components() {
            match comp {
                Component::ParentDir => return None,
                Component::CurDir => {}
                other => clean.push(other.as_os_str()),
            }
        }
        let mut existing = clean.as_path();
        let mut tail: Vec<&std::ffi::OsStr> = Vec::new();
        while !existing.exists() {
            let Some(name) = existing.file_name() else {
                break;
            };
            tail.push(name);
            let Some(parent) = existing.parent() else {
                break;
            };
            existing = parent;
        }
        let mut resolved = fs::canonicalize(existing).unwrap_or_else(|_| existing.to_path_buf());
        for segment in tail.into_iter().rev() {
            resolved.push(segment);
        }
        Some(resolved)
    }

    pub fn read_text(&self, path: &Path) -> Result<String, String> {
        fs::read_to_string(path).map_err(|e| format!("Failed to read '{}': {e}", path.display()))
    }

    /// Atomically writes `content` to `path` via a unique sibling `.tmp.<pid>.<seq>` file + rename.
    pub fn write_text_atomic(&mut self, path: &Path, content: &str) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
        }
        let pid = std::process::id();
        let seq = ATOMIC_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("atomic");
        let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{pid}.{seq}"));
        fs::write(&tmp_path, content)
            .map_err(|e| format!("Failed to write temp file '{}': {e}", tmp_path.display()))?;
        if let Err(e) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!(
                "Failed to rename temp file to '{}': {e}",
                path.display()
            ));
        }

        if let Some(state) = self.watched_files.get_mut(path) {
            state.pending_atomic_change = true;
            self.ensure_parent_dir_watched(path);
        }
        Ok(())
    }

    fn snapshot_metadata(path: &Path) -> (Option<SystemTime>, u64) {
        fs::metadata(path).map_or((None, 0), |m| (m.modified().ok(), m.len()))
    }

    fn ensure_parent_dir_watched(&mut self, path: &Path) {
        let Some(ref mut watcher) = self.watcher else {
            return;
        };
        let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) else {
            return;
        };
        if self.watched_dirs.contains(parent) {
            return;
        }
        if watcher.watch(parent, RecursiveMode::NonRecursive).is_ok() {
            self.watched_dirs.insert(parent.to_path_buf());
        }
    }

    /// Maps an OS event path back to the exact path the caller registered via `watch_file`.
    ///
    /// `Path` equality is component-wise (`a/./b == a/b`, and `/` == `\` on Windows), so the
    /// event path may differ textually from the registered key. Always return the registered key.
    fn match_watched_path(&self, event_path: &Path) -> Option<PathBuf> {
        if let Some((registered, _)) = self.watched_files.get_key_value(event_path) {
            return Some(registered.clone());
        }
        let canon = fs::canonicalize(event_path).ok();
        for watched in self.watched_files.keys() {
            if let Some(ref c) = canon
                && fs::canonicalize(watched).ok().as_ref() == Some(c)
            {
                return Some(watched.clone());
            }
            if watched.file_name() == event_path.file_name()
                && watched.parent() == event_path.parent()
            {
                return Some(watched.clone());
            }
        }
        None
    }

    /// Registers `path` with the OS file watcher (`notify` parent-dir watch + metadata snapshot).
    pub fn watch_file(&mut self, path: &Path) -> Result<(), String> {
        let (last_mtime, last_len) = Self::snapshot_metadata(path);
        self.watched_files.insert(
            path.to_path_buf(),
            WatchedFileState {
                last_mtime,
                last_len,
                pending_atomic_change: false,
                last_reported_at: None,
            },
        );
        self.ensure_parent_dir_watched(path);
        Ok(())
    }

    /// Non-blockingly drains kernel watcher events when active and reconciles file metadata deltas.
    pub fn poll_changed_paths(&mut self) -> Vec<PathBuf> {
        let now = Instant::now();
        let dedupe_window = Duration::from_millis(250);
        let mut changed = Vec::new();
        for (path, state) in &mut self.watched_files {
            if state.pending_atomic_change {
                state.pending_atomic_change = false;
                state.last_reported_at = Some(now);
                changed.push(path.clone());
            }
        }

        let mut notified_paths = Vec::new();
        if let Some(ref rx) = self.event_rx {
            while let Ok(res) = rx.try_recv() {
                if let Ok(event) = res
                    && matches!(
                        event.kind,
                        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
                    )
                {
                    notified_paths.extend(event.paths);
                }
            }
        }

        let mut notified_matched = Vec::new();
        for ev_path in notified_paths {
            if let Some(matched) = self.match_watched_path(&ev_path)
                && !notified_matched.contains(&matched)
            {
                notified_matched.push(matched);
            }
        }

        for path in notified_matched {
            let (mtime, len) = Self::snapshot_metadata(&path);
            let is_duplicate_burst = self.watched_files.get(&path).is_some_and(|state| {
                mtime == state.last_mtime
                    && len == state.last_len
                    && state
                        .last_reported_at
                        .is_some_and(|t| now.saturating_duration_since(t) < dedupe_window)
            });
            if !is_duplicate_burst && !changed.contains(&path) {
                changed.push(path);
            }
        }

        for (path, state) in &mut self.watched_files {
            let (mtime, len) = Self::snapshot_metadata(path);
            let already_changed = changed.contains(path);
            let metadata_changed =
                (mtime.is_some() && mtime != state.last_mtime) || len != state.last_len;
            if already_changed || metadata_changed {
                state.last_mtime = mtime;
                state.last_len = len;
                state.last_reported_at = Some(now);
                if !already_changed {
                    changed.push(path.clone());
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_xdg_paths_rejects_traversal_and_watches_atomic_writes() {
        let mut fs_mgr = NativeFsManager::new("ng-native-test");
        assert_eq!(fs_mgr.backend(), OsFileWatcherBackend::current());
        assert_ne!(fs_mgr.backend().as_str(), "");

        let cfg_path = fs_mgr
            .resolve_xdg_path(XdgDirKind::Config, "preferences/settings.json")
            .unwrap();
        assert!(
            cfg_path
                .to_string_lossy()
                .replace('\\', "/")
                .contains("ng-native-test/preferences/settings.json")
        );

        let traversal = fs_mgr.resolve_xdg_path(XdgDirKind::Config, "../etc/passwd");
        assert!(traversal.is_err());

        let tmp_file =
            env::temp_dir().join(format!("ng_native_fs_test_{}.json", std::process::id()));
        fs_mgr
            .write_text_atomic(&tmp_file, r#"{"favorites":[25]}"#)
            .unwrap();
        assert_eq!(
            fs_mgr.read_text(&tmp_file).unwrap(),
            r#"{"favorites":[25]}"#
        );

        fs_mgr.watch_file(&tmp_file).unwrap();
        assert_eq!(fs_mgr.poll_changed_paths().len(), 0);

        fs_mgr
            .write_text_atomic(&tmp_file, r#"{"favorites":[25,133]}"#)
            .unwrap();
        let changed = fs_mgr.poll_changed_paths();
        assert_eq!(changed, vec![tmp_file.clone()]);

        let _ = fs::remove_file(&tmp_file);
    }

    #[test]
    fn match_watched_path_returns_registered_key_not_event_spelling() {
        // `Path` equality ignores `.` components (and `/` vs `\` on Windows), so the OS event
        // path can be textually different from the registered key while still comparing equal.
        let dir = env::temp_dir().join(format!("ng_fs_match_key_{}", std::process::id()));
        let registered = dir.join("watched").join("demo.txt");
        let event_spelling = dir.join("watched").join(".").join("demo.txt");
        assert_eq!(registered, event_spelling);
        assert_ne!(registered.as_os_str(), event_spelling.as_os_str());

        let mut fs_mgr = NativeFsManager::new("ng-native-match-key");
        fs_mgr.watched_files.insert(
            registered.clone(),
            WatchedFileState {
                last_mtime: None,
                last_len: 0,
                pending_atomic_change: false,
                last_reported_at: None,
            },
        );

        let matched = fs_mgr.match_watched_path(&event_spelling).unwrap();
        assert_eq!(matched.as_os_str(), registered.as_os_str());
    }

    #[test]
    fn detects_external_atomic_rename_and_direct_write_via_watcher() {
        let watch_dir =
            env::temp_dir().join(format!("ng_fs_external_watch_{}", std::process::id()));
        fs::create_dir_all(&watch_dir).unwrap();
        let target = watch_dir.join("state.json");
        let staging = watch_dir.join("state.json.staging");
        fs::write(&target, r#"{"step":"v1"}"#).unwrap();

        let mut fs_mgr = NativeFsManager::new("ng-native-external-watch");
        fs_mgr.watch_file(&target).unwrap();
        assert_eq!(fs_mgr.poll_changed_paths(), Vec::<PathBuf>::new());

        // External atomic swap (staging write + rename over watched target)
        fs::write(&staging, r#"{"step":"v2-renamed-payload"}"#).unwrap();
        fs::rename(&staging, &target).unwrap();
        assert_eq!(fs_mgr.poll_changed_paths(), vec![target.clone()]);

        // Re-armed file watch must still catch direct writes on the new inode
        fs::write(&target, r#"{"step":"v3-direct-write-after-rename"}"#).unwrap();
        assert_eq!(fs_mgr.poll_changed_paths(), vec![target.clone()]);
        assert_eq!(fs_mgr.poll_changed_paths(), Vec::<PathBuf>::new());

        let _ = fs::remove_dir_all(&watch_dir);
    }
}
