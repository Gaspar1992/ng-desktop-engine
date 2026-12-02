use ng_native_engine::desktop::websocket::compute_ws_accept;
use ng_native_engine::desktop::{NativeFsManager, XdgDirKind};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::thread;

struct WorkbenchIpcClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl WorkbenchIpcClient {
    fn spawn(args: &[&str]) -> (Self, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ng-native-engine"))
            .args(args)
            .env("NG_DESKTOP_KEYCHAIN_MEMORY", "1")
            .env("NG_DESKTOP_WAKELOCK_MEMORY", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("Failed to spawn ng-native-engine binary for Workbench E2E");

        let stdin = child.stdin.take().expect("piped stdin");
        let stdout_raw = child.stdout.take().expect("piped stdout");
        let mut stdout = BufReader::new(stdout_raw);

        let mut banner = String::new();
        stdout
            .read_line(&mut banner)
            .expect("Failed reading startup status JSON line");
        (
            Self {
                child,
                stdin,
                stdout,
            },
            banner.trim().to_string(),
        )
    }

    fn send(&mut self, json_line: &str) -> String {
        writeln!(self.stdin, "{json_line}").expect("Failed writing IPC command");
        self.stdin.flush().expect("Failed flushing IPC stdin");

        let mut reply = String::new();
        let read = self
            .stdout
            .read_line(&mut reply)
            .expect("Failed reading IPC reply");
        assert!(
            read > 0,
            "Engine closed stdout unexpectedly after: {json_line}"
        );
        reply.trim().to_string()
    }

    fn send_ok(&mut self, json_line: &str) -> String {
        let reply = self.send(json_line);
        assert!(
            reply.contains(r#""ok":true"#),
            "IPC command failed!\nCommand: {json_line}\nReply: {reply}"
        );
        reply
    }

    fn eval_ok(&mut self, js_code: &str) -> String {
        let escaped = json_escape(js_code);
        self.send_ok(&format!(r#"{{"cmd":"eval","code":"{escaped}"}}"#))
    }

    fn quit(mut self) {
        let bye = self.send_ok(r#"{"cmd":"quit"}"#);
        assert!(bye.contains(r#""bye":true"#), "Unexpected bye: {bye}");
        let status = self.child.wait().expect("Failed waiting on child");
        assert!(status.success(), "Engine exited with failure: {status}");
    }
}

fn json_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn require_full_e2e_flag() -> bool {
    std::env::var("NG_E2E_REQUIRE_FULL").is_ok_and(|raw| {
        let trimmed = raw.trim();
        trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
    })
}

fn ensure_workbench_bundle_ready() -> bool {
    let dist_dir = PathBuf::from("dist/ng-desktop-workbench");
    let ready = dist_dir.join("app.bundle.js").is_file()
        && dist_dir.join("main.ngb").is_file()
        && dist_dir.join("ng-desktop.runtime.json").is_file();
    assert!(
        ready || !require_full_e2e_flag(),
        "NG_E2E_REQUIRE_FULL=1 requires built dist/ng-desktop-workbench bundles (app.bundle.js, main.ngb, ng-desktop.runtime.json). Run `pnpm run workbench:build:native` first."
    );
    ready
}

fn clean_xdg_app_data(app_id: &str) {
    let fs_mgr = NativeFsManager::new(app_id);
    for kind in [XdgDirKind::Data, XdgDirKind::Config] {
        if let Ok(probe) = fs_mgr.resolve_xdg_path(kind, "state.json")
            && let Some(parent) = probe.parent()
        {
            let _ = fs::remove_dir_all(parent);
        }
    }
}

fn spawn_workbench_harness(app_id: &str) -> WorkbenchIpcClient {
    let (mut client, banner) = WorkbenchIpcClient::spawn(&[
        "--headless",
        "--test-ipc=stdio",
        "--defer-boot",
        "--config",
        "dist/ng-desktop-workbench/ng-desktop.runtime.json",
        "--project",
        app_id,
        "--output-path",
        "dist/ng-desktop-workbench",
    ]);
    assert!(
        banner.contains(r#""status":"waiting_boot""#),
        "banner: {banner}"
    );
    let booted = client.send_ok(r#"{"cmd":"boot"}"#);
    assert!(
        booted.contains(r#""bundle":"angular-ivy""#),
        "booted: {booted}"
    );
    client
}

#[test]
fn workbench_ivy_boots_multi_window_dialog_and_widgets() {
    if !ensure_workbench_bundle_ready() {
        return;
    }
    let app_id = format!("e2e-workbench-boot-{}", std::process::id());
    clean_xdg_app_data(&app_id);

    let mut client = spawn_workbench_harness(&app_id);
    let ready = client.send_ok(r#"{"cmd":"wait_for","text":"README.md","timeoutMs":6000}"#);
    assert!(ready.contains("README.md"), "ready: {ready}");

    let errs = client.eval_ok("JSON.stringify(__NG_NATIVE__.getSystemErrors())");
    assert!(
        errs.contains(r#""result":"[]""#),
        "Angular runtime errors: {errs}"
    );

    let snap = client.send_ok(r#"{"cmd":"snapshot"}"#);
    for expected in [
        r#""tag":"ng-window""#,
        r#""tag":"ng-header-bar""#,
        r#""tag":"ng-paned""#,
        r#""tag":"ng-stack""#,
        r#""tag":"ng-popover""#,
        r#""tag":"ng-text-view""#,
        r#""tag":"ng-slider""#,
        r#""tag":"ng-select""#,
        r#""tag":"ng-checkbox""#,
        r#""tag":"ng-password-entry""#,
        r#""tag":"ng-progress-bar""#,
        r#""id":"wb_dropzone""#,
        r#""id":"editor_view""#,
        r#""id":"btn_logs_tab""#,
    ] {
        assert!(snap.contains(expected), "Missing {expected} in {snap}");
    }

    client.quit();
    clean_xdg_app_data(&app_id);
}

#[test]
fn workbench_dirty_close_request_drop_and_10k_virtual_list_e2e() {
    if !ensure_workbench_bundle_ready() {
        return;
    }
    let app_id = format!("e2e-workbench-flow-{}", std::process::id());
    clean_xdg_app_data(&app_id);

    let mut client = spawn_workbench_harness(&app_id);
    client.send_ok(r#"{"cmd":"wait_for","text":"README.md","timeoutMs":6000}"#);

    // 1. Dirty edit sets prevent-close=true and close-request blocks close with modal dialog
    client.send_ok(
        r#"{"cmd":"dispatch","target":"editor_view","event":"input","value":"Modified in E2E"}"#,
    );
    client.send_ok(r#"{"cmd":"tick","steps":4,"sleepMs":10}"#);

    let win_snap = client.send_ok(r#"{"cmd":"snapshot"}"#);
    assert!(
        win_snap.contains(r#""prevent-close":"true""#),
        "Expected prevent-close=true on win: {win_snap}"
    );

    client.send_ok(r#"{"cmd":"dispatch","target":"win","event":"close-request"}"#);
    client.send_ok(
        r#"{"cmd":"wait_for","text":"Close blocked — unsaved changes pending","timeoutMs":4000}"#,
    );

    // 2. Switch to 10k Logs tab and verify bounded virtualized widget count
    client.send_ok(r#"{"cmd":"dispatch","target":"btn_logs_tab","event":"clicked"}"#);
    client.send_ok(r#"{"cmd":"wait_for","text":"[#1] gtk4-host","timeoutMs":4000}"#);

    let logs_snap = client.send_ok(r#"{"cmd":"snapshot"}"#);
    let rendered_rows = logs_snap.matches("processed frame batch").count();
    assert!(
        rendered_rows > 0 && rendered_rows < 60,
        "Expected virtualized slice (< 60 rows for 10,000 items), got {rendered_rows}"
    );

    // 3. Emit file-drop on wb_dropzone with a real temp file
    let tmp_file = std::env::temp_dir().join(format!("wb-e2e-drop-{}.md", std::process::id()));
    fs::write(&tmp_file, "# Dropped via E2E\n").unwrap();
    let tmp_slash = tmp_file.to_string_lossy().replace('\\', "/");
    client.send_ok(&format!(
        r#"{{"cmd":"dispatch","target":"wb_dropzone","event":"drop","value":"{tmp_slash}"}}"#
    ));
    client.send_ok(r#"{"cmd":"wait_for","text":"Loaded 1 dropped file(s)","timeoutMs":4000}"#);
    let _ = fs::remove_file(&tmp_file);

    let final_errs = client.eval_ok("JSON.stringify(__NG_NATIVE__.getSystemErrors())");
    assert!(
        final_errs.contains(r#""result":"[]""#),
        "Final Angular runtime errors: {final_errs}"
    );

    client.quit();
    clean_xdg_app_data(&app_id);
}

#[test]
fn workbench_popover_anchor_clean_switch_and_flex_toolbars_e2e() {
    if !ensure_workbench_bundle_ready() {
        return;
    }
    let app_id = format!("e2e-workbench-polish-{}", std::process::id());
    clean_xdg_app_data(&app_id);

    let mut client = spawn_workbench_harness(&app_id);
    client.send_ok(r#"{"cmd":"wait_for","text":"README.md","timeoutMs":6000}"#);

    // 1. Switch cleanly to workbench.json and verify prevent-close remains false (not falsely dirty)
    client.send_ok(r#"{"cmd":"dispatch","target":"wb_file_config","event":"clicked"}"#);
    client.send_ok(r#"{"cmd":"wait_for","text":"Opened workbench.json","timeoutMs":4000}"#);
    client.send_ok(r#"{"cmd":"tick","steps":4,"sleepMs":10}"#);

    let snap = client.send_ok(r#"{"cmd":"snapshot"}"#);
    assert!(
        snap.contains(r#""text":"NgDesktop Workbench — workbench.json""#),
        "Expected clean window title without '*': {snap}"
    );
    assert!(
        snap.contains(r#""prevent-close":"false""#),
        "Expected prevent-close=false after clean file switch: {snap}"
    );
    assert!(
        snap.contains(r#""anchor":"btn_quick_actions""#),
        "Expected ng-popover anchored to btn_quick_actions: {snap}"
    );
    assert!(
        snap.contains(r#""id":"wb_path_input""#) && snap.contains(r#""wb-flex-grow""#),
        "Expected expanding wb_path_input with wb-flex-grow: {snap}"
    );

    // 2. Toggle Quick Actions popover open via btn_quick_actions
    client.send_ok(r#"{"cmd":"dispatch","target":"btn_quick_actions","event":"clicked"}"#);
    client.send_ok(r#"{"cmd":"tick","steps":3,"sleepMs":10}"#);
    let pop_snap = client.send_ok(r#"{"cmd":"snapshot"}"#);
    assert!(
        pop_snap.contains(r#""open":"true""#),
        "Expected ng-popover open=true after clicking btn_quick_actions: {pop_snap}"
    );

    // 3. Switch stack tabs via header buttons (Preferences -> Editor)
    client.send_ok(r#"{"cmd":"dispatch","target":"btn_prefs_tab","event":"clicked"}"#);
    client.send_ok(r#"{"cmd":"tick","steps":3,"sleepMs":10}"#);
    let prefs_snap = client.send_ok(r#"{"cmd":"snapshot"}"#);
    assert!(
        prefs_snap.contains(r#""active-page":"preferences""#),
        "Expected ng-stack active-page=preferences: {prefs_snap}"
    );
    client.send_ok(r#"{"cmd":"dispatch","target":"btn_editor_tab","event":"clicked"}"#);
    client.send_ok(r#"{"cmd":"tick","steps":3,"sleepMs":10}"#);
    let editor_snap = client.send_ok(r#"{"cmd":"snapshot"}"#);
    assert!(
        editor_snap.contains(r#""active-page":"editor""#),
        "Expected ng-stack active-page=editor: {editor_snap}"
    );

    // 4. Open secondary inspector window and verify OS close-request syncs header button text
    client.send_ok(r#"{"cmd":"dispatch","target":"btn_inspector_toggle","event":"clicked"}"#);
    client.send_ok(r#"{"cmd":"wait_for","text":"Hide Inspector","timeoutMs":4000}"#);
    client.send_ok(r#"{"cmd":"dispatch","target":"inspector_win","event":"close-request"}"#);
    client.send_ok(r#"{"cmd":"wait_for","text":"Hide Inspector","absent":true,"timeoutMs":4000}"#);
    let closed_inspector_query = client.send_ok(r#"{"cmd":"query","id":"btn_inspector_toggle"}"#);
    assert!(
        closed_inspector_query.contains(r#""text":"Inspector""#),
        "Expected Inspector button label to reset after closing inspector_win: {closed_inspector_query}"
    );

    // 5. Create a new disk-backed file via btn_new_file
    client.send_ok(r#"{"cmd":"dispatch","target":"btn_new_file","event":"clicked"}"#);
    client.send_ok(r#"{"cmd":"wait_for","text":"untitled-1.md","timeoutMs":4000}"#);

    let final_errs = client.eval_ok("JSON.stringify(__NG_NATIVE__.getSystemErrors())");
    assert!(
        final_errs.contains(r#""result":"[]""#),
        "Final Angular runtime errors: {final_errs}"
    );

    client.quit();
    clean_xdg_app_data(&app_id);
}

fn spawn_loopback_ws_echo_server() -> (u16, thread::JoinHandle<()>) {
    let ws_listener = TcpListener::bind("127.0.0.1:0").expect("bind ws loopback");
    let ws_port = ws_listener.local_addr().expect("ws addr").port();
    let handle = thread::spawn(move || {
        let (mut conn, _) = ws_listener.accept().expect("accept ws");
        let mut req_buf = [0_u8; 1024];
        let n = conn.read(&mut req_buf).expect("read ws handshake");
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
        conn.read_exact(&mut hdr).expect("read ws hdr");
        let len = usize::from(hdr[1] & 0x7F);
        let mut mask = [0_u8; 4];
        conn.read_exact(&mut mask).expect("read ws mask");
        let mut payload = vec![0_u8; len];
        conn.read_exact(&mut payload).expect("read ws payload");
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
        assert_eq!(String::from_utf8_lossy(&payload), "ping-e2e");

        let mut reply = vec![0x81, u8::try_from(payload.len()).expect("len")];
        reply.extend_from_slice(&payload);
        conn.write_all(&reply).expect("write ws echo");

        let mut close_buf = [0_u8; 64];
        let _ = conn.read(&mut close_buf);
    });
    (ws_port, handle)
}

#[test]
fn workbench_exercises_phase20_keychain_power_streaming_and_websockets() {
    if !ensure_workbench_bundle_ready() {
        return;
    }
    let app_id = format!("e2e-workbench-phase20-{}", std::process::id());
    clean_xdg_app_data(&app_id);

    let mut client = spawn_workbench_harness(&app_id);
    client.send_ok(r#"{"cmd":"wait_for","text":"README.md","timeoutMs":6000}"#);

    // 1. Keychain (in-memory isolated via NG_DESKTOP_KEYCHAIN_MEMORY=1) & OS Power status.
    let secret_roundtrip = client.eval_ok(
        "(() => { const ok = __NG_NATIVE__.secretSet('e2e_token', 'abc123'); const got = __NG_NATIVE__.secretGet('e2e_token'); const del = __NG_NATIVE__.secretDelete('e2e_token'); const after = __NG_NATIVE__.secretGet('e2e_token'); const pwr = __NG_NATIVE__.getPowerStatus(); return JSON.stringify({ ok, got, del, after, hasBatteryBool: typeof pwr.onBattery === 'boolean' }); })()",
    );
    assert!(
        secret_roundtrip.contains(r#"\"ok\":true"#)
            && secret_roundtrip.contains(r#"\"got\":\"abc123\""#)
            && secret_roundtrip.contains(r#"\"del\":true"#)
            && secret_roundtrip.contains(r#"\"after\":null"#)
            && secret_roundtrip.contains(r#"\"hasBatteryBool\":true"#),
        "Unexpected secret/power roundtrip: {secret_roundtrip}"
    );

    // 2. Chunked HTTP/1.1 streaming over loopback TcpListener.
    let http_listener = TcpListener::bind("127.0.0.1:0").expect("bind http stream loopback");
    let http_port = http_listener.local_addr().expect("http addr").port();
    let http_server = thread::spawn(move || {
        let (mut conn, _) = http_listener.accept().expect("accept http");
        let mut req_buf = [0_u8; 512];
        let _ = conn.read(&mut req_buf);
        let resp = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: text/plain\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        conn.write_all(resp).expect("write chunked resp");
    });

    let start_stream_js = format!(
        "(() => {{ globalThis.__e2eStreamChunks = []; globalThis.__e2eStreamDone = false; globalThis.__e2eStreamUnlisten = __NG_NATIVE__.listen('__host__', 'http-stream-event', (raw) => {{ const ev = raw && typeof raw.value === 'string' ? JSON.parse(raw.value) : raw; if (ev && ev.kind === 'chunk') globalThis.__e2eStreamChunks.push(ev.data); if (ev && ev.kind === 'end') globalThis.__e2eStreamDone = true; }}); return JSON.stringify(__NG_NATIVE__.httpStreamStart('http://127.0.0.1:{http_port}/stream')); }})()"
    );
    let stream_started = client.eval_ok(&start_stream_js);
    assert!(
        stream_started.contains(r#"\"ok\":true"#),
        "httpStreamStart failed: {stream_started}"
    );

    let mut stream_ok = false;
    for _ in 0..30 {
        client.send_ok(r#"{"cmd":"tick","steps":3,"sleepMs":20}"#);
        let status = client.eval_ok(
            "JSON.stringify({ done: globalThis.__e2eStreamDone, text: globalThis.__e2eStreamChunks.join('') })",
        );
        if status.contains(r#"\"done\":true"#) && status.contains("hello world") {
            stream_ok = true;
            break;
        }
    }
    assert!(
        stream_ok,
        "Expected chunked HTTP stream to complete with 'hello world'"
    );
    http_server.join().expect("http server join");

    // 3. RFC 6455 WebSocket handshake + echo over loopback TcpListener.
    let (ws_port, ws_server) = spawn_loopback_ws_echo_server();

    let ws_start_js = format!(
        "(() => {{ globalThis.__e2eWsMsgs = []; __NG_NATIVE__.listen('__host__', 'ws-event', (raw) => {{ const ev = raw && typeof raw.value === 'string' ? JSON.parse(raw.value) : raw; if (ev && ev.kind === 'message') globalThis.__e2eWsMsgs.push(ev.data); }}); const res = __NG_NATIVE__.wsConnect('ws://127.0.0.1:{ws_port}/ws'); if (res.ok) __NG_NATIVE__.wsSend(res.socketId, 'ping-e2e'); globalThis.__e2eWsId = res.socketId; return JSON.stringify(res); }})()"
    );
    let ws_started = client.eval_ok(&ws_start_js);
    assert!(
        ws_started.contains(r#"\"ok\":true"#),
        "wsConnect failed: {ws_started}"
    );

    let mut ws_ok = false;
    for _ in 0..30 {
        client.send_ok(r#"{"cmd":"tick","steps":3,"sleepMs":20}"#);
        let msgs = client.eval_ok("JSON.stringify(globalThis.__e2eWsMsgs)");
        if msgs.contains("ping-e2e") {
            ws_ok = true;
            break;
        }
    }
    assert!(ws_ok, "Expected WebSocket echo 'ping-e2e'");
    let ws_closed =
        client.eval_ok("String(__NG_NATIVE__.wsClose(globalThis.__e2eWsId, 1000, 'e2e-done'))");
    assert!(
        ws_closed.contains(r#""result":"true""#),
        "wsClose: {ws_closed}"
    );
    ws_server.join().expect("ws server join");

    // 4. Multi-monitor enumeration & Wake-Lock roundtrip.
    let display_and_wakelock = client.eval_ok(
        "(() => { const mons = __NG_NATIVE__.listMonitors(); const lockId = __NG_NATIVE__.acquireWakeLock('display', 'e2e'); const active1 = __NG_NATIVE__.getWakeLockCount(); const rel = __NG_NATIVE__.releaseWakeLock(lockId); const active0 = __NG_NATIVE__.getWakeLockCount(); return JSON.stringify({ monCount: mons.length, monWidth: mons[0]?.width ?? 0, lockId, active1, rel, active0 }); })()",
    );
    assert!(
        display_and_wakelock.contains(r#"\"monCount\":1"#)
            && display_and_wakelock.contains(r#"\"active1\":1"#)
            && display_and_wakelock.contains(r#"\"rel\":true"#)
            && display_and_wakelock.contains(r#"\"active0\":0"#),
        "Unexpected monitors/wakelock result: {display_and_wakelock}"
    );

    client.quit();
    clean_xdg_app_data(&app_id);
}
