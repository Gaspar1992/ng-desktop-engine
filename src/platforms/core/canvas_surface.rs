//! Cross-OS surface contracts, 2D painter trait, and GPU surface lifecycle for `<ng-canvas>`.

use super::canvas_commands::{CanvasDrawCommand, RgbaColor};
use super::canvas_gpu::GpuCommand;
use std::collections::HashMap;

/// Active rendering backend mode requested for an `<ng-canvas>` surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasRenderMode {
    #[default]
    Canvas2D,
    WebGpu,
    WebGl2,
}

impl CanvasRenderMode {
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gpu" | "wgpu" | "webgpu" => Self::WebGpu,
            "webgl" | "webgl2" => Self::WebGl2,
            _ => Self::Canvas2D,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Canvas2D => "2d",
            Self::WebGpu => "webgpu",
            Self::WebGl2 => "webgl2",
        }
    }
}

/// Physical/logical dimensions and DPI scale factor of a native `<ng-canvas>` surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasSurfaceMetrics {
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

impl Default for CanvasSurfaceMetrics {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            scale_factor: 1.0,
        }
    }
}

impl CanvasSurfaceMetrics {
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.width > 0 && self.height > 0 && self.scale_factor > 0.0
    }
}

/// OS-agnostic raw window/layer handle descriptor consumed by future `wgpu` / WebGL2 backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSurfaceHandle {
    Headless,
    GtkWayland { display: usize, surface: usize },
    GtkX11 { display: usize, window: usize },
    AppKitLayer { ns_view: usize, metal_layer: usize },
    Win32Hwnd { hwnd: usize, hinstance: usize },
}

/// Text styling options passed to [`Canvas2DPainter::draw_text`].
#[derive(Debug, Clone, Copy)]
pub struct CanvasTextStyle<'a> {
    pub color: RgbaColor,
    pub size: f64,
    pub family: Option<&'a str>,
    pub bold: bool,
}

/// Platform-specific 2D vector primitive sink implemented by Cairo, CoreGraphics, or Direct2D.
pub trait Canvas2DPainter {
    fn clear(&mut self, color: RgbaColor);
    fn save(&mut self);
    fn restore(&mut self);
    fn translate(&mut self, x: f64, y: f64);
    fn rotate(&mut self, radians: f64);
    fn scale(&mut self, sx: f64, sy: f64);
    fn fill_and_stroke_rect(
        &mut self,
        bounds: (f64, f64, f64, f64),
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    );
    fn fill_and_stroke_circle(
        &mut self,
        center: (f64, f64),
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    );
    fn stroke_line(
        &mut self,
        start: (f64, f64),
        end: (f64, f64),
        stroke: RgbaColor,
        line_width: f64,
    );
    fn fill_and_stroke_path(
        &mut self,
        points: &[(f64, f64)],
        closed: bool,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    );
    fn draw_text(&mut self, pos: (f64, f64), text: &str, style: CanvasTextStyle<'_>);
}

const fn scale_alpha(color: RgbaColor, alpha_mult: f64) -> RgbaColor {
    RgbaColor {
        r: color.r,
        g: color.g,
        b: color.b,
        a: (color.a * alpha_mult).clamp(0.0, 1.0),
    }
}

fn scale_opt_alpha(color: Option<RgbaColor>, alpha_mult: f64) -> Option<RgbaColor> {
    color.map(|c| scale_alpha(c, alpha_mult))
}

fn replay_shape_or_text(
    painter: &mut impl Canvas2DPainter,
    cmd: &CanvasDrawCommand,
    current_alpha: f64,
) {
    match cmd {
        CanvasDrawCommand::Rect {
            x,
            y,
            width,
            height,
            radius,
            fill,
            stroke,
            line_width,
        } => painter.fill_and_stroke_rect(
            (*x, *y, *width, *height),
            *radius,
            scale_opt_alpha(*fill, current_alpha),
            scale_opt_alpha(*stroke, current_alpha),
            *line_width,
        ),
        CanvasDrawCommand::Circle {
            cx,
            cy,
            radius,
            fill,
            stroke,
            line_width,
        } => painter.fill_and_stroke_circle(
            (*cx, *cy),
            *radius,
            scale_opt_alpha(*fill, current_alpha),
            scale_opt_alpha(*stroke, current_alpha),
            *line_width,
        ),
        CanvasDrawCommand::Line {
            x1,
            y1,
            x2,
            y2,
            stroke,
            line_width,
        } => painter.stroke_line(
            (*x1, *y1),
            (*x2, *y2),
            scale_alpha(*stroke, current_alpha),
            *line_width,
        ),
        CanvasDrawCommand::Path {
            points,
            closed,
            fill,
            stroke,
            line_width,
        } => painter.fill_and_stroke_path(
            points,
            *closed,
            scale_opt_alpha(*fill, current_alpha),
            scale_opt_alpha(*stroke, current_alpha),
            *line_width,
        ),
        CanvasDrawCommand::Text {
            x,
            y,
            text,
            color,
            size,
            family,
            bold,
        } => painter.draw_text(
            (*x, *y),
            text,
            CanvasTextStyle {
                color: scale_alpha(*color, current_alpha),
                size: *size,
                family: family.as_deref(),
                bold: *bold,
            },
        ),
        _ => {}
    }
}

/// Replays a batched [`CanvasDrawCommand`] buffer into any OS [`Canvas2DPainter`] with unified alpha state.
pub fn replay_canvas_2d_commands(
    painter: &mut impl Canvas2DPainter,
    commands: &[CanvasDrawCommand],
) {
    let mut alpha_stack = vec![1.0_f64];
    for cmd in commands {
        let current_alpha = *alpha_stack.last().unwrap_or(&1.0);
        match cmd {
            CanvasDrawCommand::Clear { color } => {
                let clear_color = color.unwrap_or(RgbaColor {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                });
                painter.clear(scale_alpha(clear_color, current_alpha));
            }
            CanvasDrawCommand::Save => {
                painter.save();
                alpha_stack.push(current_alpha);
            }
            CanvasDrawCommand::Restore => {
                painter.restore();
                if alpha_stack.len() > 1 {
                    alpha_stack.pop();
                }
            }
            CanvasDrawCommand::Translate { x, y } => painter.translate(*x, *y),
            CanvasDrawCommand::Rotate { radians } => painter.rotate(*radians),
            CanvasDrawCommand::Scale { sx, sy } => painter.scale(*sx, *sy),
            CanvasDrawCommand::SetAlpha { alpha } => {
                if let Some(top) = alpha_stack.last_mut() {
                    *top = alpha.clamp(0.0, 1.0);
                }
            }
            _ => replay_shape_or_text(painter, cmd, current_alpha),
        }
    }
}

/// Lifecycle contract for Phase 22 Slice 2 (`wgpu` / WebGL2) hardware surface backends.
pub trait CanvasGpuSurfaceBackend {
    fn mode(&self) -> CanvasRenderMode;
    fn configure(
        &mut self,
        handle: NativeSurfaceHandle,
        metrics: CanvasSurfaceMetrics,
    ) -> Result<(), String>;
    fn resize(&mut self, metrics: CanvasSurfaceMetrics);
    fn present_frame(&mut self) -> Result<(), String>;
    fn destroy(&mut self);
}

/// Per-node retained state for an `<ng-canvas>` surface across all OS backends.
#[derive(Debug, Clone, Default)]
pub struct CanvasSurfaceState {
    pub mode: CanvasRenderMode,
    pub metrics: CanvasSurfaceMetrics,
    pub commands: Vec<CanvasDrawCommand>,
    pub frame_seq: u64,
    pub gpu_commands: Vec<GpuCommand>,
    pub gpu_frame_seq: u64,
}

/// Shared registry storing `<ng-canvas>` draw buffers, dimensions, and render modes.
#[derive(Debug, Clone, Default)]
pub struct CanvasSurfaceRegistry {
    surfaces: HashMap<usize, CanvasSurfaceState>,
}

impl CanvasSurfaceRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self {
            surfaces: HashMap::new(),
        }
    }

    pub fn register(&mut self, key: usize) {
        self.surfaces.entry(key).or_default();
    }

    pub fn set_commands(&mut self, key: usize, commands: Vec<CanvasDrawCommand>) {
        let entry = self.surfaces.entry(key).or_default();
        entry.commands = commands;
        entry.frame_seq = entry.frame_seq.saturating_add(1);
    }

    pub fn set_gpu_commands(&mut self, key: usize, commands: Vec<GpuCommand>) {
        let entry = self.surfaces.entry(key).or_default();
        entry.gpu_commands = commands;
        entry.gpu_frame_seq = entry.gpu_frame_seq.saturating_add(1);
    }

    pub fn set_render_mode(&mut self, key: usize, mode: CanvasRenderMode) {
        self.surfaces.entry(key).or_default().mode = mode;
    }

    /// Updates surface dimensions; returns `true` when non-zero `(width, height)` changed.
    pub fn record_size(&mut self, key: usize, width: u32, height: u32, scale_factor: f64) -> bool {
        if width == 0 || height == 0 {
            return false;
        }
        let entry = self.surfaces.entry(key).or_default();
        let changed = entry.metrics.width != width || entry.metrics.height != height;
        entry.metrics = CanvasSurfaceMetrics {
            width,
            height,
            scale_factor: if scale_factor > 0.0 {
                scale_factor
            } else {
                1.0
            },
        };
        changed
    }

    #[must_use]
    pub fn get(&self, key: usize) -> Option<&CanvasSurfaceState> {
        self.surfaces.get(&key)
    }

    pub fn remove(&mut self, key: usize) {
        self.surfaces.remove(&key);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.surfaces.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.surfaces.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingPainter {
        ops: Vec<String>,
        last_alpha: Option<f64>,
    }

    impl Canvas2DPainter for RecordingPainter {
        fn clear(&mut self, color: RgbaColor) {
            self.last_alpha = Some(color.a);
            self.ops.push(String::from("clear"));
        }
        fn save(&mut self) {
            self.ops.push(String::from("save"));
        }
        fn restore(&mut self) {
            self.ops.push(String::from("restore"));
        }
        fn translate(&mut self, _x: f64, _y: f64) {
            self.ops.push(String::from("translate"));
        }
        fn rotate(&mut self, _radians: f64) {
            self.ops.push(String::from("rotate"));
        }
        fn scale(&mut self, _sx: f64, _sy: f64) {
            self.ops.push(String::from("scale"));
        }
        fn fill_and_stroke_rect(
            &mut self,
            _bounds: (f64, f64, f64, f64),
            _radius: f64,
            fill: Option<RgbaColor>,
            _stroke: Option<RgbaColor>,
            _line_width: f64,
        ) {
            self.last_alpha = fill.map(|c| c.a);
            self.ops.push(String::from("rect"));
        }
        fn fill_and_stroke_circle(
            &mut self,
            _center: (f64, f64),
            _radius: f64,
            _fill: Option<RgbaColor>,
            _stroke: Option<RgbaColor>,
            _line_width: f64,
        ) {
            self.ops.push(String::from("circle"));
        }
        fn stroke_line(
            &mut self,
            _start: (f64, f64),
            _end: (f64, f64),
            _stroke: RgbaColor,
            _line_width: f64,
        ) {
            self.ops.push(String::from("line"));
        }
        fn fill_and_stroke_path(
            &mut self,
            _points: &[(f64, f64)],
            _closed: bool,
            _fill: Option<RgbaColor>,
            _stroke: Option<RgbaColor>,
            _line_width: f64,
        ) {
            self.ops.push(String::from("path"));
        }
        fn draw_text(&mut self, _pos: (f64, f64), _text: &str, style: CanvasTextStyle<'_>) {
            self.last_alpha = Some(style.color.a);
            self.ops.push(String::from("text"));
        }
    }

    #[test]
    fn parses_render_modes_and_replays_nested_alpha_state() {
        assert_eq!(CanvasRenderMode::parse("webgpu"), CanvasRenderMode::WebGpu);
        assert_eq!(CanvasRenderMode::parse("wgpu"), CanvasRenderMode::WebGpu);
        assert_eq!(CanvasRenderMode::parse("webgl2"), CanvasRenderMode::WebGl2);
        assert_eq!(CanvasRenderMode::parse("2d"), CanvasRenderMode::Canvas2D);

        let mut painter = RecordingPainter::default();
        let commands = vec![
            CanvasDrawCommand::Save,
            CanvasDrawCommand::SetAlpha { alpha: 0.5 },
            CanvasDrawCommand::Rect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
                radius: 0.0,
                fill: Some(RgbaColor::BLACK),
                stroke: None,
                line_width: 1.0,
            },
            CanvasDrawCommand::Restore,
            CanvasDrawCommand::Text {
                x: 4.0,
                y: 12.0,
                text: String::from("ok"),
                color: RgbaColor::BLACK,
                size: 12.0,
                family: None,
                bold: false,
            },
        ];
        replay_canvas_2d_commands(&mut painter, &commands);
        assert_eq!(painter.ops, vec!["save", "rect", "restore", "text"]);
        assert!((painter.last_alpha.unwrap() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn registry_tracks_commands_mode_size_and_removal() {
        let mut reg = CanvasSurfaceRegistry::new();
        reg.register(7);
        assert_eq!(reg.len(), 1);
        reg.set_render_mode(7, CanvasRenderMode::WebGpu);
        reg.set_commands(7, vec![CanvasDrawCommand::Save]);
        assert!(reg.record_size(7, 640, 480, 2.0));
        assert!(!reg.record_size(7, 640, 480, 2.0));

        let state = reg.get(7).unwrap();
        assert_eq!(state.mode, CanvasRenderMode::WebGpu);
        assert_eq!(state.frame_seq, 1);
        assert!(state.metrics.is_valid());
        assert_eq!(state.commands.len(), 1);

        reg.remove(7);
        assert!(reg.is_empty());
    }

    #[test]
    fn replays_all_2d_draw_variants_and_validates_surface_metrics() {
        assert!(!CanvasSurfaceMetrics::default().is_valid());
        assert!(
            CanvasSurfaceMetrics {
                width: 100,
                height: 80,
                scale_factor: 1.0,
            }
            .is_valid()
        );
        assert_eq!(CanvasRenderMode::WebGpu.as_str(), "webgpu");
        assert_eq!(CanvasRenderMode::WebGl2.as_str(), "webgl2");
        assert_eq!(CanvasRenderMode::Canvas2D.as_str(), "2d");

        let mut painter = RecordingPainter::default();
        let commands = vec![
            CanvasDrawCommand::Clear {
                color: Some(RgbaColor::BLACK),
            },
            CanvasDrawCommand::Translate { x: 1.0, y: 2.0 },
            CanvasDrawCommand::Rotate { radians: 0.5 },
            CanvasDrawCommand::Scale { sx: 2.0, sy: 2.0 },
            CanvasDrawCommand::Circle {
                cx: 10.0,
                cy: 10.0,
                radius: 5.0,
                fill: Some(RgbaColor::BLACK),
                stroke: None,
                line_width: 1.0,
            },
            CanvasDrawCommand::Line {
                x1: 0.0,
                y1: 0.0,
                x2: 10.0,
                y2: 10.0,
                stroke: RgbaColor::BLACK,
                line_width: 2.0,
            },
            CanvasDrawCommand::Path {
                points: vec![(0.0, 0.0), (5.0, 5.0)],
                closed: true,
                fill: None,
                stroke: Some(RgbaColor::BLACK),
                line_width: 1.0,
            },
        ];
        replay_canvas_2d_commands(&mut painter, &commands);
        assert_eq!(
            painter.ops,
            vec![
                "clear",
                "translate",
                "rotate",
                "scale",
                "circle",
                "line",
                "path"
            ]
        );
    }
}
