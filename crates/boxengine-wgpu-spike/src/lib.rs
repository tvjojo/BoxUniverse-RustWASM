//! P0 Spike 2/3 — a real `wgpu` triangle.
//!
//! This crate answers two questions with **compiling, runnable code** instead
//! of opinion:
//!
//! * **Spike 2** — can we drive WebGPU from Rust/wasm at all?
//! * **Spike 3** — does wgpu's `webgl` feature give a usable WebGL2 backend?
//!
//! Both share one renderer: [`GpuTriangle`] is written against the
//! backend-agnostic wgpu API. Only surface creation differs per platform, so
//! the same pipeline code runs on either backend.
//!
//! P4-3 adds [`pbr`]: backend-neutral geometry, uniform layouts and a
//! Cook-Torrance WGSL shader used by the WebGPU PBR preview.

pub mod particles;
pub mod pbr;

/// WGSL source shared by both backends.
///
/// Matches the WebGL2 `triangle` demo exactly at the same time value: CCW
/// triangle, `x / aspect`, rotation by time seconds, and the 0.85–1.0 pulse.
pub const TRIANGLE_WGSL: &str = r#"
struct Uniforms {
    aspect: f32,
    time: f32,
    pad0: f32,
    pad1: f32,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
};

@vertex
fn vs_main(
    @location(0) position: vec2<f32>,
    @location(1) color: vec3<f32>,
) -> VertexOutput {
    let c = cos(uniforms.time);
    let s = sin(uniforms.time);
    let rotated = vec2<f32>(
        c * position.x - s * position.y,
        s * position.x + c * position.y,
    );
    var out: VertexOutput;
    out.position = vec4<f32>(rotated.x / max(uniforms.aspect, 0.01), rotated.y, 0.0, 1.0);
    out.color = color;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let pulse = 0.85 + 0.15 * sin(uniforms.time * 2.0);
    return vec4<f32>(input.color * pulse, 1.0);
}
"#;

/// Interleaved `pos(2) + color(3)` = 5 f32 = 20 bytes.
/// Same positions/colours as the WebGL2 `triangle` demo (top blue,
/// bottom-left red, bottom-right green).
#[rustfmt::skip]
pub const TRIANGLE_VERTICES: [f32; 15] = [
     0.0,  0.62,   0.35, 0.55, 1.00,
    -0.60, -0.50,  1.00, 0.32, 0.32,
     0.60, -0.50,  0.32, 1.00, 0.42,
];

/// Bytes between consecutive vertices: 5 × f32.
pub const VERTEX_STRIDE: wgpu::BufferAddress = 20;

/// A wgpu render pipeline plus the vertex buffer it consumes.
///
/// Deliberately backend-agnostic: nothing here mentions WebGPU or WebGL2.
pub struct GpuTriangle {
    #[allow(dead_code)]
    instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniforms_buffer: wgpu::Buffer,
    vertex_buffer: wgpu::Buffer,
    aspect: f32,
    adapter_name: String,
}

impl GpuTriangle {
    /// Build everything for a surface that `instance` created.
    pub async fn new(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        };

        let adapter = instance
            .request_adapter(&options)
            .await
            .ok_or_else(|| "wgpu: no adapter accepts this surface".to_string())?;

        // Chrome's WebGPU adapter info often hides the device name for privacy;
        // fall back to the backend so diagnostics are still meaningful.
        let info = adapter.get_info();
        let adapter_name = if info.name.trim().is_empty() {
            format!("{:?} adapter", info.backend)
        } else {
            info.name
        };

        let config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or_else(|| "wgpu: surface has no supported configuration".to_string())?;

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("spike-device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .map_err(|e| format!("wgpu: request_device failed: {e}"))?;

        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("triangle-shader"),
            source: wgpu::ShaderSource::Wgsl(TRIANGLE_WGSL.into()),
        });

        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("triangle-vertices"),
            size: std::mem::size_of_val(&TRIANGLE_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vertex_buffer, 0, bytemuck::cast_slice(&TRIANGLE_VERTICES));

        // Bind the attribute array to a named local: `vertex_attr_array!`
        // expands to an array expression, and `attributes` borrows it.
        let vertex_attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3];
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: VERTEX_STRIDE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &vertex_attributes,
        };

        let uniforms_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("triangle-uniforms"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("triangle-bind-group-layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                }],
            });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("triangle-bind-group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms_buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("triangle-pipeline-layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let aspect = width as f32 / height.max(1) as f32;

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("triangle-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: std::slice::from_ref(&vertex_layout),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Ok(Self {
            instance,
            device,
            queue,
            surface,
            config,
            pipeline,
            bind_group,
            uniforms_buffer,
            vertex_buffer,
            aspect,
            adapter_name,
        })
    }

    /// Create a wgpu instance with every backend this target can use.
    pub fn create_instance() -> wgpu::Instance {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.aspect = width as f32 / height.max(1) as f32;
        self.surface.configure(&self.device, &self.config);
    }

    /// Render one frame at time 0 (static triangle).
    pub fn render(&mut self) -> Result<(), String> {
        self.render_at(0.0)
    }

    /// Render one frame at `time_secs`, matching the WebGL2 triangle demo.
    pub fn render_at(&mut self, time_secs: f32) -> Result<(), String> {
        self.queue.write_buffer(
            &self.uniforms_buffer,
            0,
            bytemuck::cast_slice(&[self.aspect, time_secs, 0.0, 0.0]),
        );
        let frame = self
            .surface
            .get_current_texture()
            .map_err(|e| format!("get_current_texture: {e:?}"))?;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("spike-encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("spike-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.043,
                            g: 0.055,
                            b: 0.086,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.draw(0..3, 0..1);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
        Ok(())
    }

    /// Adapter name reported by the driver (evidence for the spike report).
    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// Surface format actually negotiated with the backend.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// Backends wgpu compiled in for this target.
    pub fn enabled_backends() -> wgpu::Backends {
        wgpu::Instance::enabled_backend_features()
    }
}

// ---------------------------------------------------------------------------
// WASM bindings (P4-2): drive the same wgpu renderer from a canvas
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;

    use crate::GpuTriangle;

    /// Browser handle for the backend-agnostic triangle renderer.
    #[wasm_bindgen]
    pub struct WebGpuTriangle {
        inner: GpuTriangle,
    }

    #[wasm_bindgen]
    impl WebGpuTriangle {
        /// Build a surface on `canvas` and run the first frame.
        #[wasm_bindgen(js_name = create)]
        pub async fn create(
            canvas: web_sys::HtmlCanvasElement,
            width: u32,
            height: u32,
        ) -> Result<WebGpuTriangle, JsValue> {
            console_error_panic_hook::set_once();
            let instance = GpuTriangle::create_instance();
            let surface = instance
                .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
                .map_err(|error| JsValue::from_str(&format!("wgpu surface: {error}")))?;
            let inner = GpuTriangle::new(instance, surface, width.max(1), height.max(1))
                .await
                .map_err(|error| JsValue::from_str(&error))?;
            Ok(WebGpuTriangle { inner })
        }

        /// Adapter/driver name reported by wgpu.
        #[wasm_bindgen(getter, js_name = adapterName)]
        pub fn adapter_name(&self) -> String {
            self.inner.adapter_name().to_string()
        }

        /// Negotiated surface format, for diagnostics.
        #[wasm_bindgen(getter, js_name = format)]
        pub fn format(&self) -> String {
            format!("{:?}", self.inner.format())
        }

        /// Resize the swapchain backing the canvas.
        pub fn resize(&mut self, width: u32, height: u32) {
            self.inner.resize(width.max(1), height.max(1));
        }

        /// Draw one frame (clear + triangle).
        pub fn render(&mut self) -> Result<(), JsValue> {
            self.inner
                .render()
                .map_err(|error| JsValue::from_str(&error))
        }

        /// Draw one frame at `time_secs` (WebGL2 triangle parity).
        #[wasm_bindgen(js_name = renderAt)]
        pub fn render_at(&mut self, time_secs: f64) -> Result<(), JsValue> {
            self.inner
                .render_at(time_secs as f32)
                .map_err(|error| JsValue::from_str(&error))
        }
    }

    // -----------------------------------------------------------------------
    // P4-3: PBR scene — vertex/index buffers, depth, bind group + dynamic
    // uniform offsets, Cook-Torrance shader.
    // -----------------------------------------------------------------------

    use wgpu::util::DeviceExt;

    use crate::pbr::{
        self, Globals, ObjectUniform, Vertex, ALBEDO_SIZE, BLUR_WGSL, BRIGHT_WGSL,
        COMPOSITE_WGSL, GLOBALS_SIZE, OBJECT_SIZE, OBJECT_STRIDE, PBR_WGSL, SHADOW_SIZE,
    };

    const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

    fn depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("pbr-depth"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn mesh_buffers(
        device: &wgpu::Device,
        label: &str,
        vertices: &[Vertex],
        indices: &[u32],
    ) -> (wgpu::Buffer, wgpu::Buffer) {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}-vertices")),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}-indices")),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        (vertex_buffer, index_buffer)
    }

    fn padded_objects(objects: &[ObjectUniform]) -> Vec<u8> {
        let mut bytes = vec![0u8; OBJECT_STRIDE as usize * objects.len()];
        for (index, object) in objects.iter().enumerate() {
            let offset = index * OBJECT_STRIDE as usize;
            bytes[offset..offset + OBJECT_SIZE as usize]
                .copy_from_slice(bytemuck::bytes_of(object));
        }
        bytes
    }

    fn color_target(
        device: &wgpu::Device,
        label: &str,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Offscreen scene + Bloom ping-pong targets. Rebuilt on resize.
    #[allow(dead_code)]
    struct PostTargets {
        width: u32,
        height: u32,
        bloom_width: u32,
        bloom_height: u32,
        #[allow(dead_code)]
        scene_texture: wgpu::Texture,
        scene_view: wgpu::TextureView,
        #[allow(dead_code)]
        bright_texture: wgpu::Texture,
        bright_view: wgpu::TextureView,
        #[allow(dead_code)]
        blur_a_texture: wgpu::Texture,
        blur_a_view: wgpu::TextureView,
        #[allow(dead_code)]
        blur_b_texture: wgpu::Texture,
        blur_b_view: wgpu::TextureView,
        bright_bind_group: wgpu::BindGroup,
        blur_h_bind_group: wgpu::BindGroup,
        blur_v_bind_group: wgpu::BindGroup,
        composite_bind_group: wgpu::BindGroup,
    }

    impl PostTargets {
        fn new(
            device: &wgpu::Device,
            format: wgpu::TextureFormat,
            width: u32,
            height: u32,
            post_layout: &wgpu::BindGroupLayout,
            composite_layout: &wgpu::BindGroupLayout,
            settings: &wgpu::Buffer,
            sampler: &wgpu::Sampler,
        ) -> Self {
            let width = width.max(1);
            let height = height.max(1);
            let bloom_width = (width / 2).max(1);
            let bloom_height = (height / 2).max(1);
            let (scene_texture, scene_view) =
                color_target(device, "post-scene", width, height, format);
            let (bright_texture, bright_view) =
                color_target(device, "post-bright", bloom_width, bloom_height, format);
            let (blur_a_texture, blur_a_view) =
                color_target(device, "post-blur-a", bloom_width, bloom_height, format);
            let (blur_b_texture, blur_b_view) =
                color_target(device, "post-blur-b", bloom_width, bloom_height, format);

            // 2.5× texel spacing widens the 9-tap blur into a visible halo.
            let texel_x = 2.5 / bloom_width as f32;
            let texel_y = 2.5 / bloom_height as f32;
            let blur_h_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("post-blur-h"),
                contents: bytemuck::cast_slice(&[1.0f32, 0.0, texel_x, texel_y]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let blur_v_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("post-blur-v"),
                contents: bytemuck::cast_slice(&[0.0f32, 1.0, texel_x, texel_y]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

            let bright_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post-bright-bind-group"),
                layout: post_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&scene_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: settings.as_entire_binding(),
                    },
                ],
            });
            let blur_h_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post-blur-h-bind-group"),
                layout: post_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&bright_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: blur_h_buffer.as_entire_binding(),
                    },
                ],
            });
            let blur_v_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post-blur-v-bind-group"),
                layout: post_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&blur_a_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: blur_v_buffer.as_entire_binding(),
                    },
                ],
            });
            let composite_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post-composite-bind-group"),
                layout: composite_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&scene_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&blur_b_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: settings.as_entire_binding(),
                    },
                ],
            });

            Self {
                width,
                height,
                bloom_width,
                bloom_height,
                scene_texture,
                scene_view,
                bright_texture,
                bright_view,
                blur_a_texture,
                blur_a_view,
                blur_b_texture,
                blur_b_view,
                bright_bind_group,
                blur_h_bind_group,
                blur_v_bind_group,
                composite_bind_group,
            }
        }
    }

    /// Browser handle for the PBR preview renderer.
    #[wasm_bindgen]
    pub struct WebGpuPbr {
        #[allow(dead_code)]
        instance: wgpu::Instance,
        device: wgpu::Device,
        queue: wgpu::Queue,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        pipeline: wgpu::RenderPipeline,
        shadow_pipeline: wgpu::RenderPipeline,
        bind_group: wgpu::BindGroup,
        shadow_bind_group: wgpu::BindGroup,
        globals_buffer: wgpu::Buffer,
        box_vertices: wgpu::Buffer,
        box_indices: wgpu::Buffer,
        box_index_count: u32,
        sphere_vertices: wgpu::Buffer,
        sphere_indices: wgpu::Buffer,
        sphere_index_count: u32,
        depth: wgpu::TextureView,
        shadow_view: wgpu::TextureView,
        #[allow(dead_code)]
        albedo_texture: wgpu::Texture,
        #[allow(dead_code)]
        shadow_texture: wgpu::Texture,
        object_offsets: Vec<u32>,
        adapter_name: String,
        shadows_enabled: bool,
        scene_format: wgpu::TextureFormat,
        post_sampler: wgpu::Sampler,
        post_texture_layout: wgpu::BindGroupLayout,
        composite_layout: wgpu::BindGroupLayout,
        bright_pipeline: wgpu::RenderPipeline,
        blur_pipeline: wgpu::RenderPipeline,
        composite_pipeline: wgpu::RenderPipeline,
        bloom_settings_buffer: wgpu::Buffer,
        bloom_intensity: f32,
        bloom_threshold: f32,
        post: PostTargets,
    }

    #[wasm_bindgen]
    impl WebGpuPbr {
        /// Build the PBR pipeline and scene on `canvas`.
        #[wasm_bindgen(js_name = create)]
        pub async fn create(
            canvas: web_sys::HtmlCanvasElement,
            width: u32,
            height: u32,
        ) -> Result<WebGpuPbr, JsValue> {
            console_error_panic_hook::set_once();
            let width = width.max(1);
            let height = height.max(1);
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::all(),
                ..Default::default()
            });
            let surface = instance
                .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
                .map_err(|error| JsValue::from_str(&format!("wgpu surface: {error}")))?;
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                })
                .await
                .ok_or_else(|| JsValue::from_str("wgpu: no adapter accepts this surface"))?;
            let info = adapter.get_info();
            let adapter_name = if info.name.trim().is_empty() {
                format!("{:?} adapter", info.backend)
            } else {
                info.name
            };
            let config = surface
                .get_default_config(&adapter, width, height)
                .ok_or_else(|| JsValue::from_str("wgpu: surface has no supported configuration"))?;
            // Linear HDR scene target for Bloom; fall back to 8-bit if the
            // adapter cannot render+sample RGBA16F.
            let scene_format = {
                let features = adapter
                    .get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
                if features.allowed_usages.contains(
                    wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                ) {
                    wgpu::TextureFormat::Rgba16Float
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                }
            };
            let (device, queue) = adapter
                .request_device(
                    &wgpu::DeviceDescriptor {
                        label: Some("pbr-device"),
                        required_features: wgpu::Features::empty(),
                        required_limits: wgpu::Limits::default(),
                        memory_hints: wgpu::MemoryHints::default(),
                    },
                    None,
                )
                .await
                .map_err(|error| JsValue::from_str(&format!("wgpu: request_device failed: {error}")))?;
            surface.configure(&device, &config);

            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("pbr-shader"),
                source: wgpu::ShaderSource::Wgsl(PBR_WGSL.into()),
            });

            let globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pbr-globals"),
                size: GLOBALS_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let objects = pbr::scene_objects();
            let object_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("pbr-objects"),
                contents: &padded_objects(&objects),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

            // Procedural albedo: 256² sRGB checker + grid.
            let albedo_data = pbr::procedural_albedo();
            let albedo_texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("pbr-albedo"),
                size: wgpu::Extent3d {
                    width: ALBEDO_SIZE,
                    height: ALBEDO_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &albedo_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &albedo_data,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(ALBEDO_SIZE * 4),
                    rows_per_image: Some(ALBEDO_SIZE),
                },
                wgpu::Extent3d {
                    width: ALBEDO_SIZE,
                    height: ALBEDO_SIZE,
                    depth_or_array_layers: 1,
                },
            );
            let albedo_view = albedo_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let albedo_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("pbr-albedo-sampler"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                address_mode_w: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });

            // Directional shadow map: 1024² depth, sampled with a comparison
            // sampler for 3×3 PCF.
            let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("pbr-shadow"),
                size: wgpu::Extent3d {
                    width: SHADOW_SIZE,
                    height: SHADOW_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let shadow_view = shadow_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("pbr-shadow-sampler"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Nearest,
                min_filter: wgpu::FilterMode::Nearest,
                compare: Some(wgpu::CompareFunction::LessEqual),
                ..Default::default()
            });

            let bind_group_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("pbr-bind-group-layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(GLOBALS_SIZE),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: true,
                                min_binding_size: wgpu::BufferSize::new(OBJECT_SIZE),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        ],
                });
            // The shadow map lives in its own bind group: the depth pass must
            // not bind the same texture it is writing (WebGPU disallows
            // RENDER_ATTACHMENT + TEXTURE_BINDING in one synchronization scope).
            let shadow_bind_group_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("pbr-shadow-bind-group-layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Depth,
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                            count: None,
                        },
                    ],
                });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("pbr-bind-group"),
                layout: &bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: globals_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &object_buffer,
                            offset: 0,
                            size: wgpu::BufferSize::new(OBJECT_SIZE),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&albedo_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&albedo_sampler),
                    },
                    ],
            });
            let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("pbr-shadow-bind-group"),
                layout: &shadow_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&shadow_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                    },
                ],
            });

            let attributes = wgpu::vertex_attr_array![
                0 => Float32x3,
                1 => Float32x3,
                2 => Float32x2
            ];
            let vertex_layout = wgpu::VertexBufferLayout {
                array_stride: Vertex::STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            };
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("pbr-pipeline-layout"),
                bind_group_layouts: &[&bind_group_layout, &shadow_bind_group_layout],
                push_constant_ranges: &[],
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("pbr-pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: std::slice::from_ref(&vertex_layout),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: scene_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    // The ground box reuses the unit cube; leaving culling off
                    // keeps the preview robust across generated winding.
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

            // Depth-only directional shadow pass: only group 0 (globals +
            // dynamic object uniforms); it must not bind the shadow map.
            let shadow_pipeline_layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("pbr-shadow-pipeline-layout"),
                    bind_group_layouts: &[&bind_group_layout],
                    push_constant_ranges: &[],
                });
            let shadow_pipeline =
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("pbr-shadow-pipeline"),
                    layout: Some(&shadow_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_shadow"),
                        compilation_options: Default::default(),
                        buffers: std::slice::from_ref(&vertex_layout),
                    },
                    fragment: None,
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: true,
                        depth_compare: wgpu::CompareFunction::Less,
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState {
                            constant: 2,
                            slope_scale: 2.0,
                            clamp: 0.0,
                        },
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    multiview: None,
                    cache: None,
                });

            // P4-5: Bloom post-processing (bright extract + separable blur + composite).
            let post_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("post-sampler"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            });
            let bloom_settings_buffer = device.create_buffer_init(
                &wgpu::util::BufferInitDescriptor {
                    label: Some("bloom-settings"),
                    contents: bytemuck::cast_slice(&[0.6f32, 1.0, 0.0, 0.0]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                },
            );
            let post_texture_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("post-texture-layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(16),
                            },
                            count: None,
                        },
                    ],
                });
            let composite_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("post-composite-layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(16),
                            },
                            count: None,
                        },
                    ],
                });

            let bright_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("bright-shader"),
                source: wgpu::ShaderSource::Wgsl(BRIGHT_WGSL.into()),
            });
            let blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("blur-shader"),
                source: wgpu::ShaderSource::Wgsl(BLUR_WGSL.into()),
            });
            let composite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("composite-shader"),
                source: wgpu::ShaderSource::Wgsl(COMPOSITE_WGSL.into()),
            });
            let post_pipeline_layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("post-pipeline-layout"),
                    bind_group_layouts: &[&post_texture_layout],
                    push_constant_ranges: &[],
                });
            let composite_pipeline_layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("composite-pipeline-layout"),
                    bind_group_layouts: &[&composite_layout],
                    push_constant_ranges: &[],
                });
            let post_target = |format: wgpu::TextureFormat| {
                [Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })]
            };
            let bright_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("bright-pipeline"),
                layout: Some(&post_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &bright_shader,
                    entry_point: Some("vs_fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &bright_shader,
                    entry_point: Some("fs_bright"),
                    compilation_options: Default::default(),
                    targets: &post_target(scene_format),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
            let blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("blur-pipeline"),
                layout: Some(&post_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &blur_shader,
                    entry_point: Some("vs_fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &blur_shader,
                    entry_point: Some("fs_blur"),
                    compilation_options: Default::default(),
                    targets: &post_target(scene_format),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
            let composite_pipeline =
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("composite-pipeline"),
                    layout: Some(&composite_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &composite_shader,
                        entry_point: Some("vs_fullscreen"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &composite_shader,
                        entry_point: Some("fs_composite"),
                        compilation_options: Default::default(),
                        targets: &post_target(config.format),
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview: None,
                    cache: None,
                });

            let (box_vertices, box_indices) = pbr::box_mesh();
            let (box_vertex_buffer, box_index_buffer) =
                mesh_buffers(&device, "box", &box_vertices, &box_indices);
            let (sphere_vertices, sphere_indices) = pbr::sphere_mesh(24, 32);
            let (sphere_vertex_buffer, sphere_index_buffer) =
                mesh_buffers(&device, "sphere", &sphere_vertices, &sphere_indices);

            let depth = depth_view(&device, width, height);
            let post = PostTargets::new(
                &device,
                scene_format,
                width,
                height,
                &post_texture_layout,
                &composite_layout,
                &bloom_settings_buffer,
                &post_sampler,
            );
            let object_offsets = (0..objects.len())
                .map(|index| index as u32 * OBJECT_STRIDE as u32)
                .collect();

            Ok(WebGpuPbr {
                instance,
                device,
                queue,
                surface,
                config,
                pipeline,
                shadow_pipeline,
                bind_group,
                shadow_bind_group,
                globals_buffer,
                box_vertices: box_vertex_buffer,
                box_indices: box_index_buffer,
                box_index_count: box_indices.len() as u32,
                sphere_vertices: sphere_vertex_buffer,
                sphere_indices: sphere_index_buffer,
                sphere_index_count: sphere_indices.len() as u32,
                depth,
                shadow_view,
                albedo_texture,
                shadow_texture,
                object_offsets,
                adapter_name,
                shadows_enabled: true,
                scene_format,
                post_sampler,
                post_texture_layout,
                composite_layout,
                bright_pipeline,
                blur_pipeline,
                composite_pipeline,
                bloom_settings_buffer,
                bloom_intensity: 1.0,
                bloom_threshold: 0.6,
                post,
            })
        }

        #[wasm_bindgen(getter, js_name = adapterName)]
        pub fn adapter_name(&self) -> String {
            self.adapter_name.clone()
        }

        #[wasm_bindgen(getter, js_name = format)]
        pub fn format(&self) -> String {
            format!("{:?}", self.config.format)
        }

        /// Number of submitted scene objects (ground + spheres).
        #[wasm_bindgen(getter, js_name = objectCount)]
        pub fn object_count(&self) -> u32 {
            self.object_offsets.len() as u32
        }

        /// Shadow-map resolution (square).
        #[wasm_bindgen(getter, js_name = shadowSize)]
        pub fn shadow_size(&self) -> u32 {
            SHADOW_SIZE
        }

        /// Procedural albedo texture resolution (square).
        #[wasm_bindgen(getter, js_name = textureSize)]
        pub fn texture_size(&self) -> u32 {
            ALBEDO_SIZE
        }

        #[wasm_bindgen(getter, js_name = shadowsEnabled)]
        pub fn shadows_enabled(&self) -> bool {
            self.shadows_enabled
        }

        /// Toggle the shadow term (keeps the shadow map allocated).
        #[wasm_bindgen(js_name = setShadowsEnabled)]
        pub fn set_shadows_enabled(&mut self, enabled: bool) -> bool {
            self.shadows_enabled = enabled;
            enabled
        }

        #[wasm_bindgen(getter, js_name = bloomIntensity)]
        pub fn bloom_intensity(&self) -> f32 {
            self.bloom_intensity
        }

        /// Bloom strength added by the composite pass (0..4).
        #[wasm_bindgen(js_name = setBloomIntensity)]
        pub fn set_bloom_intensity(&mut self, value: f32) -> f32 {
            self.bloom_intensity = value.clamp(0.0, 4.0);
            self.bloom_intensity
        }

        #[wasm_bindgen(getter, js_name = bloomThreshold)]
        pub fn bloom_threshold(&self) -> f32 {
            self.bloom_threshold
        }

        /// Bright-pass threshold in linear HDR (0..8).
        #[wasm_bindgen(js_name = setBloomThreshold)]
        pub fn set_bloom_threshold(&mut self, value: f32) -> f32 {
            self.bloom_threshold = value.clamp(0.0, 8.0);
            self.bloom_threshold
        }

        pub fn resize(&mut self, width: u32, height: u32) {
            let width = width.max(1);
            let height = height.max(1);
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.depth = depth_view(&self.device, width, height);
            self.post = PostTargets::new(
                &self.device,
                self.scene_format,
                width,
                height,
                &self.post_texture_layout,
                &self.composite_layout,
                &self.bloom_settings_buffer,
                &self.post_sampler,
            );
        }

        /// One fullscreen triangle pass in its own submit (see render stage notes).
        fn fullscreen_pass(
            &self,
            label: &str,
            view: &wgpu::TextureView,
            pipeline: &wgpu::RenderPipeline,
            bind_group: &wgpu::BindGroup,
        ) {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            self.queue.submit(std::iter::once(encoder.finish()));
        }

        /// Draw one PBR frame at `time_ms` (orbiting camera).
        pub fn render(&mut self, time_ms: f64) -> Result<(), JsValue> {
            let aspect = self.config.width as f32 / self.config.height.max(1) as f32;
            let globals: Globals = pbr::globals(time_ms, aspect, self.shadows_enabled);
            self.queue
                .write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));

            self.queue.write_buffer(
                &self.bloom_settings_buffer,
                0,
                bytemuck::cast_slice(&[
                    self.bloom_threshold,
                    self.bloom_intensity,
                    0.0,
                    0.0,
                ]),
            );

            let frame = self
                .surface
                .get_current_texture()
                .map_err(|error| JsValue::from_str(&format!("get_current_texture: {error:?}")))?;
            let view = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());

            // Every stage that writes a texture which a later stage samples is
            // submitted separately: WebGPU forbids RENDER_ATTACHMENT +
            // TEXTURE_BINDING for one texture in the same synchronization scope.
            //
            // 1) shadow map
            let mut shadow_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("pbr-shadow-encoder"),
                    });
            {
                let mut pass = shadow_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("pbr-shadow-pass"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.shadow_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.shadow_pipeline);
                pass.set_bind_group(0, &self.bind_group, &[0]);
                pass.set_vertex_buffer(0, self.box_vertices.slice(..));
                pass.set_index_buffer(self.box_indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.box_index_count, 0, 0..1);

                pass.set_vertex_buffer(0, self.sphere_vertices.slice(..));
                pass.set_index_buffer(self.sphere_indices.slice(..), wgpu::IndexFormat::Uint32);
                for offset in self.object_offsets.iter().skip(1) {
                    pass.set_bind_group(0, &self.bind_group, &[*offset]);
                    pass.draw_indexed(0..self.sphere_index_count, 0, 0..1);
                }
            }
            self.queue.submit(std::iter::once(shadow_encoder.finish()));

            // 2) PBR scene → linear HDR offscreen target
            let mut scene_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("pbr-scene-encoder"),
                    });
            {
                let mut pass = scene_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("pbr-scene-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.post.scene_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.018,
                                g: 0.022,
                                b: 0.032,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[0]);
                pass.set_bind_group(1, &self.shadow_bind_group, &[]);
                pass.set_vertex_buffer(0, self.box_vertices.slice(..));
                pass.set_index_buffer(self.box_indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.box_index_count, 0, 0..1);

                pass.set_vertex_buffer(0, self.sphere_vertices.slice(..));
                pass.set_index_buffer(self.sphere_indices.slice(..), wgpu::IndexFormat::Uint32);
                for offset in self.object_offsets.iter().skip(1) {
                    pass.set_bind_group(0, &self.bind_group, &[*offset]);
                    pass.draw_indexed(0..self.sphere_index_count, 0, 0..1);
                }
            }
            self.queue.submit(std::iter::once(scene_encoder.finish()));

            // 3) bright extract → half-res bloom target
            self.fullscreen_pass(
                "bright",
                &self.post.bright_view,
                &self.bright_pipeline,
                &self.post.bright_bind_group,
            );

            // 4) horizontal blur (bright → blur_a)
            self.fullscreen_pass(
                "blur-h",
                &self.post.blur_a_view,
                &self.blur_pipeline,
                &self.post.blur_h_bind_group,
            );

            // 5) vertical blur (blur_a → blur_b)
            self.fullscreen_pass(
                "blur-v",
                &self.post.blur_b_view,
                &self.blur_pipeline,
                &self.post.blur_v_bind_group,
            );

            // 6) composite + tone map + gamma to the swapchain
            let mut composite_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("post-composite-encoder"),
                    });
            {
                let mut pass = composite_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("post-composite-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.composite_pipeline);
                pass.set_bind_group(0, &self.post.composite_bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            self.queue.submit(std::iter::once(composite_encoder.finish()));
            frame.present();
            Ok(())
        }
    }

    // -----------------------------------------------------------------------
    // P4-6: compute particles — 100k states in storage buffers, ping-pong
    // compute, instanced quads with additive blending.
    // -----------------------------------------------------------------------

    use crate::particles::{
        self, CAMERA_SIZE, PARTICLE_COUNT, PARTICLE_STRIDE, SIM_SIZE, WORKGROUPS,
    };

    /// Browser handle for the compute-particle preview.
    #[wasm_bindgen]
    pub struct WebGpuParticles {
        #[allow(dead_code)]
        instance: wgpu::Instance,
        device: wgpu::Device,
        queue: wgpu::Queue,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        compute_pipeline: wgpu::ComputePipeline,
        render_pipeline: wgpu::RenderPipeline,
        sim_buffer: wgpu::Buffer,
        camera_buffer: wgpu::Buffer,
        buffers: [wgpu::Buffer; 2],
        compute_bind_groups: [wgpu::BindGroup; 2],
        render_bind_groups: [wgpu::BindGroup; 2],
        current: usize,
        count: u32,
        workgroups: u32,
        adapter_name: String,
    }

    #[wasm_bindgen]
    impl WebGpuParticles {
        #[wasm_bindgen(js_name = create)]
        pub async fn create(
            canvas: web_sys::HtmlCanvasElement,
            width: u32,
            height: u32,
        ) -> Result<WebGpuParticles, JsValue> {
            console_error_panic_hook::set_once();
            let width = width.max(1);
            let height = height.max(1);
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::all(),
                ..Default::default()
            });
            let surface = instance
                .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
                .map_err(|error| JsValue::from_str(&format!("wgpu surface: {error}")))?;
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                })
                .await
                .ok_or_else(|| JsValue::from_str("wgpu: no adapter accepts this surface"))?;
            let info = adapter.get_info();
            let adapter_name = if info.name.trim().is_empty() {
                format!("{:?} adapter", info.backend)
            } else {
                info.name
            };
            let config = surface
                .get_default_config(&adapter, width, height)
                .ok_or_else(|| JsValue::from_str("wgpu: surface has no supported configuration"))?;
            let (device, queue) = adapter
                .request_device(
                    &wgpu::DeviceDescriptor {
                        label: Some("particles-device"),
                        required_features: wgpu::Features::empty(),
                        required_limits: wgpu::Limits::default(),
                        memory_hints: wgpu::MemoryHints::default(),
                    },
                    None,
                )
                .await
                .map_err(|error| {
                    JsValue::from_str(&format!("wgpu: request_device failed: {error}"))
                })?;
            surface.configure(&device, &config);

            let sim_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("particles-sim"),
                size: SIM_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("particles-camera"),
                size: CAMERA_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });

            let initial = particles::initial_particles(PARTICLE_COUNT);
            let initial_bytes = bytemuck::cast_slice(&initial);
            let make_state = |label: &str| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: initial_bytes,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                })
            };
            let buffer_a = make_state("particles-a");
            let buffer_b = make_state("particles-b");

            let compute_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("particles-compute-shader"),
                source: wgpu::ShaderSource::Wgsl(particles::COMPUTE_WGSL.into()),
            });
            let render_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("particles-render-shader"),
                source: wgpu::ShaderSource::Wgsl(particles::PARTICLE_RENDER_WGSL.into()),
            });

            let compute_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("particles-compute-layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(SIM_SIZE),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: true },
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(PARTICLE_STRIDE),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: false },
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(PARTICLE_STRIDE),
                            },
                            count: None,
                        },
                    ],
                });
            let compute_pipeline_layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("particles-compute-pipeline-layout"),
                    bind_group_layouts: &[&compute_layout],
                    push_constant_ranges: &[],
                });
            let compute_pipeline =
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("particles-compute-pipeline"),
                    layout: Some(&compute_pipeline_layout),
                    module: &compute_shader,
                    entry_point: Some("simulate"),
                    compilation_options: Default::default(),
                    cache: None,
                });

            let make_compute_bind_group = |label: &str,
                                           source: &wgpu::Buffer,
                                           target: &wgpu::Buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &compute_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: sim_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: source.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: target.as_entire_binding(),
                        },
                    ],
                })
            };
            let compute_bind_groups = [
                make_compute_bind_group("particles-compute-a-b", &buffer_a, &buffer_b),
                make_compute_bind_group("particles-compute-b-a", &buffer_b, &buffer_a),
            ];

            let render_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("particles-render-layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::VERTEX,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(CAMERA_SIZE),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::VERTEX,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: true },
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(PARTICLE_STRIDE),
                            },
                            count: None,
                        },
                    ],
                });
            let render_pipeline_layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("particles-render-pipeline-layout"),
                    bind_group_layouts: &[&render_layout],
                    push_constant_ranges: &[],
                });
            let render_pipeline =
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("particles-render-pipeline"),
                    layout: Some(&render_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &render_shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &render_shader,
                        entry_point: Some("fs_main"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: config.format,
                            blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::SrcAlpha,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                },
                                alpha: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                },
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        // Billboard quads are generated in clip space, so no
                        // index buffer or vertex buffer is bound.
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview: None,
                    cache: None,
                });

            let make_render_bind_group =
                |label: &str, state: &wgpu::Buffer| {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(label),
                        layout: &render_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: camera_buffer.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: state.as_entire_binding(),
                            },
                        ],
                    })
                };
            let render_bind_groups = [
                make_render_bind_group("particles-render-a", &buffer_a),
                make_render_bind_group("particles-render-b", &buffer_b),
            ];

            Ok(WebGpuParticles {
                instance,
                device,
                queue,
                surface,
                config,
                compute_pipeline,
                render_pipeline,
                sim_buffer,
                camera_buffer,
                buffers: [buffer_a, buffer_b],
                compute_bind_groups,
                render_bind_groups,
                current: 0,
                count: PARTICLE_COUNT,
                workgroups: WORKGROUPS,
                adapter_name,
            })
        }

        #[wasm_bindgen(getter, js_name = adapterName)]
        pub fn adapter_name(&self) -> String {
            self.adapter_name.clone()
        }

        #[wasm_bindgen(getter, js_name = format)]
        pub fn format(&self) -> String {
            format!("{:?}", self.config.format)
        }

        #[wasm_bindgen(getter)]
        pub fn count(&self) -> u32 {
            self.count
        }

        /// `ceil(count / 64)` compute dispatches per frame.
        #[wasm_bindgen(getter)]
        pub fn workgroups(&self) -> u32 {
            self.workgroups
        }

        pub fn resize(&mut self, width: u32, height: u32) {
            self.config.width = width.max(1);
            self.config.height = height.max(1);
            self.surface.configure(&self.device, &self.config);
        }

        /// Re-upload the deterministic initial cloud into both ping-pong buffers.
        pub fn reset(&mut self) {
            let initial = particles::initial_particles(self.count);
            let bytes = bytemuck::cast_slice(&initial);
            self.queue.write_buffer(&self.buffers[0], 0, bytes);
            self.queue.write_buffer(&self.buffers[1], 0, bytes);
            self.current = 0;
        }

        /// One compute dispatch + one instanced draw.
        pub fn render(&mut self, time_ms: f64, dt_ms: f64) -> Result<(), JsValue> {
            let dt = (dt_ms / 1000.0).clamp(0.001, 0.05);
            let sim = particles::sim_params(dt as f32, (time_ms / 1000.0) as f32, self.count);
            self.queue
                .write_buffer(&self.sim_buffer, 0, bytemuck::bytes_of(&sim));
            let aspect = self.config.width as f32 / self.config.height.max(1) as f32;
            let camera = particles::particle_camera(time_ms, aspect);
            self.queue
                .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera));

            let next = 1 - self.current;
            let mut compute_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("particles-compute-encoder"),
                    });
            {
                let mut pass =
                    compute_encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("particles-compute-pass"),
                        timestamp_writes: None,
                    });
                pass.set_pipeline(&self.compute_pipeline);
                pass.set_bind_group(0, &self.compute_bind_groups[self.current], &[]);
                pass.dispatch_workgroups(self.workgroups, 1, 1);
            }
            // Separate submit: the render pass samples the storage buffer this
            // compute pass just wrote (WebGPU synchronization scope).
            self.queue.submit(std::iter::once(compute_encoder.finish()));
            self.current = next;

            let frame = self
                .surface
                .get_current_texture()
                .map_err(|error| JsValue::from_str(&format!("get_current_texture: {error:?}")))?;
            let view = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("particles-render-encoder"),
                });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("particles-render-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.006,
                                g: 0.008,
                                b: 0.016,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.render_pipeline);
                pass.set_bind_group(0, &self.render_bind_groups[self.current], &[]);
                pass.draw(0..6, 0..self.count);
            }
            self.queue.submit(std::iter::once(encoder.finish()));
            frame.present();
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Host-side tests: prove the API surface we depend on exists in wgpu 23
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_least_one_backend_is_enabled_for_this_target() {
        let features = GpuTriangle::enabled_backends();
        assert!(
            !features.is_empty(),
            "no wgpu backend feature enabled; Instance::new would panic"
        );
    }

    #[test]
    fn instance_constructs_without_panicking() {
        let instance = GpuTriangle::create_instance();
        let backends = instance.enumerate_adapters(wgpu::Backends::all()).len();
        // Not asserting a GPU exists (CI may be headless/soft), only that the
        // call path does not panic.
        let _ = backends;
    }

    #[test]
    fn triangle_data_layout_matches_the_shader() {
        assert_eq!(TRIANGLE_VERTICES.len(), 15, "3 vertices x (pos2 + color3)");
        assert_eq!(VERTEX_STRIDE, 20, "5 f32 per vertex");

        let vertex_count = TRIANGLE_VERTICES.len() * 4 / VERTEX_STRIDE as usize;
        assert_eq!(vertex_count, 3);

        for vertex in TRIANGLE_VERTICES.chunks_exact(5) {
            for channel in &vertex[2..5] {
                assert!(
                    (0.0..=1.0).contains(channel),
                    "colour channel {channel} out of range"
                );
            }
        }
        let c0 = &TRIANGLE_VERTICES[2..5];
        let c1 = &TRIANGLE_VERTICES[7..10];
        assert_ne!(c0, c1, "vertices must not share a colour");
    }

    #[test]
    fn triangle_is_wound_counter_clockwise() {
        // (0,0.62), (-0.6,-0.5), (0.6,-0.5) -> cross product z > 0
        let (ax, ay) = (TRIANGLE_VERTICES[0], TRIANGLE_VERTICES[1]);
        let (bx, by) = (TRIANGLE_VERTICES[5], TRIANGLE_VERTICES[6]);
        let (cx, cy) = (TRIANGLE_VERTICES[10], TRIANGLE_VERTICES[11]);
        let cross = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        assert!(cross > 0.0, "triangle must be CCW for back-face culling, cross={cross}");
    }

    #[test]
    fn wgsl_declares_the_entry_points_the_pipeline_requests() {
        assert!(TRIANGLE_WGSL.contains("@vertex"), "missing vertex stage");
        assert!(TRIANGLE_WGSL.contains("@fragment"), "missing fragment stage");
        assert!(TRIANGLE_WGSL.contains("fn vs_main"), "missing vs_main");
        assert!(TRIANGLE_WGSL.contains("fn fs_main"), "missing fs_main");
        assert!(
            TRIANGLE_WGSL.contains("@location(0) position"),
            "pipeline expects location 0 = position"
        );
        assert!(
            TRIANGLE_WGSL.contains("@location(1) color"),
            "pipeline expects location 1 = color"
        );
    }

    #[test]
    fn wgsl_braces_are_balanced() {
        let open = TRIANGLE_WGSL.matches('{').count();
        let close = TRIANGLE_WGSL.matches('}').count();
        assert_eq!(open, close, "unbalanced braces in WGSL");
    }
}
