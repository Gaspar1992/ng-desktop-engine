#[cfg(target_os = "linux")]
use super::gtk4_callbacks::enqueue_event_with_payload;
#[cfg(target_os = "linux")]
use crate::engine::EventPayload;
use crate::platforms::core::canvas_commands::CanvasDrawCommand;
#[cfg(target_os = "linux")]
use crate::platforms::core::canvas_commands::RgbaColor;
use crate::platforms::core::canvas_gpu::GpuCommand;
#[cfg(target_os = "linux")]
use crate::platforms::core::canvas_surface::{
    Canvas2DPainter, CanvasTextStyle, replay_canvas_2d_commands,
};
use crate::platforms::core::canvas_surface::{CanvasRenderMode, CanvasSurfaceRegistry};
#[cfg(target_os = "linux")]
use gtk4::prelude::DrawingAreaExtManual;
use std::cell::RefCell;

thread_local! {
    static CANVAS_REGISTRY: RefCell<CanvasSurfaceRegistry> = RefCell::new(CanvasSurfaceRegistry::new());
}

pub(super) fn set_canvas_commands(packed: usize, commands: Vec<CanvasDrawCommand>) {
    CANVAS_REGISTRY.with(|reg| {
        reg.borrow_mut().set_commands(packed, commands);
    });
}

pub(super) fn set_canvas_render_mode(packed: usize, mode: CanvasRenderMode) {
    CANVAS_REGISTRY.with(|reg| {
        reg.borrow_mut().set_render_mode(packed, mode);
    });
}

pub(super) fn set_canvas_gpu_commands(packed: usize, commands: Vec<GpuCommand>) {
    CANVAS_REGISTRY.with(|reg| {
        reg.borrow_mut().set_gpu_commands(packed, commands);
    });
}

#[cfg(test)]
pub(super) fn get_canvas_command_count(packed: usize) -> usize {
    CANVAS_REGISTRY.with(|reg| {
        reg.borrow()
            .get(packed)
            .map_or(0, |state| state.commands.len())
    })
}

pub(super) fn clear_canvas_buffer(packed: usize) {
    CANVAS_REGISTRY.with(|reg| {
        reg.borrow_mut().remove(packed);
    });
}

#[cfg(target_os = "linux")]
struct CairoPainter<'a>(&'a gtk4::cairo::Context);

#[cfg(target_os = "linux")]
impl CairoPainter<'_> {
    fn set_color(&self, color: RgbaColor) {
        self.0.set_source_rgba(color.r, color.g, color.b, color.a);
    }

    fn fill_and_stroke(&self, fill: Option<RgbaColor>, stroke: Option<RgbaColor>, line_width: f64) {
        if let Some(fill_color) = fill {
            self.set_color(fill_color);
            if stroke.is_some() {
                let _ = self.0.fill_preserve();
            } else {
                let _ = self.0.fill();
            }
        }
        if let Some(stroke_color) = stroke {
            self.set_color(stroke_color);
            self.0.set_line_width(line_width);
            let _ = self.0.stroke();
        }
        if fill.is_none() && stroke.is_none() {
            self.0.new_path();
        }
    }

    fn build_rounded_rect(&self, bounds: (f64, f64, f64, f64), radius: f64) {
        let (x_pos, y_pos, width, height) = bounds;
        let clamped = radius.min(width * 0.5).min(height * 0.5);
        if clamped <= 0.0 {
            self.0.rectangle(x_pos, y_pos, width, height);
            return;
        }
        let half_pi = std::f64::consts::FRAC_PI_2;
        self.0.new_sub_path();
        self.0.arc(
            x_pos + width - clamped,
            y_pos + clamped,
            clamped,
            -half_pi,
            0.0,
        );
        self.0.arc(
            x_pos + width - clamped,
            y_pos + height - clamped,
            clamped,
            0.0,
            half_pi,
        );
        self.0.arc(
            x_pos + clamped,
            y_pos + height - clamped,
            clamped,
            half_pi,
            std::f64::consts::PI,
        );
        self.0.arc(
            x_pos + clamped,
            y_pos + clamped,
            clamped,
            std::f64::consts::PI,
            std::f64::consts::PI + half_pi,
        );
        self.0.close_path();
    }
}

#[cfg(target_os = "linux")]
impl Canvas2DPainter for CairoPainter<'_> {
    fn clear(&mut self, color: RgbaColor) {
        self.set_color(color);
        let _ = self.0.paint();
    }

    fn save(&mut self) {
        let _ = self.0.save();
    }

    fn restore(&mut self) {
        let _ = self.0.restore();
    }

    fn translate(&mut self, x: f64, y: f64) {
        self.0.translate(x, y);
    }

    fn rotate(&mut self, radians: f64) {
        self.0.rotate(radians);
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.0.scale(sx, sy);
    }

    fn fill_and_stroke_rect(
        &mut self,
        bounds: (f64, f64, f64, f64),
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    ) {
        self.build_rounded_rect(bounds, radius);
        self.fill_and_stroke(fill, stroke, line_width);
    }

    fn fill_and_stroke_circle(
        &mut self,
        center: (f64, f64),
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    ) {
        self.0.new_sub_path();
        self.0
            .arc(center.0, center.1, radius, 0.0, std::f64::consts::TAU);
        self.fill_and_stroke(fill, stroke, line_width);
    }

    fn stroke_line(
        &mut self,
        start: (f64, f64),
        end: (f64, f64),
        stroke: RgbaColor,
        line_width: f64,
    ) {
        self.set_color(stroke);
        self.0.set_line_width(line_width);
        self.0.move_to(start.0, start.1);
        self.0.line_to(end.0, end.1);
        let _ = self.0.stroke();
    }

    fn fill_and_stroke_path(
        &mut self,
        points: &[(f64, f64)],
        closed: bool,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    ) {
        let Some(&(first_x, first_y)) = points.first() else {
            return;
        };
        self.0.new_path();
        self.0.move_to(first_x, first_y);
        for &(px, py) in &points[1..] {
            self.0.line_to(px, py);
        }
        if closed {
            self.0.close_path();
        }
        self.fill_and_stroke(fill, stroke, line_width);
    }

    fn draw_text(&mut self, pos: (f64, f64), text: &str, style: CanvasTextStyle<'_>) {
        let fam = style.family.unwrap_or("sans-serif");
        let weight = if style.bold {
            gtk4::cairo::FontWeight::Bold
        } else {
            gtk4::cairo::FontWeight::Normal
        };
        self.0
            .select_font_face(fam, gtk4::cairo::FontSlant::Normal, weight);
        self.0.set_font_size(style.size);
        self.set_color(style.color);
        self.0.move_to(pos.0, pos.1);
        let _ = self.0.show_text(text);
    }
}

#[cfg(target_os = "linux")]
pub(super) fn attach_canvas_draw_func(area: &gtk4::DrawingArea, packed: usize) {
    area.set_draw_func(move |_area, cr, width, height| {
        if let (Ok(w_u32), Ok(h_u32)) = (u32::try_from(width), u32::try_from(height)) {
            let changed =
                CANVAS_REGISTRY.with(|reg| reg.borrow_mut().record_size(packed, w_u32, h_u32, 1.0));
            if changed {
                enqueue_event_with_payload(
                    packed,
                    "canvas-resize",
                    EventPayload::Text(format!("{width}x{height}")),
                );
            }
        }
        CANVAS_REGISTRY.with(|reg| {
            if let Some(state) = reg.borrow().get(packed) {
                let mut painter = CairoPainter(cr);
                replay_canvas_2d_commands(&mut painter, &state.commands);
            }
        });
    });
}
