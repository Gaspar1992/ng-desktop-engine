//! Shared cross-platform abstractions, layout solver, retained backend helpers, and headless backend.

pub mod canvas_commands;
pub mod canvas_gpu;
pub mod canvas_surface;
pub mod canvas_wgpu;
pub mod class_style_index;
pub mod headless;
pub mod layout_solver;
pub(crate) mod retained_backend;
pub mod scene_state;
pub mod widget_tag;
