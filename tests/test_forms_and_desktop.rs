use ng_native_engine::desktop::DesktopServices;
use ng_native_engine::engine::{EventPayload, RenderEngine};
use ng_native_engine::platforms::HeadlessBackend;
use ng_native_engine::runtime::{JsEngineBackend, JsRuntime};

#[test]
fn phase4_interactive_form_controls_and_typed_event_payloads() {
    let js_bundle = r#"
        __NG_NATIVE__.createElement("win", "ng-window");
        __NG_NATIVE__.setText("win", "Form Controls Window");
        __NG_NATIVE__.createElement("box", "ng-box");
        __NG_NATIVE__.createElement("entry", "ng-entry");
        __NG_NATIVE__.setAttribute("entry", "placeholder", "Username...");
        __NG_NATIVE__.setText("entry", "InitialUser");
        __NG_NATIVE__.createElement("sw", "ng-switch");
        __NG_NATIVE__.setAttribute("sw", "active", "false");
        __NG_NATIVE__.createElement("chk", "ng-checkbox");
        __NG_NATIVE__.setText("chk", "Accept license");
        __NG_NATIVE__.setAttribute("chk", "active", "true");
        __NG_NATIVE__.createElement("slider", "ng-slider");
        __NG_NATIVE__.setAttribute("slider", "min", "0");
        __NG_NATIVE__.setAttribute("slider", "max", "100");
        __NG_NATIVE__.setAttribute("slider", "value", "45");
        __NG_NATIVE__.createElement("sel", "ng-select");
        __NG_NATIVE__.setAttribute("sel", "options", "Gtk4,WinUI3,AppKit");
        __NG_NATIVE__.setAttribute("sel", "selected", "0");
        __NG_NATIVE__.createElement("summary", "ng-label");
        __NG_NATIVE__.setText("summary", "User: InitialUser | Dark: false | Vol: 45");
        __NG_NATIVE__.appendChild("box", "entry");
        __NG_NATIVE__.appendChild("box", "sw");
        __NG_NATIVE__.appendChild("box", "chk");
        __NG_NATIVE__.appendChild("box", "slider");
        __NG_NATIVE__.appendChild("box", "sel");
        __NG_NATIVE__.appendChild("box", "summary");
        __NG_NATIVE__.appendChild("win", "box");

        globalThis.__formState = { user: "InitialUser", dark: false, vol: 45 };
        function syncSummary() {
            const s = globalThis.__formState;
            __NG_NATIVE__.setText("summary", "User: " + s.user + " | Dark: " + s.dark + " | Vol: " + s.vol);
        }

        __NG_NATIVE__.listen("entry", "input", function(evt) {
            globalThis.__formState.user = evt.value;
            __NG_NATIVE__.setText("entry", evt.value);
            syncSummary();
        });
        __NG_NATIVE__.listen("sw", "toggled", function(evt) {
            globalThis.__formState.dark = evt.checked;
            __NG_NATIVE__.setAttribute("sw", "active", evt.checked ? "true" : "false");
            syncSummary();
        });
        __NG_NATIVE__.listen("slider", "value-changed", function(evt) {
            globalThis.__formState.vol = evt.value;
            __NG_NATIVE__.setAttribute("slider", "value", String(evt.value));
            syncSummary();
        });
    "#;

    let mut engine = RenderEngine::new(HeadlessBackend::new());
    let mut runtime = JsRuntime::from_engine_config("jsc").unwrap();
    runtime.eval_js(&mut engine, js_bundle).unwrap();

    let win = runtime.resolve_var("win").unwrap();
    let initial_preview = engine.render_window_preview(win).unwrap();
    assert!(initial_preview.contains("[Entry: \"InitialUser\"]"));
    assert!(initial_preview.contains("[Switch: OFF]"));
    assert!(initial_preview.contains("[x] Accept license"));
    assert!(initial_preview.contains("[Slider: 45 (0..100)]"));
    assert!(initial_preview.contains("[Select: \"Gtk4\" (0)]"));

    if runtime.js_engine().is_jit_enabled() {
        runtime
            .trigger_event_with_payload(
                &mut engine,
                "entry",
                "input",
                &EventPayload::Text(String::from("GraceHopper")),
            )
            .unwrap();
        runtime
            .trigger_event_with_payload(&mut engine, "sw", "toggled", &EventPayload::Bool(true))
            .unwrap();
        runtime
            .trigger_event_with_payload(
                &mut engine,
                "slider",
                "value-changed",
                &EventPayload::Int(90),
            )
            .unwrap();

        let updated_preview = engine.render_window_preview(win).unwrap();
        assert!(updated_preview.contains("User: GraceHopper | Dark: true | Vol: 90"));
        assert!(updated_preview.contains("[Entry: \"GraceHopper\"]"));
        assert!(updated_preview.contains("[Switch: ON]"));
        assert!(updated_preview.contains("[Slider: 90 (0..100)]"));
    }
}

#[test]
fn phase5_desktop_services_and_native_http_bridge() {
    let js_bundle = r#"
        const cfg = __NG_NATIVE__.configureHttp({
            useFetchTransport: true,
            xsrfEnabled: true,
            xsrfCookieName: "NG-XSRF",
            xsrfHeaderName: "X-NG-XSRF",
            xsrfTokenValue: "tok-99",
            maxParallelConnections: 12,
            cacheEnabled: true
        });
        __NG_NATIVE__.registerHttpEndpoint("GET", "https://api.ng-native.dev/version", 200, '{"version":"0.5.0"}');
        __NG_NATIVE__.registerHttpEndpoint("POST", "https://api.example.test/graphql", 200, '{"data":{"ok":true}}');
        const res = __NG_NATIVE__.httpRequest("GET", "https://api.ng-native.dev/version", undefined, {
            headers: { "Accept": "application/json", "X-App": "desktop-suite" }
        });
        const batchRes = __NG_NATIVE__.httpBatchRequest([
            { method: "GET", url: "https://api.ng-native.dev/version" },
            { method: "POST", url: "https://api.example.test/graphql", body: '{"query":"{ok}"}' }
        ]);
        const parsed = JSON.parse(res.body);
        __NG_NATIVE__.setSystemTheme("light");
        __NG_NATIVE__.setClipboard("Clip:" + parsed.version);
        const clip = __NG_NATIVE__.getClipboard();
        const theme = __NG_NATIVE__.getSystemTheme();
        const opened = __NG_NATIVE__.openFileDialog("Open", "/etc/hostname");

        __NG_NATIVE__.createElement("win", "ng-window");
        __NG_NATIVE__.setText("win", "Phase 5 Desktop Window");
        __NG_NATIVE__.createElement("lbl", "ng-label");
        __NG_NATIVE__.setText("lbl", `Theme:${theme} | ${clip} | File:${opened} | Platform:${cfg.platform} | Gql:${batchRes[1].callKind}`);
        __NG_NATIVE__.appendChild("win", "lbl");
    "#;

    let mut engine = RenderEngine::new(HeadlessBackend::new());
    let mut runtime = JsRuntime::from_engine_config("jsc").unwrap();
    if !runtime.js_engine().is_jit_enabled() {
        runtime.desktop_mut().register_http_endpoint(
            "GET",
            "https://api.ng-native.dev/version",
            200,
            r#"{"version":"0.5.0"}"#,
        );
        let res =
            runtime
                .desktop_mut()
                .execute_http(&ng_native_engine::desktop::NativeHttpRequest::new(
                    "GET",
                    "https://api.ng-native.dev/version",
                ));
        assert_eq!(res.status, 200);
        return;
    }
    runtime.eval_js(&mut engine, js_bundle).unwrap();

    let win = runtime.resolve_var("win").unwrap();
    let preview = engine.render_window_preview(win).unwrap();
    assert!(preview.contains("Theme:light | Clip:0.5.0 | File:/etc/hostname"));
    assert_eq!(runtime.desktop().theme().as_str(), "light");
    assert_eq!(runtime.desktop().clipboard(), "Clip:0.5.0");

    if runtime.js_engine().is_jit_enabled() {
        assert!(
            preview.contains("Platform:linux-libsoup-3.0")
                || preview.contains("Platform:macos-")
                || preview.contains("Platform:windows-")
        );
        assert!(preview.contains("Gql:graphql"));
        let history = runtime.desktop().http_history();
        assert_eq!(history.len(), 3);
        assert_eq!(
            history[0].headers.get("X-App").map(String::as_str),
            Some("desktop-suite")
        );
        assert_eq!(
            history[2].headers.get("X-NG-XSRF").map(String::as_str),
            Some("tok-99")
        );
    }
}

#[test]
fn nivel1_native_sqlite_ffi_and_system_env() {
    let mut desktop = DesktopServices::new();
    desktop
        .sqlite_mut()
        .execute("CREATE TABLE IF NOT EXISTS items (id INTEGER PRIMARY KEY, name TEXT);")
        .unwrap();
    desktop
        .sqlite_mut()
        .execute("INSERT INTO items (id, name) VALUES (25, 'Notebook');")
        .unwrap();

    if desktop.sqlite().is_native_loaded() {
        let json = desktop
            .sqlite()
            .query_json("SELECT id, name FROM items ORDER BY id ASC;")
            .unwrap();
        assert_eq!(json, r#"[{"id":25,"name":"Notebook"}]"#);
    }

    assert_ne!(desktop.system_env().locale(), "");
    assert_ne!(desktop.system_env().timezone(), "");
    let resolved_asset = desktop
        .system_env()
        .resolve_image_asset("https://cdn.example.com/assets/avatar-6.png", Some(180))
        .replace('\\', "/");
    assert!(resolved_asset.contains("/images/img_"));
    assert!(resolved_asset.ends_with(".png?w=180"));

    desktop.system_env_mut().set_network_status(false, false);
    assert_eq!(desktop.system_env().connectivity(), "offline");
    desktop.system_env_mut().log_error("Timeout warning");
    assert_eq!(desktop.system_env().error_logs(), ["Timeout warning"]);
}

#[test]
fn nivel3_compute_pool_xdg_fs_watcher_and_native_drop_target() {
    use ng_native_engine::desktop::XdgDirKind;
    use ng_native_engine::platforms::gtk4_callbacks::{
        drain_pending_events, enqueue_event_with_payload, pack_node_id,
    };

    let desktop = DesktopServices::new();
    let catalog = vec![
        String::from("alpha"),
        String::from("bravo"),
        String::from("delta"),
        String::from("deluxe"),
    ];
    let matches = desktop.compute().fuzzy_filter(&catalog, "delta", 3);
    assert_eq!(matches[0].value, "delta");
    assert_eq!(matches[0].score, 1000);
    assert_eq!(desktop.compute().fnv1a_hex("delta").len(), 16);

    let cfg_path = desktop
        .fs_manager()
        .resolve_xdg_path(XdgDirKind::Data, "exports/favorites.json")
        .unwrap();
    assert!(
        cfg_path
            .to_string_lossy()
            .replace('\\', "/")
            .contains("exports/favorites.json")
    );
    assert!(
        desktop
            .fs_manager()
            .resolve_xdg_path(XdgDirKind::Data, "../secrets.json")
            .is_err()
    );

    let mut engine = RenderEngine::new(HeadlessBackend::default());
    let mut runtime = JsRuntime::new();
    let js_bundle = r#"
        __NG_NATIVE__.createElement("win", "ng-window");
        __NG_NATIVE__.createElement("dropZone", "ng-box");
        __NG_NATIVE__.createElement("lbl", "ng-label");
        __NG_NATIVE__.setAttribute("dropZone", "drop-target", "true");
        __NG_NATIVE__.appendChild("dropZone", "lbl");
        __NG_NATIVE__.appendChild("win", "dropZone");

        const cfgPath = __NG_NATIVE__.fsResolvePath("data", "favorites.json");
        __NG_NATIVE__.fsWatchFile(cfgPath);
        __NG_NATIVE__.fsWriteText(cfgPath, "alpha,delta");
        const changed = __NG_NATIVE__.fsPollChangedFiles();
        const scored = __NG_NATIVE__.computeFuzzyFilter(["alpha", "delta"], "del", 1);
        const topName = scored.length > 0 ? scored[0].value : "none";
        __NG_NATIVE__.setText("lbl", `Top:${topName}|Changed:${changed.length}`);

        __NG_NATIVE__.listen("dropZone", "file-drop", function(evt) {
            __NG_NATIVE__.setText("lbl", `Dropped:${evt.value}`);
        });
    "#;
    runtime.eval_js(&mut engine, js_bundle).unwrap();
    let win = runtime.resolve_var("win").unwrap();
    let drop_zone = runtime.resolve_var("dropZone").unwrap();

    if runtime.js_engine().is_jit_enabled() {
        let preview = engine.render_window_preview(win).unwrap();
        assert!(preview.contains("Top:delta|Changed:1"));

        let _ = drain_pending_events();
        enqueue_event_with_payload(
            pack_node_id(drop_zone),
            "file-drop",
            EventPayload::Text(String::from("/tmp/team.json")),
        );
        let events = drain_pending_events();
        assert_eq!(events.len(), 1);
        runtime
            .trigger_node_event_with_payload(
                &mut engine,
                events[0].node,
                &events[0].event_name,
                &events[0].payload,
            )
            .unwrap();
        let after_drop = engine.render_window_preview(win).unwrap();
        assert!(after_drop.contains("Dropped:/tmp/team.json"));
    }
}

#[test]
fn blocks_file_drop_event_when_filesystem_drop_permission_is_denied() {
    let denied_cfg = ng_native_engine::config::AngularNativeConfig::default_standalone("drop-deny");
    let mut denied_engine = RenderEngine::new(HeadlessBackend::new());
    let mut denied_rt = JsRuntime::from_config(&denied_cfg).unwrap();
    let deny_bundle = r#"
        __NG_NATIVE__.createElement("win", "ng-window");
        __NG_NATIVE__.createElement("dropZone", "ng-box");
        __NG_NATIVE__.createElement("lbl", "ng-label");
        __NG_NATIVE__.setText("lbl", "Safe");
        __NG_NATIVE__.appendChild("dropZone", "lbl");
        __NG_NATIVE__.appendChild("win", "dropZone");
        __NG_NATIVE__.listen("dropZone", "file-drop", function(evt) {
            __NG_NATIVE__.setText("lbl", `Leaked:${evt.value}`);
        });
    "#;
    denied_rt.eval_js(&mut denied_engine, deny_bundle).unwrap();
    let deny_win = denied_rt.resolve_var("win").unwrap();
    let deny_zone = denied_rt.resolve_var("dropZone").unwrap();
    denied_rt
        .trigger_node_event_with_payload(
            &mut denied_engine,
            deny_zone,
            "file-drop",
            &EventPayload::Text(String::from("/etc/shadow")),
        )
        .unwrap();
    let deny_preview = denied_engine.render_window_preview(deny_win).unwrap();
    assert!(deny_preview.contains("Safe"), "{deny_preview}");
    assert!(!deny_preview.contains("/etc/shadow"), "{deny_preview}");
}

#[test]
fn gtk4_text_view_changed_event_emits_real_buffer_text() {
    use ng_native_engine::platforms::GtkLinuxBackend;

    let backend = GtkLinuxBackend::new();
    if !backend.is_native_display_active() {
        return;
    }

    let mut engine = RenderEngine::new(backend);
    let mut runtime = JsRuntime::new();
    let js_bundle = r#"
        __NG_NATIVE__.createElement("win", "ng-window");
        __NG_NATIVE__.setText("win", "GTK4 TextView Test");
        __NG_NATIVE__.createElement("box", "ng-box");
        __NG_NATIVE__.createElement("tv", "ng-text-view");
        __NG_NATIVE__.createElement("lbl", "ng-label");
        __NG_NATIVE__.setText("tv", "Initial");
        __NG_NATIVE__.appendChild("box", "tv");
        __NG_NATIVE__.appendChild("box", "lbl");
        __NG_NATIVE__.appendChild("win", "box");
        __NG_NATIVE__.listen("tv", "input", function(evt) {
            __NG_NATIVE__.setText("lbl", `Observed:${evt.value}`);
        });
    "#;
    runtime.eval_js(&mut engine, js_bundle).unwrap();
    let win = runtime.resolve_var("win").unwrap();
    let tv = runtime.resolve_var("tv").unwrap();

    let _ = engine.backend().step_native_events(false);
    runtime
        .eval_js(
            &mut engine,
            r#"__NG_NATIVE__.setText("tv", "Line 1\nLine 2");"#,
        )
        .unwrap();

    // Programmatic setText must not emit spurious user "input" events.
    let suppressed = engine.backend().step_native_events(false);
    assert!(
        !suppressed
            .iter()
            .any(|ev| ev.node == tv && ev.event_name == "input"),
        "Programmatic setText should not emit user input event: {suppressed:?}"
    );

    // Simulate user-initiated buffer change callback and verify live GtkTextBuffer readout.
    ng_native_engine::platforms::gtk4_callbacks::enqueue_event_with_payload(
        ng_native_engine::platforms::gtk4_callbacks::pack_node_id(tv),
        "input",
        EventPayload::None,
    );
    let events = engine.backend().step_native_events(false);
    let changed = events
        .iter()
        .find(|ev| ev.node == tv && ev.event_name == "input")
        .expect("GTK4 TextView input event should be captured");
    assert_eq!(
        changed.payload,
        EventPayload::Text(String::from("Line 1\nLine 2"))
    );

    runtime
        .trigger_node_event_with_payload(
            &mut engine,
            changed.node,
            &changed.event_name,
            &changed.payload,
        )
        .unwrap();
    if runtime.js_engine().is_jit_enabled() {
        let preview = engine.render_window_preview(win).unwrap();
        assert!(
            preview.contains("Observed:Line 1\u{1e}Line 2")
                || preview.contains("Observed:Line 1\nLine 2")
        );
    }
}

#[test]
fn physical_tray_menu_events_reach_js_runtime_via_tick() {
    use ng_native_engine::config::{AngularNativeConfig, AppPermissions};
    use ng_native_engine::desktop::NativeMenuTrayEvent;
    use ng_native_engine::runtime::JsRuntime;

    let mut cfg = AngularNativeConfig::default_standalone("ng-tray-e2e");
    cfg.js_engine = String::from("quickjs");
    cfg.permissions = AppPermissions::allow_all_sandboxed();
    let mut runtime = JsRuntime::from_config(&cfg).expect("quickjs runtime");
    let mut engine = RenderEngine::new(HeadlessBackend::new());

    let script = r#"
        __NG_NATIVE__.createElement("win", "ng-window");
        __NG_NATIVE__.createElement("lbl", "ng-label");
        __NG_NATIVE__.appendChild("win", "lbl");
        globalThis.__captured = [];
        __NG_NATIVE__.listen("__host__", "menu-action", (raw) => {
          globalThis.__captured.push("menu:" + (raw?.value ?? JSON.stringify(raw)));
        });
        __NG_NATIVE__.listen("__host__", "tray-action", (raw) => {
          globalThis.__captured.push("tray:" + (raw?.value ?? JSON.stringify(raw)));
          __NG_NATIVE__.setText("lbl", globalThis.__captured.join("|"));
        });
    "#;
    runtime.eval_js(&mut engine, script).unwrap();

    runtime
        .host_bridge()
        .inject_tray_menu_event(NativeMenuTrayEvent::MenuAction(String::from("file.new")));
    runtime
        .host_bridge()
        .inject_tray_menu_event(NativeMenuTrayEvent::TrayAction(String::from("tray.quit")));

    let ticked = runtime.tick(&mut engine).unwrap();
    assert!(
        ticked,
        "tick should report activity from injected OS tray/menu events"
    );

    let win = runtime.resolve_primary_window().unwrap();
    let preview = engine.render_window_preview(win).unwrap();
    assert!(
        preview.contains("file.new") && preview.contains("tray.quit"),
        "preview:\n{preview}"
    );
}
