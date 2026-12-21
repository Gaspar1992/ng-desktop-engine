use super::http_codec::{
    encode_config_json, encode_response_json, extract_json_bool, extract_json_string,
    extract_json_u64, parse_bridge_batch, parse_bridge_request,
};
use super::url::ParsedUrl;
use crate::config::AppPermissions;
use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const MAX_HTTP_HISTORY: usize = 256;
const MAX_RESPONSE_CACHE_ENTRIES: usize = 256;
const MAX_REDIRECT_HOPS: usize = 5;
static BATCH_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn default_reason_phrase(status: u16) -> String {
    match status {
        200 => String::from("OK"),
        201 => String::from("Created"),
        204 => String::from("No Content"),
        400 => String::from("Bad Request"),
        401 => String::from("Unauthorized"),
        403 => String::from("Forbidden"),
        404 => String::from("Not Found"),
        500 => String::from("Internal Server Error"),
        _ if status < 400 => String::from("OK"),
        _ => String::from("Error"),
    }
}

/// Native host HTTP transport stack selected per target operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsHttpPlatform {
    LinuxLibsoup,
    MacOsUrlSession,
    WindowsWinHttp,
}

impl OsHttpPlatform {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOsUrlSession
        } else if cfg!(target_os = "windows") {
            Self::WindowsWinHttp
        } else {
            Self::LinuxLibsoup
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxLibsoup => "linux-libsoup-3.0",
            Self::MacOsUrlSession => "macos-nsurlsession",
            Self::WindowsWinHttp => "windows-winhttp",
        }
    }
}

/// Logical call classification enabling optimal transport routing and caching per request type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeHttpCallKind {
    JsonApi,
    GraphQl,
    BinaryAsset,
    BatchParallel,
    TextStream,
}

impl NativeHttpCallKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::JsonApi => "json",
            Self::GraphQl => "graphql",
            Self::BinaryAsset => "asset",
            Self::BatchParallel => "batch",
            Self::TextStream => "text",
        }
    }

    pub fn detect(
        method: &str,
        url: &str,
        explicit: Option<&str>,
        response_type: Option<&str>,
    ) -> Self {
        if let Some(kind) = explicit {
            match kind.trim().to_ascii_lowercase().as_str() {
                "graphql" => return Self::GraphQl,
                "asset" | "binary" => return Self::BinaryAsset,
                "batch" => return Self::BatchParallel,
                "text" => return Self::TextStream,
                "json" => return Self::JsonApi,
                _ => {}
            }
        }
        if let Some(rt) = response_type {
            match rt.trim().to_ascii_lowercase().as_str() {
                "arraybuffer" | "blob" => return Self::BinaryAsset,
                "text" => return Self::TextStream,
                _ => {}
            }
        }
        let clean_url = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
        if clean_url.contains("graphql") && method.trim().eq_ignore_ascii_case("POST") {
            return Self::GraphQl;
        }
        if [".png", ".jpg", ".jpeg", ".webp", ".svg", ".ico", ".bin"]
            .iter()
            .any(|ext| clean_url.ends_with(ext))
        {
            return Self::BinaryAsset;
        }
        if [".txt", ".html", ".css", ".xml", ".csv"]
            .iter()
            .any(|ext| clean_url.ends_with(ext))
        {
            return Self::TextStream;
        }
        Self::JsonApi
    }
}

/// Engine HTTP configuration translated directly from Angular's `provideHttpClient(...)` features.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeHttpConfig {
    pub use_fetch_transport: bool,
    pub interceptors_enabled: bool,
    pub xsrf_enabled: bool,
    pub xsrf_cookie_name: String,
    pub xsrf_header_name: String,
    pub xsrf_token_value: String,
    pub jsonp_enabled: bool,
    pub requests_via_parent: bool,
    pub max_parallel_connections: u16,
    pub cache_enabled: bool,
    pub timeout_ms: u32,
}

impl Default for NativeHttpConfig {
    fn default() -> Self {
        Self {
            use_fetch_transport: true,
            interceptors_enabled: true,
            xsrf_enabled: true,
            xsrf_cookie_name: String::from("XSRF-TOKEN"),
            xsrf_header_name: String::from("X-XSRF-TOKEN"),
            xsrf_token_value: String::new(),
            jsonp_enabled: false,
            requests_via_parent: false,
            max_parallel_connections: 24,
            cache_enabled: true,
            timeout_ms: 15_000,
        }
    }
}

/// Native HTTP request dispatched by `@ng-desktop/http` or internal desktop services.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeHttpRequest {
    pub method: String,
    pub url: String,
    pub body: Option<String>,
    pub headers: HashMap<String, String>,
    pub call_kind: NativeHttpCallKind,
    pub response_type: String,
    pub with_credentials: bool,
}

impl NativeHttpRequest {
    pub fn new(method: impl Into<String>, url: impl Into<String>) -> Self {
        let method = method.into();
        let url = url.into();
        let call_kind = NativeHttpCallKind::detect(&method, &url, None, None);
        Self {
            method,
            url,
            body: None,
            headers: HashMap::new(),
            call_kind,
            response_type: String::from("json"),
            with_credentials: false,
        }
    }
}

/// Native HTTP response returned to `@ng-desktop/http` (`HttpClient`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeHttpResponse {
    pub status: u16,
    pub status_text: String,
    pub body: String,
    pub headers: HashMap<String, String>,
    pub transport: String,
    pub call_kind: NativeHttpCallKind,
    pub cached: bool,
}

/// OS-native & call-type-aware HTTP engine combining persistent `libsoup-3.0` (`SoupSession`),
/// HTTP/2 parallel batch transfers, XSRF header enforcement, and in-memory GET caching.
pub struct NativeHttpEngine {
    platform: OsHttpPlatform,
    config: NativeHttpConfig,
    permissions: AppPermissions,
    http_routes: HashMap<String, NativeHttpResponse>,
    response_cache: HashMap<String, NativeHttpResponse>,
    cache_order: VecDeque<String>,
    http_history: Vec<NativeHttpRequest>,
}

impl Default for NativeHttpEngine {
    fn default() -> Self {
        Self::new()
    }
}

enum PreparedHttpOutcome {
    Immediate(NativeHttpResponse),
    Outbound {
        cache_key: Option<String>,
        request: NativeHttpRequest,
        timeout_ms: u32,
        platform: OsHttpPlatform,
        permissions: AppPermissions,
    },
}

struct BatchExecutionPlan {
    results: Vec<Option<NativeHttpResponse>>,
    pending_gets: Vec<(usize, String, NativeHttpRequest)>,
    non_get_outbound: Vec<(usize, Option<String>, NativeHttpRequest)>,
    max_parallel_connections: u16,
    timeout_ms: u32,
    platform: OsHttpPlatform,
    permissions: AppPermissions,
}

impl NativeHttpEngine {
    pub fn new() -> Self {
        Self::with_permissions(AppPermissions::allow_all_sandboxed())
    }

    pub fn with_permissions(permissions: AppPermissions) -> Self {
        Self {
            platform: OsHttpPlatform::current(),
            config: NativeHttpConfig::default(),
            permissions,
            http_routes: HashMap::new(),
            response_cache: HashMap::new(),
            cache_order: VecDeque::new(),
            http_history: Vec::new(),
        }
    }

    pub const fn permissions(&self) -> &AppPermissions {
        &self.permissions
    }

    pub fn set_permissions(&mut self, permissions: AppPermissions) {
        self.permissions = permissions;
    }

    pub const fn platform(&self) -> OsHttpPlatform {
        self.platform
    }

    /// Returns whether the native HTTP transport driver is available (`ureq` is always compiled in).
    #[must_use]
    pub const fn is_os_http_driver_available(&self) -> bool {
        true
    }

    pub const fn config(&self) -> &NativeHttpConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: NativeHttpConfig) {
        self.config = config;
    }

    pub fn register_http_endpoint(&mut self, method: &str, url: &str, status: u16, body: &str) {
        let key = format!("{} {}", method.trim().to_ascii_uppercase(), url.trim());
        self.http_routes.insert(
            key,
            NativeHttpResponse {
                status,
                status_text: default_reason_phrase(status),
                body: String::from(body),
                headers: HashMap::new(),
                transport: String::from("mock-route"),
                call_kind: NativeHttpCallKind::detect(method, url, None, None),
                cached: false,
            },
        );
    }

    pub fn http_history(&self) -> &[NativeHttpRequest] {
        &self.http_history
    }

    fn record_history(&mut self, req: NativeHttpRequest) {
        if self.http_history.len() >= MAX_HTTP_HISTORY {
            self.http_history.remove(0);
        }
        self.http_history.push(req);
    }

    fn base_route_key(req: &NativeHttpRequest) -> String {
        format!(
            "{} {}",
            req.method.trim().to_ascii_uppercase(),
            req.url.trim()
        )
    }

    fn cache_key_for(req: &NativeHttpRequest) -> String {
        let base = Self::base_route_key(req);
        let mut auth_headers: Vec<(&str, &str)> = req
            .headers
            .iter()
            .filter_map(|(k, v)| {
                let lower = k.trim().to_ascii_lowercase();
                if lower == "authorization" || lower == "cookie" {
                    Some((k.as_str(), v.as_str()))
                } else {
                    None
                }
            })
            .collect();
        if auth_headers.is_empty() {
            return base;
        }
        auth_headers.sort_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.cmp(b.1)));
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for (k, v) in auth_headers {
            for b in k.to_ascii_lowercase().as_bytes() {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            hash ^= u64::from(b':');
            hash = hash.wrapping_mul(0x0100_0000_01b3);
            for b in v.as_bytes() {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            hash ^= u64::from(b';');
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        let mut keyed = base;
        let _ = write!(keyed, "|auth={hash:016x}");
        keyed
    }

    fn cache_get(&mut self, key: &str) -> Option<NativeHttpResponse> {
        let mut hit = self.response_cache.get(key)?.clone();
        if let Some(pos) = self.cache_order.iter().position(|k| k == key) {
            self.cache_order.remove(pos);
        }
        self.cache_order.push_back(key.to_string());
        hit.cached = true;
        Some(hit)
    }

    fn cache_put(&mut self, key: String, response: NativeHttpResponse) {
        if let Some(pos) = self.cache_order.iter().position(|k| k == &key) {
            self.cache_order.remove(pos);
        } else {
            while self.response_cache.len() >= MAX_RESPONSE_CACHE_ENTRIES {
                let Some(oldest) = self.cache_order.pop_front() else {
                    break;
                };
                self.response_cache.remove(&oldest);
            }
        }
        self.cache_order.push_back(key.clone());
        self.response_cache.insert(key, response);
    }

    fn begin_http_request(&mut self, request: &NativeHttpRequest) -> PreparedHttpOutcome {
        self.begin_http_request_with_permissions(request, None)
    }

    fn begin_http_request_with_permissions(
        &mut self,
        request: &NativeHttpRequest,
        override_perms: Option<&AppPermissions>,
    ) -> PreparedHttpOutcome {
        let prepared = self.prepare_request(request);
        let route_key = Self::base_route_key(&prepared);
        let effective_perms = override_perms.unwrap_or(&self.permissions);
        if override_perms.is_none()
            && effective_perms.network_allow_hosts.is_empty()
            && let Some(res) = self.http_routes.get(&route_key).cloned()
        {
            self.record_history(prepared);
            return PreparedHttpOutcome::Immediate(res);
        }
        let allowed = effective_perms.allows_network_url(&prepared.url);
        if !allowed {
            return PreparedHttpOutcome::Immediate(forbidden_response(
                prepared.call_kind,
                "Permission denied: network",
            ));
        }
        let cache_key = Self::cache_key_for(&prepared);
        self.record_history(prepared.clone());

        if let Some(res) = self.http_routes.get(&route_key) {
            return PreparedHttpOutcome::Immediate(res.clone());
        }
        if self.is_cacheable(&prepared)
            && let Some(hit) = self.cache_get(&cache_key)
        {
            return PreparedHttpOutcome::Immediate(hit);
        }

        PreparedHttpOutcome::Outbound {
            cache_key: self.is_cacheable(&prepared).then_some(cache_key),
            request: prepared,
            timeout_ms: self.config.timeout_ms,
            platform: self.platform,
            permissions: override_perms.unwrap_or(&self.permissions).clone(),
        }
    }

    fn finish_http_request(
        &mut self,
        cache_key: Option<String>,
        response: NativeHttpResponse,
    ) -> NativeHttpResponse {
        if let Some(key) = cache_key
            && response.status < 400
            && !response.body.is_empty()
        {
            self.cache_put(key, response.clone());
        }
        response
    }

    pub fn execute_http(&mut self, request: &NativeHttpRequest) -> NativeHttpResponse {
        match self.begin_http_request(request) {
            PreparedHttpOutcome::Immediate(res) => res,
            PreparedHttpOutcome::Outbound {
                cache_key,
                request,
                timeout_ms,
                platform,
                permissions,
            } => {
                let response =
                    perform_outbound_detached(&request, timeout_ms, platform, &permissions);
                self.finish_http_request(cache_key, response)
            }
        }
    }

    fn prepare_batch_plan(&mut self, requests: &[NativeHttpRequest]) -> BatchExecutionPlan {
        self.prepare_batch_plan_with_permissions(requests, None)
    }

    fn prepare_batch_plan_with_permissions(
        &mut self,
        requests: &[NativeHttpRequest],
        override_perms: Option<&AppPermissions>,
    ) -> BatchExecutionPlan {
        let mut results: Vec<Option<NativeHttpResponse>> = vec![None; requests.len()];
        let mut pending_gets: Vec<(usize, String, NativeHttpRequest)> = Vec::new();
        let mut non_get_outbound: Vec<(usize, Option<String>, NativeHttpRequest)> = Vec::new();
        let effective_perms = override_perms.unwrap_or(&self.permissions).clone();

        for (idx, req) in requests.iter().enumerate() {
            let prepared = self.prepare_request(req);
            if !effective_perms.allows_network_url(&prepared.url) {
                results[idx] = Some(forbidden_response(
                    NativeHttpCallKind::BatchParallel,
                    "Permission denied: network",
                ));
                continue;
            }
            let route_key = Self::base_route_key(&prepared);
            let cache_key = Self::cache_key_for(&prepared);
            self.record_history(prepared.clone());
            if let Some(res) = self.http_routes.get(&route_key) {
                results[idx] = Some(res.clone());
            } else if self.is_cacheable(&prepared)
                && let Some(hit) = self.cache_get(&cache_key)
            {
                results[idx] = Some(hit);
            } else if prepared.method.eq_ignore_ascii_case("GET")
                && prepared.headers.is_empty()
                && (prepared.url.starts_with("http://") || prepared.url.starts_with("https://"))
            {
                pending_gets.push((idx, cache_key, prepared));
            } else {
                let maybe_cache = self.is_cacheable(&prepared).then_some(cache_key);
                non_get_outbound.push((idx, maybe_cache, prepared));
            }
        }

        BatchExecutionPlan {
            results,
            pending_gets,
            non_get_outbound,
            max_parallel_connections: self.config.max_parallel_connections,
            timeout_ms: self.config.timeout_ms,
            platform: self.platform,
            permissions: effective_perms,
        }
    }

    fn run_non_get_worker(
        plan: &BatchExecutionPlan,
        next_idx: &AtomicUsize,
    ) -> Vec<(usize, Option<String>, NativeHttpResponse)> {
        let mut local = Vec::new();
        loop {
            let item_idx = next_idx.fetch_add(1, Ordering::Relaxed);
            let Some((idx, maybe_cache, req)) = plan.non_get_outbound.get(item_idx) else {
                break;
            };
            let mut res =
                perform_outbound_detached(req, plan.timeout_ms, plan.platform, &plan.permissions);
            res.call_kind = NativeHttpCallKind::BatchParallel;
            local.push((*idx, maybe_cache.clone(), res));
        }
        local
    }

    fn execute_pending_gets_detached(
        plan: &BatchExecutionPlan,
    ) -> Vec<(usize, Option<String>, NativeHttpResponse)> {
        if plan.pending_gets.is_empty() {
            return Vec::new();
        }
        if plan.pending_gets.len() == 1 {
            let (idx, key, req) = &plan.pending_gets[0];
            let mut res =
                perform_outbound_detached(req, plan.timeout_ms, plan.platform, &plan.permissions);
            res.call_kind = NativeHttpCallKind::BatchParallel;
            return vec![(*idx, Some(key.clone()), res)];
        }

        let stamp = std::process::id();
        let seq = BATCH_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_dir = std::env::temp_dir();
        let pairs: Vec<(String, PathBuf)> = plan
            .pending_gets
            .iter()
            .map(|(idx, _, req)| {
                let path = temp_dir.join(format!("ng_native_batch_{stamp}_{seq}_{idx}.tmp"));
                (req.url.clone(), path)
            })
            .collect();
        let ok_flags = Self::download_files_parallel_with(
            plan.max_parallel_connections,
            plan.timeout_ms,
            &plan.permissions,
            &pairs,
        );
        plan.pending_gets
            .iter()
            .zip(pairs.into_iter().zip(ok_flags))
            .map(|((idx, key, req), ((_, tmp_path), ok))| {
                let unsafe_url = !is_safe_http_url(&req.url);
                let body = if ok {
                    fs::read_to_string(&tmp_path).unwrap_or_default()
                } else {
                    String::new()
                };
                let _ = fs::remove_file(&tmp_path);
                let status = if ok {
                    200
                } else if unsafe_url {
                    400
                } else {
                    500
                };
                let res = NativeHttpResponse {
                    status,
                    status_text: default_reason_phrase(status),
                    body,
                    headers: HashMap::new(),
                    transport: format!("{}-parallel", plan.platform.as_str()),
                    call_kind: NativeHttpCallKind::BatchParallel,
                    cached: false,
                };
                (*idx, Some(key.clone()), res)
            })
            .collect()
    }

    fn execute_batch_plan_detached(
        plan: &BatchExecutionPlan,
    ) -> Vec<(usize, Option<String>, NativeHttpResponse)> {
        let non_get_count = plan.non_get_outbound.len();
        let has_pending_gets = !plan.pending_gets.is_empty();

        if non_get_count == 0 {
            return Self::execute_pending_gets_detached(plan);
        }

        let worker_count = non_get_count.min(usize::from(plan.max_parallel_connections.max(1)));
        if !has_pending_gets && worker_count <= 1 {
            let next_idx = AtomicUsize::new(0);
            return Self::run_non_get_worker(plan, &next_idx);
        }

        let mut completed = Vec::with_capacity(non_get_count + plan.pending_gets.len());
        let next_idx = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..worker_count)
                .map(|_| scope.spawn(|| Self::run_non_get_worker(plan, &next_idx)))
                .collect();

            if has_pending_gets {
                completed.extend(Self::execute_pending_gets_detached(plan));
            }

            for handle in handles {
                if let Ok(worker_results) = handle.join() {
                    completed.extend(worker_results);
                }
            }
        });
        completed
    }

    fn apply_batch_results(
        &mut self,
        mut results: Vec<Option<NativeHttpResponse>>,
        completed: Vec<(usize, Option<String>, NativeHttpResponse)>,
    ) -> Vec<NativeHttpResponse> {
        for (idx, cache_key, res) in completed {
            let stored = self.finish_http_request(cache_key, res);
            if idx < results.len() {
                results[idx] = Some(stored);
            }
        }
        results
            .into_iter()
            .map(|item| {
                item.unwrap_or_else(|| not_found_response(NativeHttpCallKind::BatchParallel))
            })
            .collect()
    }

    /// Executes multiple HTTP requests, fulfilling mocks/cache hits immediately and
    /// fetching remaining HTTP `GET` URLs concurrently via an HTTP/2 parallel batch transfer.
    pub fn execute_batch(&mut self, requests: &[NativeHttpRequest]) -> Vec<NativeHttpResponse> {
        let plan = self.prepare_batch_plan(requests);
        let fetched = Self::execute_batch_plan_detached(&plan);
        self.apply_batch_results(plan.results, fetched)
    }

    /// Downloads multiple `(url, dest_path)` pairs concurrently in a single multiplexed HTTP/2 process.
    pub(crate) fn download_files_parallel_with(
        max_parallel_connections: u16,
        timeout_ms: u32,
        permissions: &AppPermissions,
        pairs: &[(String, PathBuf)],
    ) -> Vec<bool> {
        if pairs.is_empty() {
            return Vec::new();
        }
        let max_conn = max_parallel_connections.max(1).to_string();
        let timeout_secs = timeout_ms.div_ceil(1000).max(1).to_string();
        let mut cmd = Command::new("curl");
        cmd.args(["-s", "-f", "--proto", "=http,https"]);
        if curl_supports_http2() {
            cmd.arg("--http2");
        }
        cmd.args([
            "-Z",
            "--parallel-immediate",
            "--parallel-max",
            &max_conn,
            "--max-time",
            &timeout_secs,
        ]);
        let mut valid_count = 0usize;
        for (url, dest) in pairs {
            if !is_safe_http_url(url) || !permissions.allows_network_url(url) {
                continue;
            }
            if let Some(parent) = dest.parent() {
                let _ = fs::create_dir_all(parent);
            }
            cmd.arg("-o").arg(dest).arg("--url").arg(url.trim());
            valid_count += 1;
        }
        if valid_count == 0 {
            return vec![false; pairs.len()];
        }
        let curl_spawned = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok();
        if !curl_spawned {
            return pairs
                .iter()
                .map(|(url, dest)| {
                    if !is_safe_http_url(url) || !permissions.allows_network_url(url) {
                        return false;
                    }
                    let req = NativeHttpRequest::new("GET", url.clone());
                    let res = perform_outbound_detached(
                        &req,
                        timeout_ms,
                        OsHttpPlatform::current(),
                        permissions,
                    );
                    (200..300).contains(&res.status)
                        && !res.body.is_empty()
                        && fs::write(dest, res.body.as_bytes()).is_ok()
                })
                .collect();
        }
        pairs
            .iter()
            .map(|(url, dest)| {
                is_safe_http_url(url)
                    && permissions.allows_network_url(url)
                    && fs::metadata(dest).is_ok_and(|m| m.len() > 0)
            })
            .collect()
    }

    pub fn download_files_parallel(&self, pairs: &[(String, PathBuf)]) -> Vec<bool> {
        Self::download_files_parallel_with(
            self.config.max_parallel_connections,
            self.config.timeout_ms,
            &self.permissions,
            pairs,
        )
    }

    fn prepare_request(&self, req: &NativeHttpRequest) -> NativeHttpRequest {
        let mut prepared = req.clone();
        if self.config.xsrf_enabled
            && !self.config.xsrf_token_value.is_empty()
            && !matches!(
                prepared.method.trim().to_ascii_uppercase().as_str(),
                "GET" | "HEAD"
            )
            && !prepared
                .headers
                .keys()
                .any(|k| k.eq_ignore_ascii_case(&self.config.xsrf_header_name))
        {
            prepared.headers.insert(
                self.config.xsrf_header_name.clone(),
                self.config.xsrf_token_value.clone(),
            );
        }
        prepared
    }

    fn is_cacheable(&self, req: &NativeHttpRequest) -> bool {
        self.config.cache_enabled
            && req.method.trim().eq_ignore_ascii_case("GET")
            && matches!(
                req.call_kind,
                NativeHttpCallKind::JsonApi | NativeHttpCallKind::TextStream
            )
    }

    /// Executes a bridge HTTP request or batch without holding `engine`'s mutex across network I/O.
    pub(crate) fn execute_bridge_detached(engine: &Arc<Mutex<Self>>, payload_json: &str) -> String {
        Self::execute_bridge_detached_with_permissions(engine, payload_json, None)
    }

    /// Executes a bridge HTTP request or batch while enforcing `override_perms` (or the engine's
    /// configured [`AppPermissions`] when `override_perms` is `None`).
    pub(crate) fn execute_bridge_detached_with_permissions(
        engine: &Arc<Mutex<Self>>,
        payload_json: &str,
        override_perms: Option<&AppPermissions>,
    ) -> String {
        if payload_json.trim_start().starts_with('[')
            || extract_json_string(payload_json, "kind").as_deref() == Some("batch")
        {
            let requests = parse_bridge_batch(payload_json);
            let plan = {
                let Ok(mut guard) = engine.lock() else {
                    return String::from("[]");
                };
                guard.prepare_batch_plan_with_permissions(&requests, override_perms)
            };
            let fetched = Self::execute_batch_plan_detached(&plan);
            let responses = {
                let Ok(mut guard) = engine.lock() else {
                    return String::from("[]");
                };
                guard.apply_batch_results(plan.results, fetched)
            };
            let encoded: Vec<String> = responses.iter().map(encode_response_json).collect();
            return format!("[{}]", encoded.join(","));
        }

        let req = parse_bridge_request(payload_json);
        let outcome = {
            let Ok(mut guard) = engine.lock() else {
                return encode_response_json(&error_500_response(
                    req.call_kind,
                    "Host Mutex Poisoned",
                ));
            };
            guard.begin_http_request_with_permissions(&req, override_perms)
        };
        let response = match outcome {
            PreparedHttpOutcome::Immediate(res) => res,
            PreparedHttpOutcome::Outbound {
                cache_key,
                request,
                timeout_ms,
                platform,
                permissions,
            } => {
                let fetched =
                    perform_outbound_detached(&request, timeout_ms, platform, &permissions);
                if let Ok(mut guard) = engine.lock() {
                    guard.finish_http_request(cache_key, fetched)
                } else {
                    fetched
                }
            }
        };
        encode_response_json(&response)
    }
}

fn error_500_response(call_kind: NativeHttpCallKind, status_text: &str) -> NativeHttpResponse {
    NativeHttpResponse {
        status: 500,
        status_text: String::from(status_text),
        body: String::new(),
        headers: HashMap::new(),
        transport: String::from("host-error"),
        call_kind,
        cached: false,
    }
}

pub(crate) fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return false;
    }
    !trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
}

pub(crate) fn is_safe_http_method(method: &str) -> bool {
    let trimmed = method.trim();
    !trimmed.is_empty() && trimmed.len() <= 16 && trimmed.bytes().all(|b| b.is_ascii_alphabetic())
}

fn sanitize_header_part(raw: &str) -> Option<&str> {
    if raw.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        None
    } else {
        Some(raw)
    }
}

fn bad_request_response(call_kind: NativeHttpCallKind, reason: &str) -> NativeHttpResponse {
    NativeHttpResponse {
        status: 400,
        status_text: String::from("Bad Request"),
        body: format!(r#"{{"error":"{reason}"}}"#),
        headers: HashMap::new(),
        transport: String::from("http-validation"),
        call_kind,
        cached: false,
    }
}

fn forbidden_response(call_kind: NativeHttpCallKind, reason: &str) -> NativeHttpResponse {
    NativeHttpResponse {
        status: 403,
        status_text: String::from("Forbidden"),
        body: String::from(reason),
        headers: HashMap::new(),
        transport: String::from("host-denied"),
        call_kind,
        cached: false,
    }
}

const fn is_redirect_status(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn normalize_relative_path(base_path: &str, rel: &str) -> String {
    let base_no_query = base_path.split(['?', '#']).next().unwrap_or("/");
    let dir = base_no_query
        .rfind('/')
        .map_or("/", |idx| &base_no_query[..=idx]);
    let (rel_path, suffix) = rel
        .find(['?', '#'])
        .map_or((rel, ""), |idx| rel.split_at(idx));
    let combined = format!("{dir}{rel_path}");
    let mut segments: Vec<&str> = Vec::new();
    for seg in combined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    let mut normalized = format!("/{}", segments.join("/"));
    if combined.ends_with('/') && !normalized.ends_with('/') {
        normalized.push('/');
    }
    normalized.push_str(suffix);
    normalized
}

pub(crate) fn resolve_redirect_url(base_url: &str, location: &str) -> Option<String> {
    let trimmed = location.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let resolved = if let Some(rest) = trimmed
        .get(..8)
        .filter(|h| h.eq_ignore_ascii_case("https://"))
        .map(|_| &trimmed[8..])
    {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed
        .get(..7)
        .filter(|h| h.eq_ignore_ascii_case("http://"))
        .map(|_| &trimmed[7..])
    {
        format!("http://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("//") {
        let base = ParsedUrl::parse(base_url).ok()?;
        format!("{}://{rest}", base.scheme)
    } else {
        let head = trimmed.split(['/', '?', '#']).next().unwrap_or("");
        if head.contains(':') {
            return None;
        }
        let base = ParsedUrl::parse(base_url).ok()?;
        if trimmed.starts_with('/') {
            format!("{}://{}{trimmed}", base.scheme, base.host_header)
        } else if trimmed.starts_with('?') {
            let path_only = base.path_and_query.split(['?', '#']).next().unwrap_or("/");
            format!("{}://{}{path_only}{trimmed}", base.scheme, base.host_header)
        } else {
            let next_path = normalize_relative_path(&base.path_and_query, trimmed);
            format!("{}://{}{next_path}", base.scheme, base.host_header)
        }
    };

    if !is_safe_http_url(&resolved) {
        return None;
    }
    let parsed = ParsedUrl::parse(&resolved).ok()?;
    if parsed.scheme != "http" && parsed.scheme != "https" {
        return None;
    }
    Some(resolved)
}

fn apply_redirect_hop(request: &mut NativeHttpRequest, status: u16, next_url: String) {
    let origin_changed = match (ParsedUrl::parse(&request.url), ParsedUrl::parse(&next_url)) {
        (Ok(prev), Ok(next)) => {
            prev.scheme != next.scheme || prev.host_port_lowercase() != next.host_port_lowercase()
        }
        _ => true,
    };
    if origin_changed {
        request.headers.retain(|k, _| {
            !k.eq_ignore_ascii_case("authorization")
                && !k.eq_ignore_ascii_case("cookie")
                && !k.eq_ignore_ascii_case("proxy-authorization")
        });
    }
    let method_upper = request.method.trim().to_ascii_uppercase();
    let rewrite_to_get = (status == 303 && method_upper != "GET" && method_upper != "HEAD")
        || (matches!(status, 301 | 302) && method_upper == "POST");
    if rewrite_to_get {
        request.method = String::from("GET");
        request.body = None;
        request.headers.retain(|k, _| {
            !k.eq_ignore_ascii_case("content-length") && !k.eq_ignore_ascii_case("content-type")
        });
    }
    request.url = next_url;
}

fn perform_single_hop_detached(
    request: &NativeHttpRequest,
    timeout_ms: u32,
    platform: OsHttpPlatform,
) -> NativeHttpResponse {
    let trimmed_url = request.url.trim();
    let method_upper = request.method.trim().to_ascii_uppercase();
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(u64::from(timeout_ms))))
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .build();
    let agent: ureq::Agent = config.into();

    let ureq_result = match method_upper.as_str() {
        "GET" => {
            let mut req = agent.get(trimmed_url);
            for (k, v) in &request.headers {
                if let (Some(ck), Some(cv)) = (sanitize_header_part(k), sanitize_header_part(v)) {
                    req = req.header(ck, cv);
                }
            }
            req.call()
        }
        "HEAD" => {
            let mut req = agent.head(trimmed_url);
            for (k, v) in &request.headers {
                if let (Some(ck), Some(cv)) = (sanitize_header_part(k), sanitize_header_part(v)) {
                    req = req.header(ck, cv);
                }
            }
            req.call()
        }
        "DELETE" => {
            let mut req = agent.delete(trimmed_url);
            for (k, v) in &request.headers {
                if let (Some(ck), Some(cv)) = (sanitize_header_part(k), sanitize_header_part(v)) {
                    req = req.header(ck, cv);
                }
            }
            req.call()
        }
        "POST" => {
            let mut req = agent.post(trimmed_url);
            for (k, v) in &request.headers {
                if let (Some(ck), Some(cv)) = (sanitize_header_part(k), sanitize_header_part(v)) {
                    req = req.header(ck, cv);
                }
            }
            req.send(request.body.as_deref().unwrap_or(""))
        }
        "PUT" => {
            let mut req = agent.put(trimmed_url);
            for (k, v) in &request.headers {
                if let (Some(ck), Some(cv)) = (sanitize_header_part(k), sanitize_header_part(v)) {
                    req = req.header(ck, cv);
                }
            }
            req.send(request.body.as_deref().unwrap_or(""))
        }
        "PATCH" => {
            let mut req = agent.patch(trimmed_url);
            for (k, v) in &request.headers {
                if let (Some(ck), Some(cv)) = (sanitize_header_part(k), sanitize_header_part(v)) {
                    req = req.header(ck, cv);
                }
            }
            req.send(request.body.as_deref().unwrap_or(""))
        }
        _ => return execute_curl_fallback(request, timeout_ms, platform),
    };

    ureq_result.map_or_else(
        |_| execute_curl_fallback(request, timeout_ms, platform),
        |mut resp| {
            let status = resp.status().as_u16();
            let status_text = resp
                .status()
                .canonical_reason()
                .map_or_else(|| default_reason_phrase(status), String::from);
            let mut headers = HashMap::new();
            for (name, value) in resp.headers() {
                if let Ok(v) = value.to_str() {
                    headers.insert(name.as_str().to_string(), v.to_string());
                }
            }
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            NativeHttpResponse {
                status,
                status_text,
                body,
                headers,
                transport: String::from(platform.as_str()),
                call_kind: request.call_kind,
                cached: false,
            }
        },
    )
}

fn perform_outbound_detached(
    request: &NativeHttpRequest,
    timeout_ms: u32,
    platform: OsHttpPlatform,
    permissions: &AppPermissions,
) -> NativeHttpResponse {
    let mut current = request.clone();
    for hop in 0..=MAX_REDIRECT_HOPS {
        if !is_safe_http_url(&current.url) {
            return bad_request_response(current.call_kind, "Unsafe or non-HTTP URL rejected");
        }
        if !is_safe_http_method(&current.method) {
            return bad_request_response(current.call_kind, "Invalid HTTP method");
        }
        if !permissions.allows_network_url(&current.url) {
            return forbidden_response(current.call_kind, "Permission denied: network");
        }
        let response = perform_single_hop_detached(&current, timeout_ms, platform);
        if !is_redirect_status(response.status) {
            return response;
        }
        let location = response
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("location"))
            .map(|(_, v)| v.trim())
            .filter(|v| !v.is_empty());
        let Some(raw_location) = location else {
            return response;
        };
        if hop >= MAX_REDIRECT_HOPS {
            return bad_request_response(current.call_kind, "Too many HTTP redirects");
        }
        let Some(next_url) = resolve_redirect_url(&current.url, raw_location) else {
            return bad_request_response(
                current.call_kind,
                "Unsafe or non-HTTP redirect target rejected",
            );
        };
        if !permissions.allows_network_url(&next_url) {
            return forbidden_response(current.call_kind, "Permission denied: network redirect");
        }
        apply_redirect_hop(&mut current, response.status, next_url);
    }
    bad_request_response(current.call_kind, "Too many HTTP redirects")
}

fn not_found_response(call_kind: NativeHttpCallKind) -> NativeHttpResponse {
    NativeHttpResponse {
        status: 404,
        status_text: String::from("Not Found"),
        body: String::from(r#"{"error":"Endpoint not registered"}"#),
        headers: HashMap::new(),
        transport: String::from("none"),
        call_kind,
        cached: false,
    }
}

fn curl_supports_http2() -> bool {
    static SUPPORTS_HTTP2: OnceLock<bool> = OnceLock::new();
    *SUPPORTS_HTTP2.get_or_init(|| {
        Command::new("curl")
            .arg("--version")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .is_some_and(|o| {
                let text = String::from_utf8_lossy(&o.stdout);
                text.lines().any(|line| {
                    line.starts_with("Features:")
                        && line.split_whitespace().any(|feat| feat == "HTTP2")
                })
            })
    })
}

fn execute_curl_fallback(
    request: &NativeHttpRequest,
    timeout_ms: u32,
    platform: OsHttpPlatform,
) -> NativeHttpResponse {
    if !is_safe_http_url(&request.url) {
        return bad_request_response(request.call_kind, "Unsafe or non-HTTP URL rejected");
    }
    if !is_safe_http_method(&request.method) {
        return bad_request_response(request.call_kind, "Invalid HTTP method");
    }
    let clean_url = request.url.trim();
    let clean_method = request.method.trim().to_ascii_uppercase();
    let timeout_secs = timeout_ms.div_ceil(1000).max(1).to_string();
    #[allow(clippy::literal_string_with_formatting_args)]
    let write_out = r"\n__NG_STATUS__:%{http_code}\n__NG_REDIRECT__:%{redirect_url}";
    let mut cmd = Command::new("curl");
    cmd.args(["-s", "--proto", "=http,https"]);
    if curl_supports_http2() {
        cmd.arg("--http2");
    }
    cmd.args([
        "--max-time",
        &timeout_secs,
        "-w",
        write_out,
        "-X",
        &clean_method,
    ]);
    for (k, v) in &request.headers {
        if let (Some(ck), Some(cv)) = (sanitize_header_part(k), sanitize_header_part(v)) {
            cmd.arg("-H").arg(format!("{ck}: {cv}"));
        }
    }
    if request.body.is_some() {
        cmd.arg("--data-binary").arg("@-");
        cmd.stdin(Stdio::piped());
    }
    cmd.arg("--").arg(clean_url);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let transport = match platform {
        OsHttpPlatform::LinuxLibsoup => "linux-curl-http2",
        OsHttpPlatform::MacOsUrlSession => "macos-nsurlsession-curl",
        OsHttpPlatform::WindowsWinHttp => "windows-winhttp-curl",
    };

    let output_res = if let Some(body) = &request.body {
        cmd.spawn().and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(body.as_bytes());
            }
            child.wait_with_output()
        })
    } else {
        cmd.output()
    };

    if let Ok(output) = output_res
        && output.status.success()
    {
        let full = String::from_utf8_lossy(&output.stdout);
        let (before_redir, redirect_url) = match full.rsplit_once("\n__NG_REDIRECT__:") {
            Some((prefix, redir)) => (prefix.strip_suffix('\r').unwrap_or(prefix), redir.trim()),
            None => (full.as_ref(), ""),
        };
        let (body, status) = match before_redir.rsplit_once("\n__NG_STATUS__:") {
            Some((b, code)) => (
                b.strip_suffix('\r').unwrap_or(b).to_string(),
                code.trim().parse::<u16>().unwrap_or(200),
            ),
            None => (before_redir.to_string(), 200),
        };
        let mut headers = HashMap::new();
        if !redirect_url.is_empty() {
            headers.insert(String::from("location"), redirect_url.to_string());
        }
        return NativeHttpResponse {
            status,
            status_text: default_reason_phrase(status),
            body,
            headers,
            transport: String::from(transport),
            call_kind: request.call_kind,
            cached: false,
        };
    }

    NativeHttpResponse {
        status: 500,
        status_text: String::from("Error"),
        body: String::new(),
        headers: HashMap::new(),
        transport: String::from(transport),
        call_kind: request.call_kind,
        cached: false,
    }
}

impl NativeHttpEngine {
    /// Parses a JSON payload sent by the JSC bridge (`__NG_NATIVE_HOST_HTTP__`) and executes it.
    pub fn execute_bridge_json(&mut self, payload_json: &str) -> String {
        if payload_json.trim_start().starts_with('[')
            || extract_json_string(payload_json, "kind").as_deref() == Some("batch")
        {
            let requests = parse_bridge_batch(payload_json);
            let responses = self.execute_batch(&requests);
            let encoded: Vec<String> = responses.iter().map(encode_response_json).collect();
            return format!("[{}]", encoded.join(","));
        }
        let req = parse_bridge_request(payload_json);
        let res = self.execute_http(&req);
        encode_response_json(&res)
    }

    /// Parses a configuration or mock-route registration payload from `__NG_NATIVE_HOST_HTTP_CONFIG__`.
    pub fn apply_bridge_config_json(&mut self, cfg_json: &str) -> String {
        let action =
            extract_json_string(cfg_json, "action").unwrap_or_else(|| String::from("config"));
        if action == "registerEndpoint" {
            let method =
                extract_json_string(cfg_json, "method").unwrap_or_else(|| String::from("GET"));
            let url = extract_json_string(cfg_json, "url").unwrap_or_default();
            let status = extract_json_u64(cfg_json, "status")
                .and_then(|v| u16::try_from(v).ok())
                .unwrap_or(200);
            let body = extract_json_string(cfg_json, "body").unwrap_or_default();
            self.register_http_endpoint(&method, &url, status, &body);
            return encode_config_json(&self.config, self.platform);
        }

        let mut cfg = self.config.clone();
        if let Some(v) = extract_json_bool(cfg_json, "useFetchTransport") {
            cfg.use_fetch_transport = v;
        }
        if let Some(v) = extract_json_bool(cfg_json, "interceptorsEnabled") {
            cfg.interceptors_enabled = v;
        }
        if let Some(v) = extract_json_bool(cfg_json, "xsrfEnabled") {
            cfg.xsrf_enabled = v;
        }
        if let Some(v) = extract_json_string(cfg_json, "xsrfCookieName") {
            cfg.xsrf_cookie_name = v;
        }
        if let Some(v) = extract_json_string(cfg_json, "xsrfHeaderName") {
            cfg.xsrf_header_name = v;
        }
        if let Some(v) = extract_json_string(cfg_json, "xsrfTokenValue") {
            cfg.xsrf_token_value = v;
        }
        if let Some(v) = extract_json_bool(cfg_json, "jsonpEnabled") {
            cfg.jsonp_enabled = v;
        }
        if let Some(v) = extract_json_bool(cfg_json, "requestsViaParent") {
            cfg.requests_via_parent = v;
        }
        if let Some(v) = extract_json_u64(cfg_json, "maxParallelConnections")
            && let Ok(n) = u16::try_from(v)
        {
            cfg.max_parallel_connections = n.max(1);
        }
        if let Some(v) = extract_json_bool(cfg_json, "cacheEnabled") {
            cfg.cache_enabled = v;
        }
        if let Some(v) = extract_json_u64(cfg_json, "timeoutMs")
            && let Ok(ms) = u32::try_from(v)
        {
            cfg.timeout_ms = ms.max(100);
        }
        self.set_config(cfg);
        encode_config_json(&self.config, self.platform)
    }
}

#[cfg(test)]
pub(crate) const fn has_live_outbound_http_transport() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_call_kind_and_injects_xsrf_header_on_mutations() {
        assert_eq!(
            NativeHttpCallKind::detect("GET", "https://api.example.test/v2/items/25", None, None),
            NativeHttpCallKind::JsonApi
        );
        assert_eq!(
            NativeHttpCallKind::detect("POST", "https://api.example.test/graphql", None, None),
            NativeHttpCallKind::GraphQl
        );
        assert_eq!(
            NativeHttpCallKind::detect("GET", "https://cdn.example.com/25.png?v=1", None, None),
            NativeHttpCallKind::BinaryAsset
        );

        let mut engine = NativeHttpEngine::new();
        engine.apply_bridge_config_json(
            r#"{"xsrfEnabled":true,"xsrfHeaderName":"X-CUSTOM-XSRF","xsrfTokenValue":"secret-42"}"#,
        );
        engine.register_http_endpoint(
            "POST",
            "https://api.ng-native.dev/save",
            201,
            r#"{"saved":true}"#,
        );
        let mut req = NativeHttpRequest::new("POST", "https://api.ng-native.dev/save");
        req.body = Some(String::from("{}"));
        let res = engine.execute_http(&req);
        assert_eq!(res.status, 201);
        assert_eq!(
            engine.http_history()[0]
                .headers
                .get("X-CUSTOM-XSRF")
                .map(String::as_str),
            Some("secret-42")
        );
    }

    #[test]
    fn parses_bridge_json_headers_and_caches_get_responses() {
        let mut engine = NativeHttpEngine::new();
        engine.register_http_endpoint(
            "GET",
            "https://api.ng-native.dev/ping",
            200,
            r#"{"pong":1}"#,
        );
        let res_json = engine.execute_bridge_json(
            r#"{"method":"GET","url":"https://api.ng-native.dev/ping","headers":{"Accept":"application/json","X-Trace":"abc"}}"#,
        );
        assert!(res_json.contains(r#""status":200"#));
        assert!(res_json.contains(r#""callKind":"json""#));
        assert_eq!(
            engine.http_history()[0]
                .headers
                .get("X-Trace")
                .map(String::as_str),
            Some("abc")
        );
    }

    #[test]
    fn extracts_json_string_arrays_and_nested_raw_values() {
        use crate::desktop::http_codec::{extract_json_raw_value, extract_json_string_array};

        let payload = r#"{"items":["alpha","beta \"2\"","gamma"],"nested":{"a":[1,2],"text":"hi}"},"flag":true}"#;
        assert_eq!(
            extract_json_string_array(payload, "items"),
            vec!["alpha", "beta \"2\"", "gamma"]
        );
        assert_eq!(
            extract_json_raw_value(payload, "nested").as_deref(),
            Some(r#"{"a":[1,2],"text":"hi}"}"#)
        );
        assert_eq!(
            extract_json_raw_value(payload, "flag").as_deref(),
            Some("true")
        );
        assert_eq!(
            NativeHttpEngine::download_files_parallel_with(
                4,
                1000,
                &AppPermissions::allow_all_sandboxed(),
                &[]
            ),
            Vec::<bool>::new()
        );
    }

    #[test]
    fn bounds_history_and_lru_cache_and_isolates_auth_cache_keys() {
        let mut engine = NativeHttpEngine::new();
        for idx in 0..300_u32 {
            let url = format!("https://api.ng-native.dev/item/{idx}");
            engine.register_http_endpoint("GET", &url, 200, &format!(r#"{{"idx":{idx}}}"#));
            let res = engine.execute_http(&NativeHttpRequest::new("GET", &url));
            assert_eq!(res.status, 200);
        }
        assert!(engine.http_history().len() <= MAX_HTTP_HISTORY);

        let mut req_a = NativeHttpRequest::new("GET", "https://api.ng-native.dev/profile");
        req_a
            .headers
            .insert(String::from("Authorization"), String::from("Bearer tokA"));
        let mut req_b = NativeHttpRequest::new("GET", "https://api.ng-native.dev/profile");
        req_b
            .headers
            .insert(String::from("Authorization"), String::from("Bearer tokB"));
        assert_ne!(
            NativeHttpEngine::cache_key_for(&req_a),
            NativeHttpEngine::cache_key_for(&req_b)
        );

        let shared = Arc::new(Mutex::new(NativeHttpEngine::new()));
        {
            let mut guard = shared.lock().unwrap();
            guard.register_http_endpoint(
                "GET",
                "https://api.ng-native.dev/detached",
                200,
                r#"{"detached":true}"#,
            );
            for idx in 0..270_u32 {
                guard.cache_put(
                    format!("GET https://api.ng-native.dev/lru/{idx}"),
                    NativeHttpResponse {
                        status: 200,
                        status_text: String::from("OK"),
                        body: format!(r#"{{"n":{idx}}}"#),
                        headers: HashMap::new(),
                        transport: String::from("test"),
                        call_kind: NativeHttpCallKind::JsonApi,
                        cached: false,
                    },
                );
            }
            let cache_len = guard.response_cache.len();
            drop(guard);
            assert!(cache_len <= MAX_RESPONSE_CACHE_ENTRIES);
        }
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let cloned = Arc::clone(&shared);
                std::thread::spawn(move || {
                    NativeHttpEngine::execute_bridge_detached(
                        &cloned,
                        r#"{"method":"GET","url":"https://api.ng-native.dev/detached"}"#,
                    )
                })
            })
            .collect();
        for handle in handles {
            let json = handle.join().unwrap();
            assert!(json.contains(r#""status":200"#));
        }
    }

    #[test]
    fn rejects_unsafe_urls_schemes_whitespace_and_flag_methods() {
        assert!(is_safe_http_url("https://pokeapi.co/api/v2/pokemon/25"));
        assert!(is_safe_http_url("http://127.0.0.1:8080/health"));
        assert!(!is_safe_http_url("file:///etc/passwd"));
        assert!(!is_safe_http_url("gopher://127.0.0.1:70/1"));
        assert!(!is_safe_http_url("-o /tmp/pwn https://example.com"));
        assert!(!is_safe_http_url("https://example.com/a\r\nX-Inject: 1"));

        assert!(is_safe_http_method("GET"));
        assert!(is_safe_http_method("post"));
        assert!(!is_safe_http_method("-o"));
        assert!(!is_safe_http_method("GET\n-K"));
        assert!(!is_safe_http_method(""));

        let flags = NativeHttpEngine::download_files_parallel_with(
            4,
            1000,
            &AppPermissions::allow_all_sandboxed(),
            &[(
                String::from("file:///etc/passwd"),
                PathBuf::from("/tmp/ng_native_should_never_write.txt"),
            )],
        );
        assert_eq!(flags, vec![false]);
    }

    #[test]
    fn empty_parallel_downloads_and_unmatched_routes_behave_cleanly() {
        assert_eq!(
            NativeHttpEngine::download_files_parallel_with(
                2,
                500,
                &AppPermissions::allow_all_sandboxed(),
                &[]
            ),
            Vec::<bool>::new()
        );

        let mut engine = NativeHttpEngine::new();
        let req = NativeHttpRequest::new("DELETE", "http://127.0.0.1:0/missing/99");
        let res = engine.execute_http(&req);
        assert!(res.status >= 400);
    }

    struct MockServerHandle {
        base_url: String,
        max_in_flight: Arc<AtomicUsize>,
        join_handle: Option<std::thread::JoinHandle<()>>,
    }

    impl MockServerHandle {
        fn join(mut self) -> usize {
            if let Some(handle) = self.join_handle.take() {
                handle.join().unwrap();
            }
            self.max_in_flight.load(Ordering::SeqCst)
        }
    }

    fn handle_mock_connection(
        mut stream: std::net::TcpStream,
        delay: Duration,
        in_flight: &AtomicUsize,
        max_in_flight: &AtomicUsize,
    ) {
        use std::io::{BufRead, BufReader, Read};

        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
            return;
        }
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("GET").to_string();
        let path = parts.next().unwrap_or("/").to_string();

        let mut auth_header = String::new();
        let mut content_length = 0usize;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                let lower = name.trim().to_ascii_lowercase();
                let val = value.trim();
                if lower == "authorization" {
                    auth_header = val.to_string();
                } else if lower == "content-length" {
                    content_length = val.parse().unwrap_or(0);
                }
            }
        }

        let mut req_body = vec![0_u8; content_length];
        if content_length > 0 {
            let _ = reader.read_exact(&mut req_body);
        }
        let body_str = String::from_utf8_lossy(&req_body).into_owned();

        let active = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        max_in_flight.fetch_max(active, Ordering::SeqCst);
        std::thread::sleep(delay);
        in_flight.fetch_sub(1, Ordering::SeqCst);

        let (status, reason) = if method == "POST" {
            (201_u16, "Created")
        } else {
            (200_u16, "OK")
        };
        let resp_body = format!(
            r#"{{"method":"{method}","path":"{path}","auth":"{auth_header}","body":"{body_str}"}}"#
        );
        let resp = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
            resp_body.len()
        );
        let _ = stream.write_all(resp.as_bytes());
        let _ = stream.flush();
    }

    fn spawn_delayed_mock_server(expected_requests: usize, delay: Duration) -> MockServerHandle {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_in_flight = Arc::new(AtomicUsize::new(0));
        let max_clone = Arc::clone(&max_in_flight);

        let join_handle = std::thread::spawn(move || {
            let mut workers = Vec::with_capacity(expected_requests);
            for _ in 0..expected_requests {
                let Ok((stream, _)) = listener.accept() else {
                    break;
                };
                let cur = Arc::clone(&in_flight);
                let peak = Arc::clone(&max_clone);
                workers.push(std::thread::spawn(move || {
                    handle_mock_connection(stream, delay, &cur, &peak);
                }));
            }
            for worker in workers {
                let _ = worker.join();
            }
        });

        MockServerHandle {
            base_url: format!("http://{addr}"),
            max_in_flight,
            join_handle: Some(join_handle),
        }
    }

    #[test]
    fn batch_executes_authenticated_gets_and_posts_in_parallel_preserving_order() {
        let server = spawn_delayed_mock_server(8, Duration::from_millis(50));
        let mut engine = NativeHttpEngine::new();
        let mut requests = Vec::with_capacity(8);

        for idx in 0..6_u32 {
            let mut req = NativeHttpRequest::new("GET", format!("{}/auth/{idx}", server.base_url));
            req.headers
                .insert(String::from("Authorization"), format!("Bearer token-{idx}"));
            requests.push(req);
        }
        for idx in 0..2_u32 {
            let mut req =
                NativeHttpRequest::new("POST", format!("{}/mutate/{idx}", server.base_url));
            req.headers
                .insert(String::from("Authorization"), format!("Bearer post-{idx}"));
            req.body = Some(format!("payload-{idx}"));
            requests.push(req);
        }

        let started = std::time::Instant::now();
        let responses = engine.execute_batch(&requests);
        let elapsed = started.elapsed();
        let peak_in_flight = server.join();

        assert_eq!(responses.len(), 8);
        for (idx, res) in responses.iter().enumerate().take(6) {
            assert_eq!(res.status, 200);
            assert_eq!(res.call_kind, NativeHttpCallKind::BatchParallel);
            assert!(res.body.contains(&format!(r#""path":"/auth/{idx}""#)));
            assert!(
                res.body
                    .contains(&format!(r#""auth":"Bearer token-{idx}""#))
            );
        }
        for idx in 0..2_usize {
            let res = &responses[6 + idx];
            assert_eq!(res.status, 201);
            assert_eq!(res.call_kind, NativeHttpCallKind::BatchParallel);
            assert!(res.body.contains(r#""method":"POST""#));
            assert!(res.body.contains(&format!(r#""path":"/mutate/{idx}""#)));
            assert!(res.body.contains(&format!(r#""auth":"Bearer post-{idx}""#)));
            assert!(res.body.contains(&format!(r#""body":"payload-{idx}""#)));
        }
        assert!(
            elapsed < Duration::from_millis(1500),
            "expected parallel batch of 8x50ms requests to finish in <1500ms, got {}ms",
            elapsed.as_millis()
        );
        assert!(peak_in_flight >= 2, "expected concurrent execution");
    }

    #[test]
    fn batch_caps_concurrent_non_get_workers_to_max_parallel_connections() {
        let server = spawn_delayed_mock_server(6, Duration::from_millis(50));
        let mut engine = NativeHttpEngine::new();
        let mut cfg = engine.config().clone();
        cfg.max_parallel_connections = 2;
        engine.set_config(cfg);

        let requests: Vec<NativeHttpRequest> = (0..6_u32)
            .map(|idx| {
                let mut req =
                    NativeHttpRequest::new("GET", format!("{}/capped/{idx}", server.base_url));
                req.headers
                    .insert(String::from("Authorization"), format!("Bearer cap-{idx}"));
                req
            })
            .collect();

        let started = std::time::Instant::now();
        let responses = engine.execute_batch(&requests);
        let elapsed = started.elapsed();
        let peak_in_flight = server.join();

        assert_eq!(responses.len(), 6);
        for (idx, res) in responses.iter().enumerate() {
            assert_eq!(res.status, 200);
            assert_eq!(res.call_kind, NativeHttpCallKind::BatchParallel);
            assert!(res.body.contains(&format!(r#""path":"/capped/{idx}""#)));
        }
        assert!(
            peak_in_flight <= 2,
            "peak in-flight {peak_in_flight} exceeded max_parallel_connections=2"
        );
        assert!(
            elapsed < Duration::from_millis(1500),
            "expected capped parallel batch (6x50ms @ 2 workers) to finish in <1500ms, got {}ms",
            elapsed.as_millis()
        );
    }

    #[test]
    fn batch_mixes_mocked_cached_pending_gets_and_authenticated_requests() {
        let server = spawn_delayed_mock_server(5, Duration::from_millis(50));
        let mut engine = NativeHttpEngine::new();
        engine.register_http_endpoint("GET", "https://mock.local/static", 200, r#"{"mock":true}"#);

        let mut auth_get = NativeHttpRequest::new("GET", format!("{}/auth-mix", server.base_url));
        auth_get
            .headers
            .insert(String::from("Authorization"), String::from("Bearer mix-1"));
        let mut post_req = NativeHttpRequest::new("POST", format!("{}/post-mix", server.base_url));
        post_req.body = Some(String::from("hello"));

        let batch = vec![
            NativeHttpRequest::new("GET", "https://mock.local/static"),
            NativeHttpRequest::new("GET", format!("{}/plain/0", server.base_url)),
            auth_get.clone(),
            NativeHttpRequest::new("GET", format!("{}/plain/1", server.base_url)),
            post_req,
        ];

        let started = std::time::Instant::now();
        let responses = engine.execute_batch(&batch);
        let elapsed = started.elapsed();

        assert_eq!(responses.len(), 5);
        assert_eq!(responses[0].body, r#"{"mock":true}"#);
        assert_eq!(responses[1].status, 200);
        assert!(responses[1].body.contains(r#""path":"/plain/0""#));
        assert_eq!(responses[2].status, 200);
        assert!(responses[2].body.contains(r#""auth":"Bearer mix-1""#));
        assert_eq!(responses[3].status, 200);
        assert!(responses[3].body.contains(r#""path":"/plain/1""#));
        assert_eq!(responses[4].status, 201);
        assert!(responses[4].body.contains(r#""body":"hello""#));
        assert!(
            elapsed < Duration::from_millis(1500),
            "expected overlapping pending_gets and non_get_outbound to finish in <1500ms, got {}ms",
            elapsed.as_millis()
        );

        // Second execution of auth_get should hit the auth-isolated cache without hitting the server.
        let cached_res = engine.execute_batch(&[auth_get]);
        assert_eq!(cached_res.len(), 1);
        assert!(cached_res[0].cached);
        assert!(cached_res[0].body.contains(r#""auth":"Bearer mix-1""#));

        // Single non_get_outbound item runs inline without spawning scoped workers.
        let mut single_auth =
            NativeHttpRequest::new("GET", format!("{}/single-inline", server.base_url));
        single_auth
            .headers
            .insert(String::from("Authorization"), String::from("Bearer solo"));
        let single_res = engine.execute_batch(&[single_auth]);
        let _peak = server.join();
        assert_eq!(single_res.len(), 1);
        assert_eq!(single_res[0].status, 200);
        assert_eq!(single_res[0].call_kind, NativeHttpCallKind::BatchParallel);
        assert!(single_res[0].body.contains(r#""auth":"Bearer solo""#));
    }

    #[test]
    fn enforces_network_allow_hosts_for_single_batch_and_parallel_downloads() {
        let perms = AppPermissions {
            network: true,
            network_allow_hosts: vec![String::from("api.allowed.example")],
            ..AppPermissions::minimal()
        };
        let mut engine = NativeHttpEngine::with_permissions(perms.clone());
        engine.register_http_endpoint(
            "GET",
            "https://api.allowed.example/ok",
            200,
            r#"{"ok":true}"#,
        );
        engine.register_http_endpoint(
            "GET",
            "https://evil.blocked.example/secret",
            200,
            r#"{"leaked":true}"#,
        );

        let allowed = engine.execute_http(&NativeHttpRequest::new(
            "GET",
            "https://api.allowed.example/ok",
        ));
        assert_eq!(allowed.status, 200);

        let denied = engine.execute_http(&NativeHttpRequest::new(
            "GET",
            "https://evil.blocked.example/secret",
        ));
        assert_eq!(denied.status, 403);
        assert_eq!(denied.transport, "host-denied");

        let batch = engine.execute_batch(&[
            NativeHttpRequest::new("GET", "https://api.allowed.example/ok"),
            NativeHttpRequest::new("GET", "https://evil.blocked.example/secret"),
        ]);
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].status, 200);
        assert_eq!(batch[1].status, 403);

        let flags = NativeHttpEngine::download_files_parallel_with(
            4,
            1000,
            &perms,
            &[(
                String::from("https://evil.blocked.example/image.png"),
                PathBuf::from("/tmp/ng_native_disallowed_download.tmp"),
            )],
        );
        assert_eq!(flags, vec![false]);
    }

    #[test]
    fn resolves_and_validates_redirect_urls() {
        assert_eq!(
            resolve_redirect_url("http://127.0.0.1:8080/a/b", "/final").as_deref(),
            Some("http://127.0.0.1:8080/final")
        );
        assert_eq!(
            resolve_redirect_url("https://api.example.com/v1/items", "../v2/items?x=1").as_deref(),
            Some("https://api.example.com/v2/items?x=1")
        );
        assert_eq!(
            resolve_redirect_url("https://api.example.com/a", "//cdn.example.com/b").as_deref(),
            Some("https://cdn.example.com/b")
        );
        assert_eq!(
            resolve_redirect_url("http://127.0.0.1:8080/a", "HTTP://127.0.0.1:9090/b").as_deref(),
            Some("http://127.0.0.1:9090/b")
        );
        assert!(resolve_redirect_url("http://127.0.0.1:8080/a", "file:///etc/passwd").is_none());
        assert!(
            resolve_redirect_url("http://127.0.0.1:8080/a", "gopher://127.0.0.1:70/1").is_none()
        );
        assert!(resolve_redirect_url("http://127.0.0.1:8080/a", "javascript:alert(1)").is_none());
        assert!(resolve_redirect_url("http://127.0.0.1:8080/a", "http://bad host/x").is_none());
    }

    fn spawn_redirect_test_servers() -> (
        u16,
        u16,
        Arc<AtomicUsize>,
        Arc<std::sync::atomic::AtomicBool>,
        std::thread::JoinHandle<()>,
        std::thread::JoinHandle<()>,
    ) {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;
        use std::sync::atomic::AtomicBool;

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
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    d_hits.fetch_add(1, Ordering::SeqCst);
                    let mut buf = [0u8; 512];
                    let _ = stream.read(&mut buf);
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nLEAKED",
                    );
                    let _ = stream.flush();
                    let _ = stream.shutdown(std::net::Shutdown::Write);
                } else {
                    std::thread::sleep(Duration::from_millis(5));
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
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut buf = [0u8; 1024];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let path = req
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let resp = match path {
                        "/final" => String::from(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
                        ),
                        "/redir-ok" => String::from(
                            "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        ),
                        "/redir-to-disallowed" => format!(
                            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{disallowed_port}/v4\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        ),
                        "/redir-file" => String::from(
                            "HTTP/1.1 302 Found\r\nLocation: file:///etc/passwd\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        ),
                        "/redir-loop" => String::from(
                            "HTTP/1.1 302 Found\r\nLocation: /redir-loop\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        ),
                        _ => String::from(
                            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        ),
                    };
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                    let _ = stream.shutdown(std::net::Shutdown::Write);
                } else {
                    std::thread::sleep(Duration::from_millis(5));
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

    fn curl_is_available() -> bool {
        Command::new("curl")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    #[test]
    fn follows_allowed_redirects_and_blocks_disallowed_cross_host_and_loops() {
        if !has_live_outbound_http_transport() {
            return;
        }
        let (
            allowed_port,
            _disallowed_port,
            disallowed_hits,
            stop,
            allowed_thread,
            disallowed_thread,
        ) = spawn_redirect_test_servers();

        let perms = AppPermissions {
            network: true,
            network_allow_hosts: vec![format!("127.0.0.1:{allowed_port}")],
            ..AppPermissions::minimal()
        };
        let mut engine = NativeHttpEngine::with_permissions(perms);

        let ok_res = engine.execute_http(&NativeHttpRequest::new(
            "GET",
            format!("http://127.0.0.1:{allowed_port}/redir-ok"),
        ));
        assert_eq!(ok_res.status, 200);
        assert_eq!(ok_res.body, r#"{"ok":true}"#);
        assert_eq!(ok_res.transport, OsHttpPlatform::current().as_str());

        let blocked_redir = engine.execute_http(&NativeHttpRequest::new(
            "GET",
            format!("http://127.0.0.1:{allowed_port}/redir-to-disallowed"),
        ));
        assert_eq!(blocked_redir.status, 403);

        let blocked_file = engine.execute_http(&NativeHttpRequest::new(
            "GET",
            format!("http://127.0.0.1:{allowed_port}/redir-file"),
        ));
        assert_eq!(blocked_file.status, 400);

        let blocked_loop = engine.execute_http(&NativeHttpRequest::new(
            "GET",
            format!("http://127.0.0.1:{allowed_port}/redir-loop"),
        ));
        assert_eq!(blocked_loop.status, 400);

        // Also explicitly exercise the curl fallback path to verify it does not follow redirects.
        if curl_is_available() {
            let curl_single_hop = execute_curl_fallback(
                &NativeHttpRequest::new(
                    "GET",
                    format!("http://127.0.0.1:{allowed_port}/redir-to-disallowed"),
                ),
                5_000,
                OsHttpPlatform::MacOsUrlSession,
            );
            assert_eq!(
                curl_single_hop.status, 302,
                "expected 302 from curl fallback, got {curl_single_hop:?}"
            );
            assert!(
                curl_single_hop
                    .headers
                    .get("location")
                    .is_some_and(|v| !v.is_empty()),
                "expected non-empty location header from curl fallback, got {curl_single_hop:?}"
            );
        }

        stop.store(true, Ordering::SeqCst);
        let _ = allowed_thread.join();
        let _ = disallowed_thread.join();

        assert_eq!(
            disallowed_hits.load(Ordering::SeqCst),
            0,
            "Disallowed listener must receive zero requests"
        );
    }
}
