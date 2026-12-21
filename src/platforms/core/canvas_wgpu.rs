//! Optional hardware `wgpu` swapchain & offscreen GPU backend (`--features gpu-wgpu`).
#![cfg_attr(feature = "gpu-wgpu", allow(unsafe_code))]

/// Returns `true` when compiled with `--features gpu-wgpu`.
#[must_use]
pub const fn is_wgpu_feature_enabled() -> bool {
    cfg!(feature = "gpu-wgpu")
}

#[cfg(feature = "gpu-wgpu")]
mod imp {
    use crate::platforms::core::canvas_gpu::{GpuCommand, GpuFrameStats};
    use crate::platforms::core::canvas_surface::{
        CanvasGpuSurfaceBackend, CanvasRenderMode, CanvasSurfaceMetrics, NativeSurfaceHandle,
    };
    use raw_window_handle::{
        AppKitDisplayHandle, AppKitWindowHandle, RawDisplayHandle, RawWindowHandle,
        WaylandDisplayHandle, WaylandWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
        XlibDisplayHandle, XlibWindowHandle,
    };
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::num::{NonZeroIsize, NonZeroU32};
    use std::ptr::NonNull;

    fn to_non_null(addr: usize, label: &str) -> Result<NonNull<c_void>, String> {
        NonNull::new(addr as *mut c_void)
            .ok_or_else(|| format!("NativeSurfaceHandle {label} pointer must be non-null"))
    }

    pub(super) fn native_handle_to_raw(
        handle: NativeSurfaceHandle,
    ) -> Result<Option<(RawDisplayHandle, RawWindowHandle)>, String> {
        match handle {
            NativeSurfaceHandle::Headless => Ok(None),
            NativeSurfaceHandle::GtkWayland { display, surface } => {
                let d_ptr = to_non_null(display, "Wayland display")?;
                let s_ptr = to_non_null(surface, "Wayland surface")?;
                Ok(Some((
                    RawDisplayHandle::Wayland(WaylandDisplayHandle::new(d_ptr)),
                    RawWindowHandle::Wayland(WaylandWindowHandle::new(s_ptr)),
                )))
            }
            NativeSurfaceHandle::GtkX11 { display, window } => {
                let win_u32 = u32::try_from(window)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(|| String::from("NativeSurfaceHandle X11 window must be > 0"))?;
                let mut xlib_win = XlibWindowHandle::new(win_u32.get().into());
                xlib_win.visual_id = 0;
                let d_ptr = NonNull::new(display as *mut c_void);
                Ok(Some((
                    RawDisplayHandle::Xlib(XlibDisplayHandle::new(d_ptr, 0)),
                    RawWindowHandle::Xlib(xlib_win),
                )))
            }
            NativeSurfaceHandle::AppKitLayer { ns_view, .. } => {
                let view_ptr = to_non_null(ns_view, "AppKit ns_view")?;
                Ok(Some((
                    RawDisplayHandle::AppKit(AppKitDisplayHandle::new()),
                    RawWindowHandle::AppKit(AppKitWindowHandle::new(view_ptr)),
                )))
            }
            NativeSurfaceHandle::Win32Hwnd { hwnd, hinstance } => {
                let hwnd_isize = isize::try_from(hwnd)
                    .ok()
                    .and_then(NonZeroIsize::new)
                    .ok_or_else(|| String::from("NativeSurfaceHandle Win32 hwnd must be != 0"))?;
                let mut win32 = Win32WindowHandle::new(hwnd_isize);
                win32.hinstance = isize::try_from(hinstance).ok().and_then(NonZeroIsize::new);
                Ok(Some((
                    RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
                    RawWindowHandle::Win32(win32),
                )))
            }
        }
    }

    fn create_offscreen_texture(
        device: &wgpu::Device,
        metrics: CanvasSurfaceMetrics,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ng-canvas-offscreen"),
            size: wgpu::Extent3d {
                width: metrics.width,
                height: metrics.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Hardware `wgpu` implementation of [`CanvasGpuSurfaceBackend`] supporting native OS
    /// swapchains and headless offscreen render targets.
    pub struct WgpuSurfaceBackend {
        mode: CanvasRenderMode,
        metrics: CanvasSurfaceMetrics,
        instance: wgpu::Instance,
        surface: Option<wgpu::Surface<'static>>,
        device: Option<wgpu::Device>,
        queue: Option<wgpu::Queue>,
        surface_config: Option<wgpu::SurfaceConfiguration>,
        offscreen_texture: Option<wgpu::Texture>,
        target_format: wgpu::TextureFormat,
        shaders: HashMap<String, wgpu::ShaderModule>,
        buffers: HashMap<String, wgpu::Buffer>,
        pipelines: HashMap<String, wgpu::RenderPipeline>,
        clear_color: wgpu::Color,
        submitted_frames: u64,
    }

    impl WgpuSurfaceBackend {
        #[must_use]
        pub fn new(mode: CanvasRenderMode) -> Self {
            Self {
                mode,
                metrics: CanvasSurfaceMetrics::default(),
                instance: wgpu::Instance::default(),
                surface: None,
                device: None,
                queue: None,
                surface_config: None,
                offscreen_texture: None,
                target_format: wgpu::TextureFormat::Rgba8UnormSrgb,
                shaders: HashMap::new(),
                buffers: HashMap::new(),
                pipelines: HashMap::new(),
                clear_color: wgpu::Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
                submitted_frames: 0,
            }
        }

        #[must_use]
        pub const fn submitted_frames(&self) -> u64 {
            self.submitted_frames
        }

        #[must_use]
        pub const fn is_configured(&self) -> bool {
            self.device.is_some() && self.queue.is_some()
        }

        fn create_wgpu_pipeline(
            &mut self,
            device: &wgpu::Device,
            id: &str,
            vertex_shader: &str,
            fragment_shader: &str,
            topology: &str,
        ) -> Result<(), String> {
            let vs = self.shaders.get(vertex_shader).ok_or_else(|| {
                format!("Pipeline '{id}' missing vertex shader '{vertex_shader}'")
            })?;
            let fs = self.shaders.get(fragment_shader).ok_or_else(|| {
                format!("Pipeline '{id}' missing fragment shader '{fragment_shader}'")
            })?;
            let topo = match topology {
                "triangle-strip" => wgpu::PrimitiveTopology::TriangleStrip,
                "line-list" => wgpu::PrimitiveTopology::LineList,
                "point-list" => wgpu::PrimitiveTopology::PointList,
                _ => wgpu::PrimitiveTopology::TriangleList,
            };
            let targets = [Some(wgpu::ColorTargetState {
                format: self.target_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })];
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(id),
                layout: None,
                vertex: wgpu::VertexState {
                    module: vs,
                    entry_point: Some("main"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: fs,
                    entry_point: Some("main"),
                    targets: &targets,
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: topo,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            self.pipelines.insert(String::from(id), pipeline);
            Ok(())
        }

        /// Executes a batch of [`GpuCommand`] operations against the active `wgpu::Device`.
        pub fn submit_commands(
            &mut self,
            commands: &[GpuCommand],
        ) -> Result<GpuFrameStats, String> {
            let device = self
                .device
                .clone()
                .ok_or_else(|| String::from("wgpu device is not configured"))?;
            let queue = self
                .queue
                .clone()
                .ok_or_else(|| String::from("wgpu queue is not configured"))?;
            let mut stats = GpuFrameStats::default();
            for cmd in commands {
                match cmd {
                    GpuCommand::Clear { r, g, b, a, .. } => {
                        self.clear_color = wgpu::Color {
                            r: *r,
                            g: *g,
                            b: *b,
                            a: *a,
                        };
                    }
                    GpuCommand::CreateShaderModule { id, wgsl } => {
                        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                            label: Some(id.as_str()),
                            source: wgpu::ShaderSource::Wgsl(wgsl.as_str().into()),
                        });
                        self.shaders.insert(id.clone(), module);
                    }
                    GpuCommand::CreateBuffer {
                        id,
                        usage,
                        byte_length,
                        data,
                    } => {
                        let wgpu_usage = match usage.as_str() {
                            "index" => wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                            "uniform" => wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                            "storage" => wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                            _ => wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        };
                        let size =
                            u64::try_from((*byte_length).max(data.len() * 4).max(4)).unwrap_or(4);
                        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some(id.as_str()),
                            size,
                            usage: wgpu_usage,
                            mapped_at_creation: false,
                        });
                        if !data.is_empty() {
                            let mut bytes = Vec::with_capacity(data.len() * 4);
                            for val in data {
                                bytes.extend_from_slice(&val.to_le_bytes());
                            }
                            queue.write_buffer(&buffer, 0, &bytes);
                        }
                        self.buffers.insert(id.clone(), buffer);
                    }
                    GpuCommand::CreatePipeline {
                        id,
                        vertex_shader,
                        fragment_shader,
                        topology,
                    } => {
                        self.create_wgpu_pipeline(
                            &device,
                            id,
                            vertex_shader,
                            fragment_shader,
                            topology,
                        )?;
                    }
                    GpuCommand::Draw {
                        pipeline,
                        vertex_count,
                        instance_count,
                        ..
                    }
                    | GpuCommand::DrawIndexed {
                        pipeline,
                        index_count: vertex_count,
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
                        stats.instances =
                            stats.instances.saturating_add(u64::from(*instance_count));
                    }
                    GpuCommand::SetViewport { .. } | GpuCommand::SetUniform { .. } => {}
                }
            }
            Ok(stats)
        }
    }

    impl CanvasGpuSurfaceBackend for WgpuSurfaceBackend {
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
                    "Cannot configure wgpu surface with zero dimensions or non-positive scale",
                ));
            }
            let raw_handles = native_handle_to_raw(handle)?;
            let surface = if let Some((raw_display_handle, raw_window_handle)) = raw_handles {
                let s = unsafe {
                    self.instance
                        .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                            raw_display_handle: Some(raw_display_handle),
                            raw_window_handle,
                        })
                }
                .map_err(|err| format!("Failed to create wgpu surface: {err}"))?;
                Some(s)
            } else {
                None
            };

            let adapter =
                pollster::block_on(self.instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: surface.as_ref(),
                    force_fallback_adapter: false,
                    ..Default::default()
                }))
                .map_err(|err| format!("No compatible wgpu adapter found: {err}"))?;

            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                    label: Some("ng-canvas-device"),
                    ..Default::default()
                }))
                .map_err(|err| format!("Failed to request wgpu device: {err}"))?;

            if let Some(surf) = &surface {
                let caps = surf.get_capabilities(&adapter);
                let format = caps
                    .formats
                    .iter()
                    .copied()
                    .find(|f| {
                        matches!(
                            f,
                            wgpu::TextureFormat::Bgra8UnormSrgb
                                | wgpu::TextureFormat::Rgba8UnormSrgb
                        )
                    })
                    .or_else(|| caps.formats.first().copied())
                    .unwrap_or(wgpu::TextureFormat::Bgra8UnormSrgb);
                let config = wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format,
                    width: metrics.width,
                    height: metrics.height,
                    present_mode: wgpu::PresentMode::AutoVsync,
                    alpha_mode: caps
                        .alpha_modes
                        .first()
                        .copied()
                        .unwrap_or(wgpu::CompositeAlphaMode::Auto),
                    view_formats: vec![],
                    desired_maximum_frame_latency: 2,
                    color_space: wgpu::SurfaceColorSpace::default(),
                };
                surf.configure(&device, &config);
                self.target_format = format;
                self.surface_config = Some(config);
                self.offscreen_texture = None;
            } else {
                self.target_format = wgpu::TextureFormat::Rgba8UnormSrgb;
                self.offscreen_texture = Some(create_offscreen_texture(
                    &device,
                    metrics,
                    self.target_format,
                ));
                self.surface_config = None;
            }

            self.surface = surface;
            self.device = Some(device);
            self.queue = Some(queue);
            self.metrics = metrics;
            Ok(())
        }

        fn resize(&mut self, metrics: CanvasSurfaceMetrics) {
            if !metrics.is_valid() {
                return;
            }
            self.metrics = metrics;
            let Some(device) = &self.device else { return };
            if let (Some(surface), Some(config)) = (&self.surface, &mut self.surface_config) {
                config.width = metrics.width;
                config.height = metrics.height;
                surface.configure(device, config);
            } else if self.offscreen_texture.is_some() {
                self.offscreen_texture = Some(create_offscreen_texture(
                    device,
                    metrics,
                    self.target_format,
                ));
            }
        }

        fn present_frame(&mut self) -> Result<(), String> {
            let device = self
                .device
                .as_ref()
                .ok_or_else(|| String::from("wgpu device is not configured"))?;
            let queue = self
                .queue
                .as_ref()
                .ok_or_else(|| String::from("wgpu queue is not configured"))?;

            if let Some(surface) = &self.surface {
                let frame = match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(tex)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
                    other => {
                        return Err(format!("Failed to acquire swapchain texture: {other:?}"));
                    }
                };
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let mut encoder =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                {
                    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("ng-canvas-pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(self.clear_color),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                }
                queue.submit(std::iter::once(encoder.finish()));
                queue.present(frame);
            } else if let Some(tex) = &self.offscreen_texture {
                let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                let mut encoder =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                {
                    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("ng-canvas-offscreen-pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(self.clear_color),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                }
                queue.submit(std::iter::once(encoder.finish()));
            } else {
                return Err(String::from(
                    "No wgpu surface or offscreen target configured",
                ));
            }

            self.submitted_frames = self.submitted_frames.saturating_add(1);
            Ok(())
        }

        fn destroy(&mut self) {
            self.shaders.clear();
            self.buffers.clear();
            self.pipelines.clear();
            self.offscreen_texture = None;
            self.surface_config = None;
            self.surface = None;
            self.queue = None;
            self.device = None;
        }
    }
}

#[cfg(feature = "gpu-wgpu")]
pub use imp::WgpuSurfaceBackend;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_wgpu_feature_flag_consistently() {
        assert_eq!(is_wgpu_feature_enabled(), cfg!(feature = "gpu-wgpu"));
    }

    #[cfg(feature = "gpu-wgpu")]
    #[test]
    fn validates_native_surface_handles_and_headless_lifecycle() {
        use crate::platforms::core::canvas_surface::{
            CanvasGpuSurfaceBackend, CanvasRenderMode, CanvasSurfaceMetrics, NativeSurfaceHandle,
        };

        assert!(
            imp::native_handle_to_raw(NativeSurfaceHandle::Headless)
                .unwrap()
                .is_none()
        );
        assert!(
            imp::native_handle_to_raw(NativeSurfaceHandle::GtkWayland {
                display: 0,
                surface: 1,
            })
            .is_err()
        );
        assert!(
            imp::native_handle_to_raw(NativeSurfaceHandle::GtkX11 {
                display: 0,
                window: 0,
            })
            .is_err()
        );
        assert!(
            imp::native_handle_to_raw(NativeSurfaceHandle::AppKitLayer {
                ns_view: 0,
                metal_layer: 0,
            })
            .is_err()
        );
        assert!(
            imp::native_handle_to_raw(NativeSurfaceHandle::Win32Hwnd {
                hwnd: 0,
                hinstance: 0,
            })
            .is_err()
        );

        let mut backend = WgpuSurfaceBackend::new(CanvasRenderMode::WebGpu);
        assert!(
            backend
                .configure(
                    NativeSurfaceHandle::Headless,
                    CanvasSurfaceMetrics::default()
                )
                .is_err()
        );
        if backend
            .configure(
                NativeSurfaceHandle::Headless,
                CanvasSurfaceMetrics {
                    width: 64,
                    height: 64,
                    scale_factor: 1.0,
                },
            )
            .is_ok()
        {
            assert!(backend.is_configured());
            backend.present_frame().unwrap();
            assert_eq!(backend.submitted_frames(), 1);
            backend.destroy();
            assert!(!backend.is_configured());
        }
    }
}
