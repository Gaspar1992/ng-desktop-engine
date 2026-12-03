#![allow(unsafe_code)]

use super::gtk4_callbacks::enqueue_event_with_payload;
use crate::engine::EventPayload;
#[cfg(target_os = "linux")]
use crate::ffi_dl::DynLib;
use crate::platforms::core::canvas_commands::CanvasDrawCommand;
#[cfg(target_os = "linux")]
use crate::platforms::core::canvas_commands::RgbaColor;
use std::cell::RefCell;
use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::ffi::{CString, c_char};
use std::ffi::{c_int, c_void};
#[cfg(target_os = "linux")]
use std::sync::OnceLock;

thread_local! {
    static CANVAS_BUFFERS: RefCell<HashMap<usize, Vec<CanvasDrawCommand>>> = RefCell::new(HashMap::new());
    static CANVAS_LAST_SIZE: RefCell<HashMap<usize, (i32, i32)>> = RefCell::new(HashMap::new());
}

pub(super) fn set_canvas_commands(packed: usize, commands: Vec<CanvasDrawCommand>) {
    CANVAS_BUFFERS.with(|map| {
        map.borrow_mut().insert(packed, commands);
    });
}

#[cfg(test)]
pub(super) fn get_canvas_command_count(packed: usize) -> usize {
    CANVAS_BUFFERS.with(|map| map.borrow().get(&packed).map_or(0, Vec::len))
}

pub(super) fn clear_canvas_buffer(packed: usize) {
    CANVAS_BUFFERS.with(|map| {
        map.borrow_mut().remove(&packed);
    });
    CANVAS_LAST_SIZE.with(|map| {
        map.borrow_mut().remove(&packed);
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

    unsafe fn set_color(&self, cr: *mut c_void, color: RgbaColor, alpha_mult: f64) {
        unsafe {
            (self.set_source_rgba)(
                cr,
                color.r,
                color.g,
                color.b,
                (color.a * alpha_mult).clamp(0.0, 1.0),
            );
        }
    }

    unsafe fn fill_and_stroke(
        &self,
        cr: *mut c_void,
        fill: Option<RgbaColor>,
        stroke: Option<RgbaColor>,
        line_width: f64,
        alpha_mult: f64,
    ) {
        unsafe {
            if let Some(fill_color) = fill {
                self.set_color(cr, fill_color, alpha_mult);
                if stroke.is_some() {
                    (self.fill_preserve)(cr);
                } else {
                    (self.fill)(cr);
                }
            }
            if let Some(stroke_color) = stroke {
                self.set_color(cr, stroke_color, alpha_mult);
                (self.set_line_width)(cr, line_width);
                (self.stroke)(cr);
            }
            if fill.is_none() && stroke.is_none() {
                (self.new_path)(cr);
            }
        }
    }

    unsafe fn build_rounded_rect(
        &self,
        cr: *mut c_void,
        bounds: (f64, f64, f64, f64),
        radius: f64,
    ) {
        let (x_pos, y_pos, width, height) = bounds;
        let clamped = radius.min(width * 0.5).min(height * 0.5);
        unsafe {
            if clamped <= 0.0 {
                (self.rectangle)(cr, x_pos, y_pos, width, height);
                return;
            }
            let half_pi = std::f64::consts::FRAC_PI_2;
            (self.new_sub_path)(cr);
            (self.arc)(
                cr,
                x_pos + width - clamped,
                y_pos + clamped,
                clamped,
                -half_pi,
                0.0,
            );
            (self.arc)(
                cr,
                x_pos + width - clamped,
                y_pos + height - clamped,
                clamped,
                0.0,
                half_pi,
            );
            (self.arc)(
                cr,
                x_pos + clamped,
                y_pos + height - clamped,
                clamped,
                half_pi,
                std::f64::consts::PI,
            );
            (self.arc)(
                cr,
                x_pos + clamped,
                y_pos + clamped,
                clamped,
                std::f64::consts::PI,
                std::f64::consts::PI + half_pi,
            );
            (self.close_path)(cr);
        }
    }

    unsafe fn render_commands(&self, cr: *mut c_void, commands: &[CanvasDrawCommand]) {
        let mut alpha_stack = vec![1.0_f64];
        for cmd in commands {
            let current_alpha = *alpha_stack.last().unwrap_or(&1.0);
            unsafe {
                self.render_single_command(cr, cmd, current_alpha, &mut alpha_stack);
            }
        }
    }

    unsafe fn render_single_command(
        &self,
        cr: *mut c_void,
        cmd: &CanvasDrawCommand,
        current_alpha: f64,
        alpha_stack: &mut Vec<f64>,
    ) {
        unsafe {
            match cmd {
                CanvasDrawCommand::Clear { color } => {
                    let clear_color = color.unwrap_or(RgbaColor {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    });
                    self.set_color(cr, clear_color, current_alpha);
                    (self.paint)(cr);
                }
                CanvasDrawCommand::Save => {
                    (self.save)(cr);
                    alpha_stack.push(current_alpha);
                }
                CanvasDrawCommand::Restore => {
                    (self.restore)(cr);
                    if alpha_stack.len() > 1 {
                        alpha_stack.pop();
                    }
                }
                CanvasDrawCommand::Translate { x, y } => (self.translate)(cr, *x, *y),
                CanvasDrawCommand::Rotate { radians } => (self.rotate)(cr, *radians),
                CanvasDrawCommand::Scale { sx, sy } => (self.scale)(cr, *sx, *sy),
                CanvasDrawCommand::SetAlpha { alpha } => {
                    if let Some(top) = alpha_stack.last_mut() {
                        *top = alpha.clamp(0.0, 1.0);
                    }
                }
                _ => self.render_shape_or_text(cr, cmd, current_alpha),
            }
        }
    }

    unsafe fn render_shape_or_text(
        &self,
        cr: *mut c_void,
        cmd: &CanvasDrawCommand,
        current_alpha: f64,
    ) {
        unsafe {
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
                } => {
                    self.build_rounded_rect(cr, (*x, *y, *width, *height), *radius);
                    self.fill_and_stroke(cr, *fill, *stroke, *line_width, current_alpha);
                }
                CanvasDrawCommand::Circle {
                    cx,
                    cy,
                    radius,
                    fill,
                    stroke,
                    line_width,
                } => {
                    (self.new_sub_path)(cr);
                    (self.arc)(cr, *cx, *cy, *radius, 0.0, std::f64::consts::TAU);
                    self.fill_and_stroke(cr, *fill, *stroke, *line_width, current_alpha);
                }
                CanvasDrawCommand::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    stroke,
                    line_width,
                } => {
                    self.set_color(cr, *stroke, current_alpha);
                    (self.set_line_width)(cr, *line_width);
                    (self.move_to)(cr, *x1, *y1);
                    (self.line_to)(cr, *x2, *y2);
                    (self.stroke)(cr);
                }
                CanvasDrawCommand::Path {
                    points,
                    closed,
                    fill,
                    stroke,
                    line_width,
                } => {
                    if let Some(&(first_x, first_y)) = points.first() {
                        (self.new_path)(cr);
                        (self.move_to)(cr, first_x, first_y);
                        for &(px, py) in &points[1..] {
                            (self.line_to)(cr, px, py);
                        }
                        if *closed {
                            (self.close_path)(cr);
                        }
                        self.fill_and_stroke(cr, *fill, *stroke, *line_width, current_alpha);
                    }
                }
                CanvasDrawCommand::Text {
                    x,
                    y,
                    text,
                    color,
                    size,
                    family,
                    bold,
                } => {
                    let fam = family.as_deref().unwrap_or("sans-serif");
                    if let (Ok(c_fam), Ok(c_text)) =
                        (CString::new(fam), CString::new(text.as_str()))
                    {
                        let weight = c_int::from(*bold);
                        (self.select_font_face)(cr, c_fam.as_ptr(), 0, weight);
                        (self.set_font_size)(cr, *size);
                        self.set_color(cr, *color, current_alpha);
                        (self.move_to)(cr, *x, *y);
                        (self.show_text)(cr, c_text.as_ptr());
                    }
                }
                _ => {}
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
    if width > 0 && height > 0 {
        let changed = CANVAS_LAST_SIZE.with(|sizes| {
            let mut map = sizes.borrow_mut();
            if map.get(&packed).copied() == Some((width, height)) {
                false
            } else {
                map.insert(packed, (width, height));
                true
            }
        });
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
        && let Some(cairo) = CairoSys::global()
    {
        CANVAS_BUFFERS.with(|bufs| {
            if let Some(commands) = bufs.borrow().get(&packed) {
                unsafe {
                    cairo.render_commands(cr, commands);
                }
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = cr;
}
