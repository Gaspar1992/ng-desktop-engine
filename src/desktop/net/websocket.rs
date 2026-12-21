use super::http_codec::escape_json;
use super::url::ParsedUrl;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const READ_TIMEOUT_MS: u64 = 100;
const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_PENDING_OUTBOUND_FRAMES: usize = 256;
const MAX_PENDING_OUTBOUND_BYTES: usize = 4 * 1024 * 1024;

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
    for chunk in msg.as_chunks::<64>().0 {
        let mut words = [0_u32; 80];
        for (idx, &word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            words[idx] = u32::from_be_bytes(word);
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

fn parse_ws_url(url: &str) -> Result<ParsedUrl, String> {
    let parsed = ParsedUrl::parse(url)
        .map_err(|_| String::from("WebSocket URL must start with ws:// or wss://"))?;
    if parsed.is_wss() {
        return Err(String::from(
            "wss:// TLS WebSockets are not yet supported without a TLS transport; use ws:// for local/plain sockets",
        ));
    }
    if !parsed.is_ws() {
        return Err(String::from(
            "WebSocket URL must start with ws:// or wss://",
        ));
    }
    Ok(parsed)
}

enum HandshakeError {
    Cancelled,
    Failed(String),
}

enum SocketState {
    Connecting {
        pending_frames: Vec<Vec<u8>>,
        pending_bytes: usize,
        handshake_stream: Option<TcpStream>,
    },
    Open {
        writer: Arc<Mutex<TcpStream>>,
    },
    Closed,
}

struct ActiveSocket {
    state: Mutex<SocketState>,
    closed: Arc<AtomicBool>,
    reader_handle: Mutex<Option<JoinHandle<()>>>,
}

impl ActiveSocket {
    fn new_connecting() -> Self {
        Self {
            state: Mutex::new(SocketState::Connecting {
                pending_frames: Vec::new(),
                pending_bytes: 0,
                handshake_stream: None,
            }),
            closed: Arc::new(AtomicBool::new(false)),
            reader_handle: Mutex::new(None),
        }
    }
}

struct HandshakeTask {
    socket_id: u64,
    parsed: ParsedUrl,
    url: String,
    protocols: Vec<String>,
    handshake_timeout: Duration,
    entry: Arc<ActiveSocket>,
    sockets: Arc<Mutex<HashMap<u64, Arc<ActiveSocket>>>>,
    on_event: Arc<dyn Fn(String) + Send + Sync>,
}

fn connect_tcp_with_deadline(
    connect_addr: &str,
    deadline: Instant,
    closed: &AtomicBool,
) -> Result<TcpStream, HandshakeError> {
    if closed.load(Ordering::SeqCst) {
        return Err(HandshakeError::Cancelled);
    }
    let addrs: Vec<_> = connect_addr
        .to_socket_addrs()
        .map_err(|e| HandshakeError::Failed(format!("Failed resolving {connect_addr}: {e}")))?
        .collect();
    if addrs.is_empty() {
        return Err(HandshakeError::Failed(format!(
            "No addresses resolved for {connect_addr}"
        )));
    }
    let mut last_err = None;
    for addr in addrs {
        if closed.load(Ordering::SeqCst) {
            return Err(HandshakeError::Cancelled);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(HandshakeError::Failed(String::from(
                "WebSocket handshake timed out",
            )));
        }
        match TcpStream::connect_timeout(&addr, remaining) {
            Ok(stream) => return Ok(stream),
            Err(e) => last_err = Some(e),
        }
    }
    let detail = last_err.map_or_else(|| String::from("connection failed"), |e| e.to_string());
    Err(HandshakeError::Failed(format!(
        "Failed connecting to {connect_addr}: {detail}"
    )))
}

fn build_upgrade_request(
    parsed: &ParsedUrl,
    protocols: &[String],
    socket_id: u64,
) -> (String, String) {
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
    (req, expected_accept)
}

fn read_handshake_headers(
    stream: &mut TcpStream,
    deadline: Instant,
    closed: &AtomicBool,
) -> Result<Vec<u8>, HandshakeError> {
    let mut resp_buf = Vec::with_capacity(1024);
    let mut tmp = [0_u8; 512];
    loop {
        if closed.load(Ordering::SeqCst) {
            return Err(HandshakeError::Cancelled);
        }
        if Instant::now() >= deadline {
            return Err(HandshakeError::Failed(String::from(
                "WebSocket handshake timed out",
            )));
        }
        match stream.read(&mut tmp) {
            Ok(0) if closed.load(Ordering::SeqCst) => return Err(HandshakeError::Cancelled),
            Ok(0) => {
                return Err(HandshakeError::Failed(String::from(
                    "WebSocket server closed during handshake",
                )));
            }
            Ok(n) => {
                resp_buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = resp_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    resp_buf.truncate(pos);
                    return Ok(resp_buf);
                }
                if resp_buf.len() > 16_384 {
                    return Err(HandshakeError::Failed(String::from(
                        "WebSocket handshake headers too large",
                    )));
                }
            }
            Err(e) if is_timeout(&e) => {}
            Err(e) => {
                if closed.load(Ordering::SeqCst) {
                    return Err(HandshakeError::Cancelled);
                }
                return Err(HandshakeError::Failed(format!(
                    "WebSocket handshake read error: {e}"
                )));
            }
        }
    }
}

fn validate_handshake_response(header_bytes: &[u8], expected_accept: &str) -> Result<(), String> {
    let header_text = String::from_utf8_lossy(header_bytes);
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
    Ok(())
}

fn register_handshake_stream(
    entry: &ActiveSocket,
    stream: &TcpStream,
) -> Result<(), HandshakeError> {
    let cloned = stream.try_clone().ok();
    let Ok(mut state) = entry.state.lock() else {
        return Err(HandshakeError::Failed(String::from(
            "WebSocket state mutex poisoned",
        )));
    };
    match &mut *state {
        SocketState::Connecting {
            handshake_stream, ..
        } if !entry.closed.load(Ordering::SeqCst) => {
            *handshake_stream = cloned;
            Ok(())
        }
        _ => {
            let _ = stream.shutdown(Shutdown::Both);
            Err(HandshakeError::Cancelled)
        }
    }
}

fn perform_handshake(task: &HandshakeTask, deadline: Instant) -> Result<TcpStream, HandshakeError> {
    let mut stream =
        connect_tcp_with_deadline(&task.parsed.connect_addr, deadline, &task.entry.closed)?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(READ_TIMEOUT_MS)));
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(HandshakeError::Failed(String::from(
            "WebSocket handshake timed out",
        )));
    }
    let _ = stream.set_write_timeout(Some(remaining));
    register_handshake_stream(&task.entry, &stream)?;

    let (req, expected_accept) =
        build_upgrade_request(&task.parsed, &task.protocols, task.socket_id);
    if let Err(e) = stream.write_all(req.as_bytes()) {
        if task.entry.closed.load(Ordering::SeqCst) {
            return Err(HandshakeError::Cancelled);
        }
        return Err(HandshakeError::Failed(format!(
            "Failed sending WebSocket handshake: {e}"
        )));
    }

    let header_bytes = read_handshake_headers(&mut stream, deadline, &task.entry.closed)?;
    validate_handshake_response(&header_bytes, &expected_accept).map_err(HandshakeError::Failed)?;
    let _ = stream.set_write_timeout(Some(DEFAULT_HANDSHAKE_TIMEOUT));
    Ok(stream)
}

fn transition_socket_to_open(
    task: &HandshakeTask,
    stream: TcpStream,
) -> Result<(TcpStream, Arc<Mutex<TcpStream>>), HandshakeError> {
    let reader_stream = stream
        .try_clone()
        .map_err(|e| HandshakeError::Failed(format!("Failed cloning WebSocket stream: {e}")))?;
    let writer = Arc::new(Mutex::new(stream));
    let mut writer_guard = writer
        .lock()
        .map_err(|_| HandshakeError::Failed(String::from("WebSocket writer mutex poisoned")))?;

    let pending_frames = {
        let Ok(mut state) = task.entry.state.lock() else {
            return Err(HandshakeError::Failed(String::from(
                "WebSocket state mutex poisoned",
            )));
        };
        if task.entry.closed.load(Ordering::SeqCst) {
            *state = SocketState::Closed;
            let _ = reader_stream.shutdown(Shutdown::Both);
            return Err(HandshakeError::Cancelled);
        }
        let prev = std::mem::replace(
            &mut *state,
            SocketState::Open {
                writer: Arc::clone(&writer),
            },
        );
        match prev {
            SocketState::Connecting { pending_frames, .. } => pending_frames,
            SocketState::Open { .. } | SocketState::Closed => {
                *state = SocketState::Closed;
                let _ = reader_stream.shutdown(Shutdown::Both);
                return Err(HandshakeError::Cancelled);
            }
        }
    };

    for frame in pending_frames {
        if let Err(e) = writer_guard.write_all(&frame) {
            if task.entry.closed.load(Ordering::SeqCst) {
                return Err(HandshakeError::Cancelled);
            }
            return Err(HandshakeError::Failed(format!(
                "WebSocket send failed: {e}"
            )));
        }
    }
    drop(writer_guard);
    Ok((reader_stream, writer))
}

fn retire_socket_entry(
    socket_id: u64,
    entry: &ActiveSocket,
    sockets: &Mutex<HashMap<u64, Arc<ActiveSocket>>>,
) {
    if let Ok(mut state) = entry.state.lock() {
        *state = SocketState::Closed;
    }
    if let Ok(mut map) = sockets.lock() {
        map.remove(&socket_id);
    }
}

/// Manages live RFC 6455 WebSocket connections and background reader threads.
pub struct NativeWebSocketManager {
    next_id: AtomicU64,
    sockets: Arc<Mutex<HashMap<u64, Arc<ActiveSocket>>>>,
    handshake_timeout: Duration,
}

impl Default for NativeWebSocketManager {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeWebSocketManager {
    /// Creates an empty WebSocket manager with the default 10-second handshake timeout.
    #[must_use]
    pub fn new() -> Self {
        Self::with_handshake_timeout(DEFAULT_HANDSHAKE_TIMEOUT)
    }

    /// Creates an empty WebSocket manager with a custom handshake deadline.
    #[must_use]
    pub fn with_handshake_timeout(handshake_timeout: Duration) -> Self {
        Self {
            next_id: AtomicU64::new(1),
            sockets: Arc::new(Mutex::new(HashMap::new())),
            handshake_timeout,
        }
    }

    /// Validates `url`, registers a connecting socket entry, and runs the RFC 6455 handshake
    /// and frame reader loop on the dedicated `ng-ws-reader-{socket_id}` thread.
    pub fn connect(
        &self,
        url: &str,
        protocols: &[String],
        on_event: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Result<u64, String> {
        let parsed = parse_ws_url(url)?;
        let socket_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let entry = Arc::new(ActiveSocket::new_connecting());

        {
            let mut map = self
                .sockets
                .lock()
                .map_err(|_| String::from("WebSocket sockets mutex poisoned"))?;
            map.insert(socket_id, Arc::clone(&entry));
        }

        let task = HandshakeTask {
            socket_id,
            parsed,
            url: url.to_string(),
            protocols: protocols.to_vec(),
            handshake_timeout: self.handshake_timeout,
            entry: Arc::clone(&entry),
            sockets: Arc::clone(&self.sockets),
            on_event,
        };

        let handle = match thread::Builder::new()
            .name(format!("ng-ws-reader-{socket_id}"))
            .spawn(move || Self::run_socket_thread(&task))
        {
            Ok(h) => h,
            Err(e) => {
                retire_socket_entry(socket_id, &entry, &self.sockets);
                return Err(format!("Failed spawning WebSocket reader thread: {e}"));
            }
        };

        if let Ok(mut slot) = entry.reader_handle.lock() {
            *slot = Some(handle);
        }
        Ok(socket_id)
    }

    fn run_socket_thread(task: &HandshakeTask) {
        let deadline = Instant::now() + task.handshake_timeout;
        let stream = match perform_handshake(task, deadline) {
            Ok(s) => s,
            Err(HandshakeError::Cancelled) => {
                retire_socket_entry(task.socket_id, &task.entry, &task.sockets);
                return;
            }
            Err(HandshakeError::Failed(err)) => {
                let already_closed = task.entry.closed.swap(true, Ordering::SeqCst);
                retire_socket_entry(task.socket_id, &task.entry, &task.sockets);
                if !already_closed {
                    (task.on_event)(format!(
                        r#"{{"socketId":{},"kind":"error","error":"{}"}}"#,
                        task.socket_id,
                        escape_json(&err)
                    ));
                    (task.on_event)(format!(
                        r#"{{"socketId":{},"kind":"close","code":1006,"reason":"{}"}}"#,
                        task.socket_id,
                        escape_json(&err)
                    ));
                }
                return;
            }
        };

        let (reader_stream, writer) = match transition_socket_to_open(task, stream) {
            Ok(pair) => pair,
            Err(HandshakeError::Cancelled) => {
                retire_socket_entry(task.socket_id, &task.entry, &task.sockets);
                return;
            }
            Err(HandshakeError::Failed(err)) => {
                let already_closed = task.entry.closed.swap(true, Ordering::SeqCst);
                retire_socket_entry(task.socket_id, &task.entry, &task.sockets);
                if !already_closed {
                    (task.on_event)(format!(
                        r#"{{"socketId":{},"kind":"error","error":"{}"}}"#,
                        task.socket_id,
                        escape_json(&err)
                    ));
                    (task.on_event)(format!(
                        r#"{{"socketId":{},"kind":"close","code":1006,"reason":"{}"}}"#,
                        task.socket_id,
                        escape_json(&err)
                    ));
                }
                return;
            }
        };

        (task.on_event)(format!(
            r#"{{"socketId":{},"kind":"open","url":"{}"}}"#,
            task.socket_id,
            escape_json(&task.url)
        ));

        Self::reader_loop(
            task.socket_id,
            reader_stream,
            &writer,
            &task.entry.closed,
            &task.on_event,
        );
        retire_socket_entry(task.socket_id, &task.entry, &task.sockets);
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

    /// Sends a UTF-8 text frame on an active WebSocket connection, buffering frames while connecting.
    pub fn send(&self, socket_id: u64, data: &str) -> Result<(), String> {
        let entry = {
            let map = self
                .sockets
                .lock()
                .map_err(|_| String::from("WebSocket sockets mutex poisoned"))?;
            map.get(&socket_id).cloned()
        };
        let Some(socket) = entry else {
            return Err(String::from("WebSocket connection not found"));
        };
        if socket.closed.load(Ordering::SeqCst) {
            return Err(String::from("WebSocket connection is closed"));
        }
        let frame = encode_client_frame(0x1, data.as_bytes(), next_mask_bytes(socket_id));
        let writer = {
            let mut state = socket
                .state
                .lock()
                .map_err(|_| String::from("WebSocket state mutex poisoned"))?;
            match &mut *state {
                SocketState::Connecting {
                    pending_frames,
                    pending_bytes,
                    ..
                } => {
                    if pending_frames.len() >= MAX_PENDING_OUTBOUND_FRAMES
                        || pending_bytes.saturating_add(frame.len()) > MAX_PENDING_OUTBOUND_BYTES
                    {
                        return Err(String::from(
                            "WebSocket outbound buffer full while connecting",
                        ));
                    }
                    *pending_bytes += frame.len();
                    pending_frames.push(frame);
                    return Ok(());
                }
                SocketState::Open { writer } => Arc::clone(writer),
                SocketState::Closed => {
                    return Err(String::from("WebSocket connection is closed"));
                }
            }
        };
        let mut guard = writer
            .lock()
            .map_err(|_| String::from("WebSocket writer mutex poisoned"))?;
        guard
            .write_all(&frame)
            .map_err(|e| format!("WebSocket send failed: {e}"))
    }

    fn close_entry(socket_id: u64, socket: &ActiveSocket, code: u16, reason: &str) {
        socket.closed.store(true, Ordering::SeqCst);
        let prev = socket.state.lock().map_or(SocketState::Closed, |mut s| {
            std::mem::replace(&mut *s, SocketState::Closed)
        });

        match prev {
            SocketState::Open { writer } => {
                let mut payload = Vec::with_capacity(2 + reason.len());
                payload.extend_from_slice(&code.to_be_bytes());
                payload.extend_from_slice(reason.as_bytes());
                let frame = encode_client_frame(0x8, &payload, next_mask_bytes(socket_id));
                if let Ok(mut w) = writer.lock() {
                    let _ = w.write_all(&frame);
                    let _ = w.shutdown(Shutdown::Both);
                }
                if let Ok(mut handle_slot) = socket.reader_handle.lock()
                    && let Some(handle) = handle_slot.take()
                {
                    let _ = handle.join();
                }
            }
            SocketState::Connecting {
                handshake_stream, ..
            } => {
                if let Some(stream) = handshake_stream {
                    let _ = stream.shutdown(Shutdown::Both);
                }
                if let Ok(mut handle_slot) = socket.reader_handle.lock() {
                    let _ = handle_slot.take();
                }
            }
            SocketState::Closed => {}
        }
    }

    /// Cancels a connecting handshake or closes an open WebSocket connection.
    pub fn close(&self, socket_id: u64, code: u16, reason: &str) -> bool {
        let entry = self
            .sockets
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&socket_id));
        let Some(socket) = entry else {
            return false;
        };
        Self::close_entry(socket_id, &socket, code, reason);
        true
    }
}

impl Drop for NativeWebSocketManager {
    fn drop(&mut self) {
        let entries: Vec<(u64, Arc<ActiveSocket>)> = self
            .sockets
            .lock()
            .map_or_else(|_| Vec::new(), |mut map| map.drain().collect());
        for (id, socket) in entries {
            Self::close_entry(id, &socket, 1001, "shutdown");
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
        let mgr = NativeWebSocketManager::new();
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

    #[test]
    fn handshake_timeout_emits_error_and_close_1006_and_retires_socket() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind silent server");
        let port = listener.local_addr().expect("addr").port();
        let stop_server = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_server);

        let server = thread::spawn(move || {
            let (conn, _) = listener.accept().expect("accept");
            while !stop_clone.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(20));
            }
            drop(conn);
        });

        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let events_sink = Arc::clone(&events);
        let mgr = NativeWebSocketManager::with_handshake_timeout(Duration::from_millis(250));

        let started = Instant::now();
        let socket_id = mgr
            .connect(
                &format!("ws://127.0.0.1:{port}/silent"),
                &[],
                Arc::new(move |ev| {
                    if let Ok(mut guard) = events_sink.lock() {
                        guard.push(ev);
                    }
                }),
            )
            .expect("connect");
        assert!(
            started.elapsed() < Duration::from_millis(50),
            "connect should return immediately"
        );

        let mut timed_out = false;
        for _ in 0..60 {
            if let Ok(guard) = events.lock()
                && guard.iter().any(|e| e.contains(r#""kind":"close""#))
            {
                timed_out = true;
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        assert!(
            timed_out,
            "expected timeout close event within deadline, got: {:?}",
            events.lock().ok()
        );
        let captured = events.lock().expect("events lock").clone();
        let err_idx = captured
            .iter()
            .position(|e| e.contains(r#""kind":"error""#) && e.contains("timed out"))
            .expect("expected error event");
        let close_idx = captured
            .iter()
            .position(|e| {
                e.contains(r#""kind":"close""#)
                    && e.contains(r#""code":1006"#)
                    && e.contains("timed out")
            })
            .expect("expected close 1006 event");
        assert!(
            err_idx < close_idx,
            "error must precede close: {captured:?}"
        );

        assert!(mgr.send(socket_id, "after-timeout").is_err());
        assert!(!mgr.close(socket_id, 1000, "already-retired"));

        stop_server.store(true, Ordering::SeqCst);
        server.join().expect("server join");
    }

    #[test]
    fn close_during_stalled_handshake_cancels_promptly_and_cleans_up() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind stalled server");
        let port = listener.local_addr().expect("addr").port();
        let accepted = Arc::new(AtomicBool::new(false));
        let accepted_clone = Arc::clone(&accepted);
        let peer_closed = Arc::new(AtomicBool::new(false));
        let peer_closed_clone = Arc::clone(&peer_closed);

        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().expect("accept");
            let _ = conn.set_read_timeout(Some(Duration::from_millis(50)));
            accepted_clone.store(true, Ordering::SeqCst);
            let mut buf = [0_u8; 512];
            // Drain initial upgrade request, then wait until client shuts down the socket.
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                match conn.read(&mut buf) {
                    Ok(0) => {
                        peer_closed_clone.store(true, Ordering::SeqCst);
                        return;
                    }
                    Ok(_) => {}
                    Err(e) if is_timeout(&e) => {}
                    Err(_) => {
                        peer_closed_clone.store(true, Ordering::SeqCst);
                        return;
                    }
                }
            }
        });

        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let events_sink = Arc::clone(&events);
        let mgr = NativeWebSocketManager::with_handshake_timeout(Duration::from_secs(10));
        let socket_id = mgr
            .connect(
                &format!("ws://127.0.0.1:{port}/stalled"),
                &[],
                Arc::new(move |ev| {
                    if let Ok(mut guard) = events_sink.lock() {
                        guard.push(ev);
                    }
                }),
            )
            .expect("connect");

        for _ in 0..40 {
            if accepted.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            accepted.load(Ordering::SeqCst),
            "server should have accepted TCP"
        );

        // Give the background thread a moment to register handshake_stream and block on read.
        thread::sleep(Duration::from_millis(30));

        let close_started = Instant::now();
        assert!(mgr.close(socket_id, 1000, "cancelled"));
        assert!(
            close_started.elapsed() < Duration::from_millis(50),
            "close during stalled handshake must not block"
        );
        assert!(mgr.send(socket_id, "after-cancel").is_err());
        assert!(!mgr.close(socket_id, 1000, "duplicate"));

        server.join().expect("server join");
        assert!(
            peer_closed.load(Ordering::SeqCst),
            "background handshake thread should abort and close TCP stream promptly"
        );
        let captured = events.lock().expect("events lock").clone();
        assert!(
            !captured.iter().any(|e| e.contains(r#""kind":"error""#)),
            "cancelled handshake should not emit error: {captured:?}"
        );
    }

    #[test]
    fn outbound_buffer_while_connecting_is_bounded() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind silent server");
        listener.set_nonblocking(true).expect("nonblocking");
        let port = listener.local_addr().expect("addr").port();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);
        let server = thread::spawn(move || {
            let mut held_conn = None;
            while !stop_clone.load(Ordering::SeqCst) {
                if held_conn.is_none() {
                    match listener.accept() {
                        Ok((conn, _)) => held_conn = Some(conn),
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                        Err(_) => break,
                    }
                }
                thread::sleep(Duration::from_millis(10));
            }
            drop(held_conn);
        });

        let mgr = NativeWebSocketManager::with_handshake_timeout(Duration::from_secs(5));
        let socket_id = mgr
            .connect(
                &format!("ws://127.0.0.1:{port}/buffer"),
                &[],
                Arc::new(|_| {}),
            )
            .expect("connect");

        for _ in 0..MAX_PENDING_OUTBOUND_FRAMES {
            mgr.send(socket_id, "x").expect("within buffer cap");
        }
        let overflow = mgr.send(socket_id, "overflow");
        assert!(overflow.is_err(), "expected buffer cap error");

        assert!(mgr.close(socket_id, 1000, "done"));
        stop.store(true, Ordering::SeqCst);
        server.join().expect("server join");
    }
}
