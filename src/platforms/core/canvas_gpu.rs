//! GPU 3D / WGSL shader command buffer, retained GPU surface backend, and `VSync` frame pacer.

use super::canvas_surface::{
    CanvasGpuSurfaceBackend, CanvasRenderMode, CanvasSurfaceMetrics, NativeSurfaceHandle,
};
use crate::desktop::json::{JsonValue, parse_json};
use std::collections::HashMap;

/// Upper bound on batched GPU commands per `<ng-canvas>` flush.
pub const MAX_GPU_COMMANDS: usize = 8_192;

/// Maximum WGSL shader module source size (256 KiB).
pub const MAX_WGSL_SOURCE_BYTES: usize = 262_144;

/// Platform-agnostic GPU 3D / WGSL shader draw operation serialized from `@ng-desktop/platform`.
#[derive(Debug, Clone, PartialEq)]
pub enum GpuCommand {
    Clear {
        r: f64,
        g: f64,
        b: f64,
        a: f64,
        depth: f64,
    },
    SetViewport {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        min_depth: f64,
        max_depth: f64,
    },
    CreateShaderModule {
        id: String,
        wgsl: String,
    },
    CreateBuffer {
        id: String,
        usage: String,
        byte_length: usize,
        data: Vec<f32>,
    },
    CreatePipeline {
        id: String,
        vertex_shader: String,
        fragment_shader: String,
        topology: String,
    },
    SetUniform {
        name: String,
        values: Vec<f32>,
    },
    Draw {
        pipeline: String,
        vertex_count: u32,
        instance_count: u32,
        first_vertex: u32,
        first_instance: u32,
    },
    DrawIndexed {
        pipeline: String,
        index_count: u32,
        instance_count: u32,
        first_index: u32,
        base_vertex: i32,
        first_instance: u32,
    },
}

/// Frame draw statistics reported by [`RetainedGpuSurfaceBackend::submit_commands`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GpuFrameStats {
    pub draw_calls: u32,
    pub vertices: u64,
    pub instances: u64,
}

/// Retained GPU vertex/index/uniform buffer descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuBufferRecord {
    pub usage: String,
    pub byte_length: usize,
    pub data: Vec<f32>,
}

/// Retained GPU render pipeline descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuPipelineRecord {
    pub vertex_shader: String,
    pub fragment_shader: String,
    pub topology: String,
}

fn json_f64(val: &JsonValue, key: &str) -> Option<f64> {
    let raw = match val.get(key)? {
        JsonValue::Number(s) => s.parse::<f64>().ok()?,
        _ => return None,
    };
    raw.is_finite().then_some(raw)
}

fn json_u32(val: &JsonValue, key: &str) -> Option<u32> {
    match val.get(key)? {
        JsonValue::Number(s) => s.parse::<u32>().ok(),
        _ => None,
    }
}

fn json_i32(val: &JsonValue, key: &str) -> Option<i32> {
    match val.get(key)? {
        JsonValue::Number(s) => s.parse::<i32>().ok(),
        _ => None,
    }
}

fn json_f32_vec(val: &JsonValue, key: &str) -> Result<Vec<f32>, String> {
    let Some(items) = val.get_array(key) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let JsonValue::Number(s) = item else {
            return Err(format!("GPU '{key}' array must contain finite numbers"));
        };
        let parsed = s
            .parse::<f32>()
            .map_err(|_| format!("Invalid float in GPU '{key}' array"))?;
        if !parsed.is_finite() {
            return Err(format!("Non-finite float in GPU '{key}' array"));
        }
        out.push(parsed);
    }
    Ok(out)
}

fn parse_gpu_resource_command(op: &str, item: &JsonValue) -> Result<GpuCommand, String> {
    match op {
        "shader" => {
            let id = String::from(
                item.get_str("id")
                    .ok_or_else(|| String::from("GPU shader command missing 'id'"))?,
            );
            let wgsl = String::from(
                item.get_str("wgsl")
                    .ok_or_else(|| String::from("GPU shader command missing 'wgsl'"))?,
            );
            if wgsl.len() > MAX_WGSL_SOURCE_BYTES {
                return Err(format!(
                    "WGSL shader '{id}' exceeds maximum of {MAX_WGSL_SOURCE_BYTES} bytes"
                ));
            }
            Ok(GpuCommand::CreateShaderModule { id, wgsl })
        }
        "buffer" => {
            let id = String::from(
                item.get_str("id")
                    .ok_or_else(|| String::from("GPU buffer command missing 'id'"))?,
            );
            let usage = String::from(item.get_str("usage").unwrap_or("vertex"));
            let data = json_f32_vec(item, "data")?;
            let default_bytes = data.len().saturating_mul(4);
            let byte_length = json_u32(item, "byteLength")
                .map_or(default_bytes, |b| b as usize)
                .max(default_bytes);
            Ok(GpuCommand::CreateBuffer {
                id,
                usage,
                byte_length,
                data,
            })
        }
        "pipeline" => {
            let id = String::from(
                item.get_str("id")
                    .ok_or_else(|| String::from("GPU pipeline command missing 'id'"))?,
            );
            let vertex_shader = String::from(
                item.get_str("vertexShader")
                    .ok_or_else(|| String::from("GPU pipeline missing 'vertexShader'"))?,
            );
            let fragment_shader = String::from(
                item.get_str("fragmentShader")
                    .ok_or_else(|| String::from("GPU pipeline missing 'fragmentShader'"))?,
            );
            let topology = String::from(item.get_str("topology").unwrap_or("triangle-list"));
            Ok(GpuCommand::CreatePipeline {
                id,
                vertex_shader,
                fragment_shader,
                topology,
            })
        }
        "uniform" => {
            let name = String::from(
                item.get_str("name")
                    .ok_or_else(|| String::from("GPU uniform command missing 'name'"))?,
            );
            let values = json_f32_vec(item, "values")?;
            Ok(GpuCommand::SetUniform { name, values })
        }
        other => Err(format!("Unsupported GPU command op: '{other}'")),
    }
}

fn parse_single_gpu_command(item: &JsonValue) -> Result<GpuCommand, String> {
    let op = item
        .get_str("op")
        .ok_or_else(|| String::from("GPU command object missing string 'op'"))?;
    match op {
        "clear" => Ok(GpuCommand::Clear {
            r: json_f64(item, "r").unwrap_or(0.0).clamp(0.0, 1.0),
            g: json_f64(item, "g").unwrap_or(0.0).clamp(0.0, 1.0),
            b: json_f64(item, "b").unwrap_or(0.0).clamp(0.0, 1.0),
            a: json_f64(item, "a").unwrap_or(1.0).clamp(0.0, 1.0),
            depth: json_f64(item, "depth").unwrap_or(1.0).clamp(0.0, 1.0),
        }),
        "viewport" => Ok(GpuCommand::SetViewport {
            x: json_f64(item, "x").unwrap_or(0.0),
            y: json_f64(item, "y").unwrap_or(0.0),
            width: json_f64(item, "width").unwrap_or(0.0).max(0.0),
            height: json_f64(item, "height").unwrap_or(0.0).max(0.0),
            min_depth: json_f64(item, "minDepth").unwrap_or(0.0).clamp(0.0, 1.0),
            max_depth: json_f64(item, "maxDepth").unwrap_or(1.0).clamp(0.0, 1.0),
        }),
        "draw" => Ok(GpuCommand::Draw {
            pipeline: String::from(
                item.get_str("pipeline")
                    .ok_or_else(|| String::from("GPU draw command missing 'pipeline'"))?,
            ),
            vertex_count: json_u32(item, "vertexCount").unwrap_or(0),
            instance_count: json_u32(item, "instanceCount").unwrap_or(1),
            first_vertex: json_u32(item, "firstVertex").unwrap_or(0),
            first_instance: json_u32(item, "firstInstance").unwrap_or(0),
        }),
        "draw-indexed" => Ok(GpuCommand::DrawIndexed {
            pipeline: String::from(
                item.get_str("pipeline")
                    .ok_or_else(|| String::from("GPU draw-indexed command missing 'pipeline'"))?,
            ),
            index_count: json_u32(item, "indexCount").unwrap_or(0),
            instance_count: json_u32(item, "instanceCount").unwrap_or(1),
            first_index: json_u32(item, "firstIndex").unwrap_or(0),
            base_vertex: json_i32(item, "baseVertex").unwrap_or(0),
            first_instance: json_u32(item, "firstInstance").unwrap_or(0),
        }),
        _ => parse_gpu_resource_command(op, item),
    }
}

/// Parses a JSON array of GPU 3D / WGSL shader commands for `<ng-canvas>`.
pub fn parse_gpu_commands(raw: &str) -> Result<Vec<GpuCommand>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return Ok(Vec::new());
    }
    let root = parse_json(trimmed)?;
    let items = root
        .as_array()
        .ok_or_else(|| String::from("GPU commands payload must be a JSON array"))?;
    if items.len() > MAX_GPU_COMMANDS {
        return Err(format!(
            "GPU command buffer exceeds maximum of {MAX_GPU_COMMANDS} commands"
        ));
    }
    let mut commands = Vec::with_capacity(items.len());
    for item in items {
        commands.push(parse_single_gpu_command(item)?);
    }
    Ok(commands)
}

/// Retained cross-OS implementation of [`CanvasGpuSurfaceBackend`] validating shaders, pipelines,
/// and draw submissions ahead of native swapchain presentation.
#[derive(Debug, Clone)]
pub struct RetainedGpuSurfaceBackend {
    mode: CanvasRenderMode,
    handle: Option<NativeSurfaceHandle>,
    metrics: CanvasSurfaceMetrics,
    shaders: HashMap<String, String>,
    buffers: HashMap<String, GpuBufferRecord>,
    pipelines: HashMap<String, GpuPipelineRecord>,
    uniforms: HashMap<String, Vec<f32>>,
    clear_color: [f64; 4],
    viewport: Option<[f64; 6]>,
    submitted_frames: u64,
    last_stats: GpuFrameStats,
}

impl RetainedGpuSurfaceBackend {
    #[must_use]
    pub fn new(mode: CanvasRenderMode) -> Self {
        Self {
            mode,
            handle: None,
            metrics: CanvasSurfaceMetrics::default(),
            shaders: HashMap::new(),
            buffers: HashMap::new(),
            pipelines: HashMap::new(),
            uniforms: HashMap::new(),
            clear_color: [0.0, 0.0, 0.0, 1.0],
            viewport: None,
            submitted_frames: 0,
            last_stats: GpuFrameStats::default(),
        }
    }

    pub fn submit_commands(&mut self, commands: &[GpuCommand]) -> Result<GpuFrameStats, String> {
        let mut stats = GpuFrameStats::default();
        for cmd in commands {
            match cmd {
                GpuCommand::Clear { r, g, b, a, .. } => {
                    self.clear_color = [*r, *g, *b, *a];
                }
                GpuCommand::SetViewport {
                    x,
                    y,
                    width,
                    height,
                    min_depth,
                    max_depth,
                } => {
                    self.viewport = Some([*x, *y, *width, *height, *min_depth, *max_depth]);
                }
                GpuCommand::CreateShaderModule { id, wgsl } => {
                    self.shaders.insert(id.clone(), wgsl.clone());
                }
                GpuCommand::CreateBuffer {
                    id,
                    usage,
                    byte_length,
                    data,
                } => {
                    self.buffers.insert(
                        id.clone(),
                        GpuBufferRecord {
                            usage: usage.clone(),
                            byte_length: *byte_length,
                            data: data.clone(),
                        },
                    );
                }
                GpuCommand::CreatePipeline {
                    id,
                    vertex_shader,
                    fragment_shader,
                    topology,
                } => {
                    if !self.shaders.contains_key(vertex_shader) {
                        return Err(format!(
                            "Pipeline '{id}' references unknown vertex shader '{vertex_shader}'"
                        ));
                    }
                    if !self.shaders.contains_key(fragment_shader) {
                        return Err(format!(
                            "Pipeline '{id}' references unknown fragment shader '{fragment_shader}'"
                        ));
                    }
                    self.pipelines.insert(
                        id.clone(),
                        GpuPipelineRecord {
                            vertex_shader: vertex_shader.clone(),
                            fragment_shader: fragment_shader.clone(),
                            topology: topology.clone(),
                        },
                    );
                }
                GpuCommand::SetUniform { name, values } => {
                    self.uniforms.insert(name.clone(), values.clone());
                }
                GpuCommand::Draw {
                    pipeline,
                    vertex_count,
                    instance_count,
                    ..
                } => {
                    if !self.pipelines.contains_key(pipeline) {
                        return Err(format!("Draw references unknown pipeline '{pipeline}'"));
                    }
                    stats.draw_calls = stats.draw_calls.saturating_add(1);
                    stats.vertices = stats
                        .vertices
                        .saturating_add(u64::from(*vertex_count) * u64::from(*instance_count));
                    stats.instances = stats.instances.saturating_add(u64::from(*instance_count));
                }
                GpuCommand::DrawIndexed {
                    pipeline,
                    index_count,
                    instance_count,
                    ..
                } => {
                    if !self.pipelines.contains_key(pipeline) {
                        return Err(format!(
                            "DrawIndexed references unknown pipeline '{pipeline}'"
                        ));
                    }
                    stats.draw_calls = stats.draw_calls.saturating_add(1);
                    stats.vertices = stats
                        .vertices
                        .saturating_add(u64::from(*index_count) * u64::from(*instance_count));
                    stats.instances = stats.instances.saturating_add(u64::from(*instance_count));
                }
            }
        }
        self.last_stats = stats;
        Ok(stats)
    }

    #[must_use]
    pub const fn submitted_frames(&self) -> u64 {
        self.submitted_frames
    }

    #[must_use]
    pub const fn last_stats(&self) -> GpuFrameStats {
        self.last_stats
    }

    #[must_use]
    pub fn shader_count(&self) -> usize {
        self.shaders.len()
    }

    #[must_use]
    pub fn pipeline_count(&self) -> usize {
        self.pipelines.len()
    }

    #[must_use]
    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }

    #[must_use]
    pub const fn metrics(&self) -> CanvasSurfaceMetrics {
        self.metrics
    }

    #[must_use]
    pub const fn handle(&self) -> Option<NativeSurfaceHandle> {
        self.handle
    }
}

impl CanvasGpuSurfaceBackend for RetainedGpuSurfaceBackend {
    fn mode(&self) -> CanvasRenderMode {
        self.mode
    }

    fn configure(
        &mut self,
        handle: NativeSurfaceHandle,
        metrics: CanvasSurfaceMetrics,
    ) -> Result<(), String> {
        if !metrics.is_valid() {
            return Err(String::from(
                "Cannot configure GPU surface with zero dimensions or non-positive scale",
            ));
        }
        self.handle = Some(handle);
        self.metrics = metrics;
        Ok(())
    }

    fn resize(&mut self, metrics: CanvasSurfaceMetrics) {
        if metrics.is_valid() {
            self.metrics = metrics;
        }
    }

    fn present_frame(&mut self) -> Result<(), String> {
        if self.handle.is_none() || !self.metrics.is_valid() {
            return Err(String::from("GPU surface is not configured"));
        }
        self.submitted_frames = self.submitted_frames.saturating_add(1);
        Ok(())
    }

    fn destroy(&mut self) {
        self.handle = None;
        self.shaders.clear();
        self.buffers.clear();
        self.pipelines.clear();
        self.uniforms.clear();
        self.viewport = None;
    }
}

/// Deterministic `VSync` / target-FPS frame pacer for `<ng-canvas [fps]>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasFramePacer {
    target_fps: u32,
    last_present_ns: Option<u64>,
}

impl CanvasFramePacer {
    #[must_use]
    pub fn new(target_fps: u32) -> Self {
        Self {
            target_fps: target_fps.clamp(1, 240),
            last_present_ns: None,
        }
    }

    #[must_use]
    pub const fn target_fps(&self) -> u32 {
        self.target_fps
    }

    #[must_use]
    pub const fn frame_interval_ns(&self) -> u64 {
        1_000_000_000 / (self.target_fps as u64)
    }

    #[must_use]
    pub fn should_present(&self, now_ns: u64) -> bool {
        self.last_present_ns.is_none_or(|prev| {
            now_ns >= prev && now_ns.saturating_sub(prev) >= self.frame_interval_ns()
        })
    }

    pub fn record_frame(&mut self, now_ns: u64) {
        self.last_present_ns = Some(now_ns);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_gpu_commands_and_enforces_limits() {
        let payload = r#"[
            {"op":"clear","r":0.06,"g":0.09,"b":0.16,"a":1.0,"depth":1.0},
            {"op":"viewport","x":0,"y":0,"width":640,"height":480,"minDepth":0,"maxDepth":1},
            {"op":"shader","id":"tri_vs","wgsl":"@vertex fn main() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0,0.0,0.0,1.0); }"},
            {"op":"shader","id":"tri_fs","wgsl":"@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(0.2,0.7,0.9,1.0); }"},
            {"op":"buffer","id":"vbo","usage":"vertex","data":[0.0,0.5,-0.5,-0.5,0.5,-0.5]},
            {"op":"pipeline","id":"tri_pipe","vertexShader":"tri_vs","fragmentShader":"tri_fs","topology":"triangle-list"},
            {"op":"uniform","name":"u_time","values":[1.25]},
            {"op":"draw","pipeline":"tri_pipe","vertexCount":3,"instanceCount":2},
            {"op":"draw-indexed","pipeline":"tri_pipe","indexCount":6,"instanceCount":1,"baseVertex":0}
        ]"#;

        let cmds = parse_gpu_commands(payload).unwrap();
        assert_eq!(cmds.len(), 9);
        assert_eq!(parse_gpu_commands(" [] ").unwrap(), Vec::new());
        assert!(parse_gpu_commands("{}").is_err());
        assert!(parse_gpu_commands(r#"[{"op":"nope"}]"#).is_err());

        let oversized_wgsl = "x".repeat(MAX_WGSL_SOURCE_BYTES + 1);
        let too_big = format!(r#"[{{"op":"shader","id":"big","wgsl":"{oversized_wgsl}"}}]"#);
        assert!(parse_gpu_commands(&too_big).is_err());
    }

    #[test]
    fn retained_gpu_backend_validates_shaders_pipelines_and_lifecycle() {
        let mut gpu = RetainedGpuSurfaceBackend::new(CanvasRenderMode::WebGpu);
        assert!(gpu.present_frame().is_err());

        gpu.configure(
            NativeSurfaceHandle::Headless,
            CanvasSurfaceMetrics {
                width: 800,
                height: 600,
                scale_factor: 2.0,
            },
        )
        .unwrap();

        let bad_pipe = vec![GpuCommand::CreatePipeline {
            id: String::from("p0"),
            vertex_shader: String::from("missing"),
            fragment_shader: String::from("missing"),
            topology: String::from("triangle-list"),
        }];
        assert!(gpu.submit_commands(&bad_pipe).is_err());

        let valid = vec![
            GpuCommand::CreateShaderModule {
                id: String::from("vs"),
                wgsl: String::from("@vertex fn vs() {}"),
            },
            GpuCommand::CreateShaderModule {
                id: String::from("fs"),
                wgsl: String::from("@fragment fn fs() {}"),
            },
            GpuCommand::CreatePipeline {
                id: String::from("main"),
                vertex_shader: String::from("vs"),
                fragment_shader: String::from("fs"),
                topology: String::from("triangle-list"),
            },
            GpuCommand::Draw {
                pipeline: String::from("main"),
                vertex_count: 3,
                instance_count: 4,
                first_vertex: 0,
                first_instance: 0,
            },
        ];
        let stats = gpu.submit_commands(&valid).unwrap();
        assert_eq!(stats.draw_calls, 1);
        assert_eq!(stats.vertices, 12);
        assert_eq!(stats.instances, 4);

        gpu.present_frame().unwrap();
        assert_eq!(gpu.submitted_frames(), 1);
        assert_eq!(gpu.shader_count(), 2);
        assert_eq!(gpu.pipeline_count(), 1);

        gpu.resize(CanvasSurfaceMetrics {
            width: 1024,
            height: 768,
            scale_factor: 2.0,
        });
        assert_eq!(gpu.metrics().width, 1024);

        gpu.destroy();
        assert!(gpu.handle().is_none());
        assert_eq!(gpu.shader_count(), 0);
        assert_eq!(gpu.pipeline_count(), 0);
    }

    #[test]
    fn frame_pacer_enforces_vsync_interval() {
        let mut pacer = CanvasFramePacer::new(60);
        assert_eq!(pacer.target_fps(), 60);
        let interval = pacer.frame_interval_ns();
        assert!(pacer.should_present(0));
        pacer.record_frame(1_000_000_000);
        assert!(!pacer.should_present(1_000_000_000 + interval - 1));
        assert!(pacer.should_present(1_000_000_000 + interval));
    }
}
