use std::fmt::Write as _;

/// Wire-level scene graph operations exchanged between JS and the Rust `RenderEngine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireOp {
    CreateElement {
        id: String,
        tag: String,
    },
    CreateComment {
        id: String,
        text: String,
    },
    SetText {
        id: String,
        text: String,
    },
    SetAttribute {
        id: String,
        key: String,
        value: String,
    },
    AppendChild {
        parent: String,
        child: String,
    },
    InsertBefore {
        parent: String,
        child: String,
        ref_child: Option<String>,
    },
    RemoveChild {
        parent: String,
        child: String,
    },
    AddClass {
        id: String,
        class_name: String,
    },
    RemoveClass {
        id: String,
        class_name: String,
    },
    DestroyNode {
        id: String,
    },
}

/// Strategy trait abstracting `.ngb` text vs binary command-buffer serialization.
pub trait CommandCodec {
    fn encode(&self, ops: &[WireOp]) -> Vec<u8>;
    fn decode(&self, bytes: &[u8]) -> Result<Vec<WireOp>, String>;
}

/// Line-oriented `.ngb` text codec compatible with legacy debug & AST bundles.
pub struct TextNgbCodec;

fn escape_nl(raw: &str) -> String {
    raw.replace("\r\n", "\u{001e}").replace('\n', "\u{001e}")
}

fn unescape_nl(raw: &str) -> String {
    raw.replace('\u{001e}', "\n")
}

impl CommandCodec for TextNgbCodec {
    fn encode(&self, ops: &[WireOp]) -> Vec<u8> {
        let mut out = String::new();
        for (idx, op) in ops.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            match op {
                WireOp::CreateElement { id, tag } => {
                    let _ = write!(out, "create {id} {tag}");
                }
                WireOp::CreateComment { id, text } => {
                    let _ = write!(out, "comment {id} {}", escape_nl(text));
                }
                WireOp::SetText { id, text } => {
                    let _ = write!(out, "text {id} {}", escape_nl(text));
                }
                WireOp::SetAttribute { id, key, value } => {
                    let _ = write!(out, "attr {id} {key} {}", escape_nl(value));
                }
                WireOp::AppendChild { parent, child } => {
                    let _ = write!(out, "append {parent} {child}");
                }
                WireOp::InsertBefore {
                    parent,
                    child,
                    ref_child,
                } => {
                    if let Some(rc) = ref_child {
                        let _ = write!(out, "insert_before {parent} {child} {rc}");
                    } else {
                        let _ = write!(out, "insert_before {parent} {child}");
                    }
                }
                WireOp::RemoveChild { parent, child } => {
                    let _ = write!(out, "remove_child {parent} {child}");
                }
                WireOp::AddClass { id, class_name } => {
                    let _ = write!(out, "add_class {id} {class_name}");
                }
                WireOp::RemoveClass { id, class_name } => {
                    let _ = write!(out, "remove_class {id} {class_name}");
                }
                WireOp::DestroyNode { id } => {
                    let _ = write!(out, "destroy {id}");
                }
            }
        }
        out.into_bytes()
    }

    fn decode(&self, bytes: &[u8]) -> Result<Vec<WireOp>, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| format!("Invalid UTF-8 text: {e}"))?;
        let mut ops = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut parts = trimmed.splitn(4, ' ');
            let cmd = parts.next().unwrap_or("");
            match cmd {
                "create" => {
                    let id = parts.next().ok_or("Missing id")?.to_string();
                    let tag = parts.next().ok_or("Missing tag")?.to_string();
                    ops.push(WireOp::CreateElement { id, tag });
                }
                "comment" => {
                    let id = parts.next().ok_or("Missing id")?.to_string();
                    let rest = trimmed
                        .strip_prefix("comment ")
                        .and_then(|s| s.split_once(' ').map(|(_, t)| t))
                        .unwrap_or("");
                    ops.push(WireOp::CreateComment {
                        id,
                        text: unescape_nl(rest),
                    });
                }
                "text" => {
                    let id = parts.next().ok_or("Missing id")?.to_string();
                    let rest = trimmed
                        .strip_prefix("text ")
                        .and_then(|s| s.split_once(' ').map(|(_, t)| t))
                        .unwrap_or("");
                    ops.push(WireOp::SetText {
                        id,
                        text: unescape_nl(rest),
                    });
                }
                "attr" => {
                    let id = parts.next().ok_or("Missing id")?.to_string();
                    let key = parts.next().ok_or("Missing key")?.to_string();
                    let value = parts.next().unwrap_or("");
                    ops.push(WireOp::SetAttribute {
                        id,
                        key,
                        value: unescape_nl(value),
                    });
                }
                "append" => {
                    let parent = parts.next().ok_or("Missing parent")?.to_string();
                    let child = parts.next().ok_or("Missing child")?.to_string();
                    ops.push(WireOp::AppendChild { parent, child });
                }
                "insert_before" => {
                    let parent = parts.next().ok_or("Missing parent")?.to_string();
                    let child = parts.next().ok_or("Missing child")?.to_string();
                    let ref_child = parts.next().filter(|s| !s.is_empty()).map(str::to_string);
                    ops.push(WireOp::InsertBefore {
                        parent,
                        child,
                        ref_child,
                    });
                }
                "remove_child" => {
                    let parent = parts.next().ok_or("Missing parent")?.to_string();
                    let child = parts.next().ok_or("Missing child")?.to_string();
                    ops.push(WireOp::RemoveChild { parent, child });
                }
                "add_class" => {
                    let id = parts.next().ok_or("Missing id")?.to_string();
                    let class_name = parts.next().ok_or("Missing class")?.to_string();
                    ops.push(WireOp::AddClass { id, class_name });
                }
                "remove_class" => {
                    let id = parts.next().ok_or("Missing id")?.to_string();
                    let class_name = parts.next().ok_or("Missing class")?.to_string();
                    ops.push(WireOp::RemoveClass { id, class_name });
                }
                "destroy" => {
                    let id = parts.next().ok_or("Missing id")?.to_string();
                    ops.push(WireOp::DestroyNode { id });
                }
                other => return Err(format!("Unknown command: {other}")),
            }
        }
        Ok(ops)
    }
}

/// Zero-escape binary command-buffer codec (`[u8 opcode][u32 le len][utf8 bytes]...`).
pub struct BinaryOpCodec;

impl BinaryOpCodec {
    fn write_str(buf: &mut Vec<u8>, s: &str) {
        let len = u32::try_from(s.len()).unwrap_or(u32::MAX);
        buf.extend_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(&s.as_bytes()[..len as usize]);
    }

    fn read_str(bytes: &[u8], cursor: &mut usize) -> Result<String, String> {
        if *cursor + 4 > bytes.len() {
            return Err(String::from("Truncated string length in binary frame"));
        }
        let len_bytes: [u8; 4] = bytes[*cursor..*cursor + 4]
            .try_into()
            .map_err(|_| String::from("Invalid length slice"))?;
        *cursor += 4;
        let len = u32::from_le_bytes(len_bytes) as usize;
        if *cursor + len > bytes.len() {
            return Err(String::from("Truncated string payload in binary frame"));
        }
        let s = std::str::from_utf8(&bytes[*cursor..*cursor + len])
            .map_err(|e| format!("Invalid UTF-8 in binary frame: {e}"))?
            .to_string();
        *cursor += len;
        Ok(s)
    }
}

impl CommandCodec for BinaryOpCodec {
    fn encode(&self, ops: &[WireOp]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(ops.len() * 24);
        for op in ops {
            match op {
                WireOp::CreateElement { id, tag } => {
                    buf.push(1);
                    Self::write_str(&mut buf, id);
                    Self::write_str(&mut buf, tag);
                }
                WireOp::CreateComment { id, text } => {
                    buf.push(2);
                    Self::write_str(&mut buf, id);
                    Self::write_str(&mut buf, text);
                }
                WireOp::SetText { id, text } => {
                    buf.push(3);
                    Self::write_str(&mut buf, id);
                    Self::write_str(&mut buf, text);
                }
                WireOp::SetAttribute { id, key, value } => {
                    buf.push(4);
                    Self::write_str(&mut buf, id);
                    Self::write_str(&mut buf, key);
                    Self::write_str(&mut buf, value);
                }
                WireOp::AppendChild { parent, child } => {
                    buf.push(5);
                    Self::write_str(&mut buf, parent);
                    Self::write_str(&mut buf, child);
                }
                WireOp::InsertBefore {
                    parent,
                    child,
                    ref_child,
                } => {
                    buf.push(6);
                    Self::write_str(&mut buf, parent);
                    Self::write_str(&mut buf, child);
                    Self::write_str(&mut buf, ref_child.as_deref().unwrap_or(""));
                }
                WireOp::RemoveChild { parent, child } => {
                    buf.push(7);
                    Self::write_str(&mut buf, parent);
                    Self::write_str(&mut buf, child);
                }
                WireOp::AddClass { id, class_name } => {
                    buf.push(8);
                    Self::write_str(&mut buf, id);
                    Self::write_str(&mut buf, class_name);
                }
                WireOp::RemoveClass { id, class_name } => {
                    buf.push(9);
                    Self::write_str(&mut buf, id);
                    Self::write_str(&mut buf, class_name);
                }
                WireOp::DestroyNode { id } => {
                    buf.push(10);
                    Self::write_str(&mut buf, id);
                }
            }
        }
        buf
    }

    fn decode(&self, bytes: &[u8]) -> Result<Vec<WireOp>, String> {
        let mut ops = Vec::new();
        let mut cursor = 0;
        while cursor < bytes.len() {
            let opcode = bytes[cursor];
            cursor += 1;
            match opcode {
                1 => ops.push(WireOp::CreateElement {
                    id: Self::read_str(bytes, &mut cursor)?,
                    tag: Self::read_str(bytes, &mut cursor)?,
                }),
                2 => ops.push(WireOp::CreateComment {
                    id: Self::read_str(bytes, &mut cursor)?,
                    text: Self::read_str(bytes, &mut cursor)?,
                }),
                3 => ops.push(WireOp::SetText {
                    id: Self::read_str(bytes, &mut cursor)?,
                    text: Self::read_str(bytes, &mut cursor)?,
                }),
                4 => ops.push(WireOp::SetAttribute {
                    id: Self::read_str(bytes, &mut cursor)?,
                    key: Self::read_str(bytes, &mut cursor)?,
                    value: Self::read_str(bytes, &mut cursor)?,
                }),
                5 => ops.push(WireOp::AppendChild {
                    parent: Self::read_str(bytes, &mut cursor)?,
                    child: Self::read_str(bytes, &mut cursor)?,
                }),
                6 => {
                    let parent = Self::read_str(bytes, &mut cursor)?;
                    let child = Self::read_str(bytes, &mut cursor)?;
                    let rc = Self::read_str(bytes, &mut cursor)?;
                    ops.push(WireOp::InsertBefore {
                        parent,
                        child,
                        ref_child: (!rc.is_empty()).then_some(rc),
                    });
                }
                7 => ops.push(WireOp::RemoveChild {
                    parent: Self::read_str(bytes, &mut cursor)?,
                    child: Self::read_str(bytes, &mut cursor)?,
                }),
                8 => ops.push(WireOp::AddClass {
                    id: Self::read_str(bytes, &mut cursor)?,
                    class_name: Self::read_str(bytes, &mut cursor)?,
                }),
                9 => ops.push(WireOp::RemoveClass {
                    id: Self::read_str(bytes, &mut cursor)?,
                    class_name: Self::read_str(bytes, &mut cursor)?,
                }),
                10 => ops.push(WireOp::DestroyNode {
                    id: Self::read_str(bytes, &mut cursor)?,
                }),
                other => return Err(format!("Unknown binary opcode: {other}")),
            }
        }
        Ok(ops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ops() -> Vec<WireOp> {
        vec![
            WireOp::CreateElement {
                id: String::from("n1"),
                tag: String::from("ng-box"),
            },
            WireOp::CreateComment {
                id: String::from("a1"),
                text: String::from("anchor\nline2"),
            },
            WireOp::SetText {
                id: String::from("n1"),
                text: String::from("Hola 👋\nMundo"),
            },
            WireOp::SetAttribute {
                id: String::from("n1"),
                key: String::from("tooltip"),
                value: String::from("Line A\nLine B"),
            },
            WireOp::AppendChild {
                parent: String::from("win"),
                child: String::from("n1"),
            },
            WireOp::InsertBefore {
                parent: String::from("win"),
                child: String::from("a1"),
                ref_child: Some(String::from("n1")),
            },
            WireOp::AddClass {
                id: String::from("n1"),
                class_name: String::from("active"),
            },
            WireOp::RemoveClass {
                id: String::from("n1"),
                class_name: String::from("active"),
            },
            WireOp::RemoveChild {
                parent: String::from("win"),
                child: String::from("a1"),
            },
            WireOp::DestroyNode {
                id: String::from("a1"),
            },
        ]
    }

    #[test]
    fn binary_codec_roundtrips_all_wire_ops_including_newlines_and_unicode() {
        let ops = sample_ops();
        let bytes = BinaryOpCodec.encode(&ops);
        let decoded = BinaryOpCodec.decode(&bytes).expect("decode binary");
        assert_eq!(decoded, ops);
    }

    #[test]
    fn text_and_binary_codecs_produce_identical_decoded_ops() {
        let ops = sample_ops();
        let text_decoded = TextNgbCodec
            .decode(&TextNgbCodec.encode(&ops))
            .expect("decode text");
        let bin_decoded = BinaryOpCodec
            .decode(&BinaryOpCodec.encode(&ops))
            .expect("decode bin");
        assert_eq!(text_decoded, bin_decoded);
    }

    #[test]
    fn binary_codec_rejects_truncated_frames_cleanly() {
        let err = BinaryOpCodec
            .decode(&[1, 5, 0, 0, 0, b'a'])
            .expect_err("truncated payload");
        assert!(err.contains("Truncated"));
        let bad_op = BinaryOpCodec.decode(&[250]).expect_err("bad opcode");
        assert!(bad_op.contains("Unknown binary opcode"));
    }

    #[test]
    fn binary_codec_rejects_invalid_utf8_and_handles_empty_input() {
        assert_eq!(BinaryOpCodec.decode(&[]).expect("empty binary"), Vec::new());
        assert_eq!(TextNgbCodec.decode(b"").expect("empty text"), Vec::new());

        // Opcode 1 (CreateElement) with 2-byte invalid UTF-8 id
        let invalid_utf8 = [1u8, 2, 0, 0, 0, 0xFF, 0xFE, 1, 0, 0, 0, b'x'];
        let err = BinaryOpCodec
            .decode(&invalid_utf8)
            .expect_err("invalid utf8");
        assert!(err.contains("Invalid UTF-8"));
    }

    #[test]
    fn text_codec_rejects_malformed_utf8_input() {
        let err = TextNgbCodec
            .decode(&[0xFF, 0xFE])
            .expect_err("invalid text utf8");
        assert!(err.contains("Invalid UTF-8"));
    }
}
