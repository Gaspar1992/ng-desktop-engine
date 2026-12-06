use super::bootstrap_js::NG_NATIVE_BOOTSTRAP_JS;
use super::host_bridge::{HostAsyncCompletion, HostBridge};
use super::jsc_sys::JscSys;
pub use super::quickjs_engine::QuickJsEngine;
use crate::desktop::NativeHttpEngine;
use crate::engine::{EngineError, EventPayload};
use std::sync::{Arc, Mutex};

/// Hexagonal port for embedded JavaScript engines (`JavaScriptCore`, `QuickJS-NG`, etc.).
/// Decouples `RenderEngine` and `JsRuntime` from any specific JS VM implementation.
pub trait JsEngineBackend {
    fn engine_name(&self) -> &str;
    fn is_jit_enabled(&self) -> bool;
    fn attach_http_engine(&mut self, _engine: Arc<Mutex<NativeHttpEngine>>) {}
    fn attach_host_bridge(&mut self, _bridge: Arc<HostBridge>) {}
    fn eval_script(&mut self, js_code: &str) -> Result<String, EngineError>;
    fn dispatch_js_event(&mut self, node_var: &str, event_name: &str) -> Result<(), EngineError> {
        self.dispatch_js_event_with_payload(node_var, event_name, &EventPayload::None)
    }
    fn dispatch_js_event_with_payload(
        &mut self,
        node_var: &str,
        event_name: &str,
        payload: &EventPayload,
    ) -> Result<(), EngineError>;
    fn drain_native_commands(&mut self) -> Result<String, EngineError>;

    /// Dispatches a JS event and drains queued native scene mutations in one bridge roundtrip.
    fn dispatch_and_drain(
        &mut self,
        node_var: &str,
        event_name: &str,
        payload: &EventPayload,
    ) -> Result<String, EngineError> {
        self.dispatch_js_event_with_payload(node_var, event_name, payload)?;
        self.drain_native_commands()
    }

    /// Resolves host completions, ticks elapsed JS timers, and drains scene mutations in one roundtrip.
    fn tick_and_drain(
        &mut self,
        now_ms: u64,
        completions: &[HostAsyncCompletion],
    ) -> Result<String, EngineError> {
        for completion in completions {
            let payload = if completion.payload_json.trim().is_empty() {
                "null"
            } else {
                completion.payload_json.as_str()
            };
            let script = format!(
                "if (globalThis.__NG_NATIVE__ && typeof globalThis.__NG_NATIVE__.__resolveHostCallback === 'function') {{ globalThis.__NG_NATIVE__.__resolveHostCallback({}, {payload}); }}",
                completion.callback_id
            );
            let _ = self.eval_script(&script)?;
        }
        let timer_script = format!(
            "if (globalThis.__NG_NATIVE__ && typeof globalThis.__NG_NATIVE__.__tickTimers === 'function') {{ globalThis.__NG_NATIVE__.__tickTimers({now_ms}); }}"
        );
        let _ = self.eval_script(&timer_script)?;
        self.drain_native_commands()
    }
}

/// High-performance Apple/WebKit `JavaScriptCore` (JSC) adapter with 4-tier JIT (`libjavascriptcoregtk-6.0.so.1`).
pub struct JscEngine {
    jsc: Option<JscSys>,
    fallback: Option<QuickJsEngine>,
}

impl Default for JscEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl JscEngine {
    pub fn new() -> Self {
        let jsc = JscSys::try_load();
        let fallback = jsc.as_ref().map_or_else(
            || Some(QuickJsEngine::new()),
            |sys| {
                let _ = sys.eval(NG_NATIVE_BOOTSTRAP_JS);
                None
            },
        );
        Self { jsc, fallback }
    }

    pub fn is_native_jsc_loaded(&self) -> bool {
        self.jsc.is_some()
    }
}

pub(super) fn format_event_payload_js(payload: &EventPayload) -> String {
    match payload {
        EventPayload::None => String::from("{}"),
        EventPayload::Text(t) => format!("{{ value: {t:?} }}"),
        EventPayload::Bool(b) => format!("{{ value: {b}, active: {b}, checked: {b} }}"),
        EventPayload::Int(n) => format!("{{ value: {n} }}"),
    }
}

pub(super) fn format_completions_js(completions: &[HostAsyncCompletion]) -> String {
    let mut items = Vec::with_capacity(completions.len());
    for c in completions {
        let payload = if c.payload_json.trim().is_empty() {
            "null"
        } else {
            c.payload_json.as_str()
        };
        items.push(format!("[{}, {payload}]", c.callback_id));
    }
    format!("[{}]", items.join(","))
}

pub(super) fn combine_eval_and_drain(primary: &str, followup: &str) -> String {
    let mut combined = String::new();
    for chunk in [primary.trim(), followup.trim()] {
        if !chunk.is_empty() && chunk != "undefined" {
            if !combined.is_empty() {
                combined.push('\n');
            }
            combined.push_str(chunk);
        }
    }
    combined
}

fn jsc_eval_and_drain_with_microtasks(jsc: &JscSys, call: &str) -> Result<String, EngineError> {
    let primary = jsc.eval(call).map_err(EngineError::ScriptSyntaxError)?;
    let followup = jsc
        .eval("globalThis.__NG_NATIVE__.__drainQueue()")
        .map_err(EngineError::ScriptSyntaxError)?;
    Ok(combine_eval_and_drain(&primary, &followup))
}

impl JsEngineBackend for JscEngine {
    fn engine_name(&self) -> &str {
        if self.jsc.is_some() {
            if cfg!(target_os = "macos") {
                "JavaScriptCore JIT (JavaScriptCore.framework)"
            } else {
                "JavaScriptCore JIT (libjavascriptcoregtk-6.0.so.1)"
            }
        } else {
            "JavaScriptCore (Portable ES2024 Fallback: QuickJS-NG)"
        }
    }

    fn is_jit_enabled(&self) -> bool {
        self.jsc.is_some()
    }

    fn attach_http_engine(&mut self, engine: Arc<Mutex<NativeHttpEngine>>) {
        if let Some(jsc) = &self.jsc {
            jsc.set_http_engine(engine);
        } else if let Some(fallback) = &mut self.fallback {
            fallback.attach_http_engine(engine);
        }
    }

    fn attach_host_bridge(&mut self, bridge: Arc<HostBridge>) {
        if let Some(jsc) = &self.jsc {
            jsc.set_host_bridge(bridge);
        } else if let Some(fallback) = &mut self.fallback {
            fallback.attach_host_bridge(bridge);
        }
    }

    fn eval_script(&mut self, js_code: &str) -> Result<String, EngineError> {
        if let Some(jsc) = &self.jsc {
            jsc.eval(js_code).map_err(EngineError::ScriptSyntaxError)
        } else if let Some(fallback) = &mut self.fallback {
            fallback.eval_script(js_code)
        } else {
            Err(EngineError::ScriptSyntaxError(String::from(
                "No JavaScript engine initialized",
            )))
        }
    }

    fn dispatch_js_event_with_payload(
        &mut self,
        node_var: &str,
        event_name: &str,
        payload: &EventPayload,
    ) -> Result<(), EngineError> {
        if let Some(jsc) = &self.jsc {
            let payload_js = format_event_payload_js(payload);
            let call = format!(
                "globalThis.__NG_NATIVE__.__dispatchEvent({node_var:?}, {event_name:?}, {payload_js}); globalThis.__NG_NATIVE__.__flushTimers();"
            );
            let _ = jsc.eval(&call).map_err(EngineError::ScriptSyntaxError)?;
            Ok(())
        } else if let Some(fallback) = &mut self.fallback {
            fallback.dispatch_js_event_with_payload(node_var, event_name, payload)
        } else {
            Ok(())
        }
    }

    fn dispatch_and_drain(
        &mut self,
        node_var: &str,
        event_name: &str,
        payload: &EventPayload,
    ) -> Result<String, EngineError> {
        if let Some(jsc) = &self.jsc {
            let payload_js = format_event_payload_js(payload);
            let call = format!(
                "globalThis.__NG_NATIVE__.__dispatchAndDrain({node_var:?}, {event_name:?}, {payload_js})"
            );
            jsc_eval_and_drain_with_microtasks(jsc, &call)
        } else if let Some(fallback) = &mut self.fallback {
            fallback.dispatch_and_drain(node_var, event_name, payload)
        } else {
            Ok(String::new())
        }
    }

    fn tick_and_drain(
        &mut self,
        now_ms: u64,
        completions: &[HostAsyncCompletion],
    ) -> Result<String, EngineError> {
        if let Some(jsc) = &self.jsc {
            let call = if completions.is_empty() {
                format!("globalThis.__NG_NATIVE__.__tickAndDrain({now_ms})")
            } else {
                let completions_js = format_completions_js(completions);
                format!("globalThis.__NG_NATIVE__.__tickAndDrain({now_ms}, {completions_js})")
            };
            jsc_eval_and_drain_with_microtasks(jsc, &call)
        } else if let Some(fallback) = &mut self.fallback {
            fallback.tick_and_drain(now_ms, completions)
        } else {
            Ok(String::new())
        }
    }

    fn drain_native_commands(&mut self) -> Result<String, EngineError> {
        if let Some(jsc) = &self.jsc {
            jsc.eval("globalThis.__NG_NATIVE__.__drainQueue()")
                .map_err(EngineError::ScriptSyntaxError)
        } else if let Some(fallback) = &mut self.fallback {
            fallback.drain_native_commands()
        } else {
            Ok(String::new())
        }
    }
}

/// Polymorphic JS engine wrapper resolved via Factory Method from `angular.json` `jsEngine`.
pub enum AnyJsEngine {
    Jsc(JscEngine),
    QuickJs(QuickJsEngine),
}

impl Default for AnyJsEngine {
    fn default() -> Self {
        Self::Jsc(JscEngine::new())
    }
}

impl AnyJsEngine {
    pub fn from_config(engine_kind: &str) -> Result<Self, EngineError> {
        match engine_kind {
            "jsc" | "javascriptcore" => Ok(Self::Jsc(JscEngine::new())),
            "quickjs" | "rquickjs" => Ok(Self::QuickJs(QuickJsEngine::new())),
            other => Err(EngineError::ConfigError(format!(
                "Unsupported jsEngine '{other}'. Expected 'jsc' or 'quickjs'."
            ))),
        }
    }
}

impl JsEngineBackend for AnyJsEngine {
    fn engine_name(&self) -> &str {
        match self {
            Self::Jsc(e) => e.engine_name(),
            Self::QuickJs(e) => e.engine_name(),
        }
    }

    fn is_jit_enabled(&self) -> bool {
        match self {
            Self::Jsc(e) => e.is_jit_enabled(),
            Self::QuickJs(e) => e.is_jit_enabled(),
        }
    }

    fn attach_http_engine(&mut self, engine: Arc<Mutex<NativeHttpEngine>>) {
        match self {
            Self::Jsc(e) => e.attach_http_engine(engine),
            Self::QuickJs(e) => e.attach_http_engine(engine),
        }
    }

    fn attach_host_bridge(&mut self, bridge: Arc<HostBridge>) {
        match self {
            Self::Jsc(e) => e.attach_host_bridge(bridge),
            Self::QuickJs(e) => e.attach_host_bridge(bridge),
        }
    }

    fn eval_script(&mut self, js_code: &str) -> Result<String, EngineError> {
        match self {
            Self::Jsc(e) => e.eval_script(js_code),
            Self::QuickJs(e) => e.eval_script(js_code),
        }
    }

    fn dispatch_js_event_with_payload(
        &mut self,
        node_var: &str,
        event_name: &str,
        payload: &EventPayload,
    ) -> Result<(), EngineError> {
        match self {
            Self::Jsc(e) => e.dispatch_js_event_with_payload(node_var, event_name, payload),
            Self::QuickJs(e) => e.dispatch_js_event_with_payload(node_var, event_name, payload),
        }
    }

    fn dispatch_and_drain(
        &mut self,
        node_var: &str,
        event_name: &str,
        payload: &EventPayload,
    ) -> Result<String, EngineError> {
        match self {
            Self::Jsc(e) => e.dispatch_and_drain(node_var, event_name, payload),
            Self::QuickJs(e) => e.dispatch_and_drain(node_var, event_name, payload),
        }
    }

    fn tick_and_drain(
        &mut self,
        now_ms: u64,
        completions: &[HostAsyncCompletion],
    ) -> Result<String, EngineError> {
        match self {
            Self::Jsc(e) => e.tick_and_drain(now_ms, completions),
            Self::QuickJs(e) => e.tick_and_drain(now_ms, completions),
        }
    }

    fn drain_native_commands(&mut self) -> Result<String, EngineError> {
        match self {
            Self::Jsc(e) => e.drain_native_commands(),
            Self::QuickJs(e) => e.drain_native_commands(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_jsc_and_quickjs_engines_queue_and_drain_ng_native_bridge_calls() {
        let bridge_script = r#"
            __NG_NATIVE__.createElement("win", "ng-window");
            __NG_NATIVE__.setText("win", "Dual Engine Window");
            __NG_NATIVE__.createElement("btn", "ng-button");
            __NG_NATIVE__.setAttribute("btn", "halign", "center");
            __NG_NATIVE__.appendChild("win", "btn");
        "#;

        for kind in ["jsc", "quickjs"] {
            let mut engine = AnyJsEngine::from_config(kind).unwrap();
            engine.eval_script(bridge_script).unwrap();
            let batch = engine.drain_native_commands().unwrap();
            assert!(batch.contains("create win ng-window"));
            assert!(batch.contains("text win Dual Engine Window"));
            assert!(batch.contains("attr btn halign center"));
            assert!(batch.contains("append win btn"));
        }
    }

    #[test]
    fn jsc_engine_executes_es2024_and_live_event_closures() {
        let mut jsc = JscEngine::new();
        if jsc.is_native_jsc_loaded() {
            assert!(jsc.is_jit_enabled());
            let script = r#"
                let counter = 10;
                __NG_NATIVE__.createElement("lbl", "ng-label");
                __NG_NATIVE__.createElement("btn", "ng-button");
                __NG_NATIVE__.listen("btn", "clicked", () => {
                    counter += 5;
                    __NG_NATIVE__.setText("lbl", `Counter: ${counter}`);
                });
            "#;
            jsc.eval_script(script).unwrap();
            let _ = jsc.drain_native_commands().unwrap();

            jsc.dispatch_js_event("btn", "clicked").unwrap();
            let after_click = jsc.drain_native_commands().unwrap();
            assert_eq!(after_click.trim(), "text lbl Counter: 15");

            let single_roundtrip = jsc
                .dispatch_and_drain("btn", "clicked", &EventPayload::None)
                .unwrap();
            assert_eq!(single_roundtrip.trim(), "text lbl Counter: 20");

            jsc.eval_script("__NG_NATIVE__.destroyNode('btn');")
                .unwrap();
            let _ = jsc.drain_native_commands().unwrap();
            let after_destroy = jsc
                .dispatch_and_drain("btn", "clicked", &EventPayload::None)
                .unwrap();
            assert_eq!(after_destroy.trim(), "");
        }
    }

    #[test]
    fn jsc_drains_promise_microtasks_within_the_same_dispatch_tick() {
        let mut jsc = JscEngine::new();
        let script = r#"
            __NG_NATIVE__.createElement("lbl", "ng-label");
            __NG_NATIVE__.createElement("btn", "ng-button");
            __NG_NATIVE__.listen("btn", "clicked", () => {
                Promise.resolve("jsc-microtask").then((msg) => {
                    __NG_NATIVE__.setText("lbl", `Ready:${msg}`);
                });
            });
        "#;
        jsc.eval_script(script).unwrap();
        let _ = jsc.drain_native_commands().unwrap();

        let after_click = jsc
            .dispatch_and_drain("btn", "clicked", &EventPayload::None)
            .unwrap();
        assert_eq!(after_click.trim(), "text lbl Ready:jsc-microtask");
    }

    #[test]
    fn any_js_engine_rejects_unknown_backend_and_reports_syntax_errors() {
        assert!(AnyJsEngine::from_config("unknown-vm").is_err());
        let mut qjs = AnyJsEngine::from_config("quickjs").expect("quickjs engine");
        assert!(qjs.eval_script("const x = (").is_err());
    }
}
