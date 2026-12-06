use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use ng_native_engine::config::permissions::AppPermissions;
use ng_native_engine::desktop::NativeSqliteDatabase;
use ng_native_engine::engine::arena::Arena;
use ng_native_engine::engine::widget::WidgetKind;
use ng_native_engine::platforms::core::canvas_commands::parse_canvas_commands;
use ng_native_engine::platforms::core::canvas_gpu::parse_gpu_commands;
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

#[test]
fn benchmark_full_rust_engine_stack() {
    let arena_ms = bench_arena_10k();
    let (codec_ms, codec_bytes) = bench_codec_10k();
    let canvas2d_ms = bench_canvas2d_5k();
    let canvas_gpu_ms = bench_canvas_gpu_1k();
    let sqlite_ms = bench_sqlite_1k();
    let security_ms = bench_security_100k();
    let rss_kb = read_linux_vm_rss_kb().unwrap_or(0);

    println!(
        "[Bench Rust] arena_10k_ms={arena_ms:.2} codec_10k_ms={codec_ms:.2} codec_bytes={codec_bytes} canvas2d_5k_ms={canvas2d_ms:.2} canvas_gpu_1k_ms={canvas_gpu_ms:.2} sqlite_1k_ms={sqlite_ms:.2} security_100k_ms={security_ms:.2} security=PASS vm_rss_kb={rss_kb}"
    );
}
