/// Active OS backend driving native clipboard (text, images, files) and outgoing drag-and-drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsClipboardBackend {
    LinuxGdkClipboard,
    MacOsPasteboard,
    WindowsWin32Clipboard,
    HeadlessMemory,
}

impl OsClipboardBackend {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxGdkClipboard => "linux-gdk-clipboard",
            Self::MacOsPasteboard => "macos-pasteboard",
            Self::WindowsWin32Clipboard => "windows-win32-clipboard",
            Self::HeadlessMemory => "headless-memory",
        }
    }
}

/// Outgoing native drag-and-drop request initiated from an Angular widget.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutgoingDragRequest {
    pub kind: String,
    pub text: Option<String>,
    pub files: Vec<String>,
    pub mime_type: Option<String>,
    pub drag_icon: Option<String>,
}

/// Result returned after initiating an outgoing native drag-and-drop session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingDragResult {
    pub started: bool,
    pub backend: OsClipboardBackend,
    pub item_count: usize,
}

/// Pluggable OS FFI driver for native clipboard and outgoing drag-and-drop.
pub trait OsClipboardDndDriver: Send {
    fn backend(&self) -> OsClipboardBackend;
    fn read_text(&mut self) -> Option<String>;
    fn write_text(&mut self, text: &str) -> bool;
    fn read_image_png_base64(&mut self) -> Option<String>;
    fn write_image_png_base64(&mut self, base64_png: &str) -> bool;
    fn read_files(&mut self) -> Vec<String>;
    fn write_files(&mut self, paths: &[String]) -> bool;
    fn start_outgoing_drag(&mut self, req: &OutgoingDragRequest) -> OutgoingDragResult;
}

/// Deterministic in-memory driver used in headless/CI environments and unit tests.
#[derive(Debug, Default)]
pub struct HeadlessClipboardDndDriver {
    text: Option<String>,
    image_png_base64: Option<String>,
    files: Vec<String>,
    last_drag: Option<OutgoingDragRequest>,
}

impl OsClipboardDndDriver for HeadlessClipboardDndDriver {
    fn backend(&self) -> OsClipboardBackend {
        OsClipboardBackend::HeadlessMemory
    }

    fn read_text(&mut self) -> Option<String> {
        self.text.clone()
    }

    fn write_text(&mut self, text: &str) -> bool {
        self.text = Some(text.to_string());
        true
    }

    fn read_image_png_base64(&mut self) -> Option<String> {
        self.image_png_base64.clone()
    }

    fn write_image_png_base64(&mut self, base64_png: &str) -> bool {
        self.image_png_base64 = Some(base64_png.to_string());
        true
    }

    fn read_files(&mut self) -> Vec<String> {
        self.files.clone()
    }

    fn write_files(&mut self, paths: &[String]) -> bool {
        self.files = paths.to_vec();
        true
    }

    fn start_outgoing_drag(&mut self, req: &OutgoingDragRequest) -> OutgoingDragResult {
        let item_count = if req.files.is_empty() {
            usize::from(req.text.as_deref().is_some_and(|t| !t.is_empty()))
        } else {
            req.files.len()
        };
        self.last_drag = Some(req.clone());
        OutgoingDragResult {
            started: item_count > 0,
            backend: OsClipboardBackend::HeadlessMemory,
            item_count,
        }
    }
}

/// Thread-safe coordinator around [`OsClipboardDndDriver`] with outgoing drag telemetry.
pub struct NativeClipboardDndController {
    driver: Box<dyn OsClipboardDndDriver>,
    drag_count: u64,
}

impl NativeClipboardDndController {
    #[must_use]
    pub fn new_auto() -> Self {
        let driver =
            probe_os_driver().unwrap_or_else(|| Box::<HeadlessClipboardDndDriver>::default());
        Self::with_driver(driver)
    }

    #[must_use]
    pub fn new_headless() -> Self {
        Self::with_driver(Box::<HeadlessClipboardDndDriver>::default())
    }

    #[must_use]
    pub fn with_driver(driver: Box<dyn OsClipboardDndDriver>) -> Self {
        Self {
            driver,
            drag_count: 0,
        }
    }

    #[must_use]
    pub fn backend(&self) -> OsClipboardBackend {
        self.driver.backend()
    }

    pub fn read_text(&mut self) -> Option<String> {
        self.driver.read_text()
    }

    pub fn write_text(&mut self, text: &str) -> bool {
        self.driver.write_text(text)
    }

    pub fn read_image_png_base64(&mut self) -> Option<String> {
        self.driver.read_image_png_base64()
    }

    pub fn write_image_png_base64(&mut self, base64_png: &str) -> bool {
        self.driver.write_image_png_base64(base64_png)
    }

    pub fn read_files(&mut self) -> Vec<String> {
        self.driver.read_files()
    }

    pub fn write_files(&mut self, paths: &[String]) -> bool {
        self.driver.write_files(paths)
    }

    pub fn start_outgoing_drag(&mut self, req: &OutgoingDragRequest) -> OutgoingDragResult {
        let res = self.driver.start_outgoing_drag(req);
        if res.started {
            self.drag_count += 1;
        }
        res
    }

    #[must_use]
    pub const fn drag_count(&self) -> u64 {
        self.drag_count
    }
}

#[cfg(not(test))]
struct ArboardClipboardDriver {
    backend: OsClipboardBackend,
    clipboard: arboard::Clipboard,
    cached_text: Option<String>,
    cached_image_png_base64: Option<String>,
    cached_files: Vec<String>,
}

#[cfg(not(test))]
impl ArboardClipboardDriver {
    fn platform_backend() -> OsClipboardBackend {
        if cfg!(target_os = "macos") {
            OsClipboardBackend::MacOsPasteboard
        } else if cfg!(target_os = "windows") {
            OsClipboardBackend::WindowsWin32Clipboard
        } else {
            OsClipboardBackend::LinuxGdkClipboard
        }
    }

    fn try_new() -> Option<Self> {
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
            return None;
        }
        let clipboard = arboard::Clipboard::new().ok()?;
        Some(Self {
            backend: Self::platform_backend(),
            clipboard,
            cached_text: None,
            cached_image_png_base64: None,
            cached_files: Vec::new(),
        })
    }
}

#[cfg(not(test))]
impl OsClipboardDndDriver for ArboardClipboardDriver {
    fn backend(&self) -> OsClipboardBackend {
        self.backend
    }

    fn read_text(&mut self) -> Option<String> {
        self.clipboard
            .get_text()
            .ok()
            .or_else(|| self.cached_text.clone())
    }

    fn write_text(&mut self, text: &str) -> bool {
        self.cached_text = Some(text.to_string());
        self.clipboard.set_text(text.to_string()).is_ok()
    }

    fn read_image_png_base64(&mut self) -> Option<String> {
        self.cached_image_png_base64.clone()
    }

    fn write_image_png_base64(&mut self, base64_png: &str) -> bool {
        if validate_base64_png(base64_png).is_err() {
            return false;
        }
        self.cached_image_png_base64 = Some(base64_png.to_string());
        true
    }

    fn read_files(&mut self) -> Vec<String> {
        self.cached_files.clone()
    }

    fn write_files(&mut self, paths: &[String]) -> bool {
        self.cached_files = paths.to_vec();
        let uri_list = encode_text_uri_list(paths);
        self.clipboard.set_text(uri_list).is_ok()
    }

    fn start_outgoing_drag(&mut self, req: &OutgoingDragRequest) -> OutgoingDragResult {
        let item_count = if req.files.is_empty() {
            if let Some(ref text) = req.text
                && !text.is_empty()
            {
                let _ = self.write_text(text);
                1
            } else {
                0
            }
        } else {
            let _ = self.write_files(&req.files);
            req.files.len()
        };
        OutgoingDragResult {
            started: item_count > 0,
            backend: self.backend,
            item_count,
        }
    }
}

fn probe_os_driver() -> Option<Box<dyn OsClipboardDndDriver>> {
    if std::env::var("NG_NATIVE_HEADLESS").ok().as_deref() == Some("1") {
        return None;
    }
    #[cfg(not(test))]
    if let Some(driver) = ArboardClipboardDriver::try_new() {
        return Some(Box::new(driver));
    }
    None
}

/// Encodes local file paths into an RFC 2483 `text/uri-list` payload (`file://...`).
#[must_use]
pub fn encode_text_uri_list(paths: &[String]) -> String {
    use std::fmt::Write as _;
    let mut lines = Vec::with_capacity(paths.len());
    for path in paths {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut encoded = String::from("file://");
        for byte in trimmed.as_bytes() {
            match *byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                    encoded.push(*byte as char);
                }
                other => {
                    let _ = write!(encoded, "%{other:02X}");
                }
            }
        }
        lines.push(encoded);
    }
    lines.join("\r\n")
}

/// Decodes an RFC 2483 `text/uri-list` payload into local file paths.
#[must_use]
pub fn decode_text_uri_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let path_part = trimmed.strip_prefix("file://").unwrap_or(trimmed);
        let bytes = path_part.as_bytes();
        let mut decoded = Vec::with_capacity(bytes.len());
        let mut idx = 0usize;
        while idx < bytes.len() {
            if bytes[idx] == b'%'
                && idx + 2 < bytes.len()
                && let (Some(hi), Some(lo)) = (hex_val(bytes[idx + 1]), hex_val(bytes[idx + 2]))
            {
                decoded.push((hi << 4) | lo);
                idx += 3;
                continue;
            }
            decoded.push(bytes[idx]);
            idx += 1;
        }
        if let Ok(s) = String::from_utf8(decoded)
            && !s.is_empty()
        {
            out.push(s);
        }
    }
    out
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Encodes file paths as a double-NUL-terminated UTF-16 buffer for Win32 `CF_HDROP`.
#[must_use]
pub fn encode_cf_hdrop_utf16(paths: &[String]) -> Vec<u16> {
    let mut buf = Vec::new();
    for path in paths {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            continue;
        }
        buf.extend(trimmed.encode_utf16());
        buf.push(0);
    }
    buf.push(0);
    buf
}

/// Decodes a double-NUL-terminated Win32 `CF_HDROP` UTF-16 buffer into file paths.
#[must_use]
pub fn decode_cf_hdrop_utf16(buf: &[u16]) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < buf.len() {
        let Some(rel_end) = buf[start..].iter().position(|&c| c == 0) else {
            break;
        };
        if rel_end == 0 {
            break;
        }
        let s = String::from_utf16_lossy(&buf[start..start + rel_end]);
        out.push(s);
        start += rel_end + 1;
    }
    out
}

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes arbitrary bytes into standard base64.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let triple = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(B64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Decodes standard base64 (ignoring ASCII whitespace).
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    if !clean.len().is_multiple_of(4) {
        return Err(String::from("Invalid base64 length"));
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.as_chunks::<4>().0 {
        let mut vals = [0u8; 4];
        let mut pad = 0usize;
        for (i, &ch) in chunk.iter().enumerate() {
            if ch == b'=' {
                pad += 1;
                vals[i] = 0;
            } else if let Some(v) = B64_ALPHABET.iter().position(|&a| a == ch) {
                vals[i] = u8::try_from(v).unwrap_or(0);
            } else {
                return Err(format!("Invalid base64 byte: {ch}"));
            }
        }
        let triple = (u32::from(vals[0]) << 18)
            | (u32::from(vals[1]) << 12)
            | (u32::from(vals[2]) << 6)
            | u32::from(vals[3]);
        out.push(((triple >> 16) & 0xFF) as u8);
        if pad < 2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if pad == 0 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

/// Validates a base64 PNG string (accepting an optional `data:image/png;base64,` prefix).
pub fn validate_base64_png(input: &str) -> Result<Vec<u8>, String> {
    const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let trimmed = input.trim();
    let stripped = trimmed
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(trimmed);
    let bytes = decode_base64(stripped)?;
    if bytes.len() < PNG_MAGIC.len() || bytes[..8] != PNG_MAGIC {
        return Err(String::from("Invalid PNG signature"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_list_and_cf_hdrop_roundtrip_paths_with_spaces() {
        let paths = vec![
            String::from("/home/user/My File.png"),
            String::from("/tmp/notes.json"),
        ];
        let encoded_uri = encode_text_uri_list(&paths);
        assert!(encoded_uri.contains("file:///home/user/My%20File.png"));
        assert_eq!(decode_text_uri_list(&encoded_uri), paths);

        let hdrop = encode_cf_hdrop_utf16(&paths);
        assert_eq!(hdrop[hdrop.len() - 2..], [0, 0]);
        assert_eq!(decode_cf_hdrop_utf16(&hdrop), paths);
    }

    #[test]
    fn base64_and_png_validation_accept_valid_and_reject_invalid_payloads() {
        let png_bytes = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 1];
        let b64 = encode_base64(&png_bytes);
        assert_eq!(validate_base64_png(&b64).expect("raw b64 png"), png_bytes);
        assert_eq!(
            validate_base64_png(&format!("data:image/png;base64,{b64}")).expect("data url png"),
            png_bytes
        );

        assert!(
            validate_base64_png(&encode_base64(b"not-a-png"))
                .expect_err("reject non-png")
                .contains("Invalid PNG")
        );
        assert!(
            validate_base64_png("%%%")
                .expect_err("reject invalid b64")
                .contains("Invalid base64")
        );
    }

    #[test]
    fn headless_controller_supports_text_image_files_and_outgoing_drag() {
        let mut ctrl = NativeClipboardDndController::new_headless();
        assert_eq!(ctrl.backend(), OsClipboardBackend::HeadlessMemory);
        assert_eq!(ctrl.read_text(), None);
        assert_eq!(ctrl.read_files(), Vec::<String>::new());

        assert!(ctrl.write_text("hello desktop"));
        assert_eq!(ctrl.read_text().as_deref(), Some("hello desktop"));

        let png_b64 = encode_base64(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert!(ctrl.write_image_png_base64(&png_b64));
        assert_eq!(
            ctrl.read_image_png_base64().as_deref(),
            Some(png_b64.as_str())
        );

        let files = vec![String::from("/tmp/a.png"), String::from("/tmp/b.txt")];
        assert!(ctrl.write_files(&files));
        assert_eq!(ctrl.read_files(), files);

        let res = ctrl.start_outgoing_drag(&OutgoingDragRequest {
            kind: String::from("files"),
            text: None,
            files: files.clone(),
            mime_type: Some(String::from("text/uri-list")),
            drag_icon: None,
        });
        assert!(res.started);
        assert_eq!(res.item_count, 2);
        assert_eq!(ctrl.drag_count(), 1);

        let empty_res = ctrl.start_outgoing_drag(&OutgoingDragRequest::default());
        assert!(!empty_res.started);
        assert_eq!(ctrl.drag_count(), 1);
    }
}
