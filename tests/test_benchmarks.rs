use std::path::Path;
use std::time::Instant;

use ng_native_engine::config::permissions::AppPermissions;
use ng_native_engine::engine::arena::Arena;
use ng_native_engine::engine::widget::WidgetKind;
use ng_native_engine::platforms::core::canvas_commands::parse_canvas_commands;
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

#[test]
fn benchmark_arena_codec_canvas_security_and_rss() {
    // 1. Arena 10,000-node mount + borrow-checked lookup latency
    let t_arena = Instant::now();
    let mut arena = Arena::new();
    let mut ids = Vec::with_capacity(10_000);
    for i in 0..10_000 {
        ids.push(arena.insert(WidgetKind::Label {
            text: format!("Row {i}"),
        }));
    }
    let mut live_count = 0usize;
    for id in &ids {
        if arena.get(*id).is_ok() {
            live_count += 1;
        }
    }
    let arena_ms = t_arena.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(live_count, 10_000);
    assert!(
        arena_ms < 200.0,
        "Arena 10k insert+lookup exceeded budget: {arena_ms:.2}ms"
    );

    // 2. BinaryOpCodec 10,000-op encode/decode throughput
    let ops: Vec<WireOp> = (0..10_000)
        .map(|i| WireOp::SetAttribute {
            id: format!("n{i}"),
            key: String::from("text"),
            value: format!("Row {i}"),
        })
        .collect();
    let codec = BinaryOpCodec;
    let t_codec = Instant::now();
    let encoded = codec.encode(&ops);
    let decoded = codec.decode(&encoded).expect("decode binary ops");
    let codec_ms = t_codec.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(decoded.len(), 10_000);
    assert!(
        codec_ms < 250.0,
        "BinaryOpCodec 10k roundtrip exceeded budget: {codec_ms:.2}ms"
    );

    // 3. Canvas 2D 5,000-command batch parser throughput
    let mut canvas_json = String::from("[");
    for i in 0..5_000 {
        if i > 0 {
            canvas_json.push(',');
        }
        canvas_json
            .push_str(r##"{"op":"rect","x":10,"y":20,"width":40,"height":16,"fill":"#38bdf8"}"##);
    }
    canvas_json.push(']');
    let t_canvas = Instant::now();
    let cmds = parse_canvas_commands(&canvas_json).expect("parse 5k canvas commands");
    let canvas_ms = t_canvas.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(cmds.len(), 5_000);
    assert!(
        canvas_ms < 250.0,
        "parse_canvas_commands 5k exceeded budget: {canvas_ms:.2}ms"
    );

    // 4. Scoped Security Policy (network & fs allowlists)
    let mut perms = AppPermissions {
        network: true,
        network_allow_hosts: vec![
            String::from("api.github.com"),
            String::from("*.example.com"),
        ],
        fs_allow_paths: vec![String::from("/tmp/ng-desktop-safe")],
        ..AppPermissions::allow_all_sandboxed()
    };
    assert!(perms.allows_network_url("https://api.github.com/repos"));
    assert!(perms.allows_network_url("https://cdn.example.com/asset.png"));
    assert!(!perms.allows_network_url("https://evil.invalid/exfiltrate"));
    assert!(perms.allows_fs_path(Path::new("/tmp/ng-desktop-safe/data.json")));
    assert!(!perms.allows_fs_path(Path::new("/etc/passwd")));
    perms.network = false;
    assert!(!perms.allows_network_url("https://api.github.com/repos"));

    // 5. Memory consumption telemetry (Linux VmRSS)
    let rss_kb = read_linux_vm_rss_kb().unwrap_or(0);
    println!(
        "[Bench Rust] arena_10k_ms={arena_ms:.2} codec_10k_ms={codec_ms:.2} canvas_5k_ms={canvas_ms:.2} security=PASS vm_rss_kb={rss_kb}"
    );
}
