#![allow(unsafe_code)]

use super::gtk4_callbacks::enqueue_event_with_payload;
use crate::engine::EventPayload;
#[cfg(target_os = "linux")]
use crate::ffi_dl::DynLib;
use crate::platforms::core::canvas_commands::CanvasDrawCommand;
#[cfg(target_os = "linux")]
use crate::platforms::core::canvas_commands::RgbaColor;
use crate::platforms::core::canvas_gpu::GpuCommand;
#[cfg(target_os = "linux")]
use crate::platforms::core::canvas_surface::{
    Canvas2DPainter, CanvasTextStyle, replay_canvas_2d_commands,
};
use crate::platforms::core::canvas_surface::{CanvasRenderMode, CanvasSurfaceRegistry};
use std::cell::RefCell;
#[cfg(target_os = "linux")]
use std::ffi::{CString, c_char};
use std::ffi::{c_int, c_void};
#[cfg(target_os = "linux")]
use std::sync::OnceLock;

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
struct CairoSys {
    save: unsafe extern "C" fn(*mut c_void),
    restore: unsafe extern "C" fn(*mut c_void),
    translate: unsafe extern "C" fn(*mut c_void, f64, f64),
    rotate: unsafe extern "C" fn(*mut c_void, f64),
    scale: unsafe extern "C" fn(*mut c_void, f64, f64),
    set_source_rgba: unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64),
    set_line_width: unsafe extern "C" fn(*mut c_void, f64),
    rectangle: unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64),
    arc: unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64, f64),
    new_sub_path: unsafe extern "C" fn(*mut c_void),
    new_path: unsafe extern "C" fn(*mut c_void),
    move_to: unsafe extern "C" fn(*mut c_void, f64, f64),
    line_to: unsafe extern "C" fn(*mut c_void, f64, f64),
    close_path: unsafe extern "C" fn(*mut c_void),
    fill: unsafe extern "C" fn(*mut c_void),
    fill_preserve: unsafe extern "C" fn(*mut c_void),
    stroke: unsafe extern "C" fn(*mut c_void),
    paint: unsafe extern "C" fn(*mut c_void),
    select_font_face: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, c_int),
    set_font_size: unsafe extern "C" fn(*mut c_void, f64),
    show_text: unsafe extern "C" fn(*mut c_void, *const c_char),
}

#[cfg(target_os = "linux")]
static CAIRO_SYS: OnceLock<Option<CairoSys>> = OnceLock::new();

#[cfg(target_os = "linux")]
impl CairoSys {
    fn global() -> Option<&'static Self> {
        CAIRO_SYS.get_or_init(Self::try_load).as_ref()
    }

    fn try_load() -> Option<Self> {
        unsafe {
            let lib = DynLib::open(c"libcairo.so.2")?;
            Some(Self {
                save: lib.sym(c"cairo_save")?,
                restore: lib.sym(c"cairo_restore")?,
                translate: lib.sym(c"cairo_translate")?,
                rotate: lib.sym(c"cairo_rotate")?,
                scale: lib.sym(c"cairo_scale")?,
                set_source_rgba: lib.sym(c"cairo_set_source_rgba")?,
                set_line_width: lib.sym(c"cairo_set_line_width")?,
                rectangle: lib.sym(c"cairo_rectangle")?,
                arc: lib.sym(c"cairo_arc")?,
                new_sub_path: lib.sym(c"cairo_new_sub_path")?,
                new_path: lib.sym(c"cairo_new_path")?,
                move_to: lib.sym(c"cairo_move_to")?,
                line_to: lib.sym(c"cairo_line_to")?,
                close_path: lib.sym(c"cairo_close_path")?,
                fill: lib.sym(c"cairo_fill")?,
                fill_preserve: lib.sym(c"cairo_fill_preserve")?,
                stroke: lib.sym(c"cairo_stroke")?,
                paint: lib.sym(c"cairo_paint")?,
                select_font_face: lib.sym(c"cairo_select_font_face")?,
                set_font_size: lib.sym(c"cairo_set_font_size")?,
                show_text: lib.sym(c"cairo_show_text")?,
            })
        }
    }
}

#[cfg(target_os = "linux")]
struct CairoPainter<'a> {
    sys: &'a CairoSys,
    cr: *mut c_void,
}

#[cfg(target_os = "linux")]
impl CairoPainter<'_> {
    unsafe fn set_color(&self, color: RgbaColor) {
        unsafe {
            (self.sys.set_source_rgba)(self.cr, color.r, color.g, color.b, color.a);
        }
    }

    unsafe fn fill_and_stroke(
        &self,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    ) {
        unsafe {
            if let Some(fill_color) = fill {
                self.set_color(fill_color);
                if stroke.is_some() {
                    (self.sys.fill_preserve)(self.cr);
                } else {
                    (self.sys.fill)(self.cr);
                }
            }
            if let Some(stroke_color) = stroke {
                self.set_color(stroke_color);
                (self.sys.set_line_width)(self.cr, line_width);
                (self.sys.stroke)(self.cr);
            }
            if fill.is_none() && stroke.is_none() {
                (self.sys.new_path)(self.cr);
            }
        }
    }

    unsafe fn build_rounded_rect(&self, bounds: (f64, f64, f64, f64), radius: f64) {
        let (x_pos, y_pos, width, height) = bounds;
        let clamped = radius.min(width * 0.5).min(height * 0.5);
        unsafe {
            if clamped <= 0.0 {
                (self.sys.rectangle)(self.cr, x_pos, y_pos, width, height);
                return;
            }
            let half_pi = std::f64::consts::FRAC_PI_2;
            (self.sys.new_sub_path)(self.cr);
            (self.sys.arc)(
                self.cr,
                x_pos + width - clamped,
                y_pos + clamped,
                clamped,
                -half_pi,
                0.0,
            );
            (self.sys.arc)(
                self.cr,
                x_pos + width - clamped,
                y_pos + height - clamped,
                clamped,
                0.0,
                half_pi,
            );
            (self.sys.arc)(
                self.cr,
                x_pos + clamped,
                y_pos + height - clamped,
                clamped,
                half_pi,
                std::f64::consts::PI,
            );
            (self.sys.arc)(
                self.cr,
                x_pos + clamped,
                y_pos + clamped,
                clamped,
                std::f64::consts::PI,
                std::f64::consts::PI + half_pi,
            );
            (self.sys.close_path)(self.cr);
        }
    }
}

#[cfg(target_os = "linux")]
impl Canvas2DPainter for CairoPainter<'_> {
    fn clear(&mut self, color: RgbaColor) {
        unsafe {
            self.set_color(color);
            (self.sys.paint)(self.cr);
        }
    }

    fn save(&mut self) {
        unsafe {
            (self.sys.save)(self.cr);
        }
    }

    fn restore(&mut self) {
        unsafe {
            (self.sys.restore)(self.cr);
        }
    }

    fn translate(&mut self, x: f64, y: f64) {
        unsafe {
            (self.sys.translate)(self.cr, x, y);
        }
    }

    fn rotate(&mut self, radians: f64) {
        unsafe {
            (self.sys.rotate)(self.cr, radians);
        }
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        unsafe {
            (self.sys.scale)(self.cr, sx, sy);
        }
    }

    fn fill_and_stroke_rect(
        &mut self,
        bounds: (f64, f64, f64, f64),
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    ) {
        unsafe {
            self.build_rounded_rect(bounds, radius);
            self.fill_and_stroke(fill, stroke, line_width);
        }
    }

    fn fill_and_stroke_circle(
        &mut self,
        center: (f64, f64),
        radius: f64,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
    ) {
        unsafe {
            (self.sys.new_sub_path)(self.cr);
            (self.sys.arc)(
                self.cr,
                center.0,
                center.1,
                radius,
                0.0,
                std::f64::consts::TAU,
            );
            self.fill_and_stroke(fill, stroke, line_width);
        }
    }

    fn stroke_line(
        &mut self,
        start: (f64, f64),
        end: (f64, f64),
        stroke: RgbaColor,
        line_width: f64,
    ) {
        unsafe {
            self.set_color(stroke);
            (self.sys.set_line_width)(self.cr, line_width);
            (self.sys.move_to)(self.cr, start.0, start.1);
            (self.sys.line_to)(self.cr, end.0, end.1);
            (self.sys.stroke)(self.cr);
        }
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
        unsafe {
            (self.sys.new_path)(self.cr);
            (self.sys.move_to)(self.cr, first_x, first_y);
            for &(px, py) in &points[1..] {
                (self.sys.line_to)(self.cr, px, py);
            }
            if closed {
                (self.sys.close_path)(self.cr);
            }
            self.fill_and_stroke(fill, stroke, line_width);
        }
    }

    fn draw_text(&mut self, pos: (f64, f64), text: &str, style: CanvasTextStyle<'_>) {
        let fam = style.family.unwrap_or("sans-serif");
        if let (Ok(c_fam), Ok(c_text)) = (CString::new(fam), CString::new(text)) {
            let weight = c_int::from(style.bold);
            unsafe {
                (self.sys.select_font_face)(self.cr, c_fam.as_ptr(), 0, weight);
                (self.sys.set_font_size)(self.cr, style.size);
                self.set_color(style.color);
                (self.sys.move_to)(self.cr, pos.0, pos.1);
                (self.sys.show_text)(self.cr, c_text.as_ptr());
            }
        }
    }
}

pub(super) unsafe extern "C" fn on_gtk_drawing_area_draw(
    _area: *mut c_void,
    cr: *mut c_void,
    width: c_int,
    height: c_int,
    user_data: *mut c_void,
) {
    let packed = user_data as usize;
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

    #[cfg(target_os = "linux")]
    if !cr.is_null()
        && let Some(sys) = CairoSys::global()
    {
        CANVAS_REGISTRY.with(|reg| {
            if let Some(state) = reg.borrow().get(packed) {
                let mut painter = CairoPainter { sys, cr };
                replay_canvas_2d_commands(&mut painter, &state.commands);
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = cr;
}
