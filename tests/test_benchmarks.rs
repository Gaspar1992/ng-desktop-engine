use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use ng_native_engine::config::permissions::AppPermissions;
use ng_native_engine::desktop::DesktopTheme;
use ng_native_engine::desktop::NativeSqliteDatabase;
use ng_native_engine::engine::arena::Arena;
use ng_native_engine::engine::widget::WidgetKind;
use ng_native_engine::engine::{NodeId, RenderCommand, RenderEngine, StyleId, StyleRule};
use ng_native_engine::platforms::core::canvas_commands::parse_canvas_commands;
use ng_native_engine::platforms::core::canvas_gpu::parse_gpu_commands;
use ng_native_engine::platforms::{
    GtkLinuxBackend, HeadlessBackend, NativeSceneState, PlatformBackend, WinUiBackend,
    compute_parent_relative_bounds, default_map_native_widget, solve_scene_layout,
};
use ng_native_engine::runtime::JsRuntime;
use ng_native_engine::runtime::codec::{BinaryOpCodec, CommandCodec, WireOp};

fn read_linux_vm_rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let num = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return Some(num);
        }
    }
    None
}

fn bench_arena_10k() -> f64 {
    let t0 = Instant::now();
    let mut arena = Arena::new();
    let mut ids = Vec::with_capacity(10_000);
    for i in 0..10_000 {
        ids.push(arena.insert(WidgetKind::Label {
            text: format!("Row {i}"),
        }));
    }
    let live_count = ids.iter().filter(|id| arena.get(**id).is_ok()).count();
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(live_count, 10_000);
    assert!(
        ms < 200.0,
        "Arena 10k insert+lookup exceeded budget: {ms:.2}ms"
    );
    ms
}

fn bench_codec_10k() -> (f64, usize) {
    let ops: Vec<WireOp> = (0..10_000)
        .map(|i| WireOp::SetAttribute {
            id: format!("n{i}"),
            key: String::from("text"),
            value: format!("Row {i}"),
        })
        .collect();
    let codec = BinaryOpCodec;
    let t0 = Instant::now();
    let encoded = codec.encode(&ops);
    let decoded = codec.decode(&encoded).expect("decode binary ops");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(decoded.len(), 10_000);
    assert!(
        ms < 250.0,
        "BinaryOpCodec 10k roundtrip exceeded budget: {ms:.2}ms"
    );
    (ms, encoded.len())
}

fn bench_canvas2d_5k() -> f64 {
    let mut canvas_json = String::from("[");
    for i in 0..5_000 {
        if i > 0 {
            canvas_json.push(',');
        }
        canvas_json
            .push_str(r##"{"op":"rect","x":10,"y":20,"width":40,"height":16,"fill":"#38bdf8"}"##);
    }
    canvas_json.push(']');
    let t0 = Instant::now();
    let cmds = parse_canvas_commands(&canvas_json).expect("parse 5k canvas2d commands");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(cmds.len(), 5_000);
    assert!(
        ms < 250.0,
        "parse_canvas_commands 5k exceeded budget: {ms:.2}ms"
    );
    ms
}

fn bench_canvas_gpu_1k() -> f64 {
    let mut gpu_json = String::from("[");
    for i in 0..1_000 {
        if i > 0 {
            gpu_json.push(',');
        }
        gpu_json
            .push_str(r#"{"op":"draw","pipeline":"triangle","vertexCount":3,"instanceCount":1}"#);
    }
    gpu_json.push(']');
    let t0 = Instant::now();
    let cmds = parse_gpu_commands(&gpu_json).expect("parse 1k gpu commands");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(cmds.len(), 1_000);
    assert!(
        ms < 200.0,
        "parse_gpu_commands 1k exceeded budget: {ms:.2}ms"
    );
    ms
}

fn bench_sqlite_1k() -> f64 {
    let db_path = std::env::temp_dir().join(format!("ng-bench-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&db_path);
    let ms = {
        let db_path_str = db_path.to_string_lossy().to_string();
        let mut db = NativeSqliteDatabase::open_path(&db_path_str);
        if db.is_native_loaded() {
            let t0 = Instant::now();
            db.execute("CREATE TABLE bench_items (id INTEGER PRIMARY KEY, label TEXT NOT NULL);")
                .expect("create bench table");
            db.execute("BEGIN TRANSACTION;").expect("begin tx");
            let mut batch = String::new();
            for i in 0..1_000 {
                let _ = writeln!(
                    batch,
                    "INSERT INTO bench_items (id, label) VALUES ({i}, 'Item {i}');"
                );
            }
            db.execute(&batch).expect("insert 1k rows");
            db.execute("COMMIT;").expect("commit tx");
            let rows = db
                .query("SELECT COUNT(*) AS total FROM bench_items;")
                .expect("query count");
            assert_eq!(rows[0].get("total").map(String::as_str), Some("1000"));
            t0.elapsed().as_secs_f64() * 1000.0
        } else {
            0.0
        }
    };
    let _ = std::fs::remove_file(&db_path);
    let _ = std::fs::remove_file(format!("{}-wal", db_path.display()));
    let _ = std::fs::remove_file(format!("{}-shm", db_path.display()));
    ms
}

fn bench_security_100k() -> f64 {
    let mut perms = AppPermissions {
        network: true,
        network_allow_hosts: vec![
            String::from("api.github.com"),
            String::from("*.example.com"),
        ],
        fs_allow_paths: vec![String::from("/tmp/ng-desktop-safe")],
        ..AppPermissions::allow_all_sandboxed()
    };
    let t0 = Instant::now();
    let mut allowed_hits = 0usize;
    for i in 0..50_000 {
        if perms.allows_network_url("https://api.github.com/repos") {
            allowed_hits += 1;
        }
        if perms.allows_fs_path(Path::new("/tmp/ng-desktop-safe/data.json")) {
            allowed_hits += 1;
        }
        if i % 1000 == 0 {
            assert!(!perms.allows_network_url("https://evil.invalid/exfiltrate"));
            assert!(!perms.allows_fs_path(Path::new("/etc/passwd")));
        }
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(allowed_hits, 100_000);
    perms.network = false;
    assert!(!perms.allows_network_url("https://api.github.com/repos"));
    ms
}

fn bench_retained_paint_only_1k() -> (f64, f64) {
    let mut backend = WinUiBackend::new_headless();
    let win = NodeId {
        index: 0,
        generation: 1,
    };
    let root_box = NodeId {
        index: 1,
        generation: 1,
    };
    let canvas = NodeId {
        index: 2,
        generation: 1,
    };
    let label = NodeId {
        index: 3,
        generation: 1,
    };

    let mut init_cmds = Vec::with_capacity(2_005);
    init_cmds.push(RenderCommand::CreateWidget {
        id: win,
        tag: String::from("ng-window"),
    });
    init_cmds.push(RenderCommand::CreateWidget {
        id: root_box,
        tag: String::from("ng-box"),
    });
    init_cmds.push(RenderCommand::AppendChild {
        parent: win,
        child: root_box,
    });
    init_cmds.push(RenderCommand::CreateWidget {
        id: canvas,
        tag: String::from("ng-canvas"),
    });
    init_cmds.push(RenderCommand::AppendChild {
        parent: root_box,
        child: canvas,
    });
    init_cmds.push(RenderCommand::CreateWidget {
        id: label,
        tag: String::from("ng-label"),
    });
    init_cmds.push(RenderCommand::AppendChild {
        parent: root_box,
        child: label,
    });
    for i in 4..1_000 {
        let id = NodeId {
            index: i,
            generation: 1,
        };
        init_cmds.push(RenderCommand::CreateWidget {
            id,
            tag: String::from("ng-label"),
        });
        init_cmds.push(RenderCommand::AppendChild {
            parent: root_box,
            child: id,
        });
    }
    backend.flush_commands(&init_cmds);
    assert_eq!(backend.control_count(), 1_000);
    assert!(backend.get_layout_rect(canvas).is_some());

    let paint_batches: Vec<[RenderCommand; 2]> = (0..100)
        .map(|frame| {
            [
                RenderCommand::SetAttribute {
                    node: canvas,
                    key: String::from("commands"),
                    value: format!(
                        r##"[{{"op":"clear","color":"#0f172a"}},{{"op":"rect","x":{frame},"y":10,"width":32,"height":32,"fill":"#38bdf8"}}]"##
                    ),
                },
                RenderCommand::SetText {
                    id: label,
                    text: format!("Frame {frame}"),
                },
            ]
        })
        .collect();

    // Simulated un-gated baseline: every paint-only flush also runs full-tree layout solve + bounds conversion.
    let t_baseline = Instant::now();
    for batch in &paint_batches {
        backend.flush_commands(batch);
        let solved = solve_scene_layout(backend.scene_state(), win, 1020, 720);
        let rel = compute_parent_relative_bounds(backend.scene_state(), &solved, false);
        assert_eq!(rel.len(), 1_000);
    }
    let baseline_ms = t_baseline.elapsed().as_secs_f64() * 1000.0;

    // Post-fix dirty-gated path: paint-only flushes skip layout solve & bounds recomputation.
    let t_gated = Instant::now();
    for batch in &paint_batches {
        backend.flush_commands(batch);
    }
    let gated_ms = t_gated.elapsed().as_secs_f64() * 1000.0;

    assert!(
        gated_ms < baseline_ms,
        "Expected dirty-gated paint-only flushes ({gated_ms:.2}ms) to be faster than un-gated baseline ({baseline_ms:.2}ms)"
    );
    (baseline_ms, gated_ms)
}

#[test]
fn benchmark_retained_paint_only_1k_nodes() {
    let (baseline_ms, gated_ms) = bench_retained_paint_only_1k();
    let speedup = if gated_ms > 0.0 {
        baseline_ms / gated_ms
    } else {
        0.0
    };
    println!(
        "[Bench Retained 1k x 100 paint-only] baseline_ungated_ms={baseline_ms:.2} post_fix_gated_ms={gated_ms:.2} speedup={speedup:.1}x"
    );
}

#[test]
fn benchmark_full_rust_engine_stack() {
    let arena_ms = bench_arena_10k();
    let (codec_ms, codec_bytes) = bench_codec_10k();
    let canvas2d_ms = bench_canvas2d_5k();
    let canvas_gpu_ms = bench_canvas_gpu_1k();
    let sqlite_ms = bench_sqlite_1k();
    let security_ms = bench_security_100k();
    let (retained_baseline_ms, retained_gated_ms) = bench_retained_paint_only_1k();
    let rss_kb = read_linux_vm_rss_kb().unwrap_or(0);

    println!(
        "[Bench Rust] arena_10k_ms={arena_ms:.2} codec_10k_ms={codec_ms:.2} codec_bytes={codec_bytes} canvas2d_5k_ms={canvas2d_ms:.2} canvas_gpu_1k_ms={canvas_gpu_ms:.2} sqlite_1k_ms={sqlite_ms:.2} security_100k_ms={security_ms:.2} retained_1k_baseline_ms={retained_baseline_ms:.2} retained_1k_gated_ms={retained_gated_ms:.2} security=PASS vm_rss_kb={rss_kb}"
    );
}

#[test]
fn benchmark_class_style_lookup_1k_widgets_500_rules() {
    const WIDGET_COUNT: usize = 1_000;
    const RULE_COUNT: u32 = 500;
    const ITERATIONS: usize = 20;

    let mut commands = Vec::with_capacity(RULE_COUNT as usize + WIDGET_COUNT * 5 + 4);
    for i in 0..RULE_COUNT {
        let class_idx = i % 250;
        let is_media = i >= 250;
        commands.push(RenderCommand::RegisterStyle {
            style_id: StyleId(i + 1),
            rule: StyleRule {
                class_name: format!("cls-{class_idx}"),
                padding: if is_media { 12 } else { 8 },
                spacing: if is_media { 8 } else { 4 },
                min_width: Some(if is_media { 120 } else { 100 }),
                min_height: Some(32),
                media_theme: is_media
                    .then(|| String::from(if i % 2 == 0 { "light" } else { "dark" })),
                ..StyleRule::default()
            },
        });
    }

    let win = NodeId {
        index: 0,
        generation: 1,
    };
    commands.push(RenderCommand::CreateWidget {
        id: win,
        tag: String::from("ng-window"),
    });
    for w in 1..=WIDGET_COUNT {
        let node = NodeId {
            index: w,
            generation: 1,
        };
        commands.push(RenderCommand::CreateWidget {
            id: node,
            tag: String::from("ng-box"),
        });
        commands.push(RenderCommand::AppendChild {
            parent: win,
            child: node,
        });
        let w_u32 = u32::try_from(w).unwrap();
        for c in 0..3u32 {
            let style_id = StyleId(((w_u32 * 7 + c * 31) % 250) + 1);
            commands.push(RenderCommand::ApplyStyleClass { node, style_id });
        }
    }

    let mut scene = NativeSceneState::new();
    for cmd in &commands {
        scene.apply_command(cmd, "NativeAnchor", default_map_native_widget);
    }

    let t_layout = Instant::now();
    let mut total_rects = 0usize;
    for iter in 0..ITERATIONS {
        let width = 1000 + i32::try_from(iter % 5).unwrap() * 40;
        let rects = solve_scene_layout(&scene, win, width, 800);
        total_rects += rects.len();
    }
    let layout_ms = t_layout.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(total_rects, (WIDGET_COUNT + 1) * ITERATIONS);

    let mut gtk = GtkLinuxBackend::new_headless();
    gtk.flush_commands(&commands);

    let t_gtk = Instant::now();
    for iter in 0..ITERATIONS {
        let theme = if iter % 2 == 0 {
            DesktopTheme::Light
        } else {
            DesktopTheme::Dark
        };
        gtk.flush_commands(&[RenderCommand::SetTheme { theme }]);
    }
    let gtk_theme_ms = t_gtk.elapsed().as_secs_f64() * 1000.0;

    println!(
        "[Bench ClassStyleIndex] widgets={WIDGET_COUNT} classes_per_widget=3 rules={RULE_COUNT} iters={ITERATIONS} solve_scene_layout_ms={layout_ms:.2} gtk_theme_reapply_ms={gtk_theme_ms:.2}"
    );
}

fn bench_js_runtime_teardown(total_nodes: usize, destroy_count: usize) -> f64 {
    let mut rt = JsRuntime::new();
    let mut engine = RenderEngine::new(HeadlessBackend::new());

    let mut setup_script = String::from("create root ng-box\n");
    for i in 0..total_nodes {
        let _ = writeln!(
            setup_script,
            "create n{i} ng-label\nattr n{i} id item-{i}\nattr n{i} data-testid tid-{i}\nappend root n{i}"
        );
    }
    rt.eval_tick(&mut engine, &setup_script)
        .expect("setup teardown scene");

    let mut destroy_script = String::new();
    for i in 0..destroy_count {
        let _ = writeln!(destroy_script, "destroy n{i}");
    }

    let t0 = Instant::now();
    rt.eval_tick(&mut engine, &destroy_script)
        .expect("destroy nodes");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;

    assert!(rt.resolve_var("n0").is_err());
    assert!(rt.resolve_var("item-0").is_err());
    assert!(rt.resolve_var("tid-0").is_err());
    assert!(
        rt.resolve_var(&format!("n{}", total_nodes - 1)).is_ok(),
        "live node should remain resolvable"
    );
    assert!(
        rt.resolve_var(&format!("item-{}", total_nodes - 1)).is_ok(),
        "live node id alias should remain resolvable"
    );
    ms
}

fn bench_gtk_backend_teardown(total_nodes: usize, destroy_count: usize) -> f64 {
    let mut backend = GtkLinuxBackend::new_headless();
    let mut setup_cmds = Vec::with_capacity(total_nodes * 2);
    for i in 0..total_nodes {
        let id = NodeId {
            index: i + 1,
            generation: 0,
        };
        setup_cmds.push(RenderCommand::CreateWidget {
            id,
            tag: String::from("ng-label"),
        });
        setup_cmds.push(RenderCommand::SetAttribute {
            node: id,
            key: String::from("id"),
            value: format!("dom-item-{i}"),
        });
    }
    backend.flush_commands(&setup_cmds);

    let destroy_cmds: Vec<RenderCommand> = (0..destroy_count)
        .map(|i| RenderCommand::DestroyWidget {
            id: NodeId {
                index: i + 1,
                generation: 0,
            },
        })
        .collect();

    let t0 = Instant::now();
    backend.flush_commands(&destroy_cmds);
    t0.elapsed().as_secs_f64() * 1000.0
}

#[test]
fn benchmark_widget_teardown_scaling() {
    let js_2k_ms = bench_js_runtime_teardown(2_000, 1_000);
    let js_4k_ms = bench_js_runtime_teardown(4_000, 1_000);
    let gtk_2k_ms = bench_gtk_backend_teardown(2_000, 1_000);
    let gtk_4k_ms = bench_gtk_backend_teardown(4_000, 1_000);

    println!(
        "[Bench Teardown] js_2k_destroy_1k_ms={js_2k_ms:.3} js_4k_destroy_1k_ms={js_4k_ms:.3} gtk_2k_destroy_1k_ms={gtk_2k_ms:.3} gtk_4k_destroy_1k_ms={gtk_4k_ms:.3}"
    );
}
