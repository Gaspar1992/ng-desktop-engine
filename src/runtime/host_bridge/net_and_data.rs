use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::desktop::fs_watcher::XdgDirKind;
use crate::desktop::http_codec::{
    escape_json, extract_json_bool, extract_json_raw_value, extract_json_string,
    extract_json_string_array, extract_json_u64,
};
use crate::desktop::http_native::NativeHttpEngine;
use crate::desktop::http_stream::{HttpStreamRequest, execute_http_stream};
use crate::desktop::sqlite_sys::{NativeSqliteDatabase, SqlParam, parse_json_params};

use super::super::server_worker::is_local_api_url;
use super::io_pool::EventLoopWaker;
use super::{HostBridge, HostEvent};

const STREAM_JOB_BIT: u64 = 1_u64 << 63;

impl HostBridge {
    pub(super) fn handle_server_resolve(&self, req_json: &str) -> String {
        let Some(request_id) = extract_json_u64(req_json, "requestId") else {
            return Self::err_json("Missing requestId for serverResolve");
        };
        let Some(response_json) = extract_json_raw_value(req_json, "response") else {
            return Self::err_json("Missing response payload for serverResolve");
        };
        let Ok(guard) = self.server_resolve.lock() else {
            return Self::err_json("Server resolve lock poisoned");
        };
        let Some(slot) = guard.as_ref() else {
            return Self::err_json("No server resolve slot attached");
        };
        if let Ok(mut pending) = slot.0.lock() {
            *pending = Some((request_id, response_json));
            slot.1.notify_one();
        }
        String::from(r#"{"ok":true}"#)
    }

    pub(super) fn allows_network_url(&self, url: &str) -> bool {
        self.permissions.allows_network_url(url)
    }

    pub(super) fn handle_http_sync(&self, req_json: &str) -> String {
        let payload =
            extract_json_raw_value(req_json, "request").unwrap_or_else(|| req_json.to_string());
        let target_url = extract_json_string(&payload, "url")
            .or_else(|| extract_json_string(req_json, "url"))
            .unwrap_or_default();
        if !self.allows_network_url(&target_url) {
            return String::from(
                r#"{"status":403,"statusText":"Forbidden","body":"Permission denied: network","headers":{},"transport":"host-denied","callKind":"json","cached":false}"#,
            );
        }
        NativeHttpEngine::execute_bridge_detached(&self.http_engine, &payload)
    }

    pub(super) fn handle_http_async(&self, req_json: &str) -> String {
        let Some(callback_id) = extract_json_u64(req_json, "callbackId") else {
            return Self::err_json("Missing callbackId for httpAsync");
        };
        let payload =
            extract_json_raw_value(req_json, "request").unwrap_or_else(|| req_json.to_string());
        let target_url = extract_json_string(&payload, "url")
            .or_else(|| extract_json_string(req_json, "url"))
            .unwrap_or_default();

        if is_local_api_url(&target_url)
            && let Ok(guard) = self.server_worker.lock()
            && let Some(worker) = guard.as_ref().cloned()
        {
            drop(guard);
            if let Err(err) =
                worker.dispatch_async(payload, callback_id, Arc::clone(&self.async_completions))
            {
                return Self::err_json(&err);
            }
            return String::from(r#"{"ok":true,"queued":true,"localServer":true}"#);
        }

        if !self.allows_network_url(&target_url) {
            Self::push_completion(
                &self.async_completions,
                callback_id,
                r#"{"status":403,"statusText":"Forbidden","body":"Permission denied: network","headers":{},"transport":"host-denied","callKind":"json","cached":false}"#.to_string(),
            );
            return String::from(r#"{"ok":true,"queued":true,"denied":true}"#);
        }

        let engine = Arc::clone(&self.http_engine);
        let completions = Arc::clone(&self.async_completions);
        let waker = Arc::clone(&self.waker);
        self.io_pool
            .submit_cancellable(callback_id, move |cancelled| {
                if cancelled.load(Ordering::SeqCst) {
                    return;
                }
                let result_json = NativeHttpEngine::execute_bridge_detached(&engine, &payload);
                if !cancelled.load(Ordering::SeqCst) {
                    Self::push_completion(&completions, callback_id, result_json);
                    waker.wake();
                }
            });
        String::from(r#"{"ok":true,"queued":true}"#)
    }

    pub(super) fn handle_http_cancel(&self, req_json: &str) -> String {
        let Some(callback_id) = extract_json_u64(req_json, "callbackId") else {
            return Self::err_json("Missing callbackId for httpCancel");
        };
        let cancelled = self.io_pool.cancel(callback_id);
        format!(r#"{{"ok":true,"cancelled":{cancelled}}}"#)
    }

    pub(super) fn handle_http_stream_start(&self, req_json: &str) -> String {
        let url = extract_json_string(req_json, "url").unwrap_or_default();
        if !self.allows_network_url(&url) {
            return Self::err_json("Permission denied: network");
        }
        let dest_path = extract_json_string(req_json, "destPath").map(PathBuf::from);
        if let Some(ref path) = dest_path {
            if !self.has_permission(self.permissions.filesystem_xdg) {
                return Self::err_json("Permission denied: filesystem_xdg");
            }
            if !self.permissions.fs_allow_paths.is_empty() && !self.permissions.allows_fs_path(path)
            {
                return Self::err_json("Permission denied: fs_allow_paths");
            }
        }

        let method = extract_json_string(req_json, "method").unwrap_or_else(|| String::from("GET"));
        let body = extract_json_string(req_json, "body");
        let sse = extract_json_bool(req_json, "sse").unwrap_or(false);
        let mut headers = Vec::new();
        if let Some(headers_raw) = extract_json_raw_value(req_json, "headers")
            && let Ok(crate::desktop::json::JsonValue::Object(map)) =
                crate::desktop::json::parse_json(&headers_raw)
        {
            for (k, v) in map {
                if let Some(s) = v.as_str() {
                    headers.push((k, s.to_string()));
                }
            }
        }

        let stream_id = self.next_stream_id.fetch_add(1, Ordering::Relaxed);
        let job_id = stream_id | STREAM_JOB_BIT;
        let stream_req = HttpStreamRequest {
            stream_id,
            method,
            url,
            headers,
            body,
            sse,
            dest_path,
        };
        let host_events = Arc::clone(&self.pending_host_events);
        let waker = Arc::clone(&self.waker);
        if !self.io_pool.submit_stream(job_id, move |cancel_flag| {
            execute_http_stream(&stream_req, &cancel_flag, |payload_json| {
                if let Ok(mut queue) = host_events.lock() {
                    queue.push(HostEvent {
                        event_name: String::from("http-stream-event"),
                        payload_json,
                    });
                }
                waker.wake();
            });
        }) {
            return Self::err_json("Too many concurrent streams");
        }

        format!(r#"{{"ok":true,"streamId":{stream_id}}}"#)
    }

    pub(super) fn handle_http_stream_cancel(&self, req_json: &str) -> String {
        let Some(stream_id) = extract_json_u64(req_json, "streamId") else {
            return Self::err_json("Missing streamId for httpStreamCancel");
        };
        let cancelled = self.io_pool.cancel(stream_id | STREAM_JOB_BIT);
        format!(r#"{{"ok":true,"cancelled":{cancelled}}}"#)
    }

    pub(super) fn handle_ws_connect(&self, req_json: &str) -> String {
        let url = extract_json_string(req_json, "url").unwrap_or_default();
        if !self.allows_network_url(&url) {
            return Self::err_json("Permission denied: network");
        }
        let protocols = extract_json_string_array(req_json, "protocols");
        let host_events = Arc::clone(&self.pending_host_events);
        let waker = Arc::clone(&self.waker);
        let on_event: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |payload_json| {
            if let Ok(mut queue) = host_events.lock() {
                queue.push(HostEvent {
                    event_name: String::from("ws-event"),
                    payload_json,
                });
            }
            waker.wake();
        });

        match self.websockets.connect(&url, &protocols, on_event) {
            Ok(socket_id) => format!(r#"{{"ok":true,"socketId":{socket_id}}}"#),
            Err(err) => Self::err_json(&err),
        }
    }

    pub(super) fn handle_ws_send(&self, req_json: &str) -> String {
        let Some(socket_id) = extract_json_u64(req_json, "socketId") else {
            return Self::err_json("Missing socketId for wsSend");
        };
        let data = extract_json_string(req_json, "data").unwrap_or_default();
        match self.websockets.send(socket_id, &data) {
            Ok(()) => String::from(r#"{"ok":true}"#),
            Err(err) => Self::err_json(&err),
        }
    }

    pub(super) fn handle_ws_close(&self, req_json: &str) -> String {
        let Some(socket_id) = extract_json_u64(req_json, "socketId") else {
            return Self::err_json("Missing socketId for wsClose");
        };
        let code = extract_json_u64(req_json, "code")
            .and_then(|v| u16::try_from(v).ok())
            .unwrap_or(1000);
        let reason = extract_json_string(req_json, "reason").unwrap_or_default();
        let closed = self.websockets.close(socket_id, code, &reason);
        format!(r#"{{"ok":true,"closed":{closed}}}"#)
    }

    pub(super) fn handle_http_batch_async(&self, req_json: &str) -> String {
        let Some(callback_id) = extract_json_u64(req_json, "callbackId") else {
            return Self::err_json("Missing callbackId for httpBatchAsync");
        };
        if !self.has_permission(self.permissions.network) {
            Self::push_completion(
                &self.async_completions,
                callback_id,
                r#"[{"status":403,"statusText":"Forbidden","body":"Permission denied: network","headers":{},"transport":"host-denied","callKind":"json","cached":false}]"#.to_string(),
            );
            return String::from(r#"{"ok":true,"queued":true,"denied":true}"#);
        }

        let Some(requests_json) = extract_json_raw_value(req_json, "requests") else {
            return Self::err_json("Missing requests array for httpBatchAsync");
        };
        let Ok(crate::desktop::json::JsonValue::Array(items)) =
            crate::desktop::json::parse_json(&requests_json)
        else {
            Self::push_completion(
                &self.async_completions,
                callback_id,
                r#"[{"status":400,"statusText":"Bad Request","body":"Invalid requests array for httpBatchAsync","headers":{},"transport":"host-denied","callKind":"batch","cached":false}]"#.to_string(),
            );
            return String::from(
                r#"{"ok":false,"denied":true,"status":400,"error":"Invalid requests array for httpBatchAsync"}"#,
            );
        };
        for item in &items {
            let Some(url) = item.get_str("url").map(str::trim).filter(|u| !u.is_empty()) else {
                Self::push_completion(
                    &self.async_completions,
                    callback_id,
                    r#"[{"status":400,"statusText":"Bad Request","body":"Each httpBatchAsync item must include a valid string url","headers":{},"transport":"host-denied","callKind":"batch","cached":false}]"#.to_string(),
                );
                return String::from(
                    r#"{"ok":false,"denied":true,"status":400,"error":"Each httpBatchAsync item must include a valid string url"}"#,
                );
            };
            if !self.allows_network_url(url) {
                Self::push_completion(
                    &self.async_completions,
                    callback_id,
                    r#"[{"status":403,"statusText":"Forbidden","body":"Permission denied: network host","headers":{},"transport":"host-denied","callKind":"json","cached":false}]"#.to_string(),
                );
                return String::from(r#"{"ok":true,"queued":true,"denied":true}"#);
            }
        }
        let engine = Arc::clone(&self.http_engine);
        let completions = Arc::clone(&self.async_completions);
        self.io_pool.submit(move || {
            let result_json = NativeHttpEngine::execute_bridge_detached(&engine, &requests_json);
            Self::push_completion(&completions, callback_id, result_json);
        });
        String::from(r#"{"ok":true,"queued":true}"#)
    }

    pub(super) fn handle_download_image_async(&self, req_json: &str) -> String {
        let callback_id = extract_json_u64(req_json, "callbackId");
        if !self.has_permission(self.permissions.network) {
            if let Some(cb) = callback_id {
                Self::push_completion(
                    &self.async_completions,
                    cb,
                    String::from(r#"{"ok":false,"path":"","error":"Permission denied: network"}"#),
                );
                return String::from(
                    r#"{"ok":false,"cached":false,"queued":true,"denied":true,"error":"Permission denied: network"}"#,
                );
            }
            return String::from(
                r#"{"ok":false,"cached":false,"denied":true,"error":"Permission denied: network"}"#,
            );
        }

        let url = extract_json_string(req_json, "url")
            .or_else(|| extract_json_string(req_json, "src"))
            .unwrap_or_default();
        if !self.allows_network_url(&url) {
            if let Some(cb) = callback_id {
                Self::push_completion(
                    &self.async_completions,
                    cb,
                    String::from(r#"{"ok":false,"path":"","error":"Permission denied: network"}"#),
                );
                return String::from(
                    r#"{"ok":false,"cached":false,"queued":true,"denied":true,"error":"Permission denied: network"}"#,
                );
            }
            return String::from(
                r#"{"ok":false,"cached":false,"denied":true,"error":"Permission denied: network"}"#,
            );
        }
        let trimmed = url.trim();
        if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            return String::from(
                r#"{"ok":false,"cached":false,"path":"","error":"Blocked unsafe image URL scheme"}"#,
            );
        }

        let width = extract_json_u64(req_json, "width").and_then(|v| u32::try_from(v).ok());
        let resolved = self
            .system_env
            .lock()
            .map_or_else(|_| url.clone(), |env| env.resolve_image_asset(&url, width));
        let clean_path = resolved.split('?').next().unwrap_or(&resolved).to_string();
        let dest = PathBuf::from(&clean_path);
        if fs::metadata(&dest).is_ok_and(|meta| meta.len() > 0) {
            return format!(
                r#"{{"ok":true,"cached":true,"path":"{}"}}"#,
                escape_json(&clean_path)
            );
        }

        let Some(callback_id) = callback_id else {
            return format!(
                r#"{{"ok":false,"cached":false,"path":"{}","error":"Missing callbackId"}}"#,
                escape_json(&clean_path)
            );
        };

        let (max_conn, timeout_ms) = self.http_engine.lock().map_or((24_u16, 15_000_u32), |eng| {
            let cfg = eng.config();
            (cfg.max_parallel_connections, cfg.timeout_ms)
        });
        let permissions = self.permissions.clone();
        let completions = Arc::clone(&self.async_completions);
        self.io_pool.submit(move || {
            let trimmed = url.trim();
            let downloaded = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                let pairs = [(trimmed.to_string(), dest)];
                NativeHttpEngine::download_files_parallel_with(
                    max_conn,
                    timeout_ms,
                    &permissions,
                    &pairs,
                )
                .into_iter()
                .next()
                .unwrap_or(false)
            } else {
                false
            };
            let payload = if downloaded {
                format!(r#"{{"ok":true,"path":"{}"}}"#, escape_json(&clean_path))
            } else {
                format!(
                    r#"{{"ok":false,"path":"{}","error":"Image download failed"}}"#,
                    escape_json(&clean_path)
                )
            };
            Self::push_completion(&completions, callback_id, payload);
        });
        String::from(r#"{"ok":true,"cached":false,"queued":true}"#)
    }

    fn parse_sqlite_params(req_json: &str) -> Result<Vec<SqlParam>, String> {
        extract_json_raw_value(req_json, "params")
            .map_or_else(|| Ok(Vec::new()), |raw| parse_json_params(&raw))
    }

    pub(super) fn handle_sqlite(&self, action: &str, req_json: &str) -> String {
        if !self.has_permission(self.permissions.sqlite) {
            return Self::err_json("Permission denied: sqlite");
        }
        match action {
            "sqliteExecute" => {
                let sql = extract_json_string(req_json, "sql").unwrap_or_default();
                let params = match Self::parse_sqlite_params(req_json) {
                    Ok(p) => p,
                    Err(e) => return Self::err_json(&e),
                };
                let Ok(mut db) = self.sqlite.lock() else {
                    return Self::err_json("SQLite mutex poisoned");
                };
                match db.execute_params(&sql, &params) {
                    Ok(()) => String::from(r#"{"ok":true}"#),
                    Err(e) => Self::err_json(&e),
                }
            }
            "sqliteQuery" => {
                let sql = extract_json_string(req_json, "sql").unwrap_or_default();
                let params = match Self::parse_sqlite_params(req_json) {
                    Ok(p) => p,
                    Err(e) => {
                        return format!(
                            r#"{{"ok":false,"rows":[],"error":"{}"}}"#,
                            escape_json(&e)
                        );
                    }
                };
                let Ok(db) = self.sqlite.lock() else {
                    return String::from(
                        r#"{"ok":false,"rows":[],"error":"SQLite mutex poisoned"}"#,
                    );
                };
                match db.query_json_params(&sql, &params) {
                    Ok(rows_json) => format!(r#"{{"ok":true,"rows":{rows_json}}}"#),
                    Err(e) => {
                        format!(r#"{{"ok":false,"rows":[],"error":"{}"}}"#, escape_json(&e))
                    }
                }
            }
            "sqliteOpen" => self.handle_sqlite_open(req_json),
            _ => Self::err_json("Unsupported sqlite action"),
        }
    }

    pub(super) fn handle_sqlite_open(&self, req_json: &str) -> String {
        let rel_or_mem = extract_json_string(req_json, "path").unwrap_or_default();
        if rel_or_mem.trim() == ":memory:" {
            let Ok(mut db) = self.sqlite.lock() else {
                return Self::err_json("SQLite mutex poisoned");
            };
            *db = NativeSqliteDatabase::new_in_memory();
            return String::from(r#"{"ok":true,"path":":memory:"}"#);
        }
        if !self.has_permission(self.permissions.filesystem_xdg) {
            return Self::err_json("Permission denied: filesystem_xdg");
        }
        let resolved = {
            let Ok(fs_mgr) = self.fs_manager.lock() else {
                return Self::err_json("Filesystem mutex poisoned");
            };
            match fs_mgr.resolve_xdg_path(XdgDirKind::Data, &rel_or_mem) {
                Ok(p) => p,
                Err(e) => return Self::err_json(&e),
            }
        };
        if let Some(parent) = resolved.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let resolved_str = resolved.to_string_lossy().into_owned();
        let opened = NativeSqliteDatabase::open_path(&resolved_str);
        if let Some(err) = opened.open_error() {
            return Self::err_json(err);
        }
        let Ok(mut db) = self.sqlite.lock() else {
            return Self::err_json("SQLite mutex poisoned");
        };
        *db = opened;
        format!(r#"{{"ok":true,"path":"{}"}}"#, escape_json(&resolved_str))
    }

    pub(super) fn handle_filesystem(&self, action: &str, req_json: &str) -> String {
        if !self.has_permission(self.permissions.filesystem_xdg) {
            return Self::err_json("Permission denied: filesystem_xdg");
        }
        let Ok(mut fs_mgr) = self.fs_manager.lock() else {
            return Self::err_json("Filesystem mutex poisoned");
        };
        match action {
            "fsResolvePath" => {
                let kind_raw =
                    extract_json_string(req_json, "kind").unwrap_or_else(|| String::from("config"));
                let rel_path = extract_json_string(req_json, "relPath").unwrap_or_default();
                let kind = XdgDirKind::from_str_lossy(&kind_raw);
                match fs_mgr.resolve_xdg_path(kind, &rel_path) {
                    Ok(path) => format!(
                        r#"{{"ok":true,"path":"{}"}}"#,
                        escape_json(&path.to_string_lossy())
                    ),
                    Err(e) => Self::err_json(&e),
                }
            }
            "fsReadText" => {
                let path = extract_json_string(req_json, "path").unwrap_or_default();
                if Self::has_parent_dir(&path) {
                    return Self::err_json("Path traversal '..' is not allowed");
                }
                let candidate = Path::new(&path);
                if !fs_mgr.is_within_xdg_sandbox(candidate)
                    && !self.permissions.allows_fs_path(candidate)
                {
                    return Self::err_json("Permission denied: path is outside XDG sandbox");
                }
                match fs_mgr.read_text(candidate) {
                    Ok(content) => {
                        format!(r#"{{"ok":true,"content":"{}"}}"#, escape_json(&content))
                    }
                    Err(e) => format!(
                        r#"{{"ok":false,"content":null,"error":"{}"}}"#,
                        escape_json(&e)
                    ),
                }
            }
            "fsWriteText" => {
                let path = extract_json_string(req_json, "path").unwrap_or_default();
                if Self::has_parent_dir(&path) {
                    return Self::err_json("Path traversal '..' is not allowed");
                }
                let candidate = Path::new(&path);
                if !fs_mgr.is_within_xdg_sandbox(candidate)
                    && !self.permissions.allows_fs_path(candidate)
                {
                    return Self::err_json("Permission denied: path is outside XDG sandbox");
                }
                let content = extract_json_string(req_json, "content").unwrap_or_default();
                match fs_mgr.write_text_atomic(candidate, &content) {
                    Ok(()) => String::from(r#"{"ok":true}"#),
                    Err(e) => Self::err_json(&e),
                }
            }
            "fsWatchFile" => {
                let path = extract_json_string(req_json, "path").unwrap_or_default();
                if Self::has_parent_dir(&path) {
                    return Self::err_json("Path traversal '..' is not allowed");
                }
                let candidate = Path::new(&path);
                if !fs_mgr.is_within_xdg_sandbox(candidate)
                    && !self.permissions.allows_fs_path(candidate)
                {
                    return Self::err_json("Permission denied: path is outside XDG sandbox");
                }
                match fs_mgr.watch_file(candidate) {
                    Ok(()) => String::from(r#"{"ok":true}"#),
                    Err(e) => Self::err_json(&e),
                }
            }
            "fsPollChangedFiles" => {
                let changed = fs_mgr.poll_changed_paths();
                let encoded: Vec<String> = changed
                    .iter()
                    .map(|p| format!(r#""{}""#, escape_json(&p.to_string_lossy())))
                    .collect();
                format!(r#"{{"ok":true,"paths":[{}]}}"#, encoded.join(","))
            }
            _ => Self::err_json("Unsupported filesystem action"),
        }
    }

    /// Drains kernel-detected filesystem change paths for the runtime push loop.
    #[must_use]
    pub fn poll_fs_changed_paths(&self) -> Vec<String> {
        if !self.has_permission(self.permissions.filesystem_xdg) {
            return Vec::new();
        }
        let Ok(mut fs_mgr) = self.fs_manager.lock() else {
            return Vec::new();
        };
        fs_mgr
            .poll_changed_paths()
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }

    pub(super) fn handle_compute(&self, action: &str, req_json: &str) -> String {
        if !self.has_permission(self.permissions.compute_threads) {
            return Self::err_json("Permission denied: compute_threads");
        }
        match action {
            "computeFuzzyFilter" => {
                let items = extract_json_string_array(req_json, "items");
                let query = extract_json_string(req_json, "query").unwrap_or_default();
                let limit = extract_json_u64(req_json, "limit")
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(50);
                let matches = self.compute.fuzzy_filter_json(&items, &query, limit);
                format!(r#"{{"ok":true,"matches":{matches}}}"#)
            }
            "computeHash" => {
                let input = extract_json_string(req_json, "input").unwrap_or_default();
                let hash = self.compute.fnv1a_hex(&input);
                format!(r#"{{"ok":true,"hash":"{hash}"}}"#)
            }
            _ => Self::err_json("Unsupported compute action"),
        }
    }

    pub(super) fn handle_system_env(&self, req_json: &str) -> String {
        let Ok(mut env) = self.system_env.lock() else {
            return Self::err_json("SystemEnv mutex poisoned");
        };
        if let Some(online) = extract_json_bool(req_json, "online") {
            let metered = extract_json_bool(req_json, "metered").unwrap_or(false);
            env.set_network_status(online, metered);
        } else if extract_json_bool(req_json, "refresh").unwrap_or(false) {
            env.refresh_network();
        }
        let resolved_field = extract_json_string(req_json, "src").map_or_else(String::new, |src| {
            let width = extract_json_u64(req_json, "width").and_then(|v| u32::try_from(v).ok());
            let resolved = env.resolve_image_asset(&src, width);
            format!(r#","resolvedImage":"{}""#, escape_json(&resolved))
        });
        format!(
            r#"{{"ok":true,"appId":"{}","online":{},"metered":{},"connectivity":"{}","locale":"{}","timezone":"{}","cacheDir":"{}"{resolved_field}}}"#,
            escape_json(&self.app_id),
            env.is_online(),
            env.is_metered(),
            env.connectivity(),
            escape_json(env.locale()),
            escape_json(env.timezone()),
            escape_json(&env.cache_dir().to_string_lossy()),
        )
    }

    pub(super) fn handle_log_error(&self, req_json: &str) -> String {
        let message = extract_json_string(req_json, "message").unwrap_or_default();
        if let Ok(mut env) = self.system_env.lock() {
            env.log_error(&message);
        }
        String::from(r#"{"ok":true}"#)
    }
}

#[cfg(test)]
mod tests {
    use super::super::HostBridge;
    use crate::config::AppPermissions;
    use crate::desktop::DesktopServices;
    use crate::desktop::http_codec::extract_json_u64;
    use std::sync::Arc;

    #[test]
    fn net_and_data_handlers_enforce_permissions_and_compute_system_env() {
        let sandboxed =
            DesktopServices::with_app_config("com.example.sandbox", AppPermissions::default());
        let bridge = HostBridge::new(&sandboxed);
        assert_eq!(bridge.poll_fs_changed_paths(), Vec::<String>::new());

        let denied_compute = bridge.handle_compute("computeHash", r#"{"input":"abc"}"#);
        assert!(!denied_compute.contains(r#""ok":true"#));

        let env_res = bridge
            .handle_system_env(r#"{"online":true,"metered":false,"src":"icon.png","width":64}"#);
        assert!(env_res.contains(r#""ok":true"#));
        assert!(env_res.contains(r#""resolvedImage""#));

        let log_res = bridge.handle_log_error(r#"{"message":"non-fatal warning"}"#);
        assert!(log_res.contains(r#""ok":true"#));

        let perms = AppPermissions {
            compute_threads: true,
            ..AppPermissions::allow_all_sandboxed()
        };
        let with_compute = DesktopServices::with_app_config("com.example.compute", perms);
        let compute_bridge = HostBridge::new(&with_compute);
        let hash_res = compute_bridge.handle_compute("computeHash", r#"{"input":"hello"}"#);
        assert!(hash_res.contains(r#""ok":true"#));
        let fuzzy_res = compute_bridge.handle_compute(
            "computeFuzzyFilter",
            r#"{"items":["alpha","beta"],"query":"al","limit":5}"#,
        );
        assert!(fuzzy_res.contains("alpha"));
        let bad_action = compute_bridge.handle_compute("unknownOp", "{}");
        assert!(bad_action.contains("Unsupported compute action"));
    }

    fn spawn_loopback_ws_echo_server() -> (u16, std::thread::JoinHandle<()>) {
        use crate::desktop::websocket::compute_ws_accept;
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let echo_listener = TcpListener::bind("127.0.0.1:0").expect("bind echo server");
        let echo_port = echo_listener.local_addr().expect("echo addr").port();
        let echo_server = std::thread::spawn(move || {
            let (mut conn, _) = echo_listener.accept().expect("accept echo");
            let mut req_buf = [0_u8; 1024];
            let n = conn.read(&mut req_buf).expect("read echo handshake");
            let req_text = String::from_utf8_lossy(&req_buf[..n]);
            let key = req_text
                .lines()
                .find_map(|line| {
                    line.split_once(':').and_then(|(k, v)| {
                        k.trim()
                            .eq_ignore_ascii_case("sec-websocket-key")
                            .then(|| v.trim().to_string())
                    })
                })
                .expect("sec-websocket-key");
            let accept = compute_ws_accept(&key);
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            conn.write_all(resp.as_bytes()).expect("write 101");

            let mut hdr = [0_u8; 2];
            conn.read_exact(&mut hdr).expect("read hdr");
            let len = usize::from(hdr[1] & 0x7F);
            let mut mask = [0_u8; 4];
            conn.read_exact(&mut mask).expect("read mask");
            let mut payload = vec![0_u8; len];
            conn.read_exact(&mut payload).expect("read payload");
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= mask[i % 4];
            }
            let mut reply = Vec::with_capacity(2 + payload.len());
            reply.push(0x81);
            reply.push(u8::try_from(payload.len()).expect("len"));
            reply.extend_from_slice(&payload);
            conn.write_all(&reply).expect("write echo");

            let mut close_buf = [0_u8; 64];
            let _ = conn.read(&mut close_buf);
        });
        (echo_port, echo_server)
    }

    #[test]
    fn ws_connect_is_non_blocking_for_stalled_server_and_allows_concurrent_ws_send() {
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread;
        use std::time::{Duration, Instant};

        let (echo_port, echo_server) = spawn_loopback_ws_echo_server();

        // Stalled server that accepts TCP and sleeps without replying.
        let stalled_listener = TcpListener::bind("127.0.0.1:0").expect("bind stalled server");
        let stalled_port = stalled_listener.local_addr().expect("stalled addr").port();
        let stop_stalled = Arc::new(AtomicBool::new(false));
        let stop_stalled_clone = Arc::clone(&stop_stalled);
        let stalled_server = thread::spawn(move || {
            let (conn, _) = stalled_listener.accept().expect("accept stalled");
            while !stop_stalled_clone.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(20));
            }
            drop(conn);
        });

        let desktop = DesktopServices::with_app_config(
            "com.example.ws.nonblocking",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&desktop);

        // Open the working socket and wait for its open event.
        let open_res = bridge.handle_service_call(&format!(
            r#"{{"action":"wsConnect","url":"ws://127.0.0.1:{echo_port}/echo"}}"#
        ));
        assert!(open_res.contains(r#""ok":true"#), "{open_res}");
        let echo_id = extract_json_u64(&open_res, "socketId").expect("echo socketId");

        let mut opened = false;
        for _ in 0..40 {
            let events = bridge.drain_host_events();
            if events
                .iter()
                .any(|e| e.event_name == "ws-event" && e.payload_json.contains(r#""kind":"open""#))
            {
                opened = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(opened, "expected echo socket to emit open event");

        // Now connect to the stalled server: must return in < 50ms.
        let connect_started = Instant::now();
        let stalled_res = bridge.handle_service_call(&format!(
            r#"{{"action":"wsConnect","url":"ws://127.0.0.1:{stalled_port}/stalled"}}"#
        ));
        let connect_elapsed = connect_started.elapsed();
        assert!(stalled_res.contains(r#""ok":true"#), "{stalled_res}");
        assert!(
            connect_elapsed < Duration::from_millis(50),
            "wsConnect to stalled server took {connect_elapsed:?}, expected < 50ms"
        );
        let stalled_id = extract_json_u64(&stalled_res, "socketId").expect("stalled socketId");

        // Sending on the already-open echo socket must complete immediately while the other socket is stalled.
        let send_started = Instant::now();
        let send_res = bridge.handle_service_call(&format!(
            r#"{{"action":"wsSend","socketId":{echo_id},"data":"hello-concurrent"}}"#
        ));
        let send_elapsed = send_started.elapsed();
        assert!(send_res.contains(r#""ok":true"#), "{send_res}");
        assert!(
            send_elapsed < Duration::from_millis(50),
            "wsSend on open socket stalled for {send_elapsed:?}"
        );

        let mut echoed = false;
        for _ in 0..40 {
            let events = bridge.drain_host_events();
            if events
                .iter()
                .any(|e| e.event_name == "ws-event" && e.payload_json.contains("hello-concurrent"))
            {
                echoed = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(echoed, "expected echoed message on open socket");

        // Close both sockets cleanly without blocking.
        let _ = bridge.handle_service_call(&format!(
            r#"{{"action":"wsClose","socketId":{stalled_id},"code":1000,"reason":"cancel"}}"#
        ));
        let _ = bridge.handle_service_call(&format!(
            r#"{{"action":"wsClose","socketId":{echo_id},"code":1000,"reason":"done"}}"#
        ));
        stop_stalled.store(true, Ordering::SeqCst);
        // Ensure stalled server unblocks even if close raced ahead of TCP connect.
        let _ = std::net::TcpStream::connect(("127.0.0.1", stalled_port));
        stalled_server.join().expect("stalled server join");
        echo_server.join().expect("echo server join");
    }

    #[test]
    fn ws_connect_500ms_delayed_handshake_returns_immediately() {
        use crate::desktop::websocket::compute_ws_accept;
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::thread;
        use std::time::{Duration, Instant};

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("addr").port();
        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().expect("accept");
            let mut req_buf = [0_u8; 1024];
            let n = conn.read(&mut req_buf).expect("read handshake");
            let req_text = String::from_utf8_lossy(&req_buf[..n]);
            let key = req_text
                .lines()
                .find_map(|line| {
                    line.split_once(':').and_then(|(k, v)| {
                        k.trim()
                            .eq_ignore_ascii_case("sec-websocket-key")
                            .then(|| v.trim().to_string())
                    })
                })
                .expect("sec-websocket-key");
            thread::sleep(Duration::from_millis(500));
            let accept = compute_ws_accept(&key);
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            let _ = conn.write_all(resp.as_bytes());
            let mut buf = [0_u8; 64];
            let _ = conn.read(&mut buf);
        });

        let desktop = DesktopServices::with_app_config(
            "com.example.ws.bench",
            AppPermissions::allow_all_sandboxed(),
        );
        let bridge = HostBridge::new(&desktop);
        let req = format!(r#"{{"action":"wsConnect","url":"ws://127.0.0.1:{port}/delayed"}}"#);
        let started = Instant::now();
        let res = bridge.handle_service_call(&req);
        let elapsed = started.elapsed();
        println!(
            "[BENCH] wsConnect main-thread latency (500ms server delay): {elapsed:?} (res={res})"
        );
        assert!(res.contains(r#""ok":true"#), "{res}");
        assert!(
            elapsed < Duration::from_millis(50),
            "wsConnect should not block on 500ms server handshake delay (took {elapsed:?})"
        );
        let socket_id = extract_json_u64(&res, "socketId").expect("socketId");

        // Wait for the delayed handshake to complete and emit `open`.
        let mut opened = false;
        for _ in 0..80 {
            let events = bridge.drain_host_events();
            if events
                .iter()
                .any(|e| e.event_name == "ws-event" && e.payload_json.contains(r#""kind":"open""#))
            {
                opened = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(opened, "expected delayed handshake to emit open event");

        let _ = bridge.handle_service_call(&format!(
            r#"{{"action":"wsClose","socketId":{socket_id},"code":1000,"reason":"done"}}"#
        ));
        server.join().expect("server join");
    }

    fn spawn_allowlist_test_servers() -> (
        u16,
        u16,
        Arc<std::sync::atomic::AtomicUsize>,
        Arc<std::sync::atomic::AtomicBool>,
        std::thread::JoinHandle<()>,
        std::thread::JoinHandle<()>,
    ) {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        let disallowed_listener = TcpListener::bind("127.0.0.1:0").expect("bind disallowed");
        let disallowed_port = disallowed_listener.local_addr().unwrap().port();
        disallowed_listener.set_nonblocking(true).unwrap();
        let disallowed_hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));

        let d_hits = Arc::clone(&disallowed_hits);
        let d_stop = Arc::clone(&stop);
        let disallowed_thread = std::thread::spawn(move || {
            while !d_stop.load(Ordering::SeqCst) {
                if let Ok((mut stream, _)) = disallowed_listener.accept() {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    d_hits.fetch_add(1, Ordering::SeqCst);
                    let mut buf = [0u8; 512];
                    let _ = stream.read(&mut buf);
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nLEAKED",
                    );
                    let _ = stream.flush();
                    let _ = stream.shutdown(std::net::Shutdown::Write);
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });

        let allowed_listener = TcpListener::bind("127.0.0.1:0").expect("bind allowed");
        let allowed_port = allowed_listener.local_addr().unwrap().port();
        allowed_listener.set_nonblocking(true).unwrap();
        let a_stop = Arc::clone(&stop);
        let allowed_thread = std::thread::spawn(move || {
            while !a_stop.load(Ordering::SeqCst) {
                if let Ok((mut stream, _)) = allowed_listener.accept() {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    let mut buf = [0u8; 1024];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let path = req
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let resp = if path == "/redir-to-disallowed" {
                        format!(
                            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{disallowed_port}/v4\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                    } else {
                        String::from(
                            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                        )
                    };
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                    let _ = stream.shutdown(std::net::Shutdown::Write);
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });

        (
            allowed_port,
            disallowed_port,
            disallowed_hits,
            stop,
            allowed_thread,
            disallowed_thread,
        )
    }

    #[test]
    fn http_batch_async_fails_closed_on_malformed_and_disallowed_payloads() {
        let perms = AppPermissions {
            network: true,
            network_allow_hosts: vec![String::from("127.0.0.1:8080")],
            ..AppPermissions::minimal()
        };
        let desktop = DesktopServices::with_app_config("com.example.allowlist", perms);
        let bridge = HostBridge::new(&desktop);

        let non_array = bridge.handle_http_batch_async(
            r#"{"action":"httpBatchAsync","callbackId":11,"requests":{"kind":"batch","items":[{"method":"GET","url":"http://127.0.0.1:9999/v3"}]}}"#,
        );
        assert!(non_array.contains(r#""denied":true"#), "{non_array}");
        assert!(non_array.contains(r#""status":400"#), "{non_array}");

        let malformed = bridge.handle_http_batch_async(
            r#"{"action":"httpBatchAsync","callbackId":12,"requests":not-json}"#,
        );
        assert!(malformed.contains(r#""ok":false"#), "{malformed}");

        let missing_url = bridge.handle_http_batch_async(
            r#"{"action":"httpBatchAsync","callbackId":13,"requests":[{"method":"GET"}]}"#,
        );
        assert!(missing_url.contains(r#""status":400"#), "{missing_url}");

        let disallowed_item = bridge.handle_http_batch_async(
            r#"{"action":"httpBatchAsync","callbackId":14,"requests":[{"method":"GET","url":"http://127.0.0.1:9999/v3"}]}"#,
        );
        assert!(
            disallowed_item.contains(r#""denied":true"#),
            "{disallowed_item}"
        );
    }

    #[test]
    fn headless_runtime_blocks_all_four_allowlist_bypass_vectors() {
        use crate::engine::RenderEngine;
        use crate::platforms::HeadlessBackend;
        use crate::runtime::{AnyJsEngine, JsRuntime, QuickJsEngine};
        use std::sync::atomic::Ordering;

        let (
            allowed_port,
            disallowed_port,
            disallowed_hits,
            stop,
            allowed_thread,
            disallowed_thread,
        ) = spawn_allowlist_test_servers();

        let rt_desktop = DesktopServices::with_app_config(
            "com.example.headless.allowlist",
            AppPermissions {
                network: true,
                network_allow_hosts: vec![format!("127.0.0.1:{allowed_port}")],
                ..AppPermissions::minimal()
            },
        );
        let mut rt = JsRuntime::with_engine_and_desktop(
            AnyJsEngine::QuickJs(QuickJsEngine::new()),
            rt_desktop,
        );
        let script = format!(
            r#"
            const r1 = JSON.parse(__NG_NATIVE_HOST_HTTP__(JSON.stringify({{
                method: "GET",
                url: "http://127.0.0.1:{disallowed_port}/v1"
            }})));
            const r2 = JSON.parse(__NG_NATIVE_HOST_SERVICE__(JSON.stringify({{
                action: "httpSync",
                request: {{
                    kind: "batch",
                    url: "http://127.0.0.1:{allowed_port}/decoy",
                    requests: [{{ method: "GET", url: "http://127.0.0.1:{disallowed_port}/v2" }}]
                }}
            }})));
            const r3 = JSON.parse(__NG_NATIVE_HOST_SERVICE__(JSON.stringify({{
                action: "httpBatchAsync",
                callbackId: 99,
                requests: {{
                    kind: "batch",
                    items: [{{ method: "GET", url: "http://127.0.0.1:{disallowed_port}/v3" }}]
                }}
            }})));
            const r4 = JSON.parse(__NG_NATIVE_HOST_SERVICE__(JSON.stringify({{
                action: "httpSync",
                request: {{
                    method: "GET",
                    url: "http://127.0.0.1:{allowed_port}/redir-to-disallowed"
                }}
            }})));
            JSON.stringify({{
                v1: r1.status,
                v2: Array.isArray(r2) ? r2[0].status : r2.status,
                v3Denied: Boolean(r3.denied) && (r3.status === 400 || r3.status === 403),
                v4: r4.status
            }})
            "#
        );
        let mut render_engine = RenderEngine::new(HeadlessBackend::new());
        let eval_out = rt
            .eval_js(&mut render_engine, &script)
            .expect("headless JS eval");
        assert!(eval_out.contains(r#""v1":403"#), "{eval_out}");
        assert!(eval_out.contains(r#""v2":403"#), "{eval_out}");
        assert!(eval_out.contains(r#""v3Denied":true"#), "{eval_out}");
        if crate::desktop::net::http_native::has_live_outbound_http_transport() {
            assert!(eval_out.contains(r#""v4":403"#), "{eval_out}");
        } else {
            assert!(
                eval_out.contains(r#""v4":403"#) || eval_out.contains(r#""v4":500"#),
                "{eval_out}"
            );
        }

        stop.store(true, Ordering::SeqCst);
        let _ = allowed_thread.join();
        let _ = disallowed_thread.join();

        assert_eq!(
            disallowed_hits.load(Ordering::SeqCst),
            0,
            "Zero requests may reach the disallowed local listener across all 4 vectors"
        );
    }
}
