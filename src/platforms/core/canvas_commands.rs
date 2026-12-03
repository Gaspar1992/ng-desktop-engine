//! Shared 2D vector draw command buffer and CSS color parser for `<ng-canvas>`.

use crate::desktop::json::{JsonValue, parse_json};

/// Upper bound on batched 2D draw commands per `<ng-canvas>` flush.
pub const MAX_CANVAS_COMMANDS: usize = 16_384;

/// Normalized `[0.0, 1.0]` RGBA color used by cross-OS 2D canvas renderers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
}

/// Platform-agnostic 2D vector draw operation serialized from `@ng-desktop/platform`.
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasDrawCommand {
    Clear {
        color: Option<RgbaColor>,
    },
    Save,
    Restore,
    Translate {
        x: f64,
        y: f64,
    },
    Rotate {
        radians: f64,
    },
    Scale {
        sx: f64,
        sy: f64,
    },
    SetAlpha {
        alpha: f64,
    },
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        stroke: RgbaColor,
        line_width: f64,
    },
    Path {
        points: Vec<(f64, f64)>,
        closed: bool,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        color: RgbaColor,
        size: f64,
        family: Option<String>,
        bold: bool,
    },
}

fn parse_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn parse_hex_pair(hi: u8, lo: u8) -> Option<f64> {
    let h = parse_hex_nibble(hi)?;
    let l = parse_hex_nibble(lo)?;
    Some(f64::from((h << 4) | l) / 255.0)
}

fn parse_hex_color(hex: &str) -> Option<RgbaColor> {
    let bytes = hex.as_bytes();
    match bytes.len() {
        3 | 4 => {
            let r = parse_hex_pair(bytes[0], bytes[0])?;
            let g = parse_hex_pair(bytes[1], bytes[1])?;
            let b = parse_hex_pair(bytes[2], bytes[2])?;
            let a = if bytes.len() == 4 {
                parse_hex_pair(bytes[3], bytes[3])?
            } else {
                1.0
            };
            Some(RgbaColor { r, g, b, a })
        }
        6 | 8 => {
            let r = parse_hex_pair(bytes[0], bytes[1])?;
            let g = parse_hex_pair(bytes[2], bytes[3])?;
            let b = parse_hex_pair(bytes[4], bytes[5])?;
            let a = if bytes.len() == 8 {
                parse_hex_pair(bytes[6], bytes[7])?
            } else {
                1.0
            };
            Some(RgbaColor { r, g, b, a })
        }
        _ => None,
    }
}

fn parse_rgb_channel(raw: &str) -> Option<f64> {
    let val = raw.trim().parse::<f64>().ok()?;
    val.is_finite().then(|| (val / 255.0).clamp(0.0, 1.0))
}

fn parse_alpha_channel(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if let Some(pct) = trimmed.strip_suffix('%') {
        let val = pct.trim().parse::<f64>().ok()?;
        return val.is_finite().then(|| (val / 100.0).clamp(0.0, 1.0));
    }
    let val = trimmed.parse::<f64>().ok()?;
    val.is_finite().then(|| val.clamp(0.0, 1.0))
}

/// Parses `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `rgba(...)`, or `transparent`.
#[must_use]
pub fn parse_css_color(raw: &str) -> Option<RgbaColor> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("transparent") {
        return Some(RgbaColor {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        });
    }
    if let Some(hex) = trimmed.strip_prefix('#') {
        return parse_hex_color(hex);
    }
    let lower = trimmed.to_ascii_lowercase();
    let inner = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let r = parse_rgb_channel(parts[0])?;
    let g = parse_rgb_channel(parts[1])?;
    let b = parse_rgb_channel(parts[2])?;
    let a = if parts.len() == 4 {
        parse_alpha_channel(parts[3])?
    } else {
        1.0
    };
    Some(RgbaColor { r, g, b, a })
}

fn json_f64(val: &JsonValue, key: &str) -> Option<f64> {
    let raw = match val.get(key)? {
        JsonValue::Number(s) => s.parse::<f64>().ok()?,
        _ => return None,
    };
    raw.is_finite().then_some(raw)
}

fn json_color(val: &JsonValue, key: &str) -> Option<RgbaColor> {
    val.get_str(key).and_then(parse_css_color)
}

fn parse_points(val: &JsonValue) -> Result<Vec<(f64, f64)>, String> {
    let items = val
        .get_array("points")
        .ok_or_else(|| String::from("Canvas path command requires a 'points' array"))?;
    let mut points = Vec::with_capacity(items.len());
    for item in items {
        if let Some(pair) = item.as_array()
            && pair.len() >= 2
            && let (JsonValue::Number(xs), JsonValue::Number(ys)) = (&pair[0], &pair[1])
            && let (Ok(x), Ok(y)) = (xs.parse::<f64>(), ys.parse::<f64>())
            && x.is_finite()
            && y.is_finite()
        {
            points.push((x, y));
            continue;
        }
        if let (Some(x), Some(y)) = (json_f64(item, "x"), json_f64(item, "y")) {
            points.push((x, y));
            continue;
        }
        return Err(String::from("Invalid point entry in canvas path command"));
    }
    Ok(points)
}

fn parse_single_command(item: &JsonValue) -> Result<CanvasDrawCommand, String> {
    let op = item
        .get_str("op")
        .ok_or_else(|| String::from("Canvas command object missing string 'op'"))?;
    match op {
        "clear" => Ok(CanvasDrawCommand::Clear {
            color: json_color(item, "color"),
        }),
        "save" => Ok(CanvasDrawCommand::Save),
        "restore" => Ok(CanvasDrawCommand::Restore),
        "translate" => Ok(CanvasDrawCommand::Translate {
            x: json_f64(item, "x").unwrap_or(0.0),
            y: json_f64(item, "y").unwrap_or(0.0),
        }),
        "rotate" => Ok(CanvasDrawCommand::Rotate {
            radians: json_f64(item, "radians").unwrap_or(0.0),
        }),
        "scale" => Ok(CanvasDrawCommand::Scale {
            sx: json_f64(item, "sx").unwrap_or(1.0),
            sy: json_f64(item, "sy").unwrap_or(1.0),
        }),
        "alpha" => Ok(CanvasDrawCommand::SetAlpha {
            alpha: json_f64(item, "alpha").unwrap_or(1.0).clamp(0.0, 1.0),
        }),
        "rect" => Ok(CanvasDrawCommand::Rect {
            x: json_f64(item, "x").unwrap_or(0.0),
            y: json_f64(item, "y").unwrap_or(0.0),
            width: json_f64(item, "width").unwrap_or(0.0).max(0.0),
            height: json_f64(item, "height").unwrap_or(0.0).max(0.0),
            radius: json_f64(item, "radius").unwrap_or(0.0).max(0.0),
            fill: json_color(item, "fill"),
            stroke: json_color(item, "stroke"),
            line_width: json_f64(item, "lineWidth").unwrap_or(1.0).max(0.0),
        }),
        "circle" => Ok(CanvasDrawCommand::Circle {
            cx: json_f64(item, "cx").unwrap_or(0.0),
            cy: json_f64(item, "cy").unwrap_or(0.0),
            radius: json_f64(item, "radius").unwrap_or(0.0).max(0.0),
            fill: json_color(item, "fill"),
            stroke: json_color(item, "stroke"),
            line_width: json_f64(item, "lineWidth").unwrap_or(1.0).max(0.0),
        }),
        "line" => Ok(CanvasDrawCommand::Line {
            x1: json_f64(item, "x1").unwrap_or(0.0),
            y1: json_f64(item, "y1").unwrap_or(0.0),
            x2: json_f64(item, "x2").unwrap_or(0.0),
            y2: json_f64(item, "y2").unwrap_or(0.0),
            stroke: json_color(item, "stroke").unwrap_or(RgbaColor::BLACK),
            line_width: json_f64(item, "lineWidth").unwrap_or(1.0).max(0.0),
        }),
        "path" => Ok(CanvasDrawCommand::Path {
            points: parse_points(item)?,
            closed: item.get_bool("closed").unwrap_or(false),
            fill: json_color(item, "fill"),
            stroke: json_color(item, "stroke"),
            line_width: json_f64(item, "lineWidth").unwrap_or(1.0).max(0.0),
        }),
        "text" => Ok(CanvasDrawCommand::Text {
            x: json_f64(item, "x").unwrap_or(0.0),
            y: json_f64(item, "y").unwrap_or(0.0),
            text: String::from(item.get_str("text").unwrap_or("")),
            color: json_color(item, "color").unwrap_or(RgbaColor::BLACK),
            size: json_f64(item, "size").unwrap_or(14.0).max(1.0),
            family: item.get_str("family").map(String::from),
            bold: item.get_bool("bold").unwrap_or(false),
        }),
        other => Err(format!("Unsupported canvas draw op: '{other}'")),
    }
}

/// Parses a JSON array of 2D draw operations for `<ng-canvas>`.
pub fn parse_canvas_commands(raw: &str) -> Result<Vec<CanvasDrawCommand>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return Ok(Vec::new());
    }
    let root = parse_json(trimmed)?;
    let items = root
        .as_array()
        .ok_or_else(|| String::from("Canvas commands payload must be a JSON array"))?;
    if items.len() > MAX_CANVAS_COMMANDS {
        return Err(format!(
            "Canvas command buffer exceeds maximum of {MAX_CANVAS_COMMANDS} commands"
        ));
    }
    let mut commands = Vec::with_capacity(items.len());
    for item in items {
        commands.push(parse_single_command(item)?);
    }
    Ok(commands)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_css_hex_and_rgba_colors() {
        let short = parse_css_color("#f0a").unwrap();
        assert!((short.r - 1.0).abs() < 1e-6);
        assert!(short.g.abs() < 1e-6);
        assert!((short.b - (170.0 / 255.0)).abs() < 1e-6);
        assert!((short.a - 1.0).abs() < 1e-6);

        let hex8 = parse_css_color("#38bdf880").unwrap();
        assert!((hex8.a - (128.0 / 255.0)).abs() < 1e-6);

        let rgba = parse_css_color("rgba(255, 128, 0, 0.5)").unwrap();
        assert!((rgba.r - 1.0).abs() < 1e-6);
        assert!((rgba.a - 0.5).abs() < 1e-6);

        let transparent = parse_css_color("transparent").unwrap();
        assert!(transparent.a.abs() < 1e-6);
        assert!(parse_css_color("not-a-color").is_none());
    }

    #[test]
    fn parses_all_canvas_draw_operations() {
        let payload = r##"[
            {"op":"clear","color":"#0f172a"},
            {"op":"save"},
            {"op":"translate","x":10,"y":20},
            {"op":"rotate","radians":0.5},
            {"op":"scale","sx":1.5,"sy":1.5},
            {"op":"alpha","alpha":0.75},
            {"op":"rect","x":4,"y":8,"width":100,"height":50,"radius":8,"fill":"#38bdf8","stroke":"#ffffff","lineWidth":2},
            {"op":"circle","cx":60,"cy":60,"radius":24,"fill":"rgba(16, 185, 129, 0.9)"},
            {"op":"line","x1":0,"y1":0,"x2":120,"y2":80,"stroke":"#f43f5e","lineWidth":3},
            {"op":"path","points":[[0,0],[40,10],{"x":80,"y":0}],"closed":true,"stroke":"#eab308"},
            {"op":"text","x":16,"y":36,"text":"FPS 60","color":"#f8fafc","size":16,"family":"monospace","bold":true},
            {"op":"restore"}
        ]"##;

        let cmds = parse_canvas_commands(payload).unwrap();
        assert_eq!(cmds.len(), 12);
        assert!(matches!(
            cmds[0],
            CanvasDrawCommand::Clear { color: Some(_) }
        ));
        assert_eq!(cmds[1], CanvasDrawCommand::Save);
        assert!(matches!(
            cmds[6],
            CanvasDrawCommand::Rect {
                radius,
                fill: Some(_),
                stroke: Some(_),
                ..
            } if (radius - 8.0).abs() < 1e-6
        ));
        assert!(matches!(
            &cmds[9],
            CanvasDrawCommand::Path { points, closed: true, .. } if points.len() == 3
        ));
        assert!(matches!(
            &cmds[10],
            CanvasDrawCommand::Text { text, bold: true, .. } if text == "FPS 60"
        ));
        assert_eq!(cmds[11], CanvasDrawCommand::Restore);
    }

    #[test]
    fn handles_empty_invalid_and_oversized_buffers() {
        assert_eq!(parse_canvas_commands("").unwrap(), Vec::new());
        assert_eq!(parse_canvas_commands("  []  ").unwrap(), Vec::new());
        assert!(parse_canvas_commands("{}").is_err());
        assert!(parse_canvas_commands(r#"[{"op":"unknown"}]"#).is_err());

        let mut big = String::from("[");
        for i in 0..=MAX_CANVAS_COMMANDS {
            if i > 0 {
                big.push(',');
            }
            big.push_str(r#"{"op":"save"}"#);
        }
        big.push(']');
        assert!(parse_canvas_commands(&big).is_err());
    }
}
