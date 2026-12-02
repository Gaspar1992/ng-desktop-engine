use super::http_codec::escape_json;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const READ_TIMEOUT_MS: u64 = 100;
const CHUNK_BUF_SIZE: usize = 8192;

/// Request descriptor for streaming HTTP / SSE or large-file downloads.
#[derive(Debug, Clone)]
pub struct HttpStreamRequest {
    pub stream_id: u64,
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub sse: bool,
    pub dest_path: Option<PathBuf>,
}

struct ParsedHttpUrl {
    is_https: bool,
    host_header: String,
    connect_addr: String,
    path_and_query: String,
}

fn parse_http_url(url: &str) -> Result<ParsedHttpUrl, String> {
    let trimmed = url.trim();
    let (is_https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(String::from("Only http:// and https:// URLs are supported"));
    };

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
        return Err(String::from("Missing host in URL"));
    }

    let default_port = if is_https { 443 } else { 80 };
    let connect_addr = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{host_port}:{default_port}")
    };

    Ok(ParsedHttpUrl {
        is_https,
        host_header: host_port.to_string(),
        connect_addr,
        path_and_query,
    })
}

fn is_timeout_error(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

#[derive(Default)]
struct SseParser {
    line_buf: Vec<u8>,
    event_name: Option<String>,
    event_id: Option<String>,
    data_lines: Vec<String>,
}

impl SseParser {
    fn feed<F: FnMut(String)>(&mut self, stream_id: u64, bytes: &[u8], emit: &mut F) {
        for &b in bytes {
            if b == b'\n' {
                if self.line_buf.last() == Some(&b'\r') {
                    self.line_buf.pop();
                }
                let line = String::from_utf8_lossy(&self.line_buf).into_owned();
                self.line_buf.clear();
                self.process_line(stream_id, &line, emit);
            } else {
                self.line_buf.push(b);
            }
        }
    }

    fn finish<F: FnMut(String)>(&mut self, stream_id: u64, emit: &mut F) {
        if !self.line_buf.is_empty() {
            if self.line_buf.last() == Some(&b'\r') {
                self.line_buf.pop();
            }
            let line = String::from_utf8_lossy(&self.line_buf).into_owned();
            self.line_buf.clear();
            self.process_line(stream_id, &line, emit);
        }
        self.flush_event(stream_id, emit);
    }

    fn process_line<F: FnMut(String)>(&mut self, stream_id: u64, line: &str, emit: &mut F) {
        if line.is_empty() {
            self.flush_event(stream_id, emit);
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = line.find(':').map_or((line, ""), |idx| {
            let raw_val = &line[idx + 1..];
            (&line[..idx], raw_val.strip_prefix(' ').unwrap_or(raw_val))
        });
        match field {
            "event" => self.event_name = Some(value.to_string()),
            "id" => self.event_id = Some(value.to_string()),
            "data" => self.data_lines.push(value.to_string()),
            _ => {}
        }
    }

    fn flush_event<F: FnMut(String)>(&mut self, stream_id: u64, emit: &mut F) {
        if self.data_lines.is_empty() && self.event_name.is_none() && self.event_id.is_none() {
            return;
        }
        let data = self.data_lines.join("\n");
        let mut json = format!(
            r#"{{"streamId":{stream_id},"kind":"chunk","data":"{}""#,
            escape_json(&data)
        );
        if let Some(ev) = self.event_name.take() {
            let _ = write!(json, r#","event":"{}""#, escape_json(&ev));
        }
        if let Some(id) = self.event_id.take() {
            let _ = write!(json, r#","id":"{}""#, escape_json(&id));
        }
        json.push('}');
        self.data_lines.clear();
        emit(json);
    }
}

enum StreamSink {
    Chunks,
    Sse(SseParser),
    File {
        tmp_path: PathBuf,
        final_path: PathBuf,
        file: File,
        total_bytes: Option<u64>,
    },
}

impl StreamSink {
    fn create(
        stream_id: u64,
        sse_mode: bool,
        dest_path: Option<&Path>,
        total_bytes: Option<u64>,
    ) -> Result<Self, String> {
        if let Some(final_path) = dest_path {
            if let Some(parent) = final_path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create destination dir: {e}"))?;
            }
            let file_name = final_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("download");
            let tmp_path = final_path.with_file_name(format!(
                "{file_name}.tmp.{}.{stream_id}",
                std::process::id()
            ));
            let file =
                File::create(&tmp_path).map_err(|e| format!("Failed to create temp file: {e}"))?;
            Ok(Self::File {
                tmp_path,
                final_path: final_path.to_path_buf(),
                file,
                total_bytes,
            })
        } else if sse_mode {
            Ok(Self::Sse(SseParser::default()))
        } else {
            Ok(Self::Chunks)
        }
    }

    fn write_bytes<F: FnMut(String)>(
        &mut self,
        stream_id: u64,
        bytes: &[u8],
        bytes_received: u64,
        emit: &mut F,
    ) -> Result<(), String> {
        match self {
            Self::Chunks => {
                let text = String::from_utf8_lossy(bytes);
                emit(format!(
                    r#"{{"streamId":{stream_id},"kind":"chunk","data":"{}"}}"#,
                    escape_json(&text)
                ));
            }
            Self::Sse(parser) => {
                parser.feed(stream_id, bytes, emit);
            }
            Self::File {
                file, total_bytes, ..
            } => {
                file.write_all(bytes)
                    .map_err(|e| format!("Failed writing stream file: {e}"))?;
                let total_json =
                    total_bytes.map_or_else(|| String::from("null"), |v| v.to_string());
                emit(format!(
                    r#"{{"streamId":{stream_id},"kind":"progress","bytesReceived":{bytes_received},"totalBytes":{total_json}}}"#
                ));
            }
        }
        Ok(())
    }

    fn finish<F: FnMut(String)>(
        mut self,
        stream_id: u64,
        bytes_received: u64,
        emit: &mut F,
    ) -> Result<(), String> {
        match &mut self {
            Self::Chunks => {
                emit(format!(
                    r#"{{"streamId":{stream_id},"kind":"end","bytesReceived":{bytes_received}}}"#
                ));
            }
            Self::Sse(parser) => {
                parser.finish(stream_id, emit);
                emit(format!(
                    r#"{{"streamId":{stream_id},"kind":"end","bytesReceived":{bytes_received}}}"#
                ));
            }
            Self::File {
                tmp_path,
                final_path,
                file,
                ..
            } => {
                file.flush()
                    .map_err(|e| format!("Failed flushing stream file: {e}"))?;
                fs::rename(&*tmp_path, &*final_path)
                    .map_err(|e| format!("Failed finalizing stream file: {e}"))?;
                let path_str = final_path.to_string_lossy();
                emit(format!(
                    r#"{{"streamId":{stream_id},"kind":"end","bytesReceived":{bytes_received},"path":"{}"}}"#,
                    escape_json(&path_str)
                ));
            }
        }
        Ok(())
    }

    fn abort(self) {
        if let Self::File { tmp_path, file, .. } = self {
            drop(file);
            let _ = fs::remove_file(tmp_path);
        }
    }
}

fn read_http_headers(
    stream: &mut TcpStream,
    cancel_flag: &Arc<AtomicBool>,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut buf = Vec::with_capacity(2048);
    let mut temp = [0_u8; 1024];
    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            return Err(String::from("CANCELLED"));
        }
        match stream.read(&mut temp) {
            Ok(0) => return Err(String::from("Connection closed before HTTP headers")),
            Ok(n) => {
                buf.extend_from_slice(&temp[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let body_rest = buf.split_off(pos + 4);
                    return Ok((buf, body_rest));
                }
                if buf.len() > 65_536 {
                    return Err(String::from("HTTP response headers exceeded 64 KiB"));
                }
            }
            Err(e) if is_timeout_error(&e) => {}
            Err(e) => return Err(format!("Failed reading HTTP headers: {e}")),
        }
    }
}

fn parse_headers_block(raw: &[u8]) -> (u16, HashMap<String, String>) {
    let text = String::from_utf8_lossy(raw);
    let mut lines = text.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or(200);
    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((name, val)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), val.trim().to_string());
        }
    }
    (status, headers)
}

fn encode_headers_json(headers: &HashMap<String, String>) -> String {
    let mut out = String::from("{");
    for (idx, (k, v)) in headers.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let _ = write!(out, r#""{}":"{}""#, escape_json(k), escape_json(v));
    }
    out.push('}');
    out
}

struct TcpBufReader {
    stream: TcpStream,
    buf: Vec<u8>,
    pos: usize,
}

impl TcpBufReader {
    fn new(stream: TcpStream, initial: Vec<u8>) -> Self {
        Self {
            stream,
            buf: initial,
            pos: 0,
        }
    }

    fn read_more(&mut self, cancel_flag: &Arc<AtomicBool>) -> Result<usize, String> {
        if self.pos > 0 {
            self.buf.drain(..self.pos);
            self.pos = 0;
        }
        let mut tmp = [0_u8; CHUNK_BUF_SIZE];
        loop {
            if cancel_flag.load(Ordering::SeqCst) {
                return Err(String::from("CANCELLED"));
            }
            match self.stream.read(&mut tmp) {
                Ok(n) => {
                    self.buf.extend_from_slice(&tmp[..n]);
                    return Ok(n);
                }
                Err(e) if is_timeout_error(&e) => {}
                Err(e) => return Err(format!("Stream read error: {e}")),
            }
        }
    }

    fn read_line_crlf(&mut self, cancel_flag: &Arc<AtomicBool>) -> Result<Option<String>, String> {
        loop {
            if let Some(rel_idx) = self.buf[self.pos..].windows(2).position(|w| w == b"\r\n") {
                let end = self.pos + rel_idx;
                let line = String::from_utf8_lossy(&self.buf[self.pos..end]).into_owned();
                self.pos = end + 2;
                return Ok(Some(line));
            }
            if self.read_more(cancel_flag)? == 0 {
                if self.pos < self.buf.len() {
                    let line = String::from_utf8_lossy(&self.buf[self.pos..]).into_owned();
                    self.pos = self.buf.len();
                    return Ok(Some(line));
                }
                return Ok(None);
            }
        }
    }

    fn read_exact_or_eof(
        &mut self,
        len: usize,
        cancel_flag: &Arc<AtomicBool>,
    ) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            let avail = self.buf.len().saturating_sub(self.pos);
            if avail > 0 {
                let take = avail.min(len - out.len());
                out.extend_from_slice(&self.buf[self.pos..self.pos + take]);
                self.pos += take;
                continue;
            }
            if self.read_more(cancel_flag)? == 0 {
                break;
            }
        }
        Ok(out)
    }

    fn read_chunk(&mut self, cancel_flag: &Arc<AtomicBool>) -> Result<Vec<u8>, String> {
        if self.pos < self.buf.len() {
            let data = self.buf[self.pos..].to_vec();
            self.pos = self.buf.len();
            return Ok(data);
        }
        let n = self.read_more(cancel_flag)?;
        if n == 0 {
            return Ok(Vec::new());
        }
        let data = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        Ok(data)
    }
}

#[derive(Clone, Copy)]
struct BodyReadSpec {
    stream_id: u64,
    is_chunked: bool,
    total_bytes: Option<u64>,
}

fn emit_stream_error<F: FnMut(String)>(stream_id: u64, err: &str, emit: &mut F) {
    emit(format!(
        r#"{{"streamId":{stream_id},"kind":"error","error":"{}"}}"#,
        escape_json(err)
    ));
}

fn read_plain_http_body<F: FnMut(String)>(
    spec: BodyReadSpec,
    reader: &mut TcpBufReader,
    sink: &mut StreamSink,
    cancel_flag: &Arc<AtomicBool>,
    emit: &mut F,
) -> Result<u64, String> {
    let mut bytes_received = 0_u64;
    if spec.is_chunked {
        while let Some(size_line) = reader.read_line_crlf(cancel_flag)? {
            let hex_part = size_line.split(';').next().unwrap_or("").trim();
            if hex_part.is_empty() {
                continue;
            }
            let Ok(chunk_len) = usize::from_str_radix(hex_part, 16) else {
                return Err(String::from("Invalid chunk size"));
            };
            if chunk_len == 0 {
                let _ = reader.read_line_crlf(cancel_flag);
                break;
            }
            let data = reader.read_exact_or_eof(chunk_len, cancel_flag)?;
            bytes_received = bytes_received.saturating_add(data.len() as u64);
            sink.write_bytes(spec.stream_id, &data, bytes_received, emit)?;
            let _ = reader.read_line_crlf(cancel_flag);
        }
    } else {
        loop {
            let data = reader.read_chunk(cancel_flag)?;
            if data.is_empty() {
                break;
            }
            bytes_received = bytes_received.saturating_add(data.len() as u64);
            sink.write_bytes(spec.stream_id, &data, bytes_received, emit)?;
            if let Some(expected) = spec.total_bytes
                && bytes_received >= expected
            {
                break;
            }
        }
    }
    Ok(bytes_received)
}

fn send_plain_http_request(
    tcp: &mut TcpStream,
    req: &HttpStreamRequest,
    parsed: &ParsedHttpUrl,
) -> Result<(), String> {
    let method = if req.method.trim().is_empty() {
        "GET"
    } else {
        req.method.trim()
    };
    let mut raw_req = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        parsed.path_and_query, parsed.host_header
    );
    let mut has_accept = false;
    for (k, v) in &req.headers {
        if k.eq_ignore_ascii_case("host") || k.eq_ignore_ascii_case("connection") {
            continue;
        }
        if k.eq_ignore_ascii_case("accept") {
            has_accept = true;
        }
        let _ = write!(raw_req, "{k}: {v}\r\n");
    }
    if req.sse && !has_accept {
        raw_req.push_str("Accept: text/event-stream\r\n");
    }
    if let Some(body) = &req.body {
        let _ = write!(raw_req, "Content-Length: {}\r\n", body.len());
    }
    raw_req.push_str("\r\n");
    if let Some(body) = &req.body {
        raw_req.push_str(body);
    }
    tcp.write_all(raw_req.as_bytes())
        .map_err(|err| format!("Failed sending HTTP request: {err}"))
}

fn execute_plain_http_stream<F: FnMut(String)>(
    req: &HttpStreamRequest,
    parsed: &ParsedHttpUrl,
    cancel_flag: &Arc<AtomicBool>,
    emit: &mut F,
) {
    let Ok(mut tcp) = TcpStream::connect(&parsed.connect_addr) else {
        emit_stream_error(
            req.stream_id,
            &format!("Failed to connect to {}", parsed.connect_addr),
            emit,
        );
        return;
    };
    let _ = tcp.set_read_timeout(Some(Duration::from_millis(READ_TIMEOUT_MS)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(10)));

    if let Err(err) = send_plain_http_request(&mut tcp, req, parsed) {
        emit_stream_error(req.stream_id, &err, emit);
        return;
    }

    let (header_bytes, leftover) = match read_http_headers(&mut tcp, cancel_flag) {
        Ok(pair) => pair,
        Err(err) if err == "CANCELLED" => {
            emit(format!(
                r#"{{"streamId":{},"kind":"cancelled","bytesReceived":0}}"#,
                req.stream_id
            ));
            return;
        }
        Err(err) => {
            emit_stream_error(req.stream_id, &err, emit);
            return;
        }
    };

    let (status, headers) = parse_headers_block(&header_bytes);
    let headers_json = encode_headers_json(&headers);
    emit(format!(
        r#"{{"streamId":{},"kind":"headers","status":{status},"headers":{headers_json}}}"#,
        req.stream_id
    ));

    let is_chunked = headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let is_sse = req.sse
        || headers
            .get("content-type")
            .is_some_and(|v| v.to_ascii_lowercase().contains("text/event-stream"));
    let total_bytes = headers
        .get("content-length")
        .and_then(|v| v.parse::<u64>().ok());

    let mut sink =
        match StreamSink::create(req.stream_id, is_sse, req.dest_path.as_deref(), total_bytes) {
            Ok(s) => s,
            Err(err) => {
                emit(format!(
                    r#"{{"streamId":{},"kind":"error","error":"{}"}}"#,
                    req.stream_id,
                    escape_json(&err)
                ));
                return;
            }
        };

    let mut reader = TcpBufReader::new(tcp, leftover);
    match read_plain_http_body(
        BodyReadSpec {
            stream_id: req.stream_id,
            is_chunked,
            total_bytes,
        },
        &mut reader,
        &mut sink,
        cancel_flag,
        emit,
    ) {
        Ok(bytes_received) => {
            if let Err(err) = sink.finish(req.stream_id, bytes_received, emit) {
                emit_stream_error(req.stream_id, &err, emit);
            }
        }
        Err(err) if err == "CANCELLED" => {
            sink.abort();
            emit(format!(
                r#"{{"streamId":{},"kind":"cancelled","bytesReceived":0}}"#,
                req.stream_id
            ));
        }
        Err(err) => {
            sink.abort();
            emit_stream_error(req.stream_id, &err, emit);
        }
    }
}

fn execute_https_curl_stream<F: FnMut(String)>(
    req: &HttpStreamRequest,
    cancel_flag: &Arc<AtomicBool>,
    emit: &mut F,
) {
    let method = if req.method.trim().is_empty() {
        "GET"
    } else {
        req.method.trim()
    };
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-N", "--no-buffer", "-X", method]);
    for (k, v) in &req.headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    if req.sse {
        cmd.arg("-H").arg("Accept: text/event-stream");
    }
    if let Some(body) = &req.body {
        cmd.arg("-d").arg(body);
    }
    cmd.arg("--").arg(req.url.trim());
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let Ok(mut child) = cmd.spawn() else {
        emit(format!(
            r#"{{"streamId":{},"kind":"error","error":"Failed to spawn curl for HTTPS stream"}}"#,
            req.stream_id
        ));
        return;
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        emit(format!(
            r#"{{"streamId":{},"kind":"error","error":"Missing stdout pipe from curl"}}"#,
            req.stream_id
        ));
        return;
    };

    let mut sink = match StreamSink::create(req.stream_id, req.sse, req.dest_path.as_deref(), None)
    {
        Ok(s) => s,
        Err(err) => {
            let _ = child.kill();
            let _ = child.wait();
            emit(format!(
                r#"{{"streamId":{},"kind":"error","error":"{}"}}"#,
                req.stream_id,
                escape_json(&err)
            ));
            return;
        }
    };

    let mut buf = [0_u8; CHUNK_BUF_SIZE];
    let mut bytes_received = 0_u64;
    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            sink.abort();
            emit(format!(
                r#"{{"streamId":{},"kind":"cancelled","bytesReceived":{bytes_received}}}"#,
                req.stream_id
            ));
            return;
        }
        match stdout.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                bytes_received = bytes_received.saturating_add(n as u64);
                if let Err(err) = sink.write_bytes(req.stream_id, &buf[..n], bytes_received, emit) {
                    let _ = child.kill();
                    let _ = child.wait();
                    sink.abort();
                    emit(format!(
                        r#"{{"streamId":{},"kind":"error","error":"{}"}}"#,
                        req.stream_id,
                        escape_json(&err)
                    ));
                    return;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                sink.abort();
                emit(format!(
                    r#"{{"streamId":{},"kind":"error","error":"{}"}}"#,
                    req.stream_id,
                    escape_json(&format!("HTTPS stream read failed: {e}"))
                ));
                return;
            }
        }
    }

    let _ = child.wait();
    if let Err(err) = sink.finish(req.stream_id, bytes_received, emit) {
        emit(format!(
            r#"{{"streamId":{},"kind":"error","error":"{}"}}"#,
            req.stream_id,
            escape_json(&err)
        ));
    }
}

/// Executes an HTTP/SSE/file stream cooperatively checking `cancel_flag`.
pub fn execute_http_stream<F: FnMut(String)>(
    req: &HttpStreamRequest,
    cancel_flag: &Arc<AtomicBool>,
    mut emit: F,
) {
    if cancel_flag.load(Ordering::SeqCst) {
        emit(format!(
            r#"{{"streamId":{},"kind":"cancelled","bytesReceived":0}}"#,
            req.stream_id
        ));
        return;
    }

    let parsed = match parse_http_url(&req.url) {
        Ok(p) => p,
        Err(err) => {
            emit(format!(
                r#"{{"streamId":{},"kind":"error","error":"{}"}}"#,
                req.stream_id,
                escape_json(&err)
            ));
            return;
        }
    };

    if parsed.is_https {
        execute_https_curl_stream(req, cancel_flag, &mut emit);
    } else {
        execute_plain_http_stream(req, &parsed, cancel_flag, &mut emit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn streams_chunked_http_response_incrementally() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("addr").port();

        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().expect("accept");
            let mut req_buf = [0_u8; 512];
            let _ = conn.read(&mut req_buf);
            let resp = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: text/plain\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
            conn.write_all(resp).expect("write");
        });

        let req = HttpStreamRequest {
            stream_id: 7,
            method: String::from("GET"),
            url: format!("http://127.0.0.1:{port}/stream"),
            headers: Vec::new(),
            body: None,
            sse: false,
            dest_path: None,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let mut events = Vec::new();
        execute_http_stream(&req, &cancel, |ev| events.push(ev));
        server.join().expect("server join");

        assert!(events.iter().any(|e| e.contains(r#""kind":"headers""#)));
        assert!(events.iter().any(|e| e.contains(r#""data":"hello""#)));
        assert!(events.iter().any(|e| e.contains(r#""data":" world""#)));
        assert!(
            events
                .last()
                .is_some_and(|e| e.contains(r#""kind":"end","bytesReceived":11"#))
        );
    }

    #[test]
    fn streams_sse_events_with_event_and_id() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("addr").port();

        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().expect("accept");
            let mut req_buf = [0_u8; 512];
            let _ = conn.read(&mut req_buf);
            let sse_body = "event: tick\nid: 42\ndata: line1\ndata: line2\n\n";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{}",
                sse_body.len(),
                sse_body
            );
            conn.write_all(resp.as_bytes()).expect("write");
        });

        let req = HttpStreamRequest {
            stream_id: 8,
            method: String::from("GET"),
            url: format!("http://127.0.0.1:{port}/events"),
            headers: Vec::new(),
            body: None,
            sse: true,
            dest_path: None,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let mut events = Vec::new();
        execute_http_stream(&req, &cancel, |ev| events.push(ev));
        server.join().expect("server join");

        assert!(events.iter().any(|e| {
            e.contains(r#""kind":"chunk""#)
                && e.contains(r#""event":"tick""#)
                && e.contains(r#""id":"42""#)
                && e.contains(r#""data":"line1\nline2""#)
        }));
        assert!(events.last().is_some_and(|e| e.contains(r#""kind":"end""#)));
    }

    #[test]
    fn cancels_http_stream_cooperatively() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("addr").port();
        let stop_server = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_server);

        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().expect("accept");
            let mut req_buf = [0_u8; 512];
            let _ = conn.read(&mut req_buf);
            conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\npart1")
                .expect("write");
            while !stop_clone.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(20));
            }
        });

        let req = HttpStreamRequest {
            stream_id: 9,
            method: String::from("GET"),
            url: format!("http://127.0.0.1:{port}/slow"),
            headers: Vec::new(),
            body: None,
            sse: false,
            dest_path: None,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = Arc::clone(&cancel);
        let mut events = Vec::new();
        execute_http_stream(&req, &cancel, |ev| {
            if ev.contains(r#""kind":"chunk""#) {
                cancel_clone.store(true, Ordering::SeqCst);
            }
            events.push(ev);
        });
        stop_server.store(true, Ordering::SeqCst);
        server.join().expect("server join");

        assert!(
            events
                .last()
                .is_some_and(|e| e.contains(r#""kind":"cancelled""#))
        );
    }

    #[test]
    fn streams_large_body_directly_to_file_atomically() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("addr").port();
        let payload = "A".repeat(16_384);

        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().expect("accept");
            let mut req_buf = [0_u8; 512];
            let _ = conn.read(&mut req_buf);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                payload.len(),
                payload
            );
            conn.write_all(resp.as_bytes()).expect("write");
        });

        let dest = std::env::temp_dir().join(format!("ng_stream_test_{}.bin", std::process::id()));
        let _ = fs::remove_file(&dest);
        let req = HttpStreamRequest {
            stream_id: 10,
            method: String::from("GET"),
            url: format!("http://127.0.0.1:{port}/file"),
            headers: Vec::new(),
            body: None,
            sse: false,
            dest_path: Some(dest.clone()),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let mut events = Vec::new();
        execute_http_stream(&req, &cancel, |ev| events.push(ev));
        server.join().expect("server join");

        let written = fs::read_to_string(&dest).expect("read downloaded file");
        assert_eq!(written.len(), 16_384);
        assert!(events.iter().any(|e| e.contains(r#""kind":"progress""#)));
        assert!(events.last().is_some_and(|e| e.contains(r#""kind":"end""#)));
        let _ = fs::remove_file(&dest);
    }
}
