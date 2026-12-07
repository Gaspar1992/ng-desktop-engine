use ng_native_engine::config::{AngularNativeConfig, extract_cli_flag};
use ng_native_engine::desktop::{
    SingleInstanceOutcome, acquire_single_instance, classify_launch_args,
};
use ng_native_engine::engine::{NodeId, RenderEngine};
use ng_native_engine::ipc::test_harness::{
    TestHarnessState, emit_status_error, emit_status_line, run_stdio_harness,
};
use ng_native_engine::ipc::{HmrIpcServer, HmrMessage, HmrResponse};
use ng_native_engine::packager::{
    InstallerBuildOptions, InstallerBuildStatus, InstallerFormat,
    build_all_installers_with_options, build_installer_with_options,
    build_installers_for_host_with_options, stage_all_distributions, stage_linux_distribution,
};
use ng_native_engine::platforms::{AnyPlatformBackend, PlatformBackend};
use ng_native_engine::runtime::{JsEngineBackend, JsRuntime, NativeServerWorker};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};

fn bundle_modified_time(path: &str) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn handle_hmr_messages(
    server: &mut HmrIpcServer,
    engine: &mut RenderEngine<AnyPlatformBackend>,
    js_runtime: &mut JsRuntime,
    win_id: NodeId,
) -> bool {
    let mut handled = false;
    for (cid, msg) in server.poll_messages() {
        handled = true;
        match msg {
            HmrMessage::Reload { script } => {
                if let Err(err) = js_runtime.hot_reload(engine, &script) {
                    eprintln!("[HMR IPC Error] Failed to reload bundle: {err:?}");
                    server.send_response(cid, &HmrResponse::Error(format!("{err:?}")));
                } else {
                    println!("\n[HMR IPC] Applied live update (signals preserved):");
                    println!("{}", engine.render_window_preview(win_id).unwrap());
                    server.send_response(cid, &HmrResponse::Ok { reloaded: true });
                }
            }
            HmrMessage::ReloadServer { bundle_js } => {
                match js_runtime.reload_server_bundle(&bundle_js, true) {
                    Ok(()) => server.send_response(cid, &HmrResponse::Ok { reloaded: true }),
                    Err(err) => server.send_response(cid, &HmrResponse::Error(err)),
                }
            }
            HmrMessage::Eval { code } => match js_runtime.eval_js(engine, &code) {
                Ok(res) => server.send_response(cid, &HmrResponse::EvalResult(res)),
                Err(err) => {
                    server.send_response(cid, &HmrResponse::Error(format!("{err:?}")));
                }
            },
            HmrMessage::Ping => {
                server.send_response(cid, &HmrResponse::Pong);
            }
        }
    }
    handled
}

fn resolve_bundle_candidate_path(cfg: &AngularNativeConfig, filename: &str) -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from(format!("{}/{filename}", cfg.output_path))];
    if let Ok(exe_path) = env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        candidates.push(exe_dir.join(filename));
        candidates.push(exe_dir.join(format!("../Resources/{filename}")));
        candidates.push(exe_dir.join(format!("../share/{}/{filename}", cfg.project_name)));
    }
    candidates.push(PathBuf::from(format!(
        "/usr/share/{}/{filename}",
        cfg.project_name
    )));
    candidates.into_iter().find(|p| p.is_file())
}

fn resolve_app_bundle_path(cfg: &AngularNativeConfig) -> Option<PathBuf> {
    resolve_bundle_candidate_path(cfg, "app.bundle.js")
}

fn resolve_server_bundle_path(cfg: &AngularNativeConfig) -> Option<PathBuf> {
    resolve_bundle_candidate_path(cfg, "server.bundle.js")
}

fn ensure_bundle_compiled(cfg: &AngularNativeConfig, bundle_path: &str) -> Result<String, String> {
    if let Ok(script) = fs::read_to_string(bundle_path) {
        return Ok(script);
    }

    // Check installed system / bundle locations (.deb /usr/share, macOS .app Resources, adjacent to .exe)
    if let Ok(exe_path) = env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        for candidate in [
            exe_dir.join("main.ngb"),
            exe_dir.join("../Resources/main.ngb"),
            exe_dir.join(format!("../share/{}/main.ngb", cfg.project_name)),
        ] {
            if let Ok(script) = fs::read_to_string(&candidate) {
                return Ok(script);
            }
        }
    }
    if let Ok(script) = fs::read_to_string(format!("/usr/share/{}/main.ngb", cfg.project_name)) {
        return Ok(script);
    }

    if Path::new("packages/builders-native/src/compiler/build-bundle.mjs").exists() {
        println!(
            "[NgDesktop CLI] Bundle not found at '{bundle_path}'. Auto-compiling '{}' via build-bundle.mjs...",
            cfg.project_name
        );
        let _ = Command::new("node")
            .args([
                "packages/builders-native/src/compiler/build-bundle.mjs",
                "--project",
                &cfg.project_name,
            ])
            .status();
        if let Ok(script) = fs::read_to_string(bundle_path) {
            return Ok(script);
        }
    }

    Err(format!(
        "No compiled Angular bundle found at '{bundle_path}'. Run 'ng-desktop build' or 'pnpm run build' first."
    ))
}

type ServerWatchState = Option<(Arc<NativeServerWorker>, String, Option<SystemTime>)>;

struct InteractiveContext<'a> {
    cfg: &'a AngularNativeConfig,
    bundle_path: &'a str,
    is_js_bundle: bool,
    last_mtime: Option<SystemTime>,
    server_state: ServerWatchState,
    win_id: NodeId,
}

fn poll_server_hot_reload(server_state: &mut ServerWatchState) -> bool {
    let Some((worker, path, last_mtime)) = server_state.as_mut() else {
        return false;
    };
    let current_mtime = bundle_modified_time(path);
    if current_mtime.is_some()
        && current_mtime != *last_mtime
        && let Ok(updated_server_js) = fs::read_to_string(path.as_str())
        && !updated_server_js.trim().is_empty()
    {
        *last_mtime = current_mtime;
        match worker.reload(&updated_server_js) {
            Ok(()) => println!("[Hot Reload] Reloaded isolated server backend '{path}'"),
            Err(err) => eprintln!("[Hot Reload Error] Server backend reload failed: {err}"),
        }
        return true;
    }
    false
}

const fn compute_idle_sleep_ms(idle_frames: u32) -> u64 {
    match idle_frames {
        0..15 => 16,
        15..60 => 50,
        _ => 150,
    }
}

fn run_interactive_loop(
    mut ctx: InteractiveContext<'_>,
    mut engine: RenderEngine<AnyPlatformBackend>,
    mut js_runtime: JsRuntime,
    mut hmr_server: Option<HmrIpcServer>,
) {
    println!(
        "\n[Native Window Active] Opened '{}' ({}). Watching '{}' for Hot Reload...",
        ctx.cfg.project_name,
        engine.backend().backend_name(),
        ctx.bundle_path
    );

    let mut idle_frames: u32 = 0;
    let waker = js_runtime.host_bridge().waker();

    while engine.backend().open_window_count() > 0 {
        let mut had_activity = false;
        for ev in engine.backend().step_native_events(false) {
            had_activity = true;
            if let Err(err) = js_runtime.trigger_node_event_with_payload(
                &mut engine,
                ev.node,
                &ev.event_name,
                &ev.payload,
            ) {
                eprintln!("[JS Event Error] {err:?}");
            }
        }

        if ctx.is_js_bundle {
            match js_runtime.tick(&mut engine) {
                Ok(true) => had_activity = true,
                Ok(false) => {}
                Err(err) => eprintln!("[JS Tick Error] {err:?}"),
            }
        }
        // Commands queued outside event dispatch (async results, view switches) must be
        // flushed explicitly, otherwise they only reach the native toolkit on the next event.
        engine.flush_frame();

        if let Some(ref mut server) = hmr_server
            && handle_hmr_messages(server, &mut engine, &mut js_runtime, ctx.win_id)
        {
            had_activity = true;
        }

        if hmr_server.is_some() {
            let current_mtime = bundle_modified_time(ctx.bundle_path);
            if current_mtime.is_some()
                && current_mtime != ctx.last_mtime
                && let Ok(updated_script) = fs::read_to_string(ctx.bundle_path)
                && !updated_script.trim().is_empty()
            {
                had_activity = true;
                ctx.last_mtime = current_mtime;
                let update_res = if ctx.is_js_bundle {
                    js_runtime.eval_js(&mut engine, &updated_script).map(|_| ())
                } else {
                    js_runtime.hot_reload(&mut engine, &updated_script)
                };
                if let Err(err) = update_res {
                    eprintln!("[Hot Reload Error] Failed to apply bundle update: {err:?}");
                } else {
                    println!(
                        "\n[Hot Reload] Applied live update from '{}' (signals preserved):",
                        ctx.bundle_path
                    );
                    println!("{}", engine.render_window_preview(ctx.win_id).unwrap());
                }
            }
        }

        if poll_server_hot_reload(&mut ctx.server_state) {
            had_activity = true;
        }
        idle_frames = if had_activity {
            0
        } else {
            idle_frames.saturating_add(1)
        };
        let _ = waker.wait_timeout(Duration::from_millis(compute_idle_sleep_ms(idle_frames)));
    }

    println!("\n--- Scene Graph Snapshot ---");
    let _ = engine.print_tree(ctx.win_id, 0);
}

fn run_installer_cli(args: &[String], cfg: &AngularNativeConfig, target: &str) {
    let binary_arg = extract_cli_flag(args, "--binary");
    let strict = args.iter().any(|a| a == "--strict-installer");
    let opts = InstallerBuildOptions {
        binary_override: binary_arg.as_deref().map(Path::new),
        require_bundle: strict,
    };

    let build_res = match target.trim().to_ascii_lowercase().as_str() {
        "all" => build_all_installers_with_options(cfg, &cfg.version, opts),
        "auto" | "" => build_installers_for_host_with_options(cfg, &cfg.version, opts),
        other => InstallerFormat::from_str_lossy(other).map_or_else(
            || {
                Err(format!(
                    "Unknown installer format '{other}'. Expected deb|appimage|flatpak|msix|dmg|auto|all."
                ))
            },
            |fmt| build_installer_with_options(cfg, &cfg.version, fmt, opts).map(|res| vec![res]),
        ),
    };
    let results = match build_res {
        Ok(v) => v,
        Err(err) => {
            eprintln!("[NgDesktop Installer Error] {err}");
            std::process::exit(1);
        }
    };

    println!(
        "[NgDesktop Installer] Packager results for '{}' v{}:",
        cfg.project_name, cfg.version
    );
    let mut any_missing = false;
    for res in &results {
        let fmt = res.format.as_str();
        match &res.status {
            InstallerBuildStatus::Built {
                artifact_path,
                size_bytes,
            } => println!("  [BUILT]  {fmt} -> {artifact_path} ({size_bytes} bytes)"),
            InstallerBuildStatus::StagedOnly {
                staging_dir,
                missing_tool,
                command_hint,
            } => {
                any_missing = true;
                println!(
                    "  [STAGED] {fmt} -> {staging_dir} (missing '{missing_tool}'; run: {command_hint})"
                );
            }
        }
    }
    if strict && any_missing {
        eprintln!(
            "[NgDesktop Installer Error] --strict-installer requires all requested formats to compile on host."
        );
        std::process::exit(1);
    }
}

fn handle_cli_actions(args: &[String], cfg: &AngularNativeConfig) -> bool {
    if args.iter().any(|a| a == "--version") {
        println!(
            "{} {} ({})",
            cfg.project_name, cfg.version, cfg.target_platform
        );
        return true;
    }

    if args.iter().any(|a| a == "--permissions-report") {
        println!("{}", cfg.permissions.to_json());
        return true;
    }

    if let Some(target) = extract_cli_flag(args, "--installer") {
        run_installer_cli(args, cfg, &target);
        return true;
    }

    if args.iter().any(|a| a == "--package-all") {
        let artifacts = stage_all_distributions(cfg, &cfg.version).unwrap();
        println!(
            "[NgDesktop Packager] Staged multi-OS distribution artifacts for '{}' v{} (Linux + Windows + macOS):",
            cfg.project_name, cfg.version
        );
        for path in artifacts {
            println!("  -> {path}");
        }
        return true;
    }

    if args.iter().any(|a| a == "--package") {
        let artifacts = stage_linux_distribution(cfg, &cfg.version).unwrap();
        println!(
            "[NgDesktop Packager] Staged Linux distribution artifacts for '{}' v{}:",
            cfg.project_name, cfg.version
        );
        for path in artifacts {
            println!("  -> {path}");
        }
        return true;
    }

    false
}

struct BootedBundle {
    path: String,
    is_js_bundle: bool,
    last_mtime: Option<SystemTime>,
}

fn attach_server_worker_if_present(
    cfg: &AngularNativeConfig,
    js_runtime: &JsRuntime,
    quiet_stdout: bool,
) -> ServerWatchState {
    let server_path = resolve_server_bundle_path(cfg)?;
    let server_path_str = server_path.to_string_lossy().into_owned();
    let server_source = fs::read_to_string(&server_path).ok()?;
    let server_mtime = bundle_modified_time(&server_path_str);
    let worker = js_runtime.attach_server_bundle(&server_source, true).ok()?;
    if quiet_stdout {
        eprintln!("[Native Server Worker] Isolated backend started from '{server_path_str}'");
    } else {
        println!("[Native Server Worker] Isolated backend started from '{server_path_str}'\n");
    }
    Some((worker, server_path_str, server_mtime))
}

fn boot_application(
    cfg: &AngularNativeConfig,
    engine: &mut RenderEngine<AnyPlatformBackend>,
    js_runtime: &mut JsRuntime,
) -> Result<BootedBundle, String> {
    if let Some(js_path) = resolve_app_bundle_path(cfg) {
        let path_str = js_path.to_string_lossy().into_owned();
        let js_source = fs::read_to_string(&js_path)
            .map_err(|e| format!("Failed reading '{path_str}': {e}"))?;
        let mtime = bundle_modified_time(&path_str);
        js_runtime
            .eval_js(engine, &js_source)
            .map_err(|e| format!("{e:?}"))?;
        for _ in 0..100 {
            if js_runtime.resolve_primary_window().is_ok() {
                js_runtime.tick(engine).map_err(|e| format!("{e:?}"))?;
                break;
            }
            js_runtime.tick(engine).map_err(|e| format!("{e:?}"))?;
            thread::sleep(Duration::from_millis(5));
        }
        return Ok(BootedBundle {
            path: path_str,
            is_js_bundle: true,
            last_mtime: mtime,
        });
    }

    let ngb_path = format!("{}/main.ngb", cfg.output_path);
    let bootstrap_script = ensure_bundle_compiled(cfg, &ngb_path)?;
    let mtime = bundle_modified_time(&ngb_path);
    js_runtime
        .eval_tick(engine, &bootstrap_script)
        .map_err(|e| format!("{e:?}"))?;
    Ok(BootedBundle {
        path: ngb_path,
        is_js_bundle: false,
        last_mtime: mtime,
    })
}

fn run_test_ipc_mode(
    cfg: &AngularNativeConfig,
    engine: &mut RenderEngine<AnyPlatformBackend>,
    js_runtime: &mut JsRuntime,
    defer_boot: bool,
) {
    let engine_name = String::from(js_runtime.js_engine().engine_name());
    let backend_name = String::from(engine.backend().backend_name());

    let (booted, bundle_kind) = if defer_boot {
        emit_status_line(
            "waiting_boot",
            &cfg.project_name,
            &backend_name,
            &engine_name,
            None,
        );
        (false, String::from("pending"))
    } else {
        match boot_application(cfg, engine, js_runtime) {
            Ok(info) => {
                let kind = String::from(if info.is_js_bundle {
                    "angular-ivy"
                } else {
                    "ngb"
                });
                emit_status_line(
                    "ready",
                    &cfg.project_name,
                    &backend_name,
                    &engine_name,
                    Some(&kind),
                );
                (true, kind)
            }
            Err(err) => {
                emit_status_error(&err);
                std::process::exit(1);
            }
        }
    };

    let mut boot_cb = |eng: &mut RenderEngine<AnyPlatformBackend>, rt: &mut JsRuntime| {
        boot_application(cfg, eng, rt).map(|info| {
            String::from(if info.is_js_bundle {
                "angular-ivy"
            } else {
                "ngb"
            })
        })
    };

    let mut state = TestHarnessState {
        cfg,
        engine,
        js_runtime,
        booted,
        bundle_kind,
        boot_cb: &mut boot_cb,
    };

    if let Err(err) = run_stdio_harness(&mut state) {
        eprintln!("[NgDesktop TestIPC Error] {err}");
        std::process::exit(1);
    }
}

fn env_flag_enabled(name: &str) -> bool {
    env::var(name).is_ok_and(|raw| {
        let trimmed = raw.trim();
        trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
    })
}

fn has_test_ipc_stdio_flag(args: &[String]) -> bool {
    for arg in args {
        if arg == "--test-ipc" || arg == "--test-ipc=stdio" {
            return true;
        }
        if let Some(mode) = arg.strip_prefix("--test-ipc=") {
            eprintln!("[NgDesktop Error] Unsupported --test-ipc mode '{mode}' (expected 'stdio')");
            std::process::exit(2);
        }
    }
    false
}

fn acquire_startup_activation(
    args: &[String],
    cfg: &AngularNativeConfig,
    allow_multiple: bool,
) -> Option<(
    ng_native_engine::desktop::LaunchActivation,
    Option<ng_native_engine::desktop::SingleInstanceGuard>,
)> {
    let cwd = env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let initial_activation = classify_launch_args(&args[1..], &cwd);

    if allow_multiple {
        return Some((initial_activation, None));
    }
    match acquire_single_instance(&cfg.project_name, &initial_activation) {
        Ok(SingleInstanceOutcome::ForwardedToPrimary) => {
            println!("[SingleInstance] Forwarded launch arguments to running instance.");
            None
        }
        Ok(SingleInstanceOutcome::Primary(guard)) => Some((initial_activation, Some(guard))),
        Err(err) => {
            eprintln!("[SingleInstance Warning] Continuing without lock: {err}");
            Some((initial_activation, None))
        }
    }
}

fn attach_startup_activation(
    js_runtime: &JsRuntime,
    initial_activation: &ng_native_engine::desktop::LaunchActivation,
    single_instance_guard: Option<ng_native_engine::desktop::SingleInstanceGuard>,
) {
    if let Some(guard) = single_instance_guard {
        js_runtime.host_bridge().attach_single_instance(guard);
    }
    if !initial_activation.urls.is_empty() || !initial_activation.files.is_empty() {
        js_runtime
            .host_bridge()
            .emit_launch_activation(initial_activation, false);
    }
}

fn start_hmr_server(args: &[String], cfg: &AngularNativeConfig) -> Option<HmrIpcServer> {
    let hmr_enabled = args.iter().any(|a| a == "--hmr") || env_flag_enabled("NG_DESKTOP_HMR");
    let hmr_eval_enabled =
        args.iter().any(|a| a == "--hmr-eval") || env_flag_enabled("NG_DESKTOP_HMR_EVAL");
    let hmr_socket = format!("{}/hmr.sock", cfg.output_path);
    let server = if hmr_enabled {
        HmrIpcServer::bind_dev(&hmr_socket, hmr_eval_enabled).ok()
    } else {
        None
    };
    if server.is_some() {
        println!("[HMR IPC] Authenticated dev socket server active -> '{hmr_socket}'");
    }
    server
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cfg = AngularNativeConfig::from_cli_and_env(&args);
    if handle_cli_actions(&args, &cfg) {
        return;
    }

    let force_headless = args.iter().any(|a| a == "--headless");
    let test_ipc_stdio = has_test_ipc_stdio_flag(&args);
    let defer_boot = args.iter().any(|a| a == "--defer-boot");
    let allow_multiple = args.iter().any(|a| a == "--allow-multiple-instances")
        || env::var("NG_NATIVE_BATCH").is_ok()
        || test_ipc_stdio;

    let Some((initial_activation, single_instance_guard)) =
        acquire_startup_activation(&args, &cfg, allow_multiple)
    else {
        return;
    };

    let backend = if force_headless {
        AnyPlatformBackend::headless()
    } else {
        AnyPlatformBackend::from_config(&cfg).unwrap()
    };
    let mut engine = RenderEngine::new(backend);
    let mut js_runtime = JsRuntime::from_config(&cfg).unwrap();
    attach_startup_activation(&js_runtime, &initial_activation, single_instance_guard);

    if test_ipc_stdio {
        eprintln!(
            "Initialized JS Engine -> '{}' (JIT={})",
            js_runtime.js_engine().engine_name(),
            js_runtime.js_engine().is_jit_enabled()
        );
        eprintln!(
            "GPU Compositor -> '{}' ({})",
            engine.backend().backend_name(),
            engine.backend().gpu_telemetry_summary()
        );
        let _server_state = attach_server_worker_if_present(&cfg, &js_runtime, true);
        run_test_ipc_mode(&cfg, &mut engine, &mut js_runtime, defer_boot);
        return;
    }

    println!(
        "Initialized JS Engine -> '{}' (JIT={})",
        js_runtime.js_engine().engine_name(),
        js_runtime.js_engine().is_jit_enabled()
    );
    println!(
        "GPU Compositor -> '{}' ({})\n",
        engine.backend().backend_name(),
        engine.backend().gpu_telemetry_summary()
    );

    let server_state = attach_server_worker_if_present(&cfg, &js_runtime, false);
    let booted = match boot_application(&cfg, &mut engine, &mut js_runtime) {
        Ok(b) => b,
        Err(err) => {
            eprintln!("[NgDesktop Error] {err}");
            std::process::exit(1);
        }
    };

    println!(
        "Loaded runtime -> project='{}' v'{}', platform='{}', bundle='{}' ({}), permissions={:?}\n",
        cfg.project_name,
        cfg.version,
        cfg.target_platform,
        booted.path,
        if booted.is_js_bundle {
            "Angular Ivy JS"
        } else {
            "legacy .ngb"
        },
        cfg.permissions.summary_labels()
    );

    let win_id = js_runtime.resolve_primary_window().unwrap();
    println!("\n--- Rendered Window Preview ---");
    println!("{}", engine.render_window_preview(win_id).unwrap());

    let hmr_server = start_hmr_server(&args, &cfg);

    if engine.backend().is_native_display_active() && env::var("NG_NATIVE_BATCH").is_err() {
        run_interactive_loop(
            InteractiveContext {
                cfg: &cfg,
                bundle_path: &booted.path,
                is_js_bundle: booted.is_js_bundle,
                last_mtime: booted.last_mtime,
                server_state,
                win_id,
            },
            engine,
            js_runtime,
            hmr_server,
        );
    } else {
        let _ = engine.backend().step_event_loop(false);
        println!("\n--- Scene Graph Snapshot ---");
        engine.print_tree(win_id, 0).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        attach_server_worker_if_present, bundle_modified_time, compute_idle_sleep_ms,
        env_flag_enabled, has_test_ipc_stdio_flag, poll_server_hot_reload, resolve_app_bundle_path,
        resolve_bundle_candidate_path, resolve_server_bundle_path, start_hmr_server,
    };
    use ng_native_engine::config::AngularNativeConfig;
    use ng_native_engine::runtime::JsRuntime;
    use std::fs;

    #[test]
    fn adaptive_idle_sleep_backs_off_across_idle_thresholds() {
        assert_eq!(compute_idle_sleep_ms(0), 16);
        assert_eq!(compute_idle_sleep_ms(14), 16);
        assert_eq!(compute_idle_sleep_ms(15), 50);
        assert_eq!(compute_idle_sleep_ms(59), 50);
        assert_eq!(compute_idle_sleep_ms(60), 150);
        assert_eq!(compute_idle_sleep_ms(500), 150);
    }

    #[test]
    fn cli_flag_and_bundle_path_helpers_work_across_temp_workspace() {
        assert!(has_test_ipc_stdio_flag(&[
            String::from("ng-native-engine"),
            String::from("--test-ipc=stdio"),
        ]));
        assert!(has_test_ipc_stdio_flag(&[
            String::from("ng-native-engine"),
            String::from("--test-ipc"),
            String::from("stdio"),
        ]));
        assert!(!has_test_ipc_stdio_flag(&[String::from("--headless")]));
        assert!(!env_flag_enabled("NG_DESKTOP_NONEXISTENT_FLAG_XYZ"));

        let temp_dir = std::env::temp_dir().join(format!("ng-main-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).expect("create temp dir");

        let mut cfg = AngularNativeConfig::default_standalone("test-app");
        cfg.output_path = temp_dir.to_string_lossy().into_owned();

        assert!(resolve_bundle_candidate_path(&cfg, "app.bundle.js").is_none());
        let app_bundle = temp_dir.join("app.bundle.js");
        let server_bundle = temp_dir.join("server.bundle.js");
        fs::write(&app_bundle, "console.log('app');").expect("write app bundle");
        fs::write(&server_bundle, "console.log('srv');").expect("write server bundle");

        assert_eq!(
            resolve_app_bundle_path(&cfg).as_deref(),
            Some(app_bundle.as_path())
        );
        assert_eq!(
            resolve_server_bundle_path(&cfg).as_deref(),
            Some(server_bundle.as_path())
        );
        assert!(bundle_modified_time(&app_bundle.to_string_lossy()).is_some());
        assert!(bundle_modified_time("/nonexistent/path/main.ngb").is_none());

        let rt = JsRuntime::new();
        let mut watch = attach_server_worker_if_present(&cfg, &rt, true);
        assert!(watch.is_some());
        assert!(!poll_server_hot_reload(&mut watch));

        let args_no_hmr = [String::from("ng-native-engine"), String::from("--headless")];
        assert!(start_hmr_server(&args_no_hmr, &cfg).is_none());

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
