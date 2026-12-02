use super::http_codec::escape_json;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const READ_TIMEOUT_MS: u64 = 100;

/// RFC 3174 SHA-1 digest used for the RFC 6455 `Sec-WebSocket-Accept` handshake.
#[must_use]
pub fn sha1_digest(input: &[u8]) -> [u8; 20] {
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut hash_state: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    for chunk in msg.chunks_exact(64) {
        let mut words = [0_u32; 80];
        for (idx, word) in chunk.chunks_exact(4).enumerate() {
            words[idx] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for idx in 16..80 {
            words[idx] = (words[idx - 3] ^ words[idx - 8] ^ words[idx - 14] ^ words[idx - 16])
                .rotate_left(1);
        }
        let [mut st_a, mut st_b, mut st_c, mut st_d, mut st_e] = hash_state;
        for (idx, &word) in words.iter().enumerate() {
            let (mix, round_const) = match idx {
                0..=19 => ((st_b & st_c) | ((!st_b) & st_d), 0x5A82_7999_u32),
                20..=39 => (st_b ^ st_c ^ st_d, 0x6ED9_EBA1_u32),
                40..=59 => (
                    (st_b & st_c) | (st_b & st_d) | (st_c & st_d),
                    0x8F1B_BCDC_u32,
                ),
                _ => (st_b ^ st_c ^ st_d, 0xCA62_C1D6_u32),
            };
            let temp = st_a
                .rotate_left(5)
                .wrapping_add(mix)
                .wrapping_add(st_e)
                .wrapping_add(round_const)
                .wrapping_add(word);
            st_e = st_d;
            st_d = st_c;
            st_c = st_b.rotate_left(30);
            st_b = st_a;
            st_a = temp;
        }
        hash_state[0] = hash_state[0].wrapping_add(st_a);
        hash_state[1] = hash_state[1].wrapping_add(st_b);
        hash_state[2] = hash_state[2].wrapping_add(st_c);
        hash_state[3] = hash_state[3].wrapping_add(st_d);
        hash_state[4] = hash_state[4].wrapping_add(st_e);
    }

    let mut out = [0_u8; 20];
    for (idx, val) in hash_state.iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    out
}

/// Standard Base64 encoder without external dependencies.
#[must_use]
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Computes the expected `Sec-WebSocket-Accept` response header for `key`.
#[must_use]
pub fn compute_ws_accept(key: &str) -> String {
    let combined = format!("{}{WS_GUID}", key.trim());
    base64_encode(&sha1_digest(combined.as_bytes()))
}

fn next_mask_bytes(seed: u64) -> [u8; 4] {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_u64, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let mixed = nanos ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let bytes = mixed.to_be_bytes();
    [
        bytes[4] ^ 0xA5,
        bytes[5] ^ 0x5A,
        bytes[6] ^ 0x3C,
        bytes[7] ^ 0xC3,
    ]
}

/// Encodes a masked RFC 6455 client frame.
#[must_use]
pub fn encode_client_frame(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 14);
    out.push(0x80 | (opcode & 0x0F));
    let len = payload.len();
    if len < 126 {
        out.push(0x80 | u8::try_from(len).unwrap_or(0));
    } else if len <= 65_535 {
        out.push(0x80 | 0x7E);
        out.extend_from_slice(&u16::try_from(len).unwrap_or(0).to_be_bytes());
    } else {
        out.push(0x80 | 0x7F);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(&mask);
    for (idx, &b) in payload.iter().enumerate() {
        out.push(b ^ mask[idx % 4]);
    }
    out
}

#[derive(Debug)]
struct WsFrame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

enum WsReadError {
    Timeout,
    Eof,
    Io(String),
}

fn is_timeout(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

fn read_exact_cancellable(
    reader: &mut TcpStream,
    buf: &mut [u8],
    closed: &Arc<AtomicBool>,
) -> Result<(), WsReadError> {
    let mut offset = 0;
    while offset < buf.len() {
        if closed.load(Ordering::SeqCst) {
            return Err(WsReadError::Eof);
        }
        match reader.read(&mut buf[offset..]) {
            Ok(0) => return Err(WsReadError::Eof),
            Ok(n) => offset += n,
            Err(e) if is_timeout(&e) => {
                if offset == 0 {
                    return Err(WsReadError::Timeout);
                }
            }
            Err(e) => return Err(WsReadError::Io(e.to_string())),
        }
    }
    Ok(())
}

fn read_server_frame(
    reader: &mut TcpStream,
    closed: &Arc<AtomicBool>,
) -> Result<WsFrame, WsReadError> {
    let mut header = [0_u8; 2];
    read_exact_cancellable(reader, &mut header, closed)?;
    let fin = (header[0] & 0x80) != 0;
    let opcode = header[0] & 0x0F;
    let masked = (header[1] & 0x80) != 0;
    let len_code = header[1] & 0x7F;

    let payload_len: usize = match len_code {
        126 => {
            let mut ext = [0_u8; 2];
            read_exact_cancellable(reader, &mut ext, closed)?;
            usize::from(u16::from_be_bytes(ext))
        }
        127 => {
            let mut ext = [0_u8; 8];
            read_exact_cancellable(reader, &mut ext, closed)?;
            usize::try_from(u64::from_be_bytes(ext))
                .map_err(|_| WsReadError::Io(String::from("Frame too large")))?
        }
        other => usize::from(other),
    };

    let mask_key = if masked {
        let mut m = [0_u8; 4];
        read_exact_cancellable(reader, &mut m, closed)?;
        Some(m)
    } else {
        None
    };

    let mut payload = vec![0_u8; payload_len];
    if payload_len > 0 {
        read_exact_cancellable(reader, &mut payload, closed)?;
    }
    if let Some(m) = mask_key {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
    }

    Ok(WsFrame {
        fin,
        opcode,
        payload,
    })
}

struct ParsedWsUrl {
    host_header: String,
    connect_addr: String,
    path_and_query: String,
}

fn parse_ws_url(url: &str) -> Result<ParsedWsUrl, String> {
    let trimmed = url.trim();
    if trimmed.starts_with("wss://") {
        return Err(String::from(
            "wss:// TLS WebSockets are not yet supported without a TLS transport; use ws:// for local/plain sockets",
        ));
    }
    let rest = trimmed
        .strip_prefix("ws://")
        .ok_or_else(|| String::from("WebSocket URL must start with ws:// or wss://"))?;

    let (authority, path_and_query) = rest.find(['/', '?', '#']).map_or_else(
        || (rest, String::from("/")),
        |idx| {
            let auth = &rest[..idx];
            let tail = &rest[idx..];
            let path = if tail.starts_with('/') {
                tail.to_string()
            } else {
                format!("/{tail}")
            };
            (auth, path)
        },
    );

    let host_port = authority.rsplit('@').next().unwrap_or(authority).trim();
    if host_port.is_empty() {
        return Err(String::from("Missing host in WebSocket URL"));
    }
    let connect_addr = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{host_port}:80")
    };

    Ok(ParsedWsUrl {
        host_header: host_port.to_string(),
        connect_addr,
        path_and_query,
    })
}

struct ActiveSocket {
    writer: Arc<Mutex<TcpStream>>,
    closed: Arc<AtomicBool>,
    reader_handle: Option<JoinHandle<()>>,
}

/// Manages live RFC 6455 WebSocket connections and background reader threads.
pub struct NativeWebSocketManager {
    next_id: AtomicU64,
    sockets: HashMap<u64, ActiveSocket>,
}

impl Default for NativeWebSocketManager {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeWebSocketManager {
    /// Creates an empty WebSocket manager.
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            sockets: HashMap::new(),
        }
    }

    /// Connects to a `ws://` endpoint, validates the RFC 6455 handshake, and spawns a reader thread.
    pub fn connect(
        &mut self,
        url: &str,
        protocols: &[String],
        on_event: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Result<u64, String> {
        let parsed = parse_ws_url(url)?;
        let mut stream = TcpStream::connect(&parsed.connect_addr)
            .map_err(|e| format!("Failed connecting to {}: {e}", parsed.connect_addr))?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(READ_TIMEOUT_MS)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

        let socket_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let key_bytes = next_mask_bytes(socket_id ^ 0x1357_2468);
        let mut key_seed = [0_u8; 16];
        for (i, b) in key_seed.iter_mut().enumerate() {
            *b = key_bytes[i % 4] ^ u8::try_from(i * 17).unwrap_or(0);
        }
        let sec_key = base64_encode(&key_seed);
        let expected_accept = compute_ws_accept(&sec_key);

        let mut req = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {sec_key}\r\nSec-WebSocket-Version: 13\r\n",
            parsed.path_and_query, parsed.host_header
        );
        if !protocols.is_empty() {
            let _ = write!(req, "Sec-WebSocket-Protocol: {}\r\n", protocols.join(", "));
        }
        req.push_str("\r\n");

        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("Failed sending WebSocket handshake: {e}"))?;

        let mut resp_buf = Vec::with_capacity(1024);
        let mut tmp = [0_u8; 512];
        let header_end = loop {
            match stream.read(&mut tmp) {
                Ok(0) => return Err(String::from("WebSocket server closed during handshake")),
                Ok(n) => {
                    resp_buf.extend_from_slice(&tmp[..n]);
                    if let Some(pos) = resp_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break pos;
                    }
                    if resp_buf.len() > 16_384 {
                        return Err(String::from("WebSocket handshake headers too large"));
                    }
                }
                Err(e) if is_timeout(&e) => {}
                Err(e) => return Err(format!("WebSocket handshake read error: {e}")),
            }
        };

        let header_text = String::from_utf8_lossy(&resp_buf[..header_end]);
        let mut lines = header_text.split("\r\n");
        let status_line = lines.next().unwrap_or("");
        if !status_line.contains(" 101 ") {
            return Err(format!("WebSocket handshake rejected: {status_line}"));
        }
        let accept_ok = lines.any(|line| {
            line.split_once(':').is_some_and(|(name, val)| {
                name.trim().eq_ignore_ascii_case("sec-websocket-accept")
                    && val.trim() == expected_accept
            })
        });
        if !accept_ok {
            return Err(String::from("Invalid Sec-WebSocket-Accept header"));
        }

        let reader_stream = stream
            .try_clone()
            .map_err(|e| format!("Failed cloning WebSocket stream: {e}"))?;
        let writer = Arc::new(Mutex::new(stream));
        let closed = Arc::new(AtomicBool::new(false));

        on_event(format!(
            r#"{{"socketId":{socket_id},"kind":"open","url":"{}"}}"#,
            escape_json(url)
        ));

        let writer_for_reader = Arc::clone(&writer);
        let closed_for_reader = Arc::clone(&closed);
        let handle = thread::Builder::new()
            .name(format!("ng-ws-reader-{socket_id}"))
            .spawn(move || {
                Self::reader_loop(
                    socket_id,
                    reader_stream,
                    &writer_for_reader,
                    &closed_for_reader,
                    &on_event,
                );
            })
            .map_err(|e| format!("Failed spawning WebSocket reader thread: {e}"))?;

        self.sockets.insert(
            socket_id,
            ActiveSocket {
                writer,
                closed,
                reader_handle: Some(handle),
            },
        );
        Ok(socket_id)
    }

    fn reader_loop(
        socket_id: u64,
        mut reader: TcpStream,
        writer: &Arc<Mutex<TcpStream>>,
        closed: &Arc<AtomicBool>,
        on_event: &Arc<dyn Fn(String) + Send + Sync>,
    ) {
        let mut fragmented = Vec::new();
        while !closed.load(Ordering::SeqCst) {
            match read_server_frame(&mut reader, closed) {
                Ok(frame) => match frame.opcode {
                    0x1 | 0x0 => {
                        fragmented.extend_from_slice(&frame.payload);
                        if frame.fin {
                            let text = String::from_utf8_lossy(&fragmented).into_owned();
                            fragmented.clear();
                            on_event(format!(
                                r#"{{"socketId":{socket_id},"kind":"message","data":"{}"}}"#,
                                escape_json(&text)
                            ));
                        }
                    }
                    0x8 => {
                        let (code, reason) = if frame.payload.len() >= 2 {
                            let c = u16::from_be_bytes([frame.payload[0], frame.payload[1]]);
                            let r = String::from_utf8_lossy(&frame.payload[2..]).into_owned();
                            (c, r)
                        } else {
                            (1000, String::new())
                        };
                        closed.store(true, Ordering::SeqCst);
                        on_event(format!(
                            r#"{{"socketId":{socket_id},"kind":"close","code":{code},"reason":"{}"}}"#,
                            escape_json(&reason)
                        ));
                        break;
                    }
                    0x9 => {
                        let pong =
                            encode_client_frame(0xA, &frame.payload, next_mask_bytes(socket_id));
                        if let Ok(mut w) = writer.lock() {
                            let _ = w.write_all(&pong);
                        }
                    }
                    _ => {}
                },
                Err(WsReadError::Timeout) => {}
                Err(WsReadError::Eof) => {
                    if !closed.swap(true, Ordering::SeqCst) {
                        on_event(format!(
                            r#"{{"socketId":{socket_id},"kind":"close","code":1006,"reason":""}}"#
                        ));
                    }
                    break;
                }
                Err(WsReadError::Io(err)) => {
                    if !closed.swap(true, Ordering::SeqCst) {
                        on_event(format!(
                            r#"{{"socketId":{socket_id},"kind":"error","error":"{}"}}"#,
                            escape_json(&err)
                        ));
                        on_event(format!(
                            r#"{{"socketId":{socket_id},"kind":"close","code":1006,"reason":""}}"#
                        ));
                    }
                    break;
                }
            }
        }
    }

    /// Sends a UTF-8 text frame on an active WebSocket connection.
    pub fn send(&self, socket_id: u64, data: &str) -> Result<(), String> {
        let Some(socket) = self.sockets.get(&socket_id) else {
            return Err(String::from("WebSocket connection not found"));
        };
        if socket.closed.load(Ordering::SeqCst) {
            return Err(String::from("WebSocket connection is closed"));
        }
        let frame = encode_client_frame(0x1, data.as_bytes(), next_mask_bytes(socket_id));
        let mut writer = socket
            .writer
            .lock()
            .map_err(|_| String::from("WebSocket writer mutex poisoned"))?;
        writer
            .write_all(&frame)
            .map_err(|e| format!("WebSocket send failed: {e}"))
    }

    /// Sends an RFC 6455 close frame, shuts down the socket, and joins the reader thread.
    pub fn close(&mut self, socket_id: u64, code: u16, reason: &str) -> bool {
        let Some(mut socket) = self.sockets.remove(&socket_id) else {
            return false;
        };
        socket.closed.store(true, Ordering::SeqCst);
        let mut payload = Vec::with_capacity(2 + reason.len());
        payload.extend_from_slice(&code.to_be_bytes());
        payload.extend_from_slice(reason.as_bytes());
        let frame = encode_client_frame(0x8, &payload, next_mask_bytes(socket_id));
        if let Ok(mut writer) = socket.writer.lock() {
            let _ = writer.write_all(&frame);
            let _ = writer.shutdown(Shutdown::Both);
        }
        if let Some(handle) = socket.reader_handle.take() {
            let _ = handle.join();
        }
        true
    }
}

impl Drop for NativeWebSocketManager {
    fn drop(&mut self) {
        let ids: Vec<u64> = self.sockets.keys().copied().collect();
        for id in ids {
            let _ = self.close(id, 1001, "shutdown");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn computes_rfc6455_sec_websocket_accept_vector() {
        assert_eq!(
            compute_ws_accept("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn connects_sends_receives_and_closes_over_loopback_ws_server() {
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
            let accept = compute_ws_accept(&key);
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            conn.write_all(resp.as_bytes()).expect("write 101");

            // Read client masked text frame ("ping-ws") and echo unmasked text frame back.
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
            assert_eq!(String::from_utf8_lossy(&payload), "ping-ws");

            let mut reply = Vec::new();
            reply.push(0x81);
            reply.push(u8::try_from(payload.len()).expect("len"));
            reply.extend_from_slice(&payload);
            conn.write_all(&reply).expect("write echo");

            // Wait briefly for close frame.
            let mut close_buf = [0_u8; 64];
            let _ = conn.read(&mut close_buf);
        });

        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let events_sink = Arc::clone(&events);
        let mut mgr = NativeWebSocketManager::new();
        let socket_id = mgr
            .connect(
                &format!("ws://127.0.0.1:{port}/chat"),
                &[],
                Arc::new(move |ev| {
                    if let Ok(mut guard) = events_sink.lock() {
                        guard.push(ev);
                    }
                }),
            )
            .expect("connect");

        mgr.send(socket_id, "ping-ws").expect("send");

        let mut received_echo = false;
        for _ in 0..40 {
            if events
                .lock()
                .is_ok_and(|g| g.iter().any(|e| e.contains(r#""data":"ping-ws""#)))
            {
                received_echo = true;
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        assert!(received_echo, "expected echoed WebSocket message");
        assert!(mgr.close(socket_id, 1000, "done"));
        server.join().expect("server join");
    }
}
