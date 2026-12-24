//! # BoxEngine WASM
//!
//! BoxEngine 的 WebAssembly 绑定层。
//!
//! ## 概述
//!
//! `boxengine-wasm` 提供了 BoxEngine 的 WASM 绑定，包括：
//! - JavaScript API 绑定
//! - Canvas 初始化
//! - 渲染循环管理
//! - 事件处理
//! - 物理引擎集成
//!
//! ## 使用方式
//!
//! ```javascript
//! import { BoxEngine } from './boxengine_wasm.js';
//!
//! const engine = new BoxEngine('canvas3d');
//! engine.initialize();
//!
//! function animate() {
//!     engine.render();
//!     requestAnimationFrame(animate);
//! }
//! animate();
//! ```

use wasm_bindgen::prelude::*;
use web_sys::{window, HtmlCanvasElement, WebGlFramebuffer, console};
use std::collections::HashMap;
use boxengine_core::{
    ActionId, AnimationMixer, Clip, Degrees, EventMask, Interpolation, LoopMode, NodeEvent, NodeId,
    TrackBinding, TrackPath, MAX_COMPONENTS,
};
use boxengine_physics::{
    CharacterController, Collider, Joint, PhysicsWorld, RigidBody, TriggerEventKind,
};
mod webgl2;
mod animation_binding;
mod boundary;
mod object_store;
mod geometry;
mod material;
mod raycast;
mod gltf_scene;
mod instanced;
mod batched;
mod lod;
mod preprocess;
mod performance;
mod environment;
mod environment_gpu;
mod xr;
mod capabilities;
mod lut;
mod grading;
use animation_binding::{ParsedProperty, PropertyBinding, PropertyKind, PropertyRegistry};
use object_store::{LightKind, LightSpec, ObjectStore};
pub use webgl2::{
    cascade_shadow_matrices, checkerboard_pixels, cube_mesh, normal_matrix,
    point_shadow_view_projections, punctual_shadow_indices, scene_bounds, select_scene_lights,
    shadow_view_projection, sort_scene_instances, sort_transparent_instances,
    spot_shadow_view_projection,
    sphere_mesh, triangle_mesh, Aabb, CascadeShadows, Frustum, GlCapabilities, MeshData,
    SceneCamera, SceneInstance, SceneInstanceGroup, SceneLight, SceneLightKind, SceneMesh,
    SceneStats, StateStats, ToneMapping, XrStats,
    AoMode, OutputColorSpace, WebGl2Renderer, MAX_SCENE_LIGHTS, MAX_SHADOW_CASCADES,
    SHADOW_DISTANCE_DEFAULT,
};
pub use xr::{stereo_viewports, XrController, XrEye, XrFrame, XrOverlay, XrReticle, XrViewport};
pub use geometry::{
    apply_morph, capsule_mesh, compute_tangents, cone_mesh, cylinder_mesh, local_bounds, plane_mesh,
    recompute_normals, skin_vertices, torus_mesh, MorphTarget,
};
pub use material::{
    CacheStats, MaterialParams, MaterialSoA, ProgramCache, ProgramKey, ShadeModel,
};
pub use performance::{AdaptiveResolution, QualityPreset};
pub use boundary::{SceneGraph, build_chain, build_tree, FLOATS_PER_NODE, ROOT};

// 设置 panic hook
#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
    tracing_wasm::set_as_global_default();
}

/// BoxEngine WASM 接口
#[wasm_bindgen]
pub struct BoxEngineWasm {
    canvas_id: String,
    width: u32,
    height: u32,
    initialized: bool,
    objects: ObjectStore,
    frame_count: u64,
    fps: f64,
    last_time: f64,
    physics_world: Option<PhysicsWorld>,
    physics_bodies: HashMap<String, u64>,
    /// 角色控制器（P2-C6）；与 `character_object` 视觉对象同步。
    character: Option<CharacterController>,
    character_object: Option<String>,
    /// JS 侧关节句柄（u32）→ 物理世界关节 ID。
    joints: HashMap<u32, u64>,
    /// 物理世界关节 ID → JS 侧句柄。
    joint_handles: HashMap<u64, u32>,
    next_joint_handle: u32,
    /// 最近一次 `raycast` 命中的刚体 ID（P2-C7）。
    last_raycast_body: Option<u64>,
    /// Rust-owned WebGL2 renderer. None until `initialize()` succeeds.
    renderer: Option<WebGl2Renderer>,
    /// Which smoke demo to draw each frame ("triangle" | "lit-cube" | "textured-cube" | "scene").
    demo: String,
    /// Camera used by the `scene` path.
    camera: SceneCamera,
    /// Rebuilt from `objects` each frame in `scene` mode (allocation reused).
    scene_instances: Vec<SceneInstance>,
    /// Per-frame scratch for sorting the draw list (P3-6): cleared, refilled
    /// and sorted in place instead of allocating a fresh `Vec` every render.
    instance_scratch: Vec<(i32, SceneInstance)>,
    /// GPU-instanced groups (P3-1), one per `create_instanced` object.
    instance_groups: Vec<SceneInstanceGroup>,
    /// Object name → index into `instance_groups`.
    instance_index: HashMap<String, usize>,
    /// CPU-baked multi-geometry batches (P3-3), one per `create_batched_mesh`.
    batched_meshes: Vec<batched::BatchedMesh>,
    /// Batch name → index into `batched_meshes`.
    batched_index: HashMap<String, usize>,
    /// Next id handed out by `create_batched_mesh`.
    next_batched_id: u32,
    /// Why the most recent batch call failed (empty after success).
    last_batched_error: String,
    /// Static-frame fast path: revisions and filters used to build the last
    /// `scene_instances` snapshot. Rebuild only when one of these changes.
    scene_cache_valid: bool,
    scene_cache_graph_revision: u64,
    scene_cache_object_revision: u64,
    scene_cache_layers: u32,
    scene_cache_sorting: bool,
    /// Diagnostics: how many times the instance list was actually rebuilt.
    scene_rebuilds: u64,
    /// Bumped when CPU skinning/morph targets rewrite vertex buffers, so the
    /// shadow cache knows the casters changed even though transforms did not.
    deform_revision: u64,
    /// Wall time of the most recent instance rebuild (fast path included).
    last_rebuild_ms: f64,
    /// Next [`SceneInstanceGroup::id`] handed out.
    next_instance_id: u32,
    /// Why the most recent `set_instance_*` call returned `false`.
    last_instance_error: String,
    /// Distance LOD ladders, keyed by object name (P3-5).
    lod_levels: HashMap<String, Vec<lod::LodLevel>>,
    /// Why the most recent `add_lod_level` returned `false`.
    last_lod_error: String,
    /// Why the most recent environment call failed (P3-10).
    last_environment_error: String,
    /// Sort draws by (renderOrder, program, mesh) to minimise state switches
    /// (P3-7). `false` keeps plain renderOrder ordering for A/B runs.
    draw_sorting: bool,
    /// Rebuilt from light objects each frame in `scene` mode.
    scene_lights: Vec<SceneLight>,
    /// Draw counters from the latest `scene` frame.
    last_scene_stats: SceneStats,
    /// Set by [`Self::dispose`]; later `render()` calls are no-ops.
    disposed: bool,
    /// Bitmask of layers the camera renders (default: all layers).
    active_layers: u32,
    /// Last measured draw time in milliseconds (for the P0 spike report).
    last_draw_ms: f64,
    /// Name of the object hit by the most recent [`Self::raycast_scene`].
    last_raycast_name: Option<String>,
    /// How many glTF documents have been loaded (name prefixes).
    gltf_loads: u32,
    /// Clips + actions for glTF animations (P2-A4).
    animation: AnimationMixer,
    /// Mixer target id → engine object name.
    animation_targets: Vec<String>,
    /// Engine object name → mixer target id.
    animation_target_ids: HashMap<String, usize>,
    /// Interned runtime property channels (P2-B2).
    animation_properties: PropertyRegistry,
    /// Skinned object names, in load order.
    skinned_objects: Vec<String>,
    /// Morph-target object names, in load order (P2-A5).
    morphed_objects: Vec<String>,
    /// Draco-compressed primitives decoded across all loads (P2-A6).
    draco_primitives: u32,
    /// KTX2 / Basis images transcoded across all loads (P2-A7).
    ktx2_textures: u32,
    /// Meshopt bufferViews decoded across all loads (P2-A8).
    meshopt_views: u32,
    /// Non-blocking warnings from the last `boxscene_load` (P2-D1).
    last_boxscene_warnings: Vec<String>,
    /// Texture asset ids referenced by the last `boxscene_load` but not
    /// uploaded under that name yet (deduplicated, declaration order).
    last_boxscene_missing_textures: Vec<String>,
}

/// 物理对象数据
#[allow(dead_code)]
struct PhysicsObjectData {
    body_id: u64,
    collider_type: String,
    mass: f32,
    is_static: bool,
}

#[wasm_bindgen]
impl BoxEngineWasm {
    /// 创建新的引擎实例
    #[wasm_bindgen(constructor)]
    pub fn new(canvas_id: &str) -> Result<BoxEngineWasm, JsValue> {
        console::log_1(&format!("Creating BoxEngineWasm for canvas: {}", canvas_id).into());
        
        Ok(Self {
            canvas_id: canvas_id.to_string(),
            width: 800,
            height: 600,
            initialized: false,
            objects: ObjectStore::new(),
            frame_count: 0,
            fps: 0.0,
            last_time: 0.0,
            physics_world: None,
            physics_bodies: HashMap::new(),
            character: None,
            character_object: None,
            joints: HashMap::new(),
            joint_handles: HashMap::new(),
            next_joint_handle: 1,
            last_raycast_body: None,
            renderer: None,
            demo: String::new(),
            camera: SceneCamera::default(),
            scene_instances: Vec::new(),
            // Scratch for the per-frame draw sort (P3-6); grows once and is
            // reused for the lifetime of the engine.
            instance_scratch: Vec::with_capacity(1024),
            instance_groups: Vec::new(),
            instance_index: HashMap::new(),
            batched_meshes: Vec::new(),
            batched_index: HashMap::new(),
            next_batched_id: 1,
            last_batched_error: String::new(),
            scene_cache_valid: false,
            scene_cache_graph_revision: u64::MAX,
            scene_cache_object_revision: u64::MAX,
            scene_cache_layers: 0,
            scene_cache_sorting: false,
            scene_rebuilds: 0,
            deform_revision: 0,
            last_rebuild_ms: 0.0,
            next_instance_id: 1,
            last_instance_error: String::new(),
            lod_levels: HashMap::new(),
            last_lod_error: String::new(),
            last_environment_error: String::new(),
            draw_sorting: true,
            scene_lights: Vec::new(),
            last_scene_stats: SceneStats::default(),
            disposed: false,
            active_layers: u32::MAX,
            last_draw_ms: 0.0,
            last_raycast_name: None,
            gltf_loads: 0,
            animation: AnimationMixer::new(),
            animation_targets: Vec::new(),
            animation_target_ids: HashMap::new(),
            animation_properties: PropertyRegistry::default(),
            skinned_objects: Vec::new(),
            morphed_objects: Vec::new(),
            draco_primitives: 0,
            ktx2_textures: 0,
            meshopt_views: 0,
            last_boxscene_warnings: Vec::new(),
            last_boxscene_missing_textures: Vec::new(),
        })
    }
    
    /// 初始化引擎
    #[wasm_bindgen]
    pub fn initialize(&mut self) -> Result<(), JsValue> {
        console::log_1(&"Initializing BoxEngineWasm".into());
        
        // 获取 canvas 元素
        let document = window()
            .ok_or_else(|| JsValue::from_str("No window found"))?
            .document()
            .ok_or_else(|| JsValue::from_str("No document found"))?;
        
        let canvas = document
            .get_element_by_id(&self.canvas_id)
            .ok_or_else(|| JsValue::from_str(&format!("Canvas '{}' not found", self.canvas_id)))?
            .dyn_into::<HtmlCanvasElement>()
            .map_err(|_| JsValue::from_str("Element is not a canvas"))?;
        
        // 获取 canvas 尺寸
        self.width = canvas.width();
        self.height = canvas.height();

        // 创建 Rust WebGL2 渲染器（JS 侧不持有任何 GL 上下文）
        let renderer = WebGl2Renderer::new(canvas)?;
        self.width = renderer.width();
        self.height = renderer.height();
        self.renderer = Some(renderer);
        
        self.initialized = true;
        console::log_1(&format!("BoxEngineWasm initialized: {}x{}", self.width, self.height).into());
        
        Ok(())
    }

    /// 选择要绘制的 demo。
    ///
    /// 接受 `"triangle"`、`"lit-cube"`、`"textured-cube"`、`"scene"`；
    /// `"scene"` 会绘制 `objects` 中的真实对象（含物理体）。
    /// 空字符串表示只清屏。
    #[wasm_bindgen]
    pub fn set_demo(&mut self, demo: &str) {
        self.demo = demo.to_string();
    }

    /// 设置场景相机（位置与观察目标，世界坐标）。
    #[wasm_bindgen]
    pub fn set_camera(&mut self, x: f32, y: f32, z: f32, target_x: f32, target_y: f32, target_z: f32) {
        self.camera.position = [x, y, z];
        self.camera.target = [target_x, target_y, target_z];
    }

    /// 当前相机位置。
    #[wasm_bindgen]
    pub fn camera_position(&self) -> Vec<f32> {
        self.camera.position.to_vec()
    }

    /// 垂直视场角（度）。
    #[wasm_bindgen]
    pub fn set_camera_fov(&mut self, fov_degrees: f32) {
        self.camera.fov_degrees = fov_degrees.clamp(5.0, 170.0);
    }

    /// Set the clear colour (linear RGBA, 0..1).
    #[wasm_bindgen]
    pub fn set_clear_color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_clear_color([r, g, b, a]);
        }
    }

    /// Current clear colour (linear RGBA).
    #[wasm_bindgen]
    pub fn clear_color(&self) -> Vec<f32> {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.clear_color().to_vec())
            .unwrap_or_else(|| vec![0.043, 0.055, 0.086, 1.0])
    }

    /// Set the ambient term (linear RGB). Compat `AmbientLight`s are summed
    /// into this one uniform.
    #[wasm_bindgen]
    pub fn set_ambient_color(&mut self, r: f32, g: f32, b: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_ambient_color([r, g, b]);
        }
    }

    /// Current ambient term (linear RGB).
    #[wasm_bindgen]
    pub fn ambient_color(&self) -> Vec<f32> {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.ambient_color().to_vec())
            .unwrap_or_else(|| vec![0.16, 0.16, 0.16])
    }

    /// 最近一帧场景绘制统计：`[绘制数, 视锥剔除数, 实例数]`。
    #[wasm_bindgen]
    pub fn scene_stats(&self) -> Vec<u32> {
        vec![
            self.last_scene_stats.drawn as u32,
            self.last_scene_stats.culled as u32,
            self.last_scene_stats.instances as u32,
        ]
    }

    /// 最近一帧实例缓冲上传字节数（诊断；颜色变化不应重传矩阵）。
    #[wasm_bindgen]
    pub fn instance_upload_bytes(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.instance_upload_bytes().min(u32::MAX as usize) as u32)
            .unwrap_or(0)
    }

    /// 最近一帧参与透明混合的绘制数（普通实例 + 实例组，alpha < 1）。
    #[wasm_bindgen]
    pub fn transparent_draws(&self) -> u32 {
        self.last_scene_stats.transparent as u32
    }

    /// 分配 `bytes` 字节并立即释放，强制 wasm 线性内存增长（P1-A5 测试钩子）。
    ///
    /// wasm 线性内存只增不减：一旦增长，旧 `ArrayBuffer` 会被 detach，
    /// 任何长期持有的内存视图都会失效。引擎的每个跨边界数组都由
    /// wasm-bindgen `.slice()` 拷贝成独立 JS 数组，因此不受影响 ——
    /// 本函数就是让 e2e 测试能真实触发这次增长来验证该约定。
    #[wasm_bindgen]
    pub fn debug_grow_memory(&self, bytes: u32) -> u32 {
        let block = vec![0u8; bytes as usize];
        let len = block.len() as u32;
        std::hint::black_box(&block);
        len
    }

    /// 当前 demo 名称。
    #[wasm_bindgen]
    pub fn demo(&self) -> String {
        self.demo.clone()
    }

    /// 上一帧绘制耗时（毫秒），用于 Spike 报告与性能断言。
    #[wasm_bindgen]
    pub fn last_draw_ms(&self) -> f64 {
        self.last_draw_ms
    }

    /// 渲染器标识字符串（驱动上报的 renderer 名）。
    #[wasm_bindgen]
    pub fn renderer_name(&self) -> Result<String, JsValue> {
        self.renderer
            .as_ref()
            .map(|r| r.renderer_name())
            .ok_or_else(|| JsValue::from_str("renderer not initialized"))
    }
    
    /// 渲染一帧
    #[wasm_bindgen]
    pub fn render(&mut self, timestamp: f64) -> Result<(), JsValue> {
        if self.disposed {
            // Standard lifecycle contract (three.js / wgpu behave the same):
            // a pending requestAnimationFrame loop may still call in after
            // teardown, and that must not raise. `renderer_info()` stays all
            // zeros so tests can still observe the disposal.
            return Ok(());
        }
        if !self.initialized {
            return Err(JsValue::from_str("Engine not initialized"));
        }
        
        // 更新 FPS 计算
        self.frame_count += 1;
        let mut delta_secs = 0.0f32;
        if self.last_time > 0.0 {
            let delta = timestamp - self.last_time;
            if delta > 0.0 {
                self.fps = 1000.0 / delta;
                delta_secs = (delta / 1000.0) as f32;
            }
        }
        self.last_time = timestamp;

        // 真正的绘制：由 Rust 渲染器消费渲染状态，JS 不参与 GL 调用。
        let time_secs = (timestamp / 1000.0) as f32;
        if self.demo == "scene" {
            // P1-B4: only nodes registered for `beforeRender` enqueue an event.
            self.objects.graph_mut().dispatch_before_render();
            // P2-A4: advance clips and deform skinned meshes before the
            // instance list (and therefore culling bounds) is rebuilt.
            self.update_animation(delta_secs);
            // P3-3: bake dirty BatchedMeshes before the scene snapshot so a
            // mutation is visible in the same frame.
            self.flush_dirty_batches();
            self.rebuild_scene_instances();
        }
        let scene_revision = self
            .objects
            .graph()
            .revision()
            .wrapping_mul(31)
            .wrapping_add(self.objects.revision())
            .wrapping_mul(31)
            .wrapping_add(self.deform_revision);
        if let Some(renderer) = self.renderer.as_mut() {
            // P1-D7: skip drawing while the GL context is revoked; rebuild
            // automatically once the browser restores it.
            if !renderer.poll_context() {
                return Ok(());
            }
            let started = now_ms();
            if self.demo == "scene" {
                self.last_scene_stats =
                    renderer.draw_scene(
                        &self.scene_instances,
                        &self.instance_groups,
                        &self.scene_lights,
                        &self.camera,
                        scene_revision,
                        delta_secs,
                    );
            } else {
                renderer.draw(&self.demo, time_secs);
            }
            self.last_draw_ms = now_ms() - started;
            // P3-19: adapt the render scale from the real frame interval.
            if delta_secs > 0.0 {
                renderer.adapt_resolution(delta_secs * 1000.0);
            }
        }
        
        Ok(())
    }

    /// Call `makeXRCompatible()` on the Rust-owned WebGL2 context (P4-8).
    ///
    /// Returns the browser promise so JS can `await` it before constructing
    /// the `XRWebGLLayer` (which requires an XR-compatible context).
    #[wasm_bindgen(js_name = xrMakeCompatible)]
    pub fn xr_make_compatible(&self) -> Result<js_sys::Promise, JsValue> {
        let renderer = self
            .renderer
            .as_ref()
            .ok_or_else(|| JsValue::from_str("Engine not initialized"))?;
        renderer.make_xr_compatible()
    }

    /// Construct an `XRWebGLLayer` against the Rust-owned context (P4-8).
    ///
    /// The session and layer stay JS-owned; JS passes the layer back to
    /// [`Self::xr_render`], which reads `layer.framebuffer` in Rust.
    #[wasm_bindgen(js_name = xrCreateLayer)]
    pub fn xr_create_layer(&self, session: &JsValue, alpha: bool) -> Result<JsValue, JsValue> {
        let renderer = self
            .renderer
            .as_ref()
            .ok_or_else(|| JsValue::from_str("Engine not initialized"))?;
        renderer.create_xr_layer(session, alpha)
    }

    /// Render one WebXR frame (P4-8).
    ///
    /// `views` / `projections` are `16 × eye_count` column-major floats from
    /// `XRView.transform.inverse.matrix` / `XRView.projectionMatrix`;
    /// `viewports` is `4 × eye_count` from `XRWebGLLayer.getViewport(view)`;
    /// `controllers` is `20 × n` (grip matrix + handedness + select + pad).
    ///
    /// Returns `[eyes, draw_calls, instances]` for the HUD and tests.
    #[wasm_bindgen(js_name = xrRender)]
    pub fn xr_render(
        &mut self,
        layer: &JsValue,
        framebuffer_width: u32,
        framebuffer_height: u32,
        views: &[f32],
        projections: &[f32],
        viewports: &[i32],
        controllers: &[f32],
        timestamp: f64,
    ) -> Result<Vec<u32>, JsValue> {
        self.xr_render_frame(
            layer,
            framebuffer_width,
            framebuffer_height,
            views,
            projections,
            viewports,
            controllers,
            &[],
            false,
            timestamp,
        )
    }

    /// Render one WebXR AR frame (P4-9).
    ///
    /// Same inputs as [`Self::xr_render`] plus `reticle`, the 16 column-major
    /// floats of `XRHitTestResult.getPose(refSpace).transform.matrix` (empty
    /// when no surface was hit). The layer is cleared with alpha 0 so the
    /// camera passthrough shows through; the Rust renderer draws the hit-test
    /// ring and centre dot in addition to the scene and any controllers.
    #[wasm_bindgen(js_name = xrRenderAr)]
    pub fn xr_render_ar(
        &mut self,
        layer: &JsValue,
        framebuffer_width: u32,
        framebuffer_height: u32,
        views: &[f32],
        projections: &[f32],
        viewports: &[i32],
        controllers: &[f32],
        reticle: &[f32],
        timestamp: f64,
    ) -> Result<Vec<u32>, JsValue> {
        self.xr_render_frame(
            layer,
            framebuffer_width,
            framebuffer_height,
            views,
            projections,
            viewports,
            controllers,
            reticle,
            true,
            timestamp,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn xr_render_frame(
        &mut self,
        layer: &JsValue,
        framebuffer_width: u32,
        framebuffer_height: u32,
        views: &[f32],
        projections: &[f32],
        viewports: &[i32],
        controllers: &[f32],
        reticle: &[f32],
        transparent: bool,
        timestamp: f64,
    ) -> Result<Vec<u32>, JsValue> {
        if self.disposed {
            return Ok(vec![0, 0, 0, 0, 0]);
        }
        if !self.initialized {
            return Err(JsValue::from_str("Engine not initialized"));
        }

        let frame = XrFrame::from_arrays(views, projections, viewports, controllers)
            .map_err(|error| JsValue::from_str(&error))?;
        let reticle = XrReticle::from_array(reticle)
            .map_err(|error| JsValue::from_str(&error))?;
        let (framebuffer_width, framebuffer_height) =
            (framebuffer_width.max(1) as i32, framebuffer_height.max(1) as i32);
        for eye in &frame.eyes {
            let viewport = eye.viewport;
            if viewport.x + viewport.width > framebuffer_width
                || viewport.y + viewport.height > framebuffer_height
            {
                return Err(JsValue::from_str(&format!(
                    "XR viewport ({}, {}, {}, {}) exceeds the {}×{} framebuffer",
                    viewport.x,
                    viewport.y,
                    viewport.width,
                    viewport.height,
                    framebuffer_width,
                    framebuffer_height
                )));
            }
        }

        // Same frame-bookkeeping contract as `render()`.
        self.frame_count += 1;
        let mut delta_secs = 0.0f32;
        if self.last_time > 0.0 {
            let delta = timestamp - self.last_time;
            if delta > 0.0 {
                self.fps = 1000.0 / delta;
                delta_secs = (delta / 1000.0) as f32;
            }
        }
        self.last_time = timestamp;

        // The viewer pose is the camera for LOD, lighting and animation.
        if let Some(camera) = frame.camera() {
            self.camera = camera;
        }
        self.objects.graph_mut().dispatch_before_render();
        self.update_animation(delta_secs);
        self.flush_dirty_batches();
        self.rebuild_scene_instances();

        let framebuffer = xr_framebuffer(layer)?;
        let renderer = self
            .renderer
            .as_mut()
            .ok_or_else(|| JsValue::from_str("Engine not initialized"))?;
        let started = now_ms();
        let stats = renderer.draw_xr(
            framebuffer.as_ref(),
            &frame,
            reticle.as_ref(),
            transparent,
            &self.scene_instances,
            &self.instance_groups,
            &self.scene_lights,
            delta_secs,
        );
        self.last_draw_ms = now_ms() - started;
        self.last_scene_stats = SceneStats {
            drawn: stats.draws,
            culled: 0,
            instances: stats.instances,
            transparent: stats.transparent,
        };

        Ok(vec![
            stats.eyes as u32,
            stats.draws as u32,
            stats.instances as u32,
            stats.transparent as u32,
            stats.culled as u32,
        ])
    }

    /// Restore the default framebuffer/viewport after an XR session (P4-8).
    #[wasm_bindgen(js_name = xrEnd)]
    pub fn xr_end(&mut self) {
        if let Some(renderer) = self.renderer.as_ref() {
            renderer.finish_xr();
        }
    }

    /// 调整渲染尺寸
    #[wasm_bindgen]
    pub fn resize(&mut self, width: u32, height: u32) {        self.width = width;
        self.height = height;
        
        // 更新 canvas 尺寸
        if let Some(window) = window() {
            if let Some(document) = window.document() {
                if let Some(element) = document.get_element_by_id(&self.canvas_id) {
                    if let Ok(canvas) = element.dyn_into::<HtmlCanvasElement>() {
                        canvas.set_width(width);
                        canvas.set_height(height);
                    }
                }
            }
        }

        // 同步 Rust 渲染器视口
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize();
            self.width = renderer.width();
            self.height = renderer.height();
        }
        
        console::log_1(&format!("Resized to {}x{}", width, height).into());
    }
    
    /// 创建网格对象
    #[wasm_bindgen]
    pub fn create_mesh(&mut self, name: &str, mesh_type: &str) -> u32 {
        // Replacing a batched-mesh backing object must not leave a stale CPU
        // batch that would later re-bind the object to a rebuilt mesh.
        self.drop_batched_mesh(name);
        let id = self.objects.create(name, mesh_type, [1.0, 1.0, 1.0, 1.0]);
        console::log_1(&format!("Created {} mesh: {} (id: {})", mesh_type, name, id).into());
        id
    }
    
    /// 设置对象位置（父坐标系）
    #[wasm_bindgen]
    pub fn set_position(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects
            .graph_mut()
            .set_position(node, glam::Vec3::new(x, y, z))
            .is_ok()
    }
    
    /// 获取对象位置（父坐标系）
    #[wasm_bindgen]
    pub fn get_position(&self, name: &str) -> Option<Vec<f32>> {
        let node = self.objects.node(name)?;
        self.objects
            .graph()
            .position(node)
            .map(|p| vec![p.x, p.y, p.z])
    }

    /// 获取对象在**世界坐标系**中的位置（层级变换之后）。
    #[wasm_bindgen]
    pub fn get_world_position(&self, name: &str) -> Option<Vec<f32>> {
        let node = self.objects.node(name)?;
        self.objects
            .graph()
            .world_position(node)
            .map(|p| vec![p.x, p.y, p.z])
    }

    /// 设置父子关系。`parent` 为空字符串表示把对象放回根层级。
    ///
    /// 返回 `false` 表示任一对象不存在，或该操作会形成环。
    #[wasm_bindgen]
    pub fn set_parent(&mut self, child: &str, parent: &str) -> bool {
        let (Some(child_node), parent_node) = (
            self.objects.node(child),
            if parent.is_empty() {
                None
            } else {
                self.objects.node(parent)
            },
        ) else {
            return false;
        };
        if !parent.is_empty() && parent_node.is_none() {
            return false;
        }
        self.objects
            .graph_mut()
            .set_parent(child_node, parent_node)
            .is_ok()
    }
    
    /// 设置对象旋转（XYZ 欧拉角，**弧度**）
    #[wasm_bindgen]
    pub fn set_rotation(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects.graph_mut().set_euler_xyz(node, [x, y, z]).is_ok()
    }

    /// 设置对象旋转（XYZ 欧拉角，**角度**）。边界处转换为内部弧度。
    #[wasm_bindgen]
    pub fn set_rotation_degrees(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        self.set_rotation(
            name,
            Degrees(x).to_radians().0,
            Degrees(y).to_radians().0,
            Degrees(z).to_radians().0,
        )
    }
    
    /// 获取对象旋转（XYZ 欧拉角，**弧度**）
    #[wasm_bindgen]
    pub fn get_rotation(&self, name: &str) -> Option<Vec<f32>> {
        let node = self.objects.node(name)?;
        self.objects.graph().node(node).map(|n| n.euler_xyz().to_vec())
    }

    /// 获取对象旋转（XYZ 欧拉角，**角度**）。
    #[wasm_bindgen]
    pub fn get_rotation_degrees(&self, name: &str) -> Option<Vec<f32>> {
        self.get_rotation(name).map(|rotation| {
            rotation
                .into_iter()
                .map(|radians| boxengine_core::Radians(radians).to_degrees().0)
                .collect()
        })
    }
    
    /// 设置对象缩放
    #[wasm_bindgen]
    pub fn set_scale(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects
            .graph_mut()
            .set_scale(node, glam::Vec3::new(x, y, z))
            .is_ok()
    }
    
    /// 获取对象缩放
    #[wasm_bindgen]
    pub fn get_scale(&self, name: &str) -> Option<Vec<f32>> {
        let node = self.objects.node(name)?;
        self.objects
            .graph()
            .node(node)
            .map(|n| n.scale().to_array().to_vec())
    }
    
    /// 设置对象颜色
    #[wasm_bindgen]
    pub fn set_color(&mut self, name: &str, r: f32, g: f32, b: f32, a: f32) -> bool {
        if let Some(obj) = self.objects.get_mut(name) {
            obj.color = [r, g, b, a];
            true
        } else {
            false
        }
    }
    
    /// 获取对象颜色
    #[wasm_bindgen]
    pub fn get_color(&self, name: &str) -> Option<Vec<f32>> {
        self.objects.get(name).map(|obj| obj.color.to_vec())
    }

    /// 设置对象透明度（0 = 完全透明，1 = 不透明）。
    ///
    /// 透明对象在所有不透明对象之后按相机距离**从远到近**绘制，开启
    /// `SRC_ALPHA / ONE_MINUS_SRC_ALPHA` 混合并关闭深度写入；透明对象不投射
    /// 阴影，也不进入 SSAO/DOF 深度预通道。颜色 alpha 与 `set_color` 的第四
    /// 个参数是同一份数据。
    #[wasm_bindgen]
    pub fn set_opacity(&mut self, name: &str, alpha: f32) -> bool {
        if let Some(obj) = self.objects.get_mut(name) {
            obj.color[3] = alpha.clamp(0.0, 1.0);
            true
        } else {
            false
        }
    }

    /// 读取对象透明度；对象不存在时返回 `None`。
    #[wasm_bindgen]
    pub fn opacity(&self, name: &str) -> Option<f32> {
        self.objects.get(name).map(|obj| obj.color[3])
    }

    /// 设置 alpha test / cutout 阈值（three.js `material.alphaTest`）。
    ///
    /// `0` 保持混合路径；`> 0` 丢弃 alpha 低于阈值的片元，对象走不透明
    /// 路径（写深度、投射 cutout 阴影）。对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn set_alpha_cutoff(&mut self, name: &str, cutoff: f32) -> bool {
        if let Some(obj) = self.objects.get_mut(name) {
            obj.alpha_cutoff = cutoff.clamp(0.0, 1.0);
            true
        } else {
            false
        }
    }

    /// 读取 alpha test 阈值；对象不存在时返回 `None`。
    ///
    /// glTF `OPAQUE` 使用内部负值哨兵强制 alpha=1，对外报告为 `0`。
    #[wasm_bindgen]
    pub fn alpha_cutoff(&self, name: &str) -> Option<f32> {
        self.objects
            .get(name)
            .map(|obj| obj.alpha_cutoff.max(0.0))
    }

    /// 设置基础色贴图的 UV 变换（three.js `texture.repeat` / `texture.offset`）。
    ///
    /// 顶点着色器采样前计算 `uv * (repeat_x, repeat_y) + (offset_x, offset_y)`；
    /// 阴影、SSAO/DOF 深度预通道和 XR 路径使用同一变换，因此 cutout 阴影与
    /// 颜色通道始终对齐。默认值为 `(1, 1, 0, 0)`。对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn set_uv_transform(
        &mut self,
        name: &str,
        repeat_x: f32,
        repeat_y: f32,
        offset_x: f32,
        offset_y: f32,
    ) -> bool {
        let Some(obj) = self.objects.get_mut(name) else {
            return false;
        };
        obj.uv_transform = [
            finite_or(repeat_x, 1.0),
            finite_or(repeat_y, 1.0),
            finite_or(offset_x, 0.0),
            finite_or(offset_y, 0.0),
        ];
        true
    }

    /// 读取 UV 变换（`[repeat_x, repeat_y, offset_x, offset_y]`）。
    ///
    /// 对象不存在时返回 `None`。
    #[wasm_bindgen]
    pub fn uv_transform(&self, name: &str) -> Option<Vec<f32>> {
        self.objects.get(name).map(|obj| obj.uv_transform.to_vec())
    }

    /// 设置基础色贴图的 UV 旋转（three.js `texture.rotation` / `texture.center`）。
    ///
    /// `rotation` 为弧度，围绕 `(center_x, center_y)` 逆时针旋转，顺序与
    /// three.js 一致：先绕中心旋转、再乘 `repeat`、最后加 `offset`。默认
    /// 旋转为 0、中心为 `(0, 0)`。阴影、深度预通道和 XR 使用同一变换，
    /// 因此 cutout 阴影与颜色通道始终对齐。非有限值回退到默认值。
    /// 对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn set_uv_rotation(
        &mut self,
        name: &str,
        rotation: f32,
        center_x: f32,
        center_y: f32,
    ) -> bool {
        let Some(obj) = self.objects.get_mut(name) else {
            return false;
        };
        obj.uv_rotation = uv_rotation_uniform(rotation, center_x, center_y);
        true
    }

    /// 读取 UV 旋转（`[cos(rotation), sin(rotation), center_x, center_y]`）。
    ///
    /// 对象不存在时返回 `None`。
    #[wasm_bindgen]
    pub fn uv_rotation(&self, name: &str) -> Option<Vec<f32>> {
        self.objects.get(name).map(|obj| obj.uv_rotation.to_vec())
    }

    /// 设置对象是否投射阴影（three.js `castShadow`）。
    ///
    /// 关闭只影响阴影贴图，对象仍正常绘制。对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn set_cast_shadows(&mut self, name: &str, enabled: bool) -> bool {
        if let Some(obj) = self.objects.get_mut(name) {
            obj.cast_shadows = enabled;
            true
        } else {
            false
        }
    }

    /// 读取对象的投射阴影开关；对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn cast_shadows(&self, name: &str) -> bool {
        self.objects
            .get(name)
            .map(|obj| obj.cast_shadows)
            .unwrap_or(false)
    }

    /// 开启/关闭透明对象的**内部三角形排序**（逐视图远→近）。
    ///
    /// 透明对象原先只按对象包围体中心排序；一个网格内部的三角形仍按索引
    /// 顺序绘制，自相交/多层透明面片会出现混合顺序错误。开启后，渲染器在
    /// 每个透明 draw 前按视空间三角形质心重排索引并上传动态 EBO。
    ///
    /// 仅对普通对象生效；GPU 实例组一次 draw 覆盖多个实例，无法为每个实例
    /// 维护不同索引顺序，因此忽略该开关。网格超过 20 000 个三角形或使用
    /// 蒙皮/morph 变形时回退到索引顺序（诊断计数见 `state_stats`）。
    /// 对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn set_transparent_triangle_sort(&mut self, name: &str, enabled: bool) -> bool {
        if let Some(obj) = self.objects.get_mut(name) {
            obj.triangle_sort = enabled;
            self.invalidate_scene_cache();
            true
        } else {
            false
        }
    }

    /// 读取透明三角形排序开关；对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn transparent_triangle_sort(&self, name: &str) -> bool {
        self.objects
            .get(name)
            .map(|obj| obj.triangle_sort)
            .unwrap_or(false)
    }
    
    /// 设置对象可见性
    #[wasm_bindgen]
    pub fn set_visible(&mut self, name: &str, visible: bool) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects.graph_mut().set_visible(node, visible).is_ok()
    }
    
    /// 检查对象是否可见
    #[wasm_bindgen]
    pub fn is_visible(&self, name: &str) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects
            .graph()
            .node(node)
            .map(|n| n.meta().visible)
            .unwrap_or(false)
    }
    
    /// 检查对象是否存在
    #[wasm_bindgen]
    pub fn has_object(&self, name: &str) -> bool {
        self.objects.contains_key(name)
    }

    // ========== 场景图渲染标志（P1-B3） ==========

    /// 设置对象所属图层位掩码（默认 `1`，即第 0 层）。
    #[wasm_bindgen]
    pub fn set_layers(&mut self, name: &str, layers: u32) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects.graph_mut().set_layers(node, layers).is_ok()
    }

    /// 对象图层位掩码；对象不存在时返回 0。
    #[wasm_bindgen]
    pub fn layers(&self, name: &str) -> u32 {
        self.objects
            .node(name)
            .and_then(|n| self.objects.graph().node(n))
            .map(|n| n.meta().layers)
            .unwrap_or(0)
    }

    /// 相机渲染的图层掩码（默认 `0xFFFFFFFF`，全部层）。
    #[wasm_bindgen]
    pub fn set_active_layers(&mut self, layers: u32) {
        self.active_layers = layers;
    }

    /// 当前相机图层掩码。
    #[wasm_bindgen]
    pub fn active_layers(&self) -> u32 {
        self.active_layers
    }

    /// 设置绘制顺序（稳定排序，越大越晚绘制）。
    #[wasm_bindgen]
    pub fn set_render_order(&mut self, name: &str, order: i32) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects.graph_mut().set_render_order(node, order).is_ok()
    }

    /// 绘制顺序；对象不存在时返回 0。
    #[wasm_bindgen]
    pub fn render_order(&self, name: &str) -> i32 {
        self.objects
            .node(name)
            .and_then(|n| self.objects.graph().node(n))
            .map(|n| n.meta().render_order)
            .unwrap_or(0)
    }

    /// 设置是否参与视锥剔除（`false` = 永远绘制）。
    #[wasm_bindgen]
    pub fn set_frustum_culled(&mut self, name: &str, culled: bool) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects
            .graph_mut()
            .set_frustum_culled(node, culled)
            .is_ok()
    }

    /// 是否参与视锥剔除；对象不存在时返回 `false`。
    #[wasm_bindgen]
    pub fn frustum_culled(&self, name: &str) -> bool {
        self.objects
            .node(name)
            .and_then(|n| self.objects.graph().node(n))
            .map(|n| n.meta().frustum_culled)
            .unwrap_or(false)
    }

    // ========== 节点事件（P1-B4） ==========

    /// 注册对象的节点事件监听掩码：`1`=added（对象作为父级时），
    /// `2`=removed，`4`=beforeRender。
    #[wasm_bindgen]
    pub fn set_node_listeners(&mut self, name: &str, mask: u32) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        self.objects
            .graph_mut()
            .set_listeners(node, EventMask::from_bits(mask as u8))
            .is_ok()
    }

    /// 对象的节点事件监听掩码；对象不存在时返回 0。
    #[wasm_bindgen]
    pub fn node_listeners(&self, name: &str) -> u32 {
        self.objects
            .node(name)
            .and_then(|n| self.objects.graph().node(n))
            .map(|n| n.listeners().bits() as u32)
            .unwrap_or(0)
    }

    /// 取出并清空待处理的节点事件。每项是一个字符串：
    /// `"added:<父名>:<子名>"`、`"removed:<名>"`、`"beforeRender:<名>"`。
    #[wasm_bindgen]
    pub fn drain_node_events(&mut self) -> Vec<String> {
        let events = self.objects.graph_mut().drain_events();

        let mut out = Vec::with_capacity(events.len());
        for event in events {
            match event {
                NodeEvent::Added { parent, child } => {
                    let parent_name = self.name_of_node(parent);
                    let child_name = self.name_of_node(child);
                    out.push(format!("added:{parent_name}:{child_name}"));
                }
                NodeEvent::Removed(_) => {
                    // The object is already gone from the store, so the name
                    // was captured at removal time.
                    let name = self.objects.take_removed_name().unwrap_or_else(|| "?".into());
                    out.push(format!("removed:{name}"));
                }
                NodeEvent::BeforeRender(node) => {
                    let name = self.name_of_node(node);
                    out.push(format!("beforeRender:{name}"));
                }
            }
        }
        out
    }
    
    // ========== 光源（P1-D4） ==========

    /// 创建光源对象（不绘制网格）。
    ///
    /// `kind` 接受 `"directional"` / `"point"` / `"spot"` / `"hemisphere"`，
    /// 未知类型返回 0。光源的位置取自场景图节点的世界变换，颜色取自
    /// `set_color`，强度/范围/锥角用下面的 `set_light_*` 配置。
    #[wasm_bindgen]
    pub fn create_light(&mut self, name: &str, kind: &str) -> u32 {
        let Some(kind) = LightKind::parse(kind) else {
            return 0;
        };
        let spec = LightSpec {
            kind,
            ..LightSpec::default()
        };
        self.drop_batched_mesh(name);
        self.objects.create_light(name, spec, [1.0, 1.0, 1.0, 1.0])
    }

    /// 对象是否是光源。
    #[wasm_bindgen]
    pub fn is_light(&self, name: &str) -> bool {
        self.objects.get(name).and_then(|o| o.light).is_some()
    }

    /// 设置光源强度（乘到颜色上）。非光源返回 `false`。
    #[wasm_bindgen]
    pub fn set_light_intensity(&mut self, name: &str, intensity: f32) -> bool {
        self.update_light(name, |spec| spec.intensity = intensity.max(0.0))
    }

    /// 光源强度；非光源返回 `None`。
    #[wasm_bindgen]
    pub fn light_intensity(&self, name: &str) -> Option<f32> {
        self.objects
            .get(name)
            .and_then(|o| o.light)
            .map(|spec| spec.intensity)
    }

    /// 设置点光/聚光的衰减范围（世界单位；`0` = 仅平方衰减）。
    #[wasm_bindgen]
    pub fn set_light_range(&mut self, name: &str, range: f32) -> bool {
        self.update_light(name, |spec| spec.range = range.max(0.0))
    }

    /// 点光/聚光的衰减范围；非光源返回 `None`。
    #[wasm_bindgen]
    pub fn light_range(&self, name: &str) -> Option<f32> {
        self.objects
            .get(name)
            .and_then(|o| o.light)
            .map(|spec| spec.range)
    }

    /// 设置聚光灯锥角（**角度**），内锥 ≤ 外锥。
    #[wasm_bindgen]
    pub fn set_light_cone_degrees(&mut self, name: &str, inner_deg: f32, outer_deg: f32) -> bool {
        let inner = Degrees(inner_deg.clamp(0.0, 89.9)).to_radians().0;
        let outer = Degrees(outer_deg.clamp(inner_deg.max(0.1), 90.0)).to_radians().0;
        self.update_light(name, |spec| {
            spec.inner_rad = inner;
            spec.outer_rad = outer.max(inner);
        })
    }

    /// 设置光源在**自身局部空间**的照射方向（会被节点的世界旋转带着转）。
    #[wasm_bindgen]
    pub fn set_light_direction(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        let length = (x * x + y * y + z * z).sqrt();
        if length < 1e-6 {
            return false;
        }
        self.update_light(name, |spec| {
            spec.local_direction = [x / length, y / length, z / length];
        })
    }

    /// 设置半球光的地面颜色（天空色用 `set_color`）。
    #[wasm_bindgen]
    pub fn set_light_ground(&mut self, name: &str, r: f32, g: f32, b: f32) -> bool {
        self.update_light(name, |spec| spec.ground = [r, g, b])
    }

    /// 当前帧的光源数量（`scene` 模式下每帧重建）。
    #[wasm_bindgen]
    pub fn light_count(&self) -> u32 {
        self.scene_lights.len() as u32
    }

    // ========== 材质（P1-C5/C6） ==========

    /// 设置对象的着色模型：`"basic"` / `"lambert"` / `"phong"` / `"standard"`。
    ///
    /// 每种着色模型对应一个编译好的 shader 程序；切换会命中或触发一次
    /// 编译，之后由 [`Self::shader_program_count`] 可见缓存增长。
    #[wasm_bindgen]
    pub fn set_material(&mut self, name: &str, shade: &str) -> bool {
        let Some(shade) = ShadeModel::parse(shade) else {
            return false;
        };
        let Some(obj) = self.objects.get_mut(name) else {
            return false;
        };
        obj.material.shade = shade;
        true
    }

    /// 对象的着色模型名称；对象不存在返回 `None`。
    #[wasm_bindgen]
    pub fn material(&self, name: &str) -> Option<String> {
        self.objects
            .get(name)
            .map(|obj| obj.material.shade.as_str().to_string())
    }

    /// 设置材质粗糙度（`0..1`，仅 `standard` 用；内部下限 0.045 防 NaN）。
    #[wasm_bindgen]
    pub fn set_material_roughness(&mut self, name: &str, roughness: f32) -> bool {
        let Some(obj) = self.objects.get_mut(name) else {
            return false;
        };
        obj.material.roughness = roughness.clamp(0.0, 1.0);
        true
    }

    /// 材质粗糙度；对象不存在返回 `None`。
    #[wasm_bindgen]
    pub fn material_roughness(&self, name: &str) -> Option<f32> {
        self.objects.get(name).map(|obj| obj.material.roughness)
    }

    /// 材质自发光 RGB；对象不存在返回 `None`。
    #[wasm_bindgen]
    pub fn material_emissive(&self, name: &str) -> Option<Vec<f32>> {
        self.objects
            .get(name)
            .map(|obj| obj.material.emissive.to_vec())
    }

    /// 设置材质金属度（`0..1`，仅 `standard` 用）。
    #[wasm_bindgen]
    pub fn set_material_metallic(&mut self, name: &str, metallic: f32) -> bool {
        let Some(obj) = self.objects.get_mut(name) else {
            return false;
        };
        obj.material.metallic = metallic.clamp(0.0, 1.0);
        true
    }

    /// 设置 Blinn-Phong 高光指数（仅 `phong` 用）。
    #[wasm_bindgen]
    pub fn set_material_shininess(&mut self, name: &str, shininess: f32) -> bool {
        let Some(obj) = self.objects.get_mut(name) else {
            return false;
        };
        obj.material.shininess = shininess.clamp(1.0, 512.0);
        true
    }

    /// 已编译的 shader 程序数量。
    #[wasm_bindgen]
    pub fn shader_program_count(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|r| r.shader_stats().0 as u32)
            .unwrap_or(0)
    }

    /// shader 缓存统计 `[命中, 未命中]`。
    #[wasm_bindgen]
    pub fn shader_cache_stats(&self) -> Vec<u32> {
        self.renderer
            .as_ref()
            .map(|r| {
                let (_, stats) = r.shader_stats();
                vec![stats.hits, stats.misses]
            })
            .unwrap_or_else(|| vec![0, 0])
    }

    /// 开启/关闭方向光阴影（P1-D5）。
    ///
    /// 返回 `false` 表示浏览器不支持深度纹理，阴影无法启用。
    /// 关闭时不进行阴影通道，也不编译采样阴影的 shader 变体。
    #[wasm_bindgen]
    pub fn set_shadows_enabled(&mut self, enabled: bool) -> bool {
        match self.renderer.as_mut() {
            Some(renderer) => renderer.set_shadows_enabled(enabled),
            None => false,
        }
    }

    /// 阴影当前是否生效。
    #[wasm_bindgen]
    pub fn shadows_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.shadows_enabled())
            .unwrap_or(false)
    }

    /// 级联阴影在分割边界附近的混合（默认开启）。
    #[wasm_bindgen]
    pub fn set_shadow_blend(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|renderer| renderer.set_shadow_blend(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn shadow_blend(&self) -> bool {
        self.renderer
            .as_ref()
            .is_some_and(|renderer| renderer.shadow_blend())
    }

    /// 设置方向光级联数（1–4，P3-13）；返回实际生效的级数。
    #[wasm_bindgen]
    pub fn set_shadow_cascades(&mut self, count: u32) -> u32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_shadow_cascades(count))
            .unwrap_or(0)
    }

    /// 当前方向光级联数。
    #[wasm_bindgen]
    pub fn shadow_cascades(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|r| r.shadow_cascades())
            .unwrap_or(0)
    }

    /// 设置级联链覆盖的相机前向距离（世界单位）；返回实际值。
    #[wasm_bindgen]
    pub fn set_shadow_distance(&mut self, distance: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_shadow_distance(distance))
            .unwrap_or(0.0)
    }

    /// 当前级联链覆盖距离。
    #[wasm_bindgen]
    pub fn shadow_distance(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.shadow_distance())
            .unwrap_or(0.0)
    }

    // ========== SSAO（P3-14） ==========

    /// 开启/关闭 SSAO。首次开启时分配深度预通道与半分辨率 AO 缓冲；
    /// 没有离屏场景目标或 GPU 资源不足时返回 `false`。
    #[wasm_bindgen]
    pub fn set_ssao_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_ssao_enabled(enabled))
            .unwrap_or(false)
    }

    /// SSAO 当前是否生效。
    #[wasm_bindgen]
    pub fn ssao_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.ssao_enabled())
            .unwrap_or(false)
    }

    /// 设置 AO 混合强度（0–1），返回实际值。
    #[wasm_bindgen]
    pub fn set_ssao_strength(&mut self, strength: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_ssao_strength(strength))
            .unwrap_or(0.0)
    }

    /// 当前 AO 混合强度。
    #[wasm_bindgen]
    pub fn ssao_strength(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.ssao_strength())
            .unwrap_or(0.0)
    }

    /// 设置 AO 采样半径（世界单位，0.05–4），返回实际值。
    #[wasm_bindgen]
    pub fn set_ssao_radius(&mut self, radius: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_ssao_radius(radius))
            .unwrap_or(0.0)
    }

    /// 当前 AO 采样半径。
    #[wasm_bindgen]
    pub fn ssao_radius(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.ssao_radius())
            .unwrap_or(0.0)
    }

    /// 选择 AO 算法（V1014 口径）：`"off"` / `"ssao"` / `"hdao"`。
    ///
    /// `off` 关闭 AO；`ssao` / `hdao` 同时开启 AO 并切换算法。
    #[wasm_bindgen]
    pub fn set_ao_mode(&mut self, name: &str) -> bool {
        match (self.renderer.as_mut(), AoMode::parse(name)) {
            (Some(renderer), Some(mode)) => renderer.set_ao_mode(mode),
            _ => false,
        }
    }

    /// 当前生效的 AO 算法名：`"off"` / `"ssao"` / `"hdao"`。
    #[wasm_bindgen]
    pub fn ao_mode(&self) -> String {
        self.renderer
            .as_ref()
            .map(|r| r.ao_mode().as_str().to_string())
            .unwrap_or_else(|| "off".to_string())
    }

    // ========== 滤镜/调色/LUT/色差/胶片颗粒 ==========

    /// 设置五参色彩分级（温度/色调/对比/饱和/亮度），返回钳制后的五元组。
    #[wasm_bindgen]
    pub fn set_color_grading(
        &mut self,
        temperature: f32,
        tint: f32,
        contrast: f32,
        saturation: f32,
        brightness: f32,
    ) -> Vec<f32> {
        match self.renderer.as_mut() {
            Some(renderer) => renderer
                .set_color_grading(temperature, tint, contrast, saturation, brightness)
                .to_vec(),
            None => grading::COLOR_GRADING_DEFAULT.to_vec(),
        }
    }

    #[wasm_bindgen]
    pub fn set_color_grading_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_color_grading_enabled(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn color_grading_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.color_grading_enabled())
            .unwrap_or(false)
    }

    /// `[temperature, tint, contrast, saturation, brightness]`（已钳制）。
    #[wasm_bindgen]
    pub fn color_grading_info(&self) -> Vec<f32> {
        self.renderer
            .as_ref()
            .map(|r| r.color_grading().to_vec())
            .unwrap_or_else(|| grading::COLOR_GRADING_DEFAULT.to_vec())
    }

    /// 应用内置分级预设并开启分级（dawn/noon/dusk/night/dungeon/flashback）。
    #[wasm_bindgen]
    pub fn set_color_grading_preset(&mut self, name: &str) -> bool {
        let Some(preset) = grading::builtin_grading_preset(name) else {
            return false;
        };
        let params = preset.as_array();
        match self.renderer.as_mut() {
            Some(renderer) => {
                renderer.set_color_grading(
                    params[0], params[1], params[2], params[3], params[4],
                );
                renderer.set_color_grading_enabled(true);
                true
            }
            None => false,
        }
    }

    #[wasm_bindgen]
    pub fn color_grading_presets(&self) -> Vec<String> {
        grading::GRADING_PRESET_NAMES
            .iter()
            .map(|name| name.to_string())
            .collect()
    }

    /// 上传 RGBA8 3D LUT（size 2..=64，红最快序）。
    #[wasm_bindgen]
    pub fn set_lut_rgba8(&mut self, size: u32, rgba: &[u8]) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_lut_rgba8(size, rgba))
            .unwrap_or(false)
    }

    /// 解析 `.cube` 文本并上传为 3D LUT（强度置 1）。
    #[wasm_bindgen]
    pub fn set_lut_cube(&mut self, text: &str) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_lut_cube(text))
            .unwrap_or(false)
    }

    /// 应用内置 LUT 预设（day/dusk/night/map_verdant/map_arid/indoor_warm/low_hp/boss_cold）。
    #[wasm_bindgen]
    pub fn set_lut_preset(&mut self, name: &str) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_lut_preset(name))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn clear_lut(&mut self) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.clear_lut();
        }
    }

    #[wasm_bindgen]
    pub fn set_lut_intensity(&mut self, intensity: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_lut_intensity(intensity))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn lut_intensity(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.lut_intensity())
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn lut_active(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.lut_active())
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn lut_error(&self) -> String {
        self.renderer
            .as_ref()
            .map(|r| r.lut_error().to_string())
            .unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn lut_presets(&self) -> Vec<String> {
        grading::LUT_PRESET_NAMES
            .iter()
            .map(|name| name.to_string())
            .collect()
    }

    #[wasm_bindgen]
    pub fn set_chromatic_aberration(&mut self, amount: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_chromatic_aberration(amount))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn chromatic_aberration(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.chromatic_aberration())
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn set_film_grain(&mut self, intensity: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_film_grain(intensity))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn film_grain(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.film_grain())
            .unwrap_or(0.0)
    }

    // ========== 后处理链：Bloom / DOF / Outline / Vignette（P3-15） ==========

    /// 开启/关闭 Bloom（亮部提取 + 半分辨率分离高斯模糊）。
    #[wasm_bindgen]
    pub fn set_bloom_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_bloom_enabled(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn bloom_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.bloom_enabled())
            .unwrap_or(false)
    }

    /// Bloom 的 ping-pong 目标是否为 RGBA16F。
    #[wasm_bindgen]
    pub fn bloom_hdr_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .is_some_and(|renderer| renderer.bloom_hdr_enabled())
    }

    /// 切换 RGBA16F Bloom 缓冲；返回实际状态。
    #[wasm_bindgen]
    pub fn set_bloom_hdr_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .is_some_and(|renderer| renderer.set_bloom_hdr_enabled(enabled))
    }

    /// Bloom 强度（0–4）。
    #[wasm_bindgen]
    pub fn set_bloom_intensity(&mut self, intensity: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_bloom_intensity(intensity))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn bloom_intensity(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.bloom_intensity())
            .unwrap_or(0.0)
    }

    /// Bloom 亮部阈值（0–4）。
    #[wasm_bindgen]
    pub fn set_bloom_threshold(&mut self, threshold: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_bloom_threshold(threshold))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn bloom_threshold(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.bloom_threshold())
            .unwrap_or(0.0)
    }

    /// 开启/关闭景深（基于共享深度预通道的 5 tap DOF）。
    #[wasm_bindgen]
    pub fn set_dof_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_dof_enabled(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn dof_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.dof_enabled())
            .unwrap_or(false)
    }

    /// 对焦距离（世界单位，0.1–10000）。
    #[wasm_bindgen]
    pub fn set_dof_focus(&mut self, focus: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_dof_focus(focus))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn dof_focus(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.dof_focus())
            .unwrap_or(0.0)
    }

    /// 景深清晰范围（世界单位，0.1–10000）。
    #[wasm_bindgen]
    pub fn set_dof_range(&mut self, range: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_dof_range(range))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn dof_range(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.dof_range())
            .unwrap_or(0.0)
    }

    /// 最大模糊半径（像素，0–32）。
    #[wasm_bindgen]
    pub fn set_dof_max_blur(&mut self, pixels: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_dof_max_blur(pixels))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn dof_max_blur(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.dof_max_blur())
            .unwrap_or(0.0)
    }

    /// 开启/关闭深度轮廓描边。
    #[wasm_bindgen]
    pub fn set_outline_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_outline_enabled(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn outline_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.outline_enabled())
            .unwrap_or(false)
    }

    /// 描边强度（0–1）。
    #[wasm_bindgen]
    pub fn set_outline_strength(&mut self, strength: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_outline_strength(strength))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn outline_strength(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.outline_strength())
            .unwrap_or(0.0)
    }

    /// 描边深度阈值（0.0001–0.5）。
    #[wasm_bindgen]
    pub fn set_outline_threshold(&mut self, threshold: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_outline_threshold(threshold))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn outline_threshold(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.outline_threshold())
            .unwrap_or(0.0)
    }

    /// 开启/关闭暗角。
    #[wasm_bindgen]
    pub fn set_vignette_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_vignette_enabled(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn vignette_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.vignette_enabled())
            .unwrap_or(false)
    }

    /// 暗角强度（0–1）。
    #[wasm_bindgen]
    pub fn set_vignette_strength(&mut self, strength: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_vignette_strength(strength))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn vignette_strength(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.vignette_strength())
            .unwrap_or(0.0)
    }

    // ========== FXAA（P3-16） ==========

    /// 开启/关闭最终显示空间 FXAA。首次开启分配全分辨率 LDR 中间目标。
    #[wasm_bindgen]
    pub fn set_fxaa_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_fxaa_enabled(enabled))
            .unwrap_or(false)
    }

    /// FXAA 当前是否生效。
    #[wasm_bindgen]
    pub fn fxaa_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.fxaa_enabled())
            .unwrap_or(false)
    }

    // ========== 移动端质量 / 动态分辨率（P3-19） ==========

    /// 应用质量档位：`"high"` / `"balanced"` / `"mobile"` / `"low"`。
    #[wasm_bindgen]
    pub fn set_quality_preset(&mut self, name: &str) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_quality_preset(name))
            .unwrap_or(false)
    }

    /// 当前质量档位（未应用预设时为 `"custom"`）。
    #[wasm_bindgen]
    pub fn quality_preset(&self) -> String {
        self.renderer
            .as_ref()
            .map(|r| r.quality_preset().to_string())
            .unwrap_or_else(|| "custom".to_string())
    }

    /// 按设备能力预测自动质量档位，不改变渲染状态。
    ///
    /// `mobile_hint` 由页面传入（粗指针 / 移动 UA）。自动档位不会选择
    /// `high`，避免用启发式把散热/续航较弱的设备推到最高画质。
    #[wasm_bindgen]
    pub fn auto_quality_preset(&self, mobile_hint: bool) -> String {
        self.renderer
            .as_ref()
            .map(|renderer| {
                QualityPreset::auto(&renderer.device_capabilities(), mobile_hint)
                    .name
                    .to_string()
            })
            .unwrap_or_else(|| "custom".to_string())
    }

    /// 应用自动质量档位，返回实际应用的名称。
    #[wasm_bindgen]
    pub fn apply_auto_quality(&mut self, mobile_hint: bool) -> String {
        let Some(renderer) = self.renderer.as_mut() else {
            return "custom".to_string();
        };
        let preset = QualityPreset::auto(&renderer.device_capabilities(), mobile_hint);
        if renderer.set_quality_preset(preset.name) {
            preset.name.to_string()
        } else {
            "custom".to_string()
        }
    }

    /// 设置渲染缩放（0.4–1.0），返回实际值。画布 CSS 尺寸不变，GPU 分辨率降低。
    #[wasm_bindgen]
    pub fn set_render_scale(&mut self, scale: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_render_scale(scale))
            .unwrap_or(1.0)
    }

    #[wasm_bindgen]
    pub fn render_scale(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.render_scale())
            .unwrap_or(1.0)
    }

    /// 开启/关闭按帧时间自动调整渲染缩放。
    #[wasm_bindgen]
    pub fn set_auto_scale(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_auto_scale(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn auto_scale_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.auto_scale_enabled())
            .unwrap_or(false)
    }

    /// 目标帧率（24–120）；返回实际值。
    #[wasm_bindgen]
    pub fn set_target_fps(&mut self, fps: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.set_target_fps(fps))
            .unwrap_or(60.0)
    }

    #[wasm_bindgen]
    pub fn target_fps(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.target_fps())
            .unwrap_or(60.0)
    }

    /// 手动喂入一帧时间（ms）给自适应控制器；返回当前渲染缩放。
    #[wasm_bindgen]
    pub fn adapt_resolution(&mut self, frame_ms: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|r| r.adapt_resolution(frame_ms))
            .unwrap_or(1.0)
    }

    /// `[scale×1000, target_fps×10, auto, msaa, cascades, ssao, bloom, dof, fxaa]`。
    #[wasm_bindgen]
    pub fn performance_info(&self) -> Vec<u32> {
        self.renderer
            .as_ref()
            .map(|r| r.performance_info())
            .unwrap_or_else(|| vec![0; 9])
    }

    // ========== GPU 粒子（P3-17） ==========

    /// 分配（或重建）GPU 粒子系统并启用；返回实际数量，失败返回 0。
    ///
    /// 状态存储在 GPU 的 RGBA32F 双缓冲纹理中，CPU 不回读。
    #[wasm_bindgen]
    pub fn enable_particles(&mut self, count: u32) -> u32 {
        self.renderer
            .as_mut()
            .map(|r| r.enable_particles(count))
            .unwrap_or(0)
    }

    /// 开启/关闭粒子绘制（保留 GPU 状态）。
    #[wasm_bindgen]
    pub fn set_particles_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|r| r.set_particles_enabled(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn particles_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.particles_enabled())
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn particle_count(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|r| r.particle_count())
            .unwrap_or(0)
    }

    /// 设备是否支持浮点渲染目标（`EXT_color_buffer_float`）。
    #[wasm_bindgen]
    pub fn particles_supported(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.particles_supported())
            .unwrap_or(false)
    }

    /// `[supported, enabled, count, grid width, grid height]`。
    #[wasm_bindgen]
    pub fn particle_info(&self) -> Vec<u32> {
        self.renderer
            .as_ref()
            .map(|r| r.particle_info())
            .unwrap_or_else(|| vec![0; 5])
    }

    /// 发射器位置 + 磁盘半径。
    #[wasm_bindgen]
    pub fn set_particle_emitter(&mut self, x: f32, y: f32, z: f32, radius: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_particle_emitter(x, y, z, radius);
        }
    }

    /// `[x, y, z, radius]`。
    #[wasm_bindgen]
    pub fn particle_emitter(&self) -> Vec<f32> {
        self.renderer
            .as_ref()
            .map(|r| r.particle_emitter_values())
            .unwrap_or_else(|| vec![0.0; 4])
    }

    #[wasm_bindgen]
    pub fn set_particle_gravity(&mut self, gravity: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_particle_gravity(gravity);
        }
    }

    #[wasm_bindgen]
    pub fn set_particle_speed(&mut self, speed: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_particle_speed(speed);
        }
    }

    #[wasm_bindgen]
    pub fn set_particle_spread(&mut self, spread: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_particle_spread(spread);
        }
    }

    #[wasm_bindgen]
    pub fn set_particle_lifetime(&mut self, seconds: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_particle_lifetime(seconds);
        }
    }

    #[wasm_bindgen]
    pub fn particle_lifetime(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.particle_lifetime())
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn set_particle_size(&mut self, size: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_particle_size(size);
        }
    }

    #[wasm_bindgen]
    pub fn particle_size(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.particle_size())
            .unwrap_or(0.0)
    }

    // ========== 后处理：RenderTarget / MSAA / 色调映射 / 色彩空间（P1-D6） ==========

    /// 设置色调映射：`"none"` / `"reinhard"` / `"aces"`。未知名返回 `false`。
    #[wasm_bindgen]
    pub fn set_tone_mapping(&mut self, name: &str) -> bool {
        match self.renderer.as_mut() {
            Some(renderer) => match ToneMapping::parse(name) {
                Some(tone) => {
                    renderer.set_tone_mapping(tone);
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    /// 当前色调映射名称。
    #[wasm_bindgen]
    pub fn tone_mapping(&self) -> String {
        self.renderer
            .as_ref()
            .map(|r| r.tone_mapping().as_str().to_string())
            .unwrap_or_else(|| ToneMapping::default().as_str().to_string())
    }

    /// 设置输出色彩空间：`"linear"`（不转换，P0 行为）/ `"srgb"`。
    #[wasm_bindgen]
    pub fn set_output_color_space(&mut self, name: &str) -> bool {
        match (self.renderer.as_mut(), OutputColorSpace::parse(name)) {
            (Some(renderer), Some(space)) => {
                renderer.set_output_color_space(space);
                true
            }
            _ => false,
        }
    }

    /// 当前输出色彩空间名称。
    #[wasm_bindgen]
    pub fn output_color_space(&self) -> String {
        self.renderer
            .as_ref()
            .map(|r| r.output_color_space().as_str().to_string())
            .unwrap_or_else(|| OutputColorSpace::default().as_str().to_string())
    }

    /// 设置曝光（>0，色调映射前的乘数；非有限值回落到 1）。
    #[wasm_bindgen]
    pub fn set_exposure(&mut self, exposure: f32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_exposure(exposure);
        }
    }

    /// 当前曝光值。
    #[wasm_bindgen]
    pub fn exposure(&self) -> f32 {
        self.renderer.as_ref().map(|r| r.exposure()).unwrap_or(1.0)
    }

    /// 重建离屏 RenderTarget 并设置 MSAA 采样数；返回实际生效的采样数
    /// （1 表示设备不支持或关闭）。离屏目标创建失败时返回 0。
    #[wasm_bindgen]
    pub fn set_msaa(&mut self, samples: u32) -> u32 {
        let Some(renderer) = self.renderer.as_mut() else {
            return 0;
        };
        let (width, height) = (renderer.width(), renderer.height());
        renderer.recreate_scene_target(width, height, samples)
    }

    /// 当前 RenderTarget 的 MSAA 采样数（0 = 无离屏目标）。
    #[wasm_bindgen]
    pub fn msaa_samples(&self) -> u32 {
        self.renderer.as_ref().map(|r| r.msaa_samples()).unwrap_or(0)
    }

    /// 场景目标是否为 RGBA16F 线性 HDR。
    #[wasm_bindgen]
    pub fn hdr_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .is_some_and(|renderer| renderer.hdr_enabled())
    }

    /// 切换 RGBA16F 线性 HDR 场景目标；返回实际状态。
    ///
    /// 设备不支持 `EXT_color_buffer_float` 时保持 RGBA8 并返回 `false`。
    #[wasm_bindgen]
    pub fn set_hdr_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .is_some_and(|renderer| renderer.set_hdr_enabled(enabled))
    }

    // ========== 资源生命周期（P1-D7/D8） ==========

    /// GPU 资源统计：`[程序, 纹理, 缓冲, VAO, 帧缓冲, 渲染缓冲]`。
    ///
    /// 引擎销毁后返回全 0，可用于验证释放是否彻底。
    #[wasm_bindgen]
    pub fn renderer_info(&self) -> Vec<u32> {
        match self.renderer.as_ref() {
            Some(renderer) => {
                let info = renderer.info();
                vec![
                    info.programs as u32,
                    info.textures as u32,
                    info.buffers as u32,
                    info.vaos as u32,
                    info.framebuffers as u32,
                    info.renderbuffers as u32,
                ]
            }
            None => vec![0; 6],
        }
    }

    // ========== GPU timer / 内存追踪（P3-8 · P3-9） ==========

    /// `EXT_disjoint_timer_query_webgl2` 是否可用（P3-8）。
    #[wasm_bindgen]
    pub fn gpu_timer_supported(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.gpu_timer_supported())
            .unwrap_or(false)
    }

    /// 最近一次完成的 **GPU** 帧耗时（毫秒）。不支持扩展或还没有结果时返回 `-1`，
    /// 面板据此显示 "n/a" 而不是编造数字。
    #[wasm_bindgen]
    pub fn gpu_frame_time_ms(&self) -> f64 {
        self.renderer
            .as_ref()
            .and_then(|renderer| renderer.gpu_frame_time_ms())
            .unwrap_or(-1.0)
    }

    /// 被判定为 disjoint 而丢弃的计时结果数（诊断用，P3-8）。
    #[wasm_bindgen]
    pub fn gpu_timer_disjoint_count(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.gpu_timer_disjoint_count())
            .unwrap_or(0)
    }

    // ========== 环境贴图 / IBL（P3-10） ==========

    /// 烘焙一张**程序化 HDR 环境**并立即启用（P3-10）。
    ///
    /// `name`: `studio`（默认）、`sunset`、`night`。`width`/`height` 传 0 使用
    /// 默认 512×256；像素为线性 RGB，太阳/柔光箱亮度 > 1，因此 PMREM 的
    /// roughness 阶梯是真实的 HDR 模糊而不是 LDR 拉伸。
    #[wasm_bindgen]
    pub fn set_environment_preset(&mut self, name: &str, width: u32, height: u32) -> bool {
        self.last_environment_error.clear();
        let width = if width == 0 {
            environment::DEFAULT_WIDTH
        } else {
            width
        };
        let height = if height == 0 {
            environment::DEFAULT_HEIGHT
        } else {
            height
        };
        let Some(source) = environment::preset(name, width, height) else {
            self.last_environment_error = format!(
                "unknown environment preset '{name}' (expected studio, sunset or night)"
            );
            return false;
        };
        self.apply_environment(source)
    }

    /// 从 JS 提供的线性 RGB 浮点数据设置环境贴图（P3-10）。
    ///
    /// `pixels` 必须是 `width * height * 3` 个非负有限浮点数（行优先，
    /// 第 0 行对应 `v = 0`，即正下方 `-Y`）。等同于加载一张 HDR equirect。
    #[wasm_bindgen]
    pub fn set_environment_pixels(&mut self, width: u32, height: u32, pixels: &[f32]) -> bool {
        self.last_environment_error.clear();
        match environment::EnvironmentSource::new(width, height, pixels.to_vec()) {
            Ok(source) => self.apply_environment(source),
            Err(error) => {
                self.last_environment_error = error;
                false
            }
        }
    }

    /// 从 Radiance `.hdr` / OpenEXR `.exr` 文件字节加载 HDR 环境（P3-11）。
    ///
    /// `filename` 只用于选择解码器（按扩展名；未知扩展名时回退到魔数），
    /// 不会访问文件系统。解码后的图像按引擎约定上下翻转（文件第 0 行是
    /// 顶部，环境源要求第 0 行是 `v = 0` 的底部）。失败原因通过
    /// [`Self::environment_error`] 返回。
    #[wasm_bindgen]
    pub fn load_environment_image(&mut self, bytes: &[u8], filename: &str) -> bool {
        self.last_environment_error.clear();
        let image = match boxengine_loader::decode_environment_image(bytes, filename) {
            Ok(image) => image,
            Err(error) => {
                self.last_environment_error = error.to_string();
                return false;
            }
        };
        let (width, height, pixels) = image.into_bottom_up_rgb();
        match environment::EnvironmentSource::new(width, height, pixels) {
            Ok(source) => self.apply_environment(source),
            Err(error) => {
                self.last_environment_error = error;
                false
            }
        }
    }

    fn apply_environment(&mut self, source: environment::EnvironmentSource) -> bool {
        let Some(renderer) = self.renderer.as_mut() else {
            self.last_environment_error = "renderer is not initialized".to_string();
            return false;
        };
        match renderer.set_environment(source) {
            Ok(()) => true,
            Err(error) => {
                self.last_environment_error = error;
                false
            }
        }
    }

    /// 环境贴图 / IBL 是否可用（有渲染器即可；HDR 目标只是增强）。
    #[wasm_bindgen]
    pub fn environment_supported(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.environment_supported())
            .unwrap_or(false)
    }

    /// 是否已经烘焙了环境。
    #[wasm_bindgen]
    pub fn environment_active(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.environment_active())
            .unwrap_or(false)
    }

    /// IBL 开关状态（没有环境时始终为 `false`）。
    #[wasm_bindgen]
    pub fn environment_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.environment_enabled())
            .unwrap_or(false)
    }

    /// 打开/关闭 IBL，不销毁已烘焙的 cubemap（用于 A/B 对比）。
    #[wasm_bindgen]
    pub fn set_environment_enabled(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|renderer| renderer.set_environment_enabled(enabled))
            .unwrap_or(false)
    }

    /// IBL 强度倍率（0–32）。
    #[wasm_bindgen]
    pub fn set_environment_intensity(&mut self, intensity: f32) -> f32 {
        self.renderer
            .as_mut()
            .map(|renderer| renderer.set_environment_intensity(intensity))
            .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn environment_intensity(&self) -> f32 {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.environment_intensity())
            .unwrap_or(0.0)
    }

    /// 是否把 equirect 源作为天空背景绘制。
    #[wasm_bindgen]
    pub fn set_environment_background(&mut self, enabled: bool) -> bool {
        self.renderer
            .as_mut()
            .map(|renderer| renderer.set_environment_background(enabled))
            .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn environment_background(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.environment_background())
            .unwrap_or(false)
    }

    /// 环境诊断：
    /// `[supported, active, enabled, hdr, specular_levels, specular_base,
    ///   irradiance_size, brdf_size, source_width, source_height,
    ///   background, intensity×1000]`
    #[wasm_bindgen]
    pub fn environment_info(&self) -> Vec<u32> {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.environment_info())
            .unwrap_or_else(|| vec![0; 12])
    }

    /// 最近一次环境调用失败的原因（成功时为空字符串）。
    #[wasm_bindgen]
    pub fn environment_error(&self) -> String {
        self.last_environment_error.clone()
    }

    /// 释放环境 cubemap 与程序；强度/背景设置保留。
    #[wasm_bindgen]
    pub fn clear_environment(&mut self) {
        self.last_environment_error.clear();
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.clear_environment();
        }
    }

    /// 资源 / 内存快照（P3-9，泄漏检测探针）：
    /// `[wasm堆字节, 对象数, 实例组数, 实例总容量, LOD梯子数, 纹理数, 上传网格数, 场景实例数]`
    ///
    /// 用法：跑一轮"创建/销毁"压力后对比 `[0]` 与 `[1]`——对象数必须回到基线，
    /// 堆增长必须落在预算内（wasm 线性内存只增不减，所以看的是上界）。
    #[wasm_bindgen]
    pub fn memory_stats(&self) -> Vec<u32> {
        let instance_capacity: usize = self
            .instance_groups
            .iter()
            .map(|group| group.matrices.len() / instanced::MATRIX_FLOATS)
            .sum();
        vec![
            wasm_heap_bytes().min(u32::MAX as u64) as u32,
            self.objects.len() as u32,
            self.instance_groups.len() as u32,
            instance_capacity as u32,
            self.lod_levels.len() as u32,
            self.texture_count(),
            self.mesh_count(),
            self.scene_instances.len() as u32,
        ]
    }

    /// 释放引擎持有的全部 GPU 资源。
    ///
    /// 之后 `renderer_info()` 全为 0；仍在运行的 `requestAnimationFrame`
    /// 循环调用 `render()` 会静默跳过（不抛异常），因此页面无需先停循环。
    /// 用于验证 10 分钟循环等场景下资源不会泄漏。
    #[wasm_bindgen]
    pub fn dispose(&mut self) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.dispose();
        }
        self.renderer = None;
        self.initialized = false;
        self.disposed = true;
        self.objects.clear();
        self.physics_bodies.clear();
        self.physics_world = None;
        self.batched_meshes.clear();
        self.batched_index.clear();
        self.last_batched_error.clear();
    }

    /// 引擎是否已释放（`dispose` 之后为 `true`）。
    #[wasm_bindgen]
    pub fn is_disposed(&self) -> bool {
        self.disposed
    }

    /// 设备能力（P1-D10）：
    /// `[max_texture_size, max_renderbuffer_size, max_texture_units,
    /// max_vertex_attribs, max_samples, supports_depth_texture(0/1)]`。
    #[wasm_bindgen]
    pub fn gl_capabilities(&self) -> Vec<u32> {
        match self.renderer.as_ref() {
            Some(renderer) => {
                let caps = renderer.capabilities();
                vec![
                    caps.max_texture_size,
                    caps.max_renderbuffer_size,
                    caps.max_texture_units,
                    caps.max_vertex_attribs,
                    caps.max_samples,
                    caps.supports_depth_texture as u32,
                ]
            }
            None => vec![0; 6],
        }
    }

    /// 能力检测 + 回退计划（P4-10），返回 JSON 字符串：
    /// `{ device: {...}, plan: {...}, rows: [{feature, status, detail}] }`。
    ///
    /// `device` 是原始限制/扩展事实，`plan` 是引擎实际采用的质量档
    /// （MSAA、颜色目标、阴影尺寸、粒子/IBL/GPU timer/各向异性）。
    #[wasm_bindgen(js_name = capabilityReport)]
    pub fn capability_report(&self) -> String {
        let capabilities = match self.renderer.as_ref() {
            Some(renderer) => renderer.device_capabilities(),
            None => crate::capabilities::DeviceCapabilities::default(),
        };
        crate::capabilities::capability_json(&capabilities)
    }

    /// 用给定的设备事实生成回退计划（P4-10）。
    ///
    /// 供能力文档/模拟器展示“低端设备会降级成什么”，不改变当前渲染器。
    #[wasm_bindgen(js_name = capabilityPlan)]
    pub fn capability_plan(
        &self,
        max_texture_size: u32,
        max_samples: u32,
        supports_depth_texture: bool,
        supports_float_color: bool,
        supports_gpu_timer: bool,
        max_anisotropy: u32,
    ) -> String {
        let capabilities = crate::capabilities::DeviceCapabilities {
            max_texture_size,
            max_samples,
            supports_depth_texture,
            supports_float_color,
            supports_gpu_timer,
            max_anisotropy,
        };
        crate::capabilities::capability_json(&capabilities)
    }

    /// GL 上下文是否处于丢失状态（丢失期间 `render()` 会跳过绘制）。
    #[wasm_bindgen]
    pub fn is_context_lost(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|r| r.is_context_lost())
            .unwrap_or(false)
    }

    /// 移除对象（同时移除其物理刚体）
    #[wasm_bindgen]
    pub fn remove_object(&mut self, name: &str) -> bool {
        self.remove_physics_body(name);
        self.remove_instance_group(name);
        self.drop_batched_mesh(name);
        self.lod_levels.remove(name);
        self.objects.remove(name)
    }
    
    /// 清空场景
    #[wasm_bindgen]
    pub fn clear_scene(&mut self) {
        if let Some(world) = &mut self.physics_world {
            for (_, body_id) in self.physics_bodies.drain() {
                world.remove_body(body_id);
            }
        } else {
            self.physics_bodies.clear();
        }
        self.objects.clear();
        self.instance_groups.clear();
        self.instance_index.clear();
        self.last_instance_error.clear();
        if let Some(renderer) = self.renderer.as_mut() {
            for batch in &self.batched_meshes {
                renderer.remove_mesh(&Self::batch_mesh_name(&batch.name));
            }
        }
        self.batched_meshes.clear();
        self.batched_index.clear();
        self.last_batched_error.clear();
        self.invalidate_scene_cache();
        self.lod_levels.clear();
        self.last_lod_error.clear();
        console::log_1(&"Scene cleared".into());
    }
    
    /// 获取对象数量
    #[wasm_bindgen]
    pub fn object_count(&self) -> u32 {
        self.objects.len() as u32
    }
    
    /// 获取所有对象名称
    #[wasm_bindgen]
    pub fn object_names(&self) -> Vec<String> {
        self.objects.keys().cloned().collect()
    }
    
    /// 获取渲染宽度
    #[wasm_bindgen]
    pub fn width(&self) -> u32 {
        self.width
    }
    
    /// 获取渲染高度
    #[wasm_bindgen]
    pub fn height(&self) -> u32 {
        self.height
    }
    
    /// 获取后端类型
    #[wasm_bindgen]
    pub fn backend(&self) -> String {
        // TODO: 实际检测后端类型
        "WebGL2".to_string()
    }
    
    /// 检查是否已初始化
    #[wasm_bindgen]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }
    
    /// 获取帧数
    #[wasm_bindgen]
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// 实例列表实际重建次数（静态帧快路径诊断）。
    #[wasm_bindgen]
    pub fn scene_rebuild_count(&self) -> u32 {
        self.scene_rebuilds.min(u32::MAX as u64) as u32
    }

    /// 最近一次实例重建耗时（毫秒；命中静态快路径时接近 0）。
    #[wasm_bindgen]
    pub fn last_rebuild_ms(&self) -> f64 {
        self.last_rebuild_ms
    }

    /// 阴影视图实际重绘次数（静态复用诊断）。
    #[wasm_bindgen]
    pub fn shadow_update_count(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.shadow_updates().min(u32::MAX as u64) as u32)
            .unwrap_or(0)
    }
    
    /// 获取 FPS
    #[wasm_bindgen]
    pub fn fps(&self) -> f64 {
        self.fps
    }
    
    // ========== 视锥裁剪 / LOD / 绘制状态（P3-4 · P3-5 · P3-7） ==========

    /// 全局视锥裁剪开关（P3-4）。
    ///
    /// 逐对象的 `frustum_culled` 决定对象**是否参与**裁剪；这个开关决定整趟
    /// pass **是否执行**裁剪测试。关闭后画面不变（被裁掉的对象本来就不会产生
    /// 像素），只是每个对象都会被提交 —— 用于 A/B 对比与"提交一切"的工具模式。
    #[wasm_bindgen]
    pub fn set_frustum_culling(&mut self, enabled: bool) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_frustum_culling(enabled);
        }
    }

    #[wasm_bindgen]
    pub fn frustum_culling_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.frustum_culling())
            .unwrap_or(true)
    }

    /// 按 `(renderOrder, 程序, 网格)` 排序绘制以减少状态切换（P3-7）。
    ///
    /// 关闭后退回"只按 renderOrder（稳定）"的原始顺序，便于对比切换次数。
    #[wasm_bindgen]
    pub fn set_draw_sorting(&mut self, enabled: bool) {
        self.draw_sorting = enabled;
    }

    #[wasm_bindgen]
    pub fn draw_sorting_enabled(&self) -> bool {
        self.draw_sorting
    }

    /// 上一帧的绘制状态统计：
    /// `[程序切换, VAO/网格切换, 纹理绑定, draw call, 三角形排序, 排序跳过]`（P3-7）。
    #[wasm_bindgen]
    pub fn state_stats(&self) -> Vec<u32> {
        self.renderer
            .as_ref()
            .map(|renderer| {
                let stats = renderer.state_stats();
                vec![
                    stats.program_switches as u32,
                    stats.mesh_switches as u32,
                    stats.texture_binds as u32,
                    stats.draws as u32,
                    stats.triangle_sorts as u32,
                    stats.triangle_sort_skips as u32,
                ]
            })
            .unwrap_or_else(|| vec![0; 6])
    }

    /// 上一帧经过校验的渲染图 pass 顺序（逗号分隔，P4-1 诊断）。
    #[wasm_bindgen]
    pub fn frame_graph_passes(&self) -> String {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.last_graph_passes().to_string())
            .unwrap_or_default()
    }

    // --- 距离 LOD（P3-5） ---

    /// 给对象挂一个 LOD 级别：相机距离 ≥ `distance` 米时改画 `mesh_name`
    /// （内置图元名或已上传的网格名）。级别按距离升序插入，上限 8 级。
    #[wasm_bindgen]
    pub fn add_lod_level(&mut self, name: &str, distance: u32, mesh_name: &str) -> bool {
        self.last_lod_error.clear();
        if self.objects.get(name).is_none() {
            self.last_lod_error = format!("no object named '{name}'");
            return false;
        }
        let Some(mesh) = self.resolve_mesh_name(mesh_name) else {
            self.last_lod_error = format!(
                "unknown mesh '{mesh_name}' (expected a primitive or an uploaded mesh)"
            );
            return false;
        };
        let levels = self.lod_levels.entry(name.to_string()).or_default();
        match lod::add(levels, distance, mesh_name, mesh) {
            Ok(_) => {
                self.invalidate_scene_cache();
                true
            }
            Err(error) => {
                self.last_lod_error = error;
                false
            }
        }
    }

    /// 当前相机距离下应当绘制的 LOD 级别（没有 LOD 时为 `-1`）。
    #[wasm_bindgen]
    pub fn lod_level(&self, name: &str) -> i32 {
        match self.lod_levels.get(name) {
            Some(levels) if !levels.is_empty() => {
                lod::active(levels, self.lod_distance(name)) as i32
            }
            _ => -1,
        }
    }

    #[wasm_bindgen]
    pub fn lod_level_count(&self, name: &str) -> u32 {
        self.lod_levels
            .get(name)
            .map(|levels| levels.len() as u32)
            .unwrap_or(0)
    }

    /// 当前级别对应的网格名（HUD / e2e 断言用）。
    #[wasm_bindgen]
    pub fn lod_active_mesh(&self, name: &str) -> String {
        match self.lod_levels.get(name) {
            Some(levels) if !levels.is_empty() => {
                levels[lod::active(levels, self.lod_distance(name))].mesh_name.clone()
            }
            _ => String::new(),
        }
    }

    #[wasm_bindgen]
    pub fn clear_lod_levels(&mut self, name: &str) -> bool {
        self.last_lod_error.clear();
        match self.lod_levels.remove(name) {
            Some(_) => {
                self.invalidate_scene_cache();
                true
            }
            None => {
                self.last_lod_error = format!("no LOD levels on '{name}'");
                false
            }
        }
    }

    /// 最近一次 `add_lod_level` / `clear_lod_levels` 失败的原因。
    #[wasm_bindgen]
    pub fn lod_error(&self) -> String {
        self.last_lod_error.clone()
    }

    /// Camera → object world distance used by the LOD rule.
    fn lod_distance(&self, name: &str) -> f32 {
        let Some(node) = self.objects.node(name) else {
            return 0.0;
        };
        let Some(world) = self.objects.graph().world_position(node) else {
            return 0.0;
        };
        glam::Vec3::from(self.camera.position).distance(world)
    }

    /// Resolve a mesh name to a slot: uploaded meshes first, then the seven
    /// built-in primitives (unknown names are rejected, never silently mapped
    /// to a cube).
    fn resolve_mesh_name(&self, mesh_name: &str) -> Option<SceneMesh> {
        if let Some(slot) = self
            .renderer
            .as_ref()
            .and_then(|renderer| renderer.mesh_slot(mesh_name))
        {
            return Some(SceneMesh::Custom(slot));
        }
        matches!(
            mesh_name,
            "box" | "sphere" | "plane" | "cylinder" | "cone" | "torus" | "capsule"
        )
        .then(|| SceneMesh::from_name(mesh_name))
    }

    // ========== GPU 实例化（P3-1 / P3-2） ==========

    /// 创建 GPU 实例化组：同一图元一次性绘制 `capacity` 份，每份拥有独立的
    /// 变换、颜色与可见性，**一次 draw call** 完成。
    ///
    /// 对象仍然存在于场景图中，因此 `set_position` / `set_color` /
    /// `set_material` / `set_visible` 作用于**整组**；实例级数据用下面的
    /// `set_instance_*`。`capacity` 是初始容量，超出时自动增长
    /// （上限 500 000 实例 ≈ 40 MB）。
    #[wasm_bindgen]
    pub fn create_instanced(&mut self, name: &str, mesh_type: &str, capacity: usize) -> u32 {
        self.last_instance_error.clear();
        if name.trim().is_empty() {
            self.last_instance_error = "instance group name must not be empty".into();
            return 0;
        }
        if self.instance_index.contains_key(name) {
            self.last_instance_error =
                format!("instance group '{name}' already exists");
            return 0;
        }

        let capacity = capacity.clamp(1, instanced::MAX_INSTANCES);
        self.drop_batched_mesh(name);
        let id = self.objects.create(name, mesh_type, [1.0, 1.0, 1.0, 1.0]);
        let group_id = self.next_instance_id;
        self.next_instance_id = self.next_instance_id.wrapping_add(1);

        let mut matrices = vec![0.0f32; capacity * instanced::MATRIX_FLOATS];
        let colors = vec![1.0f32; capacity * instanced::TINT_FLOATS];
        let cutoffs = vec![instanced::CUTOFF_DEFAULT; capacity * instanced::CUTOFF_FLOATS];
        for index in 0..capacity {
            let offset = index * instanced::MATRIX_FLOATS;
            matrices[offset..offset + instanced::MATRIX_FLOATS]
                .copy_from_slice(&glam::Mat4::IDENTITY.to_cols_array());
        }

        let mut group = SceneInstanceGroup {
            id: group_id,
            name: name.to_string(),
            mesh: SceneMesh::from_name(mesh_type),
            model: glam::Mat4::IDENTITY,
            color: [1.0, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0],
            material: ProgramKey::default(),
            material_params: [0.0, 0.5, 32.0, 1.0],
            alpha_cutoff: 0.0,
            uv_transform: [1.0, 1.0, 0.0, 0.0],
            uv_rotation: [1.0, 0.0, 0.0, 0.0],
            texture: None,
            maps: crate::object_store::MaterialMapSlots::default(),
            double_sided: false,
            frustum_culled: true,
            visible: true,
            cast_shadows: false,
            local_bounds: Aabb::empty(),
            count: 0,
            matrices,
            colors,
            cutoffs,
            max_cutoff: instanced::CUTOFF_DEFAULT,
            version: 0,
            matrix_version: 0,
            tint_version: 0,
            cutoff_version: 0,
            matrix_dirty: std::cell::Cell::new(None),
            tint_dirty: std::cell::Cell::new(None),
            cutoff_dirty: std::cell::Cell::new(None),
        };
        instanced::recompute_bounds(&mut group, instanced::unit_bounds());

        self.instance_index
            .insert(name.to_string(), self.instance_groups.len());
        self.instance_groups.push(group);
        self.invalidate_scene_cache();
        id
    }

    /// 批量写入实例矩阵（列主序，每个实例 16 个 float）。成功后 `count`
    /// 等于 `matrices.len() / 16`，并重算组包围体。
    #[wasm_bindgen]
    pub fn set_instance_matrices(&mut self, name: &str, matrices: &[f32]) -> bool {
        self.last_instance_error.clear();
        let local = self.instance_local_bounds(name);
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_matrices(group, matrices, local) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 批量写入实例颜色与可见性（每个实例 4 个 float：`rgb` + `a`）。
    #[wasm_bindgen]
    pub fn set_instance_colors(&mut self, name: &str, colors: &[f32]) -> bool {
        self.last_instance_error.clear();
        let local = self.instance_local_bounds(name);
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_colors(group, colors, local) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 设置实际绘制的实例数量（可小于容量，用于“部分显示”）。
    #[wasm_bindgen]
    pub fn set_instance_count(&mut self, name: &str, count: usize) -> bool {
        self.last_instance_error.clear();
        let local = self.instance_local_bounds(name);
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_count(group, count, local) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 单个实例的变换（位置 / 弧度欧拉旋转 / 缩放）。
    #[wasm_bindgen]
    pub fn set_instance_transform(
        &mut self,
        name: &str,
        index: usize,
        px: f32,
        py: f32,
        pz: f32,
        rx: f32,
        ry: f32,
        rz: f32,
        sx: f32,
        sy: f32,
        sz: f32,
    ) -> bool {
        self.last_instance_error.clear();
        let local = self.instance_local_bounds(name);
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_transform(
            group,
            index,
            [px, py, pz],
            [rx, ry, rz],
            [sx, sy, sz],
            local,
        ) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 单个实例的颜色（可见性不变）。
    #[wasm_bindgen]
    pub fn set_instance_color(&mut self, name: &str, index: usize, r: f32, g: f32, b: f32) -> bool {
        self.last_instance_error.clear();
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_color(group, index, [r, g, b]) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 显示/隐藏单个实例（片元着色器按可见性 `discard`，无需重建缓冲）。
    #[wasm_bindgen]
    pub fn set_instance_visible(&mut self, name: &str, index: usize, visible: bool) -> bool {
        self.last_instance_error.clear();
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_visible(group, index, visible) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 设置单个实例的 alpha cutoff 覆盖值（逐实例 cutout）。
    ///
    /// `cutoff >= 0` 时该实例使用自己的阈值（`0` 表示该实例关闭 cutout）；
    /// 负值、`NaN` 或无穷大表示恢复为组级 `set_alpha_cutoff` 阈值。实例组
    /// 仍是一次 instanced draw：只要任一实例阈值 > 0，整组走不透明 cutout
    /// 路径，不能在同组内混合“混合模式”和 cutout。
    #[wasm_bindgen]
    pub fn set_instance_alpha_cutoff(&mut self, name: &str, index: usize, cutoff: f32) -> bool {
        self.last_instance_error.clear();
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_cutoff(group, index, cutoff) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 批量写入每个实例的 alpha cutoff（每实例 1 个 float）。
    ///
    /// 数据长度必须等于当前实例数；负值表示该实例继承组级阈值。
    #[wasm_bindgen]
    pub fn set_instance_alpha_cutoffs(&mut self, name: &str, cutoffs: &[f32]) -> bool {
        self.last_instance_error.clear();
        let Some(group) = self.instance_group_mut(name) else {
            self.last_instance_error = format!("no instance group named '{name}'");
            return false;
        };
        match instanced::set_cutoffs(group, cutoffs) {
            Ok(()) => true,
            Err(error) => {
                self.last_instance_error = error;
                false
            }
        }
    }

    /// 读回单个实例的 cutoff 覆盖值；`-1` 表示继承组级阈值，越界返回 `None`。
    #[wasm_bindgen]
    pub fn instance_alpha_cutoff(&self, name: &str, index: usize) -> Option<f32> {
        self.instance_group(name)
            .and_then(|group| instanced::cutoff(group, index))
    }

    /// 当前绘制的实例数量。
    #[wasm_bindgen]
    pub fn instance_count(&self, name: &str) -> u32 {        self.instance_group(name)
            .map(|group| group.count as u32)
            .unwrap_or(0)
    }

    /// 已分配容量（矩阵缓冲可容纳的实例数）。
    #[wasm_bindgen]
    pub fn instance_capacity(&self, name: &str) -> u32 {
        self.instance_group(name)
            .map(|group| (group.matrices.len() / instanced::MATRIX_FLOATS) as u32)
            .unwrap_or(0)
    }

    /// 读回单个实例的矩阵（16 个 float；越界返回空数组）。
    #[wasm_bindgen]
    pub fn instance_matrix(&self, name: &str, index: usize) -> Vec<f32> {
        self.instance_group(name)
            .and_then(|group| instanced::instance_matrix(group, index))
            .map(|matrix| matrix.to_vec())
            .unwrap_or_default()
    }

    /// 组空间包围体 `[minX,minY,minZ, maxX,maxY,maxZ]`（P3-2）。
    #[wasm_bindgen]
    pub fn instance_bounds(&self, name: &str) -> Vec<f32> {
        match self.instance_group(name) {
            Some(group) if group.count > 0 => vec![
                group.local_bounds.min.x,
                group.local_bounds.min.y,
                group.local_bounds.min.z,
                group.local_bounds.max.x,
                group.local_bounds.max.y,
                group.local_bounds.max.z,
            ],
            _ => Vec::new(),
        }
    }

    /// 实例组是否投射阴影（默认关闭）。
    #[wasm_bindgen]
    pub fn set_instance_cast_shadows(&mut self, name: &str, enabled: bool) -> bool {
        let Some(group) = self.instance_group_mut(name) else {
            return false;
        };
        group.cast_shadows = enabled;
        true
    }

    #[wasm_bindgen]
    pub fn instance_cast_shadows(&self, name: &str) -> bool {
        self.instance_group(name)
            .is_some_and(|group| group.cast_shadows)
    }

    /// 实例化组数量。
    #[wasm_bindgen]
    pub fn instance_group_count(&self) -> u32 {
        self.instance_groups.len() as u32
    }

    /// 最近一次 `set_instance_*` 失败的原因（成功时为空字符串）。
    #[wasm_bindgen]
    pub fn instance_error(&self) -> String {
        self.last_instance_error.clone()
    }

    fn instance_group(&self, name: &str) -> Option<&SceneInstanceGroup> {
        self.instance_index
            .get(name)
            .and_then(|&index| self.instance_groups.get(index))
    }

    fn instance_group_mut(&mut self, name: &str) -> Option<&mut SceneInstanceGroup> {
        let index = *self.instance_index.get(name)?;
        self.instance_groups.get_mut(index)
    }

    /// The base mesh's bounds in mesh space (uploaded geometry carries its
    /// own; built-in primitives are unit-sized).
    fn instance_local_bounds(&self, name: &str) -> Aabb {
        let Some(object) = self.objects.get(name) else {
            return instanced::unit_bounds();
        };
        match object.mesh_slot {
            Some(slot) => self
                .renderer
                .as_ref()
                .and_then(|renderer| renderer.custom_mesh_bounds(slot))
                .unwrap_or_else(instanced::unit_bounds),
            None => instanced::unit_bounds(),
        }
    }

    /// Drop the group (if any) that belonged to `name`.
    fn remove_instance_group(&mut self, name: &str) {
        let Some(index) = self.instance_index.remove(name) else {
            return;
        };
        if index < self.instance_groups.len() {
            self.instance_groups.swap_remove(index);
            // `swap_remove` moved the last entry into `index`; repair it.
            if let Some(moved) = self.instance_groups.get(index) {
                self.instance_index.insert(moved.name.clone(), index);
            }
        }
        self.invalidate_scene_cache();
    }

    // ========== BatchedMesh 多几何合批（P3-3） ==========

    /// 内部上传槽名字：批网格在渲染器的已上传网格表中复用同名槽，
    /// 重建时替换旧 VAO/VBO 而不是不断占用新槽。
    fn batch_mesh_name(name: &str) -> String {
        format!("__batch_mesh__/{name}")
    }

    /// 解析批几何来源：已上传网格优先，其次 7 种内置图元。
    /// 未知名字返回 `None`（不静默降级成立方体）。
    fn resolve_mesh_data(&self, mesh_name: &str) -> Option<webgl2::MeshData> {
        if let Some(renderer) = self.renderer.as_ref() {
            if let Some(slot) = renderer.mesh_slot(mesh_name) {
                return renderer.custom_mesh(slot).map(|mesh| mesh.data.clone());
            }
        }
        match mesh_name {
            "box" | "sphere" | "plane" | "cylinder" | "cone" | "torus" | "capsule" => {
                Some(SceneMesh::from_name(mesh_name).mesh_data())
            }
            _ => None,
        }
    }

    /// 创建多几何合批对象（P3-3）：把**多个不同几何**的多个实例各自的
    /// 变换烘焙进一张合并网格，整批用**一次 draw call** 绘制。
    ///
    /// 返回批 id（>0）；失败返回 0，原因见 [`Self::batch_error`]。批本身
    /// 是普通场景对象（同名），因此 `set_position` / `set_color` /
    /// `set_material` / `set_visible` 作用于整批。`capacity` 是初始实例
    /// 容量（自动增长，上限 100 000 实例）。
    ///
    /// 批内共享对象材质与颜色，不支持逐实例颜色；修改实例后标脏，
    /// 下一次 `render()` 或显式 [`Self::batch_build`] 重新烘焙上传。
    #[wasm_bindgen]
    pub fn create_batched_mesh(&mut self, name: &str, capacity: usize) -> u32 {
        self.last_batched_error.clear();
        if name.trim().is_empty() {
            self.last_batched_error = "batched mesh name must not be empty".into();
            return 0;
        }
        if self.batched_index.contains_key(name) {
            self.last_batched_error = format!("batched mesh '{name}' already exists");
            return 0;
        }
        if self.objects.get(name).is_some() {
            self.last_batched_error = format!("object '{name}' already exists");
            return 0;
        }
        let capacity = capacity.clamp(1, batched::MAX_BATCH_INSTANCES);
        // Placeholder object: `group` never draws until the first build sets
        // a merged mesh slot.
        self.objects.create(name, "group", [1.0, 1.0, 1.0, 1.0]);
        let index = self.batched_meshes.len();
        self.batched_meshes
            .push(batched::BatchedMesh::new(name, capacity));
        self.batched_index.insert(name.to_string(), index);
        let id = self.next_batched_id;
        self.next_batched_id = self.next_batched_id.wrapping_add(1);
        self.invalidate_scene_cache();
        id
    }

    /// 向批注册一个源几何（内置图元名或已上传网格名），返回几何 id
    /// （>=0）；失败返回 -1。源几何数据在注册时缓存，之后移除源网格
    /// 不影响已创建的批。
    #[wasm_bindgen]
    pub fn batch_add_geometry(&mut self, name: &str, source_mesh: &str) -> i32 {
        self.last_batched_error.clear();
        let Some(&index) = self.batched_index.get(name) else {
            self.last_batched_error = format!("no batched mesh named '{name}'");
            return -1;
        };
        let Some(data) = self.resolve_mesh_data(source_mesh) else {
            self.last_batched_error = format!(
                "unknown mesh '{source_mesh}' (expected a primitive or an uploaded mesh)"
            );
            return -1;
        };
        batched::add_geometry(&mut self.batched_meshes[index], source_mesh, data) as i32
    }

    /// 向批添加一个几何实例。`geometry_id` 来自 [`Self::batch_add_geometry`]，
    /// `matrix` 为 16 个列主序 float（空数组表示单位矩阵）。返回实例 id
    /// （>=0）；失败返回 -1。
    #[wasm_bindgen]
    pub fn batch_add_instance(&mut self, name: &str, geometry_id: u32, matrix: &[f32]) -> i32 {
        self.last_batched_error.clear();
        let Some(&index) = self.batched_index.get(name) else {
            self.last_batched_error = format!("no batched mesh named '{name}'");
            return -1;
        };
        let matrix = match batched::parse_matrix("batch_add_instance", matrix) {
            Ok(matrix) => matrix,
            Err(error) => {
                self.last_batched_error = error;
                return -1;
            }
        };
        match batched::add_instance(&mut self.batched_meshes[index], geometry_id, matrix) {
            Ok(instance) => instance as i32,
            Err(error) => {
                self.last_batched_error = error;
                -1
            }
        }
    }

    /// 更新批内某个实例的变换（16 个列主序 float；空数组 = 单位矩阵）。
    /// 成功标脏，下一次 `render()` / `batch_build` 重新烘焙。
    #[wasm_bindgen]
    pub fn batch_set_instance_matrix(&mut self, name: &str, instance: u32, matrix: &[f32]) -> bool {
        self.last_batched_error.clear();
        let Some(&index) = self.batched_index.get(name) else {
            self.last_batched_error = format!("no batched mesh named '{name}'");
            return false;
        };
        let matrix = match batched::parse_matrix("batch_set_instance_matrix", matrix) {
            Ok(matrix) => matrix,
            Err(error) => {
                self.last_batched_error = error;
                return false;
            }
        };
        match batched::set_instance_matrix(&mut self.batched_meshes[index], instance as usize, matrix)
        {
            Ok(()) => true,
            Err(error) => {
                self.last_batched_error = error;
                false
            }
        }
    }

    /// 显示/隐藏批内单个实例（隐藏实例不进入合并网格，重建后不占顶点）。
    #[wasm_bindgen]
    pub fn batch_set_instance_visible(&mut self, name: &str, instance: u32, visible: bool) -> bool {
        self.last_batched_error.clear();
        let Some(&index) = self.batched_index.get(name) else {
            self.last_batched_error = format!("no batched mesh named '{name}'");
            return false;
        };
        match batched::set_instance_visible(&mut self.batched_meshes[index], instance as usize, visible)
        {
            Ok(()) => true,
            Err(error) => {
                self.last_batched_error = error;
                false
            }
        }
    }

    /// 立即烘焙并上传批的合并网格（脏时；已构建且干净时为 no-op）。
    /// `render()` 会自动对脏批调用同一路径。
    #[wasm_bindgen]
    pub fn batch_build(&mut self, name: &str) -> bool {
        self.last_batched_error.clear();
        self.build_batched_mesh(name)
    }

    /// 批内当前实例总数（含隐藏实例）。
    #[wasm_bindgen]
    pub fn batch_instance_count(&self, name: &str) -> u32 {
        self.batched_mesh(name)
            .map(|batch| batch.instances.len() as u32)
            .unwrap_or(0)
    }

    /// 批内当前可见实例数。
    #[wasm_bindgen]
    pub fn batch_visible_count(&self, name: &str) -> u32 {
        self.batched_mesh(name)
            .map(|batch| batched::visible_count(batch) as u32)
            .unwrap_or(0)
    }

    /// 批内已注册的源几何数量。
    #[wasm_bindgen]
    pub fn batch_geometry_count(&self, name: &str) -> u32 {
        self.batched_mesh(name)
            .map(|batch| batch.geometries.len() as u32)
            .unwrap_or(0)
    }

    /// 批成功上传 GPU 的次数（验证静态帧不重复烘焙上传）。
    #[wasm_bindgen]
    pub fn batch_build_count(&self, name: &str) -> u32 {
        self.batched_mesh(name)
            .map(|batch| batch.build_count)
            .unwrap_or(0)
    }

    /// 上次构建后的合并顶点数。
    #[wasm_bindgen]
    pub fn batch_vertex_count(&self, name: &str) -> u32 {
        self.batched_mesh(name).map(|batch| batch.vertices).unwrap_or(0)
    }

    /// 上次构建后的合并三角形数。
    #[wasm_bindgen]
    pub fn batch_triangle_count(&self, name: &str) -> u32 {
        self.batched_mesh(name)
            .map(|batch| batch.triangles)
            .unwrap_or(0)
    }

    /// 上次构建后的批空间包围体 `[minX,minY,minZ, maxX,maxY,maxZ]`；
    /// 尚未构建或没有可见实例时为空数组。
    #[wasm_bindgen]
    pub fn batch_bounds(&self, name: &str) -> Vec<f32> {
        match self.batched_mesh(name).and_then(|batch| batch.bounds) {
            Some(bounds) => vec![
                bounds.min.x,
                bounds.min.y,
                bounds.min.z,
                bounds.max.x,
                bounds.max.y,
                bounds.max.z,
            ],
            None => Vec::new(),
        }
    }

    /// 读回批内单个实例的矩阵（16 个 float；越界返回空数组）。
    #[wasm_bindgen]
    pub fn batch_instance_matrix(&self, name: &str, instance: u32) -> Vec<f32> {
        self.batched_mesh(name)
            .and_then(|batch| batch.instances.get(instance as usize))
            .map(|instance| instance.matrix.to_cols_array().to_vec())
            .unwrap_or_default()
    }

    /// 读回批内单个实例的可见标记（越界返回 `false`）。
    #[wasm_bindgen]
    pub fn batch_instance_visible(&self, name: &str, instance: u32) -> bool {
        self.batched_mesh(name)
            .and_then(|batch| batch.instances.get(instance as usize))
            .map(|instance| instance.visible)
            .unwrap_or(false)
    }

    /// 是否存在名为 `name` 的批。
    #[wasm_bindgen]
    pub fn batch_exists(&self, name: &str) -> bool {
        self.batched_index.contains_key(name)
    }

    /// 当前批数量。
    #[wasm_bindgen]
    pub fn batch_count(&self) -> u32 {
        self.batched_meshes.len() as u32
    }

    /// 最近一次批操作失败的原因（成功时为空字符串）。
    #[wasm_bindgen]
    pub fn batch_error(&self) -> String {
        self.last_batched_error.clone()
    }

    fn batched_mesh(&self, name: &str) -> Option<&batched::BatchedMesh> {
        self.batched_index
            .get(name)
            .and_then(|&index| self.batched_meshes.get(index))
    }

    /// Drop a batch's CPU record and its internal uploaded mesh.
    fn drop_batched_mesh(&mut self, name: &str) {
        let Some(index) = self.batched_index.remove(name) else {
            return;
        };
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.remove_mesh(&Self::batch_mesh_name(name));
        }
        if index < self.batched_meshes.len() {
            self.batched_meshes.swap_remove(index);
            // `swap_remove` moved the last entry into `index`; repair it.
            if let Some(moved) = self.batched_meshes.get(index) {
                self.batched_index.insert(moved.name.clone(), index);
            }
        }
        self.invalidate_scene_cache();
    }

    /// Bake every dirty batch before the scene snapshot is rebuilt.
    fn flush_dirty_batches(&mut self) {
        if self.batched_meshes.is_empty() {
            return;
        }
        let names: Vec<String> = self
            .batched_meshes
            .iter()
            .filter(|batch| batch.dirty || !batch.built)
            .map(|batch| batch.name.clone())
            .collect();
        for name in names {
            self.build_batched_mesh(&name);
        }
    }

    fn build_batched_mesh(&mut self, name: &str) -> bool {
        let Some(&index) = self.batched_index.get(name) else {
            self.last_batched_error = format!("no batched mesh named '{name}'");
            return false;
        };
        if self.batched_meshes[index].built && !self.batched_meshes[index].dirty {
            return true;
        }
        let merged = match batched::merge_visible(&self.batched_meshes[index]) {
            Ok(merged) => merged,
            Err(error) => {
                self.last_batched_error = error;
                return false;
            }
        };
        let internal = Self::batch_mesh_name(name);
        match merged {
            None => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.remove_mesh(&internal);
                }
                if let Some(object) = self.objects.get_mut(name) {
                    object.mesh_slot = None;
                    object.mesh_type = "group".to_string();
                }
                let batch = &mut self.batched_meshes[index];
                batch.vertices = 0;
                batch.triangles = 0;
                batch.visible_instances = 0;
                batch.bounds = None;
                batch.built = true;
                batch.dirty = false;
                self.invalidate_scene_cache();
                true
            }
            Some(merged) => {
                let Some(renderer) = self.renderer.as_mut() else {
                    self.last_batched_error = "renderer not initialized".into();
                    return false;
                };
                let slot = match renderer.upload_mesh_interleaved(&internal, merged.data) {
                    Ok(slot) => slot,
                    Err(error) => {
                        self.last_batched_error = format!("batch `{name}`: {error}");
                        return false;
                    }
                };
                let Some(object) = self.objects.get_mut(name) else {
                    self.last_batched_error =
                        format!("batched mesh backing object '{name}' is missing");
                    return false;
                };
                object.mesh_slot = Some(slot);
                // Any non-`group` mesh type works; the uploaded slot wins.
                object.mesh_type = "box".to_string();
                let batch = &mut self.batched_meshes[index];
                batch.vertices = merged.vertices;
                batch.triangles = merged.triangles;
                batch.visible_instances = merged.visible_instances;
                batch.bounds = Some(merged.bounds);
                batch.built = true;
                batch.build_count = batch.build_count.wrapping_add(1);
                batch.dirty = false;
                self.invalidate_scene_cache();
                true
            }
        }
    }

    // ========== `.boxscene` v1（P2-D1） ==========

    /// 校验 `.boxscene` v1 文档，返回 `{ok, errors, warnings}` JSON。
    ///
    /// 不改变引擎状态；`errors` 为空即 `ok: true`，`warnings` 为非阻塞提示
    /// （未知字段、v1 未实现的环境贴图等）。
    #[wasm_bindgen]
    pub fn boxscene_validate(&self, json: &str) -> String {
        boxengine_format::validate_str(json).to_json()
    }

    /// 最近一次 [`Self::boxscene_load`] 的非阻塞警告，格式 `"$path: message"`。
    #[wasm_bindgen]
    pub fn boxscene_warnings(&self) -> Vec<String> {
        self.last_boxscene_warnings.clone()
    }

    /// 最近一次 [`Self::boxscene_load`] 引用了、但尚未以同名上传的贴图资产 id。
    ///
    /// 贴图上传是异步的（浏览器需要 fetch + 解码）；先调用
    /// `upload_texture(id, ...)` 再 `boxscene_load`，或使用 JS SDK 的
    /// `loadBoxScene()`（自动完成 fetch/解码/上传）。返回空数组表示全部绑定成功。
    #[wasm_bindgen]
    pub fn boxscene_missing_textures(&self) -> Vec<String> {
        self.last_boxscene_missing_textures.clone()
    }

    /// 载入 `.boxscene` v1：先校验，再清空场景并应用节点/层级/灯光/相机/材质。
    ///
    /// 校验失败时**不改动引擎状态**，并以 JSON 字符串（与
    /// [`Self::boxscene_validate`] 同结构）作为错误抛出。
    #[wasm_bindgen]
    pub fn boxscene_load(&mut self, json: &str) -> Result<(), JsValue> {
        let (scene, warnings) = boxengine_format::parse(json)
            .map_err(|report| JsValue::from_str(&report.to_json()))?;
        self.last_boxscene_warnings = warnings
            .iter()
            .map(|w| format!("{}: {}", w.path, w.message))
            .collect();
        self.last_boxscene_missing_textures.clear();

        // "打开场景"语义：先清空，再应用。
        self.clear_scene();
        self.camera = SceneCamera::default();

        if let Some(background) = scene.scene.background.as_deref() {
            if let Some([r, g, b]) = boxengine_format::parse_hex(background) {
                self.set_clear_color(r, g, b, 1.0);
            }
        }

        if let Some(camera) = scene.scene.cameras.first() {
            self.set_camera(
                camera.position[0],
                camera.position[1],
                camera.position[2],
                camera.target[0],
                camera.target[1],
                camera.target[2],
            );
            self.set_camera_fov(camera.fov);
            self.set_camera_clip(camera.near, camera.far);
        }

        for node in &scene.scene.nodes {
            match node.r#type.as_str() {
                "Group" => {
                    self.create_group(&node.id);
                }
                _ => {
                    let kind = node
                        .geometry
                        .as_ref()
                        .map(|g| g.kind.as_str())
                        .unwrap_or("box");
                    self.create_mesh(&node.id, boxengine_format::geometry_mesh_name(kind));
                }
            }

            let transform = &node.transform;
            let _ = self.set_position(
                &node.id,
                transform.position[0],
                transform.position[1],
                transform.position[2],
            );
            let _ = self.set_rotation(
                &node.id,
                transform.rotation[0],
                transform.rotation[1],
                transform.rotation[2],
            );

            // 几何参数先换算成图元缩放，再乘节点自身的 transform.scale。
            let geometry_scale = node
                .geometry
                .as_ref()
                .map(|g| boxengine_format::geometry_scale(&g.kind, &g.params))
                .unwrap_or([1.0, 1.0, 1.0]);
            let _ = self.set_scale(
                &node.id,
                geometry_scale[0] * transform.scale[0],
                geometry_scale[1] * transform.scale[1],
                geometry_scale[2] * transform.scale[2],
            );

            if node.visible == Some(false) {
                let _ = self.set_visible(&node.id, false);
            }
            if node.cast_shadow == Some(false) {
                let _ = self.set_cast_shadows(&node.id, false);
            }

            if let Some(material) = &node.material {
                let colour = boxengine_format::parse_hex(&material.color).unwrap_or([1.0; 3]);
                let _ = self.set_color(
                    &node.id,
                    colour[0],
                    colour[1],
                    colour[2],
                    material.opacity,
                );
                let _ = self.set_material(&node.id, &material.kind);
                let _ = self.set_material_roughness(&node.id, material.roughness);
                let _ = self.set_material_metallic(&node.id, material.metalness);
                if material.alpha_test > 0.0 {
                    let _ = self.set_alpha_cutoff(&node.id, material.alpha_test);
                }
                if material.map.is_some()
                    || material.uv_repeat.is_some()
                    || material.uv_offset.is_some()
                {
                    let repeat = material.uv_repeat.unwrap_or([1.0, 1.0]);
                    let offset = material.uv_offset.unwrap_or([0.0, 0.0]);
                    let _ = self.set_uv_transform(
                        &node.id,
                        repeat[0],
                        repeat[1],
                        offset[0],
                        offset[1],
                    );
                }
                if material.uv_rotation.is_some() || material.uv_center.is_some() {
                    let rotation = material.uv_rotation.unwrap_or(0.0);
                    let center = material.uv_center.unwrap_or([0.0, 0.0]);
                    let _ = self.set_uv_rotation(&node.id, rotation, center[0], center[1]);
                }
                if let Some(map) = material.map.as_deref() {
                    if !self.set_material_texture(&node.id, map)
                        && !self
                            .last_boxscene_missing_textures
                            .iter()
                            .any(|known| known == map)
                    {
                        self.last_boxscene_missing_textures.push(map.to_string());
                    }
                }
                if let Some(emissive) = material
                    .emissive
                    .as_deref()
                    .and_then(boxengine_format::parse_hex)
                {
                    let _ = self.set_material_emissive(&node.id, emissive[0], emissive[1], emissive[2]);
                }
            }
        }

        // 层级：节点全部创建完成后再连父子，顺序不影响结果。
        for node in &scene.scene.nodes {
            for child in &node.children {
                let _ = self.set_parent(child, &node.id);
            }
        }

        for light in &scene.scene.lights {
            self.create_light(&light.id, &light.r#type);
            let colour = boxengine_format::parse_hex(&light.color).unwrap_or([1.0; 3]);
            let _ = self.set_color(&light.id, colour[0], colour[1], colour[2], 1.0);
            let _ = self.set_position(
                &light.id,
                light.position[0],
                light.position[1],
                light.position[2],
            );
            let _ = self.set_light_intensity(&light.id, light.intensity);
            if let Some(direction) = light.direction {
                let _ = self.set_light_direction(&light.id, direction[0], direction[1], direction[2]);
            }
            if let Some(range) = light.range {
                let _ = self.set_light_range(&light.id, range);
            }
            if let Some(angle) = light.angle {
                let _ = self.set_light_cone_degrees(&light.id, angle * 0.6, angle);
            }
        }

        // 阴影：方向光/点光/聚光共用全局阴影开关（P3-12），任一投影光源请求即开启。
        if scene.scene.lights.iter().any(|light| {
            light.cast_shadow == Some(true)
                && matches!(light.r#type.as_str(), "directional" | "point" | "spot")
        }) {
            let _ = self.set_shadows_enabled(true);
        }

        console::log_1(
            &format!(
                ".boxscene loaded: {} nodes, {} lights, {} warnings",
                scene.scene.nodes.len(),
                scene.scene.lights.len(),
                self.last_boxscene_warnings.len()
            )
            .into(),
        );
        Ok(())
    }

    /// 创建一个空的 Group 节点（不绘制，只承载层级变换）。
    #[wasm_bindgen]
    pub fn create_group(&mut self, name: &str) -> u32 {
        self.drop_batched_mesh(name);
        self.objects.create(name, "group", [1.0, 1.0, 1.0, 1.0])
    }

    /// 设置相机近/远裁剪面（`.boxscene` 的 `camera.near` / `camera.far`）。
    #[wasm_bindgen]
    pub fn set_camera_clip(&mut self, near: f32, far: f32) {
        if near.is_finite() && far.is_finite() && near > 0.0 && far > near {
            self.camera.near = near;
            self.camera.far = far;
        }
    }

    /// 设置自发光颜色（线性 0..1），`.boxscene` 的 `material.emissive`。
    #[wasm_bindgen]
    pub fn set_material_emissive(&mut self, name: &str, r: f32, g: f32, b: f32) -> bool {
        let Some(object) = self.objects.get_mut(name) else {
            return false;
        };
        object.material.emissive = [r.max(0.0), g.max(0.0), b.max(0.0)];
        true
    }

    /// 从 JSON 加载场景
    #[wasm_bindgen]
    pub fn load_scene_from_json(&mut self, json: &str) -> Result<(), JsValue> {
        console::log_1(&"Loading scene from JSON".into());
        
        // 解析 JSON
        let value: serde_json::Value = serde_json::from_str(json)
            .map_err(|e| JsValue::from_str(&format!("JSON parse error: {}", e)))?;
        
        // 解析对象
        if let Some(objects) = value.get("objects").and_then(|v| v.as_array()) {
            for obj in objects {
                if let Some(name) = obj.get("name").and_then(|v| v.as_str()) {
                    let mesh_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("box");
                    self.create_mesh(name, mesh_type);
                    
                    // 设置位置
                    if let Some(pos) = obj.get("position").and_then(|v| v.as_array()) {
                        if pos.len() >= 3 {
                            let x = pos[0].as_f64().unwrap_or(0.0) as f32;
                            let y = pos[1].as_f64().unwrap_or(0.0) as f32;
                            let z = pos[2].as_f64().unwrap_or(0.0) as f32;
                            self.set_position(name, x, y, z);
                        }
                    }
                    
                    // 设置旋转
                    if let Some(rot) = obj.get("rotation").and_then(|v| v.as_array()) {
                        if rot.len() >= 3 {
                            let x = rot[0].as_f64().unwrap_or(0.0) as f32;
                            let y = rot[1].as_f64().unwrap_or(0.0) as f32;
                            let z = rot[2].as_f64().unwrap_or(0.0) as f32;
                            self.set_rotation(name, x, y, z);
                        }
                    }
                    
                    // 设置缩放
                    if let Some(scl) = obj.get("scale").and_then(|v| v.as_array()) {
                        if scl.len() >= 3 {
                            let x = scl[0].as_f64().unwrap_or(1.0) as f32;
                            let y = scl[1].as_f64().unwrap_or(1.0) as f32;
                            let z = scl[2].as_f64().unwrap_or(1.0) as f32;
                            self.set_scale(name, x, y, z);
                        }
                    }
                }
            }
        }
        
        console::log_1(&format!("Loaded scene with {} objects", self.objects.len()).into());
        
        Ok(())
    }
    
    /// 导出场景为 JSON
    #[wasm_bindgen]
    pub fn export_scene_to_json(&self) -> String {
        let mut objects = Vec::new();
        
        for (name, obj) in self.objects.iter() {
            let node = self.objects.graph().node(obj.node);
            let position = node.map(|n| n.position()).unwrap_or(glam::Vec3::ZERO);
            let rotation = node.map(|n| n.euler_xyz()).unwrap_or([0.0; 3]);
            let scale = node.map(|n| n.scale()).unwrap_or(glam::Vec3::ONE);
            let visible = node.map(|n| n.meta().visible).unwrap_or(true);
            let object_json = serde_json::json!({
                "name": name,
                "type": obj.mesh_type,
                "position": [position.x, position.y, position.z],
                "rotation": rotation,
                "scale": [scale.x, scale.y, scale.z],
                "visible": visible,
                "color": obj.color,
            });
            objects.push(object_json);
        }
        
        let scene = serde_json::json!({
            "objects": objects,
        });
        
        serde_json::to_string(&scene).unwrap_or_else(|_| "{}".to_string())
    }
    
    /// 销毁引擎
    #[wasm_bindgen]
    pub fn destroy(&mut self) {
        console::log_1(&"Destroying BoxEngineWasm".into());
        self.objects.clear();
        self.physics_bodies.clear();
        self.physics_world = None;
        self.character = None;
        self.character_object = None;
        self.joints.clear();
        self.joint_handles.clear();
        self.last_raycast_body = None;
        self.instance_groups.clear();
        self.instance_index.clear();
        self.last_instance_error.clear();
        self.lod_levels.clear();
        self.invalidate_scene_cache();
        self.last_lod_error.clear();
        self.initialized = false;
    }
    
    // ========== 物理系统方法 ==========
    
    /// 初始化物理世界
    #[wasm_bindgen]
    pub fn init_physics(&mut self, gravity_x: f32, gravity_y: f32, gravity_z: f32) {
        let mut world = PhysicsWorld::new();
        world.set_gravity(gravity_x, gravity_y, gravity_z);
        self.physics_world = Some(world);
        // 新世界意味着旧句柄全部失效。
        self.physics_bodies.clear();
        self.character = None;
        self.character_object = None;
        self.joints.clear();
        self.joint_handles.clear();
        self.next_joint_handle = 1;
        self.last_raycast_body = None;
        console::log_1(&format!("Physics initialized with gravity: {}, {}, {}", gravity_x, gravity_y, gravity_z).into());
    }
    
    /// 检查物理世界是否已初始化
    #[wasm_bindgen]
    pub fn is_physics_initialized(&self) -> bool {
        self.physics_world.is_some()
    }
    
    /// 设置物理重力
    #[wasm_bindgen]
    pub fn set_physics_gravity(&mut self, x: f32, y: f32, z: f32) -> bool {
        if let Some(world) = &mut self.physics_world {
            world.set_gravity(x, y, z);
            true
        } else {
            false
        }
    }
    
    /// 为对象添加物理刚体（动态）。
    ///
    /// 碰撞体由对象的 `mesh_type` 与 `scale` 推导，保证视觉与物理一致：
    /// `box` → 长方体、`sphere` → 球、`plane` → 水平面。
    #[wasm_bindgen]
    pub fn add_physics_body(&mut self, name: &str, mass: f32) -> bool {
        if self.objects.get(name).and_then(|o| o.light).is_some() {
            return false; // lights are not simulation objects
        }
        let (collider, position) = self.inferred_collider(name);
        if let Some(world) = &mut self.physics_world {
            let mut body = if mass > 0.0 {
                let mut body = RigidBody::dynamic();
                body.set_mass(mass);
                body
            } else {
                RigidBody::static_body()
            };
            // 引擎默认值：不反弹 + 较高摩擦，避免堆叠抖动。
            body.set_restitution(0.0);
            body.set_friction(0.6);
            body.set_position(position);

            let body_id = world.add_body(body, collider);
            
            self.physics_bodies.insert(name.to_string(), body_id);
            
            // 更新对象的物理体ID
            if let Some(obj) = self.objects.get_mut(name) {
                obj.physics_body_id = Some(body_id);
            }
            
            console::log_1(&format!("Added physics body for '{}' with id: {}", name, body_id).into());
            true
        } else {
            false
        }
    }
    
    /// 为对象添加无限斜平面静态碰撞体（P2-C6 斜坡）。
    ///
    /// 视觉可以是旋转过的盒/平面网格；碰撞用解析平面 `n·p = distance`
    /// （法线自动归一化）。世界坐标，与对象位置无关。
    #[wasm_bindgen]
    pub fn add_static_plane(&mut self, name: &str, nx: f32, ny: f32, nz: f32, distance: f32) -> bool {
        if self.physics_bodies.contains_key(name) {
            return false;
        }
        let normal = glam::Vec3::new(nx, ny, nz);
        if normal.length_squared() < 1.0e-8 {
            return false;
        }
        let length = normal.length();
        let normal = normal / length;
        let Some(world) = &mut self.physics_world else {
            return false;
        };
        let mut body = RigidBody::static_body();
        body.set_restitution(0.0);
        body.set_friction(0.8);
        let body_id = world.add_body(body, Collider::plane(normal, distance / length));
        self.physics_bodies.insert(name.to_string(), body_id);
        if let Some(obj) = self.objects.get_mut(name) {
            obj.physics_body_id = Some(body_id);
        }
        true
    }

    /// 为对象添加静态物理刚体。
    #[wasm_bindgen]
    pub fn add_static_physics_body(&mut self, name: &str) -> bool {
        if self.objects.get(name).and_then(|o| o.light).is_some() {
            return false;
        }
        let (collider, position) = self.inferred_collider(name);
        if let Some(world) = &mut self.physics_world {
            let mut body = RigidBody::static_body();
            body.set_restitution(0.0);
            body.set_friction(0.6);
            body.set_position(position);

            let body_id = world.add_body(body, collider);
            
            self.physics_bodies.insert(name.to_string(), body_id);
            
            if let Some(obj) = self.objects.get_mut(name) {
                obj.physics_body_id = Some(body_id);
            }
            
            console::log_1(&format!("Added static physics body for '{}' with id: {}", name, body_id).into());
            true
        } else {
            false
        }
    }
    
    /// 移除对象的物理刚体
    #[wasm_bindgen]
    pub fn remove_physics_body(&mut self, name: &str) -> bool {
        if let Some(world) = &mut self.physics_world {
            if let Some(body_id) = self.physics_bodies.remove(name) {
                world.remove_body(body_id);
                
                if let Some(obj) = self.objects.get_mut(name) {
                    obj.physics_body_id = None;
                }
                
                console::log_1(&format!("Removed physics body for '{}'", name).into());
                return true;
            }
        }
        false
    }
    
    /// 设置物理体位置
    #[wasm_bindgen]
    pub fn set_physics_position(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        if let Some(&body_id) = self.physics_bodies.get(name) {
            if let Some(world) = &mut self.physics_world {
                if let Some(body) = world.get_body_mut(body_id) {
                    body.set_position(glam::Vec3::new(x, y, z));
                    world.wake_body(body_id);
                    return true;
                }
            }
        }
        false
    }
    
    /// 获取物理体位置
    #[wasm_bindgen]
    pub fn get_physics_position(&self, name: &str) -> Option<Vec<f32>> {
        if let Some(world) = &self.physics_world {
            if let Some(&body_id) = self.physics_bodies.get(name) {
                if let Some(body) = world.get_body(body_id) {
                    let pos = body.position();
                    return Some(vec![pos.x, pos.y, pos.z]);
                }
            }
        }
        None
    }
    
    /// 设置物理体速度
    #[wasm_bindgen]
    pub fn set_physics_velocity(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        if let Some(&body_id) = self.physics_bodies.get(name) {
            if let Some(world) = &mut self.physics_world {
                if let Some(body) = world.get_body_mut(body_id) {
                    body.set_velocity(glam::Vec3::new(x, y, z));
                    world.wake_body(body_id);
                    return true;
                }
            }
        }
        false
    }

    /// 设置物理材质（摩擦系数、恢复系数）。运行中的物体会被唤醒。
    #[wasm_bindgen]
    pub fn set_physics_material(&mut self, name: &str, friction: f32, restitution: f32) -> bool {
        if let Some(&body_id) = self.physics_bodies.get(name) {
            if let Some(world) = &mut self.physics_world {
                if let Some(body) = world.get_body_mut(body_id) {
                    body.set_friction(friction.clamp(0.0, 1.0));
                    body.set_restitution(restitution.clamp(0.0, 1.0));
                    world.wake_body(body_id);
                    return true;
                }
            }
        }
        false
    }
    
    /// 开关单个刚体的重力（例如滑门、悬浮平台）。
    #[wasm_bindgen]
    pub fn set_physics_use_gravity(&mut self, name: &str, enabled: bool) -> bool {
        if let Some(&body_id) = self.physics_bodies.get(name) {
            if let Some(world) = &mut self.physics_world {
                if let Some(body) = world.get_body_mut(body_id) {
                    body.set_use_gravity(enabled);
                    world.wake_body(body_id);
                    return true;
                }
            }
        }
        false
    }

    /// 获取物理体速度
    #[wasm_bindgen]
    pub fn get_physics_velocity(&self, name: &str) -> Option<Vec<f32>> {
        if let Some(world) = &self.physics_world {
            if let Some(&body_id) = self.physics_bodies.get(name) {
                if let Some(body) = world.get_body(body_id) {
                    let vel = body.velocity();
                    return Some(vec![vel.x, vel.y, vel.z]);
                }
            }
        }
        None
    }
    
    /// 对物理体施加力
    #[wasm_bindgen]
    pub fn apply_physics_force(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        if let Some(world) = &mut self.physics_world {
            if let Some(&body_id) = self.physics_bodies.get(name) {
                if let Some(body) = world.get_body_mut(body_id) {
                    body.apply_force(glam::Vec3::new(x, y, z));
                    return true;
                }
            }
        }
        false
    }
    
    /// 对物理体施加冲量
    #[wasm_bindgen]
    pub fn apply_physics_impulse(&mut self, name: &str, x: f32, y: f32, z: f32) -> bool {
        if let Some(world) = &mut self.physics_world {
            if let Some(&body_id) = self.physics_bodies.get(name) {
                if let Some(body) = world.get_body_mut(body_id) {
                    body.apply_impulse(glam::Vec3::new(x, y, z));
                    return true;
                }
            }
        }
        false
    }
    
    /// 物理模拟一步
    #[wasm_bindgen]
    pub fn physics_step(&mut self, delta_time: f32) -> bool {
        if let Some(world) = &mut self.physics_world {
            world.step(delta_time);
            
            // 同步物理体位置到对象（写入场景图节点的本地变换）
            for (name, &body_id) in &self.physics_bodies {
                if let Some(body) = world.get_body(body_id) {
                    // 无限平面没有“位置”，不要把它拖回原点。
                    if world
                        .get_collider(body_id)
                        .map(|collider| matches!(collider.shape(), boxengine_physics::ColliderShape::Plane { .. }))
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    let pos = body.position();
                    if let Some(node) = self.objects.node(name) {
                        let _ = self.objects.graph_mut().set_position(node, pos);
                    }
                }
            }
            
            return true;
        }
        false
    }
    
    /// 当前物理体数量。
    #[wasm_bindgen]
    pub fn physics_body_count(&self) -> usize {
        self.physics_bodies.len()
    }

    /// 当前处于睡眠状态的物理体数量。
    #[wasm_bindgen]
    pub fn physics_sleeping_count(&self) -> usize {
        let Some(world) = &self.physics_world else {
            return 0;
        };
        self.physics_bodies
            .values()
            .filter(|id| world.is_sleeping(**id).unwrap_or(false))
            .count()
    }

    /// 最近一次 step 的统计：`[宽相对, 流形, 接触点, 清醒体, 睡眠体]`。
    #[wasm_bindgen]
    pub fn physics_step_stats(&self) -> Vec<u32> {
        let Some(world) = &self.physics_world else {
            return vec![0; 5];
        };
        let stats = world.last_stats();
        vec![
            stats.broadphase_pairs as u32,
            stats.manifolds as u32,
            stats.contact_points as u32,
            stats.awake_bodies as u32,
            stats.sleeping_bodies as u32,
            stats.joints as u32,
        ]
    }

    // ===== 角色控制器（P2-C6）=============================================

    /// 用场景对象 `name` 的当前位置创建角色控制器。
    ///
    /// `height` 是胶囊圆柱段长度（总高 = height + 2 * radius）。
    #[wasm_bindgen]
    pub fn init_character(&mut self, name: &str, radius: f32, height: f32, step_height: f32) -> bool {
        let Some(node) = self.objects.node(name) else {
            return false;
        };
        let Some(position) = self.objects.graph().node(node).map(|node| node.position()) else {
            return false;
        };
        let mut controller = CharacterController::new(radius, height);
        controller.set_step_height(step_height);
        controller.set_position(position);
        self.character = Some(controller);
        self.character_object = Some(name.to_string());
        true
    }

    /// 推进角色一步；返回 `[x, y, z, grounded, steppedUp, hits]`。
    #[wasm_bindgen]
    pub fn character_move(
        &mut self,
        dx: f32,
        dy: f32,
        dz: f32,
        delta_time: f32,
    ) -> Option<Vec<f32>> {
        let dt = if delta_time.is_finite() && delta_time > 0.0 {
            delta_time
        } else {
            1.0 / 60.0
        };
        let world = self.physics_world.as_ref()?;
        let result = {
            let controller = self.character.as_mut()?;
            controller.move_character(world, glam::Vec3::new(dx, dy, dz), dt)
        };
        let controller = self.character.as_ref()?;
        let position = controller.position();
        if let Some(name) = self.character_object.as_ref() {
            if let Some(node) = self.objects.node(name) {
                let _ = self.objects.graph_mut().set_position(node, position);
            }
        }
        Some(vec![
            position.x,
            position.y,
            position.z,
            if result.grounded { 1.0 } else { 0.0 },
            result.stepped_up as f32,
            result.hits as f32,
        ])
    }

    /// 角色跳跃；仅在地面时生效。
    #[wasm_bindgen]
    pub fn character_jump(&mut self, speed: f32) -> bool {
        self.character
            .as_mut()
            .map(|controller| controller.jump(speed))
            .unwrap_or(false)
    }

    /// 角色当前位置 `[x, y, z]`。
    #[wasm_bindgen]
    pub fn character_position(&self) -> Option<Vec<f32>> {
        self.character.as_ref().map(|controller| {
            let position = controller.position();
            vec![position.x, position.y, position.z]
        })
    }

    /// 直接放置角色（瞬移/重生），不会与场景做扫掠。
    #[wasm_bindgen]
    pub fn character_set_position(&mut self, x: f32, y: f32, z: f32) -> bool {
        let Some(controller) = self.character.as_mut() else {
            return false;
        };
        controller.set_position(glam::Vec3::new(x, y, z));
        if let Some(name) = self.character_object.as_ref() {
            if let Some(node) = self.objects.node(name) {
                let _ = self.objects.graph_mut().set_position(node, glam::Vec3::new(x, y, z));
            }
        }
        true
    }

    /// 角色是否贴地。
    #[wasm_bindgen]
    pub fn character_grounded(&self) -> bool {
        self.character
            .as_ref()
            .map(|controller| controller.is_grounded())
            .unwrap_or(false)
    }

    /// 移除角色控制器（视觉对象保留）。
    #[wasm_bindgen]
    pub fn remove_character(&mut self) -> bool {
        let removed = self.character.take().is_some();
        self.character_object = None;
        removed
    }

    // ===== 关节（P2-C8）===================================================

    /// 创建关节，返回 JS 侧句柄。
    ///
    /// `kind`: `fixed` | `fixed_at` | `hinge` | `slider` | `ball` | `distance`。
    /// `anchor` 是世界坐标；`axis` 只对 hinge/slider 有意义。
    /// `limitMin < limitMax` 时为 slider 设置行程限制；`breakingForce > 0`
    /// 时超过反力会断开并产生断裂事件。
    #[wasm_bindgen]
    #[allow(clippy::too_many_arguments)]
    pub fn add_joint(
        &mut self,
        kind: &str,
        body_a: &str,
        body_b: &str,
        anchor_x: f32,
        anchor_y: f32,
        anchor_z: f32,
        axis_x: f32,
        axis_y: f32,
        axis_z: f32,
        limit_min: f32,
        limit_max: f32,
        breaking_force: f32,
    ) -> Option<u32> {
        let id_a = *self.physics_bodies.get(body_a)?;
        let id_b = *self.physics_bodies.get(body_b)?;
        let anchor = glam::Vec3::new(anchor_x, anchor_y, anchor_z);
        let axis = glam::Vec3::new(axis_x, axis_y, axis_z);
        let mut joint = match kind {
            "fixed" => Joint::fixed(id_a, id_b),
            "fixed_at" => Joint::fixed_at(id_a, id_b, anchor),
            "hinge" => Joint::hinge(id_a, id_b, anchor, axis),
            "slider" => Joint::slider(id_a, id_b, anchor, axis),
            "ball" | "ball_socket" | "ball-socket" => Joint::ball_socket(id_a, id_b, anchor),
            "distance" => Joint::distance(id_a, id_b),
            _ => return None,
        };
        if kind == "slider" && limit_min < limit_max {
            joint.set_limits(limit_min, limit_max);
        }
        if breaking_force > 0.0 {
            joint.set_breaking_force(breaking_force);
        }

        let world = self.physics_world.as_mut()?;
        let joint_id = world.add_joint(joint)?;
        let handle = self.next_joint_handle;
        self.next_joint_handle += 1;
        self.joints.insert(handle, joint_id);
        self.joint_handles.insert(joint_id, handle);
        Some(handle)
    }

    /// 移除关节句柄。
    #[wasm_bindgen]
    pub fn remove_joint(&mut self, handle: u32) -> bool {
        let Some(joint_id) = self.joints.remove(&handle) else {
            return false;
        };
        self.joint_handles.remove(&joint_id);
        self.physics_world
            .as_mut()
            .map(|world| world.remove_joint(joint_id))
            .unwrap_or(false)
    }

    /// 当前关节数量。
    #[wasm_bindgen]
    pub fn joint_count(&self) -> usize {
        self.physics_world
            .as_ref()
            .map(|world| world.joint_count())
            .unwrap_or(0)
    }

    /// 关节最近一次求解的约束反力（N）。
    #[wasm_bindgen]
    pub fn joint_reaction_force(&self, handle: u32) -> Option<f32> {
        let joint_id = *self.joints.get(&handle)?;
        let world = self.physics_world.as_ref()?;
        world.joint_reaction_force(joint_id)
    }

    /// 本帧断裂的关节数量。
    #[wasm_bindgen]
    pub fn joint_break_event_count(&self) -> usize {
        self.physics_world
            .as_ref()
            .map(|world| world.joint_break_events().len())
            .unwrap_or(0)
    }

    /// 断裂事件 `[handle, reactionForce]`。
    #[wasm_bindgen]
    pub fn get_joint_break_event(&self, index: usize) -> Option<Vec<f32>> {
        let world = self.physics_world.as_ref()?;
        let event = world.joint_break_events().get(index)?;
        let handle = self.joint_handles.get(&event.joint_id)?;
        Some(vec![*handle as f32, event.force])
    }

    // ===== 触发器 / 射线（P2-C7）==========================================

    /// 切换刚体的触发器标记：只发事件，不产生接触响应。
    #[wasm_bindgen]
    pub fn set_physics_trigger(&mut self, name: &str, is_trigger: bool) -> bool {
        let Some(&body_id) = self.physics_bodies.get(name) else {
            return false;
        };
        self.physics_world
            .as_mut()
            .map(|world| world.set_trigger(body_id, is_trigger))
            .unwrap_or(false)
    }

    /// 本帧触发器事件数量。
    #[wasm_bindgen]
    pub fn trigger_event_count(&self) -> usize {
        self.physics_world
            .as_ref()
            .map(|world| world.trigger_events().len())
            .unwrap_or(0)
    }

    /// 触发器事件 `[kind, triggerId, otherId, px, py, pz, nx, ny, nz]`；
    /// `kind`：0 = Enter，1 = Stay，2 = Exit。
    #[wasm_bindgen]
    pub fn get_trigger_event(&self, index: usize) -> Option<Vec<f32>> {
        let world = self.physics_world.as_ref()?;
        let event = world.trigger_events().get(index)?;
        let kind = match event.kind {
            TriggerEventKind::Enter => 0.0,
            TriggerEventKind::Stay => 1.0,
            TriggerEventKind::Exit => 2.0,
        };
        Some(vec![
            kind,
            event.trigger_body as f32,
            event.other_body as f32,
            event.contact_point.x,
            event.contact_point.y,
            event.contact_point.z,
            event.contact_normal.x,
            event.contact_normal.y,
            event.contact_normal.z,
        ])
    }

    /// 刚体 ID → 对象名（射线/事件反查）。
    #[wasm_bindgen]
    pub fn physics_body_name(&self, id: u32) -> Option<String> {
        let id = id as u64;
        self.physics_bodies
            .iter()
            .find(|(_, &body)| body == id)
            .map(|(name, _)| name.clone())
    }

    /// 获取碰撞事件数量
    #[wasm_bindgen]
    pub fn collision_event_count(&self) -> usize {
        if let Some(world) = &self.physics_world {
            world.collision_events().len()
        } else {
            0
        }
    }
    
    /// 获取碰撞事件信息
    #[wasm_bindgen]
    pub fn get_collision_event(&self, index: usize) -> Option<Vec<f32>> {
        if let Some(world) = &self.physics_world {
            let events = world.collision_events();
            if let Some(event) = events.get(index) {
                return Some(vec![
                    event.body_a as f32,
                    event.body_b as f32,
                    event.contact_point.x,
                    event.contact_point.y,
                    event.contact_point.z,
                    event.contact_normal.x,
                    event.contact_normal.y,
                    event.contact_normal.z,
                    event.penetration_depth,
                    if event.started { 1.0 } else { 0.0 },
                    if event.is_trigger { 1.0 } else { 0.0 },
                ]);
            }
        }
        None
    }
    
    /// 射线检测；返回 `[distance, px, py, pz, nx, ny, nz, bodyId]`。
    #[wasm_bindgen]
    pub fn raycast(&mut self, origin_x: f32, origin_y: f32, origin_z: f32, dir_x: f32, dir_y: f32, dir_z: f32, max_distance: f32) -> Option<Vec<f32>> {
        if let Some(world) = &self.physics_world {
            let origin = glam::Vec3::new(origin_x, origin_y, origin_z);
            let direction = glam::Vec3::new(dir_x, dir_y, dir_z).normalize();
            
            if let Some(hit) = world.raycast(origin, direction, max_distance) {
                self.last_raycast_body = Some(hit.body);
                return Some(vec![
                    hit.distance,
                    hit.point.x,
                    hit.point.y,
                    hit.point.z,
                    hit.normal.x,
                    hit.normal.y,
                    hit.normal.z,
                    hit.body as f32,
                ]);
            }
        }
        self.last_raycast_body = None;
        None
    }

    /// 最近一次物理射线命中的刚体 ID。
    #[wasm_bindgen]
    pub fn raycast_hit_body(&self) -> Option<u32> {
        self.last_raycast_body.map(|body| body as u32)
    }

    /// 最近一次物理射线命中的对象名。
    #[wasm_bindgen]
    pub fn raycast_hit_body_name(&self) -> Option<String> {
        self.last_raycast_body.and_then(|id| {
            self.physics_bodies
                .iter()
                .find(|(_, &body)| body == id)
                .map(|(name, _)| name.clone())
        })
    }

    /// Pick the nearest **mesh** along a world-space ray (P1-E4).
    ///
    /// Returns `[distance, point.x, point.y, point.z, normal.x, normal.y,
    /// normal.z, face]` and stores the object name for
    /// [`Self::raycast_hit_name`].
    /// The BVH is rebuilt from live world transforms on each call, so it is
    /// always in sync with the scene graph.
    #[wasm_bindgen]
    pub fn raycast_scene(
        &mut self,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
        dir_x: f32,
        dir_y: f32,
        dir_z: f32,
        min_distance: f32,
        max_distance: f32,
    ) -> Option<Vec<f32>> {
        let direction = glam::Vec3::new(dir_x, dir_y, dir_z);
        if direction.length_squared() < 1e-12 {
            return None;
        }
        let direction = direction.normalize();
        let max_distance = if max_distance.is_finite() && max_distance > 0.0 {
            max_distance
        } else {
            f32::INFINITY
        };

        // Picks read world matrices directly, so flush pending dirty nodes.
        self.objects.graph_mut().update_world_transforms();
        let objects = build_pick_objects(&self.objects, self.active_layers, self.renderer.as_ref());
        let bvh = raycast::SceneBvh::build(objects);
        let ray = raycast::Ray {
            origin: glam::Vec3::new(origin_x, origin_y, origin_z),
            direction,
            min_distance: min_distance.max(0.0),
            max_distance,
        };
        let hit = bvh.raycast(&ray)?;
        let name = hit.name.clone();
        self.last_raycast_name = Some(name);
        Some(vec![
            hit.distance,
            hit.point.x,
            hit.point.y,
            hit.point.z,
            hit.normal.x,
            hit.normal.y,
            hit.normal.z,
            hit.face as f32,
        ])
    }

    /// Name of the object returned by the latest [`Self::raycast_scene`].
    #[wasm_bindgen]
    pub fn raycast_hit_name(&self) -> Option<String> {
        self.last_raycast_name.clone()
    }

    // --- Base-colour textures (P2-A2) ------------------------------------

    /// Upload an RGBA8 texture (`width * height * 4` bytes).
    ///
    /// `wrap_s`/`wrap_t`: `"repeat"` | `"clamp"` | `"mirror"`;
    /// `filter`: `"nearest"` | `"linear"` | `"mipmap"`.
    /// Returns the slot id; re-using a name replaces the texture in place.
    #[wasm_bindgen]
    pub fn upload_texture(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
        wrap_s: &str,
        wrap_t: &str,
        filter: &str,
    ) -> Result<u32, JsValue> {
        let renderer = self
            .renderer
            .as_mut()
            .ok_or_else(|| JsValue::from_str("renderer not initialized"))?;
        renderer
            .upload_texture(name, width, height, pixels, wrap_s, wrap_t, filter)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// Delete an uploaded texture; objects fall back to the white default.
    #[wasm_bindgen]
    pub fn remove_texture(&mut self, name: &str) -> bool {
        self.renderer
            .as_mut()
            .map(|renderer| renderer.remove_texture(name))
            .unwrap_or(false)
    }

    /// Slot of an uploaded texture (`undefined` when unknown).
    #[wasm_bindgen]
    pub fn texture_slot(&self, name: &str) -> Option<u32> {
        self.renderer.as_ref().and_then(|r| r.texture_slot(name))
    }

    /// Number of live textures in the renderer registry.
    #[wasm_bindgen]
    pub fn texture_count(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|r| r.texture_count() as u32)
            .unwrap_or(0)
    }

    /// Effective anisotropic filtering applied to a texture (0 = off).
    #[wasm_bindgen]
    pub fn texture_anisotropy(&self, name: &str) -> u32 {
        self.renderer
            .as_ref()
            .and_then(|r| r.texture_anisotropy(name))
            .unwrap_or(0)
    }

    /// Whether an uploaded texture contains any non-opaque texel.
    ///
    /// Textured materials using such a map are automatically sorted into the
    /// transparent pass. Unknown names return `false`.
    #[wasm_bindgen]
    pub fn texture_has_alpha(&self, name: &str) -> bool {
        self.renderer
            .as_ref()
            .and_then(|r| r.texture_has_alpha(name))
            .unwrap_or(false)
    }

    /// Monotonic texture upload/removal counter (diagnostics/tests).
    #[wasm_bindgen]
    pub fn textures_revision(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|r| r.textures_revision() as u32)
            .unwrap_or(0)
    }

    /// Assign an uploaded texture as an object's base colour map.
    ///
    /// Switches the material to the textured shader variant; pass an unknown
    /// texture name to get `false` (state untouched).
    #[wasm_bindgen]
    pub fn set_material_texture(&mut self, name: &str, texture: &str) -> bool {
        let Some(slot) = self.renderer.as_ref().and_then(|r| r.texture_slot(texture)) else {
            return false;
        };
        self.objects.set_texture_slot(name, Some(slot))
    }

    /// Drop the base colour map: back to the flat material colour.
    #[wasm_bindgen]
    pub fn clear_material_texture(&mut self, name: &str) -> bool {
        self.objects.set_texture_slot(name, None)
    }

    // --- PBR / compat material map slots ----------------------------------

    /// Bind an uploaded texture to one material map slot.
    ///
    /// `map` accepts `base` (alias of `set_material_texture`),
    /// `metallic_roughness`, `normal`, `occlusion` (`ao`), `emissive`,
    /// `roughness`, `metalness` and `alpha`. Unknown map kinds or texture
    /// names return `false` without touching the object.
    #[wasm_bindgen]
    pub fn set_material_map(&mut self, name: &str, map: &str, texture: &str) -> bool {
        let Some(kind) = object_store::MaterialMapKind::parse(map) else {
            return false;
        };
        let Some(slot) = self.renderer.as_ref().and_then(|r| r.texture_slot(texture)) else {
            return false;
        };
        self.objects.set_material_map_slot(name, kind, Some(slot))
    }

    /// Clear one material map slot; the shader falls back to its neutral
    /// value (white texture + gated-off map flag).
    #[wasm_bindgen]
    pub fn clear_material_map(&mut self, name: &str, map: &str) -> bool {
        let Some(kind) = object_store::MaterialMapKind::parse(map) else {
            return false;
        };
        self.objects.set_material_map_slot(name, kind, None)
    }

    /// Set the UV transform of one material map slot.
    ///
    /// `u' = rotate(uv) * (scale_x, scale_y) + (offset_x, offset_y)` using
    /// the renderer's three.js-compatible rotation convention. Non-finite
    /// values fall back to identity components. The base map uses the legacy
    /// vertex-stage transform (center ignored here).
    #[wasm_bindgen]
    pub fn set_material_map_transform(
        &mut self,
        name: &str,
        map: &str,
        scale_x: f32,
        scale_y: f32,
        offset_x: f32,
        offset_y: f32,
        rotation: f32,
    ) -> bool {
        let Some(kind) = object_store::MaterialMapKind::parse(map) else {
            return false;
        };
        let transform = object_store::UvTransform {
            scale: [finite_or(scale_x, 1.0), finite_or(scale_y, 1.0)],
            offset: [finite_or(offset_x, 0.0), finite_or(offset_y, 0.0)],
            rotation: finite_or(rotation, 0.0),
        };
        self.objects.set_material_map_transform(name, kind, transform)
    }

    /// Tangent-space normal map strength `(x, y)` (three.js `normalScale`,
    /// glTF `normalTexture.scale` sets both components).
    #[wasm_bindgen]
    pub fn set_material_normal_scale(&mut self, name: &str, x: f32, y: f32) -> bool {
        self.objects
            .set_material_normal_scale(name, finite_or(x, 1.0), finite_or(y, 1.0))
    }

    /// Occlusion map strength in `0..1` (three.js `aoMapIntensity`).
    #[wasm_bindgen]
    pub fn set_material_occlusion_strength(&mut self, name: &str, strength: f32) -> bool {
        self.objects
            .set_material_occlusion_strength(name, finite_or(strength, 1.0))
    }

    /// Disable back-face culling for one object (glTF `doubleSided` /
    /// three.js `FrontSide`/`DoubleSide`).
    #[wasm_bindgen]
    pub fn set_material_double_sided(&mut self, name: &str, double_sided: bool) -> bool {
        self.objects.set_double_sided(name, double_sided)
    }

    /// Read back whether an object draws double-sided (`None` if absent).
    #[wasm_bindgen]
    pub fn material_double_sided(&self, name: &str) -> Option<bool> {
        self.objects.get(name).map(|object| object.double_sided)
    }

    /// Effective texture slots in map order:
    /// `[base, metallic_roughness, normal, occlusion, emissive, roughness,
    /// metalness, alpha]` (`-1` when a slot is unbound).
    #[wasm_bindgen]
    pub fn material_maps(&self, name: &str) -> Option<Vec<i32>> {
        self.objects
            .material_map_slots(name)
            .map(|slots| slots.to_vec())
    }

    // --- Uploaded geometry (P2-A3) ---------------------------------------

    /// Upload arbitrary triangle geometry for the scene pass.
    ///
    /// `positions`/`normals` are flat xyz triplets, `uvs` flat pairs and
    /// `indices` triangle lists. Missing normals are recomputed, missing UVs
    /// default to zero. Returns the slot used by [`Self::set_object_mesh`].
    #[wasm_bindgen]
    pub fn upload_mesh(
        &mut self,
        name: &str,
        positions: &[f32],
        normals: &[f32],
        uvs: &[f32],
        indices: &[u32],
    ) -> Result<u32, JsValue> {
        if name.starts_with("__batch_mesh__/") {
            return Err(JsValue::from_str(
                "mesh name prefix '__batch_mesh__/' is reserved for BatchedMesh",
            ));
        }
        let renderer = self
            .renderer
            .as_mut()
            .ok_or_else(|| JsValue::from_str("renderer not initialized"))?;
        renderer
            .upload_mesh_data(name, positions, normals, uvs, indices)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// Point an object at an uploaded mesh instead of a built-in primitive.
    ///
    /// Returns `false` when either name is unknown (state untouched).
    #[wasm_bindgen]
    pub fn set_object_mesh(&mut self, object: &str, mesh: &str) -> bool {
        // A live batch owns its object's mesh slot; the next bake would
        // overwrite any manual binding.
        if self.batched_index.contains_key(object) {
            return false;
        }
        let Some(slot) = self.renderer.as_ref().and_then(|renderer| renderer.mesh_slot(mesh)) else {
            return false;
        };
        let Some(obj) = self.objects.get_mut(object) else {
            return false;
        };
        obj.mesh_slot = Some(slot);
        true
    }

    /// Drop the uploaded-geometry binding: the object draws `mesh_type` again.
    #[wasm_bindgen]
    pub fn clear_object_mesh(&mut self, object: &str) -> bool {
        if self.batched_index.contains_key(object) {
            return false;
        }
        let Some(obj) = self.objects.get_mut(object) else {
            return false;
        };
        obj.mesh_slot = None;
        true
    }

    /// Delete an uploaded mesh.
    #[wasm_bindgen]
    pub fn remove_mesh(&mut self, name: &str) -> bool {
        // Internal merged meshes are released through the batch API.
        if let Some(batch) = name.strip_prefix("__batch_mesh__/") {
            if self.batched_index.contains_key(batch) {
                return false;
            }
        }
        self.renderer
            .as_mut()
            .map(|renderer| renderer.remove_mesh(name))
            .unwrap_or(false)
    }

    /// Slot of an uploaded mesh (`undefined` when unknown).
    #[wasm_bindgen]
    pub fn mesh_slot(&self, name: &str) -> Option<u32> {
        self.renderer.as_ref().and_then(|renderer| renderer.mesh_slot(name))
    }

    /// Uploaded geometry bound to an **object** (`undefined` when the object
    /// draws a built-in primitive). This is the accessor demos use to find
    /// glTF-loaded meshes.
    #[wasm_bindgen]
    pub fn object_mesh(&self, name: &str) -> Option<u32> {
        self.objects.get(name).and_then(|object| object.mesh_slot)
    }

    /// Number of live uploaded meshes.
    #[wasm_bindgen]
    pub fn mesh_count(&self) -> u32 {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.mesh_count() as u32)
            .unwrap_or(0)
    }

    // --- glTF loading (P2-A3) --------------------------------------------

    /// Load a glTF 2.0 document straight into the scene: uploaded geometry,
    /// PBR materials, decoded textures, punctual lights, cameras and the
    /// node hierarchy.
    ///
    /// The bytes must be self-contained (`.glb` or `.gltf` with `data:` URIs);
    /// external `.bin`/image files cannot be resolved from a byte slice.
    /// Each load gets its own name prefix, so several documents can coexist.
    ///
    /// Returns the number of objects created.
    #[wasm_bindgen]
    pub fn load_gltf(&mut self, bytes: &[u8]) -> Result<u32, JsValue> {
        let document = boxengine_loader::GltfLoader::new()
            .load_document_from_bytes(bytes, None)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        self.adopt_gltf(&document)
    }

    /// Load a document produced by worker-side `preprocess_gltf` (P2-A10).
    ///
    /// The worker already parsed the file, decoded Draco/meshopt buffers and
    /// transcoded every image to RGBA8; this path only deserializes and
    /// uploads, so it does not block the main thread on asset decode.
    #[wasm_bindgen]
    pub fn load_gltf_prepared(&mut self, bytes: &[u8]) -> Result<u32, JsValue> {
        if self.renderer.is_none() {
            return Err(JsValue::from_str("renderer not initialized"));
        }
        let document = preprocess::deserialize(bytes).map_err(|error| JsValue::from_str(&error))?;
        self.adopt_gltf(&document)
    }

    /// Shared adoption path for parsed and worker-preprocessed documents.
    fn adopt_gltf(&mut self, document: &boxengine_loader::GltfDocument) -> Result<u32, JsValue> {
        if self.renderer.is_none() {
            return Err(JsValue::from_str("renderer not initialized"));
        }

        let prefix = format!("gltf{}_", self.gltf_loads);
        self.gltf_loads += 1;

        let renderer = self.renderer.as_mut().expect("checked above");
        let mut target = gltf_scene::RendererTarget(renderer);
        let report = gltf_scene::load_gltf_into(document, &mut self.objects, &mut target, &prefix)
            .map_err(|error| JsValue::from_str(&error))?;

        // Adopt the document's first camera so the scene is framed as authored.
        if let Some((position, target_point, fov)) = report.first_camera {
            self.camera.position = position;
            self.camera.target = target_point;
            self.camera.fov_degrees = fov.clamp(5.0, 170.0);
        }

        // P2-A4: register resolved clips and skeleton bindings.
        for clip in report.clips {
            self.register_animation_clip(clip);
        }
        for binding in report.skin_bindings {
            let object = binding.object.clone();
            if self.objects.set_skin_binding(
                &object,
                object_store::SkinBinding {
                    joints: binding.joints,
                    inverse_bind: binding.inverse_bind,
                },
            ) {
                self.skinned_objects.push(object);
            }
        }
        for binding in report.morph_bindings {
            let object = binding.object.clone();
            if self.objects.set_morph_binding(
                &object,
                object_store::MorphBinding {
                    target_count: binding.target_count,
                    weights: binding.weights,
                },
            ) {
                self.morphed_objects.push(object);
            }
        }

        // P2-A6: diagnostics for the compressed-asset path.
        self.draco_primitives += report.draco as u32;
        self.ktx2_textures += report.ktx2 as u32;
        self.meshopt_views += report.meshopt as u32;

        Ok(report.objects as u32)
    }

    /// Objects created by [`Self::load_gltf`] (diagnostics; the count itself
    /// is the return value of the load).
    #[wasm_bindgen]
    pub fn gltf_load_count(&self) -> u32 {
        self.gltf_loads
    }

    // --- Animation (P2-A4) ------------------------------------------------

    /// Number of animation clips registered by glTF loads.
    #[wasm_bindgen]
    pub fn animation_count(&self) -> u32 {
        self.animation.clip_count() as u32
    }

    /// Clip name (`""` for an out-of-range index).
    #[wasm_bindgen]
    pub fn animation_name(&self, index: u32) -> String {
        self.animation
            .clip(index as usize)
            .map(|clip| clip.name.clone())
            .unwrap_or_default()
    }

    /// Clip duration in seconds.
    #[wasm_bindgen]
    pub fn animation_duration(&self, index: u32) -> f32 {
        self.animation
            .clip(index as usize)
            .map(|clip| clip.duration)
            .unwrap_or(0.0)
    }

    /// Current clip-local time (wrapped by the loop mode), or `0` when idle.
    #[wasm_bindgen]
    pub fn animation_time(&self, index: u32) -> f32 {
        self.animation.clip_time(index as usize).unwrap_or(0.0)
    }

    /// Start `index` (stops other actions of the same clip first).
    #[wasm_bindgen]
    pub fn play_animation(&mut self, index: u32) -> bool {
        let clip = index as usize;
        if clip >= self.animation.clip_count() {
            return false;
        }
        self.animation.stop_clip(clip);
        self.animation.play(clip, LoopMode::Repeat, 1.0).is_some()
    }

    /// Pause or resume every action of `index`.
    #[wasm_bindgen]
    pub fn pause_animation(&mut self, index: u32, paused: bool) -> bool {
        let clip = index as usize;
        if clip >= self.animation.clip_count() {
            return false;
        }
        self.animation.pause_clip(clip, paused) > 0
    }

    /// Stop every action of `index`.
    #[wasm_bindgen]
    pub fn stop_animation(&mut self, index: u32) -> bool {
        let clip = index as usize;
        if clip >= self.animation.clip_count() {
            return false;
        }
        self.animation.stop_clip(clip) > 0
    }

    #[wasm_bindgen]
    pub fn is_animation_playing(&self, index: u32) -> bool {
        self.animation.is_playing_clip(index as usize)
    }

    /// Seek every action of `index` to `time` seconds.
    #[wasm_bindgen]
    pub fn set_animation_time(&mut self, index: u32, time: f32) -> bool {
        let clip = index as usize;
        if clip >= self.animation.clip_count() {
            return false;
        }
        self.animation.seek_clip(clip, time) > 0
    }

    /// Playback speed multiplier (`1` is authored speed).
    #[wasm_bindgen]
    pub fn set_animation_speed(&mut self, index: u32, speed: f32) -> bool {
        let clip = index as usize;
        if clip >= self.animation.clip_count() {
            return false;
        }
        self.animation.set_clip_speed(clip, speed) > 0
    }

    /// Loop mode: `once` | `repeat` | `pingpong`.
    #[wasm_bindgen]
    pub fn set_animation_loop(&mut self, index: u32, mode: &str) -> bool {
        let clip = index as usize;
        if clip >= self.animation.clip_count() {
            return false;
        }
        let Some(loop_mode) = LoopMode::parse(mode) else {
            return false;
        };
        self.animation.set_clip_loop(clip, loop_mode) > 0
    }

    // --- Runtime property binding + blending (P2-B2/B3) ------------------

    /// Create an empty runtime clip; returns its index, or `-1` when the name
    /// is empty or the duration is not a finite, non-negative number.
    #[wasm_bindgen]
    pub fn create_animation_clip(&mut self, name: &str, duration: f32) -> i32 {
        let name = name.trim();
        if name.is_empty() || !duration.is_finite() || duration < 0.0 {
            return -1;
        }
        self.animation.add_empty_clip(name, duration) as i32
    }

    /// Bind a keyed property track to `object` (P2-B2).
    ///
    /// `property` accepts the vocabulary documented in
    /// [`animation_binding`]; component paths (`position.y`, `color.r`) map to
    /// an independent blend bucket. Returns `false` for unknown properties,
    /// mismatched value counts, or properties the object cannot carry
    /// (e.g. `intensity` on a mesh).
    #[wasm_bindgen]
    pub fn add_property_track(
        &mut self,
        clip: u32,
        object: &str,
        property: &str,
        times: &[f32],
        values: &[f32],
        interpolation: &str,
    ) -> bool {
        let clip_index = clip as usize;
        if self.animation.clip(clip_index).is_none() {
            return false;
        }
        let Some((key, parsed)) = animation_binding::parse_property(property) else {
            return false;
        };
        let Some(interpolation) = Interpolation::parse(interpolation) else {
            return false;
        };

        // Resolve the path and validate the binding against the object while
        // only borrowing the object store; intern the property id last.
        let (path, expected_components, morph_components) = {
            let Some(object) = self.objects.get(object) else {
                return false;
            };
            match parsed {
                ParsedProperty::Transform { path, components } => (path, Some(components), None),
                ParsedProperty::Weights => {
                    let Some(morph) = object.morph.as_ref() else {
                        return false;
                    };
                    (TrackPath::Weights, None, Some(morph.target_count))
                }
                ParsedProperty::Channel { binding, components } => {
                    if !animation_binding::supports(object, binding) {
                        return false;
                    }
                    let Some(id) = self.animation_properties.intern(&key, binding) else {
                        return false;
                    };
                    (TrackPath::Property(id), Some(components), None)
                }
            }
        };

        let Ok(track) = boxengine_core::KeyframeTrack::new(
            path,
            times.to_vec(),
            values.to_vec(),
            interpolation,
        ) else {
            return false;
        };
        if let Some(expected) = expected_components {
            if track.components != expected {
                return false;
            }
        }
        if let Some(targets) = morph_components {
            if track.components != targets {
                return false;
            }
        }

        let target = self.intern_animation_target(object);
        self.animation
            .add_track(clip_index, TrackBinding { target, track })
    }

    /// Ramp `index` from its current weight to one (starts it when idle).
    #[wasm_bindgen]
    pub fn fade_in_animation(&mut self, index: u32, duration: f32) -> bool {
        let clip = index as usize;
        if self.animation.clip(clip).is_none() {
            return false;
        }
        let Some(action) = self.ensure_animation_action(clip, 0.0) else {
            return false;
        };
        self.animation.fade_in(action, duration)
    }

    /// Ramp `index` down to zero; the action stops when the ramp completes.
    #[wasm_bindgen]
    pub fn fade_out_animation(&mut self, index: u32, duration: f32) -> bool {
        let clip = index as usize;
        let Some(action) = self.animation.first_action(clip) else {
            return false;
        };
        self.animation.fade_out(action, duration)
    }

    /// Fade `from` out while fading `to` in (starts `to` at weight zero when
    /// it is not playing). `duration = 0` applies the end state immediately.
    #[wasm_bindgen]
    pub fn cross_fade_animation(&mut self, from: u32, to: u32, duration: f32) -> bool {
        let from_clip = from as usize;
        let to_clip = to as usize;
        if self.animation.clip(from_clip).is_none() || self.animation.clip(to_clip).is_none() {
            return false;
        }
        if from_clip == to_clip {
            return self.animation.fade_in(
                match self.animation.first_action(to_clip) {
                    Some(action) => action,
                    None => return false,
                },
                duration,
            );
        }
        let Some(to_action) = self.ensure_animation_action(to_clip, 0.0) else {
            return false;
        };
        match self.animation.first_action(from_clip) {
            Some(from_action) => self.animation.cross_fade(from_action, to_action, duration),
            // Nothing to fade from: just bring the target up.
            None => self.animation.fade_in(to_action, duration),
        }
    }

    /// Overwrite the weight of every live action of `index` (cancels a fade).
    #[wasm_bindgen]
    pub fn set_animation_weight(&mut self, index: u32, weight: f32) -> bool {
        let clip = index as usize;
        if self.animation.clip(clip).is_none() {
            return false;
        }
        self.animation.set_clip_weight(clip, weight) > 0
    }

    /// Current weight of `index` (`0` when it is not playing).
    #[wasm_bindgen]
    pub fn animation_weight(&self, index: u32) -> f32 {
        self.animation.clip_weight(index as usize).unwrap_or(0.0)
    }

    /// Live actions of `index` (usually 0 or 1).
    #[wasm_bindgen]
    pub fn animation_action_count(&self, index: u32) -> u32 {
        self.animation.clip_action_count(index as usize) as u32
    }

    /// Interned runtime property channels (diagnostics).
    #[wasm_bindgen]
    pub fn animation_property_count(&self) -> u32 {
        self.animation_properties.len() as u32
    }

    /// Add a timeline marker to `index` (P2-B3).
    #[wasm_bindgen]
    pub fn add_animation_event(&mut self, index: u32, time: f32, name: &str) -> bool {
        let Some(clip) = self.animation.clip_mut(index as usize) else {
            return false;
        };
        clip.add_event(time, name)
    }

    /// Drain markers crossed since the previous call as a JSON array.
    ///
    /// Each entry: `{ clip, action, clipName, name, time }`. Markers only fire
    /// while playback moves forward; seeks and reverse playback are silent.
    #[wasm_bindgen]
    pub fn drain_animation_events(&mut self) -> String {
        let events = self.animation.take_events();
        let json: Vec<serde_json::Value> = events
            .into_iter()
            .map(|event| {
                let clip_name = self
                    .animation
                    .clip(event.clip)
                    .map(|clip| clip.name.clone())
                    .unwrap_or_default();
                serde_json::json!({
                    "clip": event.clip,
                    "action": event.action.0,
                    "clipName": clip_name,
                    "name": event.name,
                    "time": event.time,
                })
            })
            .collect();
        serde_json::Value::Array(json).to_string()
    }

    /// Number of skinned objects loaded from glTF (diagnostics).
    #[wasm_bindgen]
    pub fn skin_count(&self) -> u32 {
        self.skinned_objects.len() as u32
    }

    // --- Morph targets (P2-A5) -------------------------------------------

    /// Number of objects loaded with morph targets.
    #[wasm_bindgen]
    pub fn morph_count(&self) -> u32 {
        self.morphed_objects.len() as u32
    }

    /// Morph targets on `name` (0 when the object has none).
    #[wasm_bindgen]
    pub fn morph_target_count(&self, name: &str) -> u32 {
        self.objects
            .morph_binding(name)
            .map(|binding| binding.target_count as u32)
            .unwrap_or(0)
    }

    /// Object name of the `index`-th morphed object ("" when out of range).
    #[wasm_bindgen]
    pub fn morph_object(&self, index: u32) -> String {
        self.morphed_objects
            .get(index as usize)
            .cloned()
            .unwrap_or_default()
    }

    /// Current weight of one morph target (0 when unknown).
    #[wasm_bindgen]
    pub fn morph_weight(&self, name: &str, target: u32) -> f32 {
        self.objects
            .morph_binding(name)
            .and_then(|binding| binding.weights.get(target as usize).copied())
            .unwrap_or(0.0)
    }

    /// Set one morph-target weight. Non-finite values become zero; finite
    /// values are preserved as-is (glTF does not constrain weights to 0..1).
    /// Returns `false` when the object or target does not exist.
    #[wasm_bindgen]
    pub fn set_morph_weight(&mut self, name: &str, target: u32, weight: f32) -> bool {
        self.objects.set_morph_weight(name, target as usize, weight)
    }

    /// Replace every morph weight of `name`.
    #[wasm_bindgen]
    pub fn set_morph_weights(&mut self, name: &str, weights: &[f32]) -> bool {
        self.objects.set_morph_weights(name, weights)
    }

    // --- Draco compression (P2-A6) ---------------------------------------

    /// Number of Draco-compressed primitives decoded by [`Self::load_gltf`].
    #[wasm_bindgen]
    pub fn draco_count(&self) -> u32 {
        self.draco_primitives
    }

    /// Number of KTX2 / Basis Universal images transcoded by
    /// [`Self::load_gltf`] (P2-A7).
    #[wasm_bindgen]
    pub fn ktx2_count(&self) -> u32 {
        self.ktx2_textures
    }

    /// Number of `EXT_meshopt_compression` bufferViews decoded by
    /// [`Self::load_gltf`] (P2-A8).
    #[wasm_bindgen]
    pub fn meshopt_count(&self) -> u32 {
        self.meshopt_views
    }
}

/// Collect visible mesh objects with their world AABBs for the picker.
///
/// `renderer` supplies the CPU copies and bounds of uploaded geometry
/// (P2-A3); built-in primitives use the static per-mesh data.
fn build_pick_objects<'a>(
    store: &ObjectStore,
    active_layers: u32,
    renderer: Option<&'a WebGl2Renderer>,
) -> Vec<raycast::PickObject<'a>> {
    let mut objects = Vec::with_capacity(store.len());
    for (name, object) in store.iter() {
        // Lights and hidden group proxies are not clickable.
        if object.light.is_some() {
            continue;
        }
        if object.mesh_type == "group" {
            continue;
        }
        let Some(node) = store.graph().node(object.node) else {
            continue;
        };
        let meta = node.meta();
        if !meta.visible || (meta.layers & active_layers) == 0 {
            continue;
        }
        let model = node.world_matrix();

        // Uploaded geometry (glTF) carries its own mesh data and bounds.
        if let Some(slot) = object.mesh_slot {
            let Some(custom) = renderer.and_then(|renderer| renderer.custom_mesh(slot)) else {
                continue; // mesh removed since the object was bound
            };
            objects.push(raycast::PickObject {
                name: name.clone(),
                mesh: SceneMesh::Custom(slot),
                data: Some(&custom.data),
                model,
                aabb: raycast::data_bounds(&custom.data, &model),
            });
            continue;
        }

        let mesh = SceneMesh::from_name(&object.mesh_type);
        objects.push(raycast::PickObject {
            name: name.clone(),
            mesh,
            data: None,
            model,
            aabb: raycast::instance_bounds(mesh, &model),
        });
    }
    objects
}

impl BoxEngineWasm {
    /// Mutate a light spec in place; `false` when the object is not a light.
    fn update_light(&mut self, name: &str, mutate: impl FnOnce(&mut LightSpec)) -> bool {
        let Some(obj) = self.objects.get_mut(name) else {
            return false;
        };
        let Some(spec) = obj.light.as_mut() else {
            return false;
        };
        mutate(spec);
        true
    }

    /// 场景图节点 id → 对象名（未知节点返回 `"?"`）。
    fn name_of_node(&self, node: NodeId) -> String {
        self.objects
            .iter()
            .find(|(_, data)| data.node == node)
            .map(|(name, _)| name.clone())
            .unwrap_or_else(|| "?".to_string())
    }

    /// Intern an animation target (engine object name → mixer id).
    fn intern_animation_target(&mut self, name: &str) -> usize {
        if let Some(&id) = self.animation_target_ids.get(name) {
            return id;
        }
        let id = self.animation_targets.len();
        self.animation_targets.push(name.to_string());
        self.animation_target_ids.insert(name.to_string(), id);
        id
    }

    /// First live action of `clip`, starting the clip at `weight` when idle.
    fn ensure_animation_action(&mut self, clip: usize, weight: f32) -> Option<ActionId> {
        if let Some(action) = self.animation.first_action(clip) {
            return Some(action);
        }
        let action = self.animation.play(clip, LoopMode::Repeat, 1.0)?;
        if let Some(state) = self.animation.action_mut(action) {
            state.weight = weight;
        }
        Some(action)
    }

    /// Intern an animation track target (engine object name → mixer id) and
    /// add the clip to the mixer (P2-A4).
    fn register_animation_clip(&mut self, loaded: gltf_scene::LoadedClip) -> usize {
        let mut tracks = Vec::with_capacity(loaded.tracks.len());
        for loaded_track in loaded.tracks {
            let target = self.intern_animation_target(&loaded_track.target);
            tracks.push(TrackBinding {
                target,
                track: loaded_track.track,
            });
        }

        // Clip names are display strings; keep them unique across loads.
        let base = loaded.name;
        let mut name = base.clone();
        let mut suffix = 1usize;
        while self.animation.clip_index(&name).is_some() {
            name = format!("{base}#{suffix}");
            suffix += 1;
        }
        self.animation.add_clip(Clip::new(name, tracks))
    }

    /// Advance every playing clip, write sampled TRS back to the graph and
    /// deform skinned meshes (P2-A4). Runs before instance rebuilding so
    /// culling and picking see the deformed bounds.
    fn update_animation(&mut self, dt: f32) {
        let deformables = !self.skinned_objects.is_empty() || !self.morphed_objects.is_empty();
        if self.animation.clip_count() == 0 && !deformables {
            return;
        }

        // Clamp the step so a background tab cannot teleport a character.
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let samples = self.animation.update(dt);

        // Resolve targets first: mutating the store invalidates its borrow.
        let mut updates = Vec::with_capacity(samples.len());
        let mut weight_updates: Vec<(String, [f32; MAX_COMPONENTS], usize)> = Vec::new();
        let mut property_updates: Vec<(String, PropertyBinding, [f32; MAX_COMPONENTS], usize)> =
            Vec::new();
        for sample in &samples {
            let Some(name) = self.animation_targets.get(sample.target) else {
                continue;
            };
            let Some(node) = self.objects.node(name) else {
                continue;
            };
            match sample.path {
                TrackPath::Weights => {
                    weight_updates.push((name.clone(), sample.value, sample.components));
                }
                TrackPath::Property(id) => {
                    if let Some(binding) = self.animation_properties.get(id) {
                        property_updates.push((
                            name.clone(),
                            binding,
                            sample.value,
                            sample.components,
                        ));
                    }
                }
                path => updates.push((node, path, sample.value)),
            }
        }

        for (name, value, components) in weight_updates {
            self.objects.set_morph_weights(&name, &value[..components]);
        }

        {
            let graph = self.objects.graph_mut();
            for (node, path, value) in updates {
                let _ = match path {
                    TrackPath::Translation => graph.set_position(
                        node,
                        glam::Vec3::new(value[0], value[1], value[2]),
                    ),
                    TrackPath::Rotation => graph.set_rotation(
                        node,
                        glam::Quat::from_array([value[0], value[1], value[2], value[3]]),
                    ),
                    TrackPath::Scale => {
                        graph.set_scale(node, glam::Vec3::new(value[0], value[1], value[2]))
                    }
                    TrackPath::Weights | TrackPath::Property(_) => continue,
                };
            }
        }

        for (name, binding, value, components) in property_updates {
            self.apply_property_update(&name, binding, &value[..components]);
        }

        if samples.is_empty() && !deformables {
            return;
        }
        self.objects.graph_mut().update_world_transforms();
        self.apply_deformation();
    }

    /// Apply one runtime property sample (P2-B2).
    ///
    /// Graph-backed channels (`position.y`, `scale.z`, `visible`) are written
    /// here; material and light channels go through [`animation_binding`].
    fn apply_property_update(&mut self, name: &str, binding: PropertyBinding, value: &[f32]) {
        match binding.kind {
            PropertyKind::Visible => {
                let Some(node) = self.objects.node(name) else {
                    return;
                };
                let visible = value.first().is_some_and(|v| *v > 0.5);
                let _ = self.objects.graph_mut().set_visible(node, visible);
            }
            PropertyKind::Position | PropertyKind::Scale => {
                let (Some(node), Some(component)) = (self.objects.node(name), binding.component)
                else {
                    return;
                };
                let Some(scalar) = value.first().copied().filter(|v| v.is_finite()) else {
                    return;
                };
                let graph = self.objects.graph_mut();
                let Some(current) = graph.node(node).map(|node| match binding.kind {
                    PropertyKind::Position => node.position().to_array(),
                    PropertyKind::Scale => node.scale().to_array(),
                    _ => [0.0; 3],
                }) else {
                    return;
                };
                let mut xyz = current;
                let Some(slot) = xyz.get_mut(component) else {
                    return;
                };
                *slot = scalar;
                let vector = glam::Vec3::from_array(xyz);
                let _ = match binding.kind {
                    PropertyKind::Position => graph.set_position(node, vector),
                    PropertyKind::Scale => graph.set_scale(node, vector),
                    _ => Ok(()),
                };
            }
            _ => {
                if let Some(object) = self.objects.get_mut(name) {
                    animation_binding::apply_object_property(object, binding, value);
                }
            }
        }
    }

    /// Blend morph targets and skin every deformed mesh on the CPU (P2-A4/A5).
    ///
    /// glTF skinning is relative to the skinned mesh's world transform:
    /// `inverse(meshWorld) × jointWorld × inverseBind`. Morphing runs first so
    /// the skin deforms the morphed rest pose.
    fn apply_deformation(&mut self) {
        if self.skinned_objects.is_empty() && self.morphed_objects.is_empty() {
            return;
        }

        let mut updates: Vec<(u32, Option<Vec<f32>>, Option<Vec<glam::Mat4>>)> = Vec::new();
        let mut visited: Vec<String> = Vec::new();
        let names = self
            .skinned_objects
            .iter()
            .chain(self.morphed_objects.iter());
        for name in names {
            if visited.iter().any(|seen| seen == name) {
                continue;
            }
            visited.push(name.clone());

            let Some(object) = self.objects.get(name) else {
                continue;
            };
            let Some(slot) = object.mesh_slot else {
                continue;
            };

            let morph_weights = self
                .objects
                .morph_binding(name)
                .map(|binding| binding.weights.clone());

            let matrices = if let Some(binding) = self.objects.skin_binding(name) {
                let Some(mesh_node) = self.objects.graph().node(object.node) else {
                    continue;
                };
                let mesh_world = mesh_node.world_matrix();
                let mesh_inverse = if mesh_world.determinant().abs() > 1.0e-12 {
                    mesh_world.inverse()
                } else {
                    glam::Mat4::IDENTITY
                };

                let mut matrices = Vec::with_capacity(binding.joints.len());
                let mut complete = true;
                for (joint_name, inverse_bind) in binding.joints.iter().zip(&binding.inverse_bind) {
                    let Some(joint_node) = self
                        .objects
                        .node(joint_name)
                        .and_then(|id| self.objects.graph().node(id))
                    else {
                        complete = false;
                        break;
                    };
                    matrices.push(
                        mesh_inverse
                            * joint_node.world_matrix()
                            * glam::Mat4::from_cols_array(inverse_bind),
                    );
                }
                if complete && !matrices.is_empty() {
                    Some(matrices)
                } else {
                    None
                }
            } else {
                None
            };

            if morph_weights.is_some() || matrices.is_some() {
                updates.push((slot, morph_weights, matrices));
            }
        }

        if !updates.is_empty() {
            self.deform_revision = self.deform_revision.wrapping_add(1);
        }
        if let Some(renderer) = self.renderer.as_mut() {
            for (slot, weights, matrices) in &updates {
                renderer.update_deformed_mesh(*slot, weights.as_deref(), matrices.as_deref());
            }
        }
    }

    fn invalidate_scene_cache(&mut self) {
        self.scene_cache_valid = false;
    }

    /// 由 `objects` 重建场景实例列表（世界变换来自场景图）。
    ///
    /// 顺序：更新世界矩阵 → 按 `layers` 过滤 → 按 `renderOrder` 稳定排序。
    fn rebuild_scene_instances(&mut self) {
        let started = now_ms();
        let graph_revision = self.objects.graph().revision();
        let object_revision = self.objects.revision();
        // Static-frame fast path: LOD is camera-dependent, so any LOD ladder
        // opts out; everything else only changes with the two revisions or the
        // layer/sort filters.
        if self.scene_cache_valid
            && self.lod_levels.is_empty()
            && graph_revision == self.scene_cache_graph_revision
            && object_revision == self.scene_cache_object_revision
            && self.active_layers == self.scene_cache_layers
            && self.draw_sorting == self.scene_cache_sorting
        {
            self.last_rebuild_ms = now_ms() - started;
            return;
        }
        self.scene_rebuilds = self.scene_rebuilds.wrapping_add(1);

        // World matrices first: physics and API calls only mark nodes dirty.
        self.objects.graph_mut().update_world_transforms();

        let active_layers = self.active_layers;
        let camera_position = glam::Vec3::from(self.camera.position);
        // Reused across frames (P3-6): a 1k-object scene would otherwise
        // allocate ~100 KB of scratch on every single render.
        self.instance_scratch.clear();
        self.scene_lights.clear();
        for (name, obj) in self.objects.iter() {
            let Some(node) = self.objects.graph().node(obj.node) else {
                continue;
            };
            let meta = *node.meta();

            // Lights are collected into the light list, not drawn as meshes.
            if let Some(spec) = obj.light {
                if meta.visible && (meta.layers & active_layers) != 0 {
                    self.scene_lights
                        .push(build_scene_light(spec, obj.color, node));
                }
                continue;
            }
            // GPU-instanced groups render in their own pass (P3-1).
            if self.instance_index.contains_key(name) {
                continue;
            }
            if !meta.visible || (meta.layers & active_layers) == 0 {
                continue;
            }
            // Groups are transform-only placeholders; they never draw.
            if obj.mesh_type == "group" {
                continue;
            }
            let mesh = SceneMesh::from_name(&obj.mesh_type);
            // Decompose the world matrix so nested parents compose correctly.
            let (scale, rotation, position) = node.world_matrix().to_scale_rotation_translation();
            let euler = rotation.to_euler(glam::EulerRot::XYZ);
            // Uploaded geometry (glTF) overrides the primitive slot and
            // carries its own bounds for culling.
            let (mut mesh, mut local_bounds) = match obj.mesh_slot {
                Some(slot) => (
                    SceneMesh::Custom(slot),
                    self.renderer
                        .as_ref()
                        .and_then(|renderer| renderer.custom_mesh_bounds(slot)),
                ),
                None => (mesh, None),
            };

            // P3-5: distance LOD swaps the mesh (and its bounds) per frame.
            if let Some(levels) = self.lod_levels.get(name) {
                if !levels.is_empty() {
                    let distance = self
                        .objects
                        .graph()
                        .world_position(obj.node)
                        .map(|world| world.distance(camera_position))
                        .unwrap_or(0.0);
                    let level = &levels[lod::active(levels, distance)];
                    mesh = level.mesh;
                    local_bounds = match level.mesh {
                        SceneMesh::Custom(slot) => self
                            .renderer
                            .as_ref()
                            .and_then(|renderer| renderer.custom_mesh_bounds(slot)),
                        _ => None,
                    };
                }
            }
            self.instance_scratch.push((
                meta.render_order,
                SceneInstance {
                    mesh,
                    position: [position.x, position.y, position.z],
                    rotation: [euler.0, euler.1, euler.2],
                    scale: [scale.x, scale.y, scale.z],
                    color: [obj.color[0], obj.color[1], obj.color[2]],
                    emissive: obj.material.emissive,
                    frustum_culled: meta.frustum_culled,
                    cast_shadows: obj.cast_shadows,
                    material: obj.material.program_key(),
                    material_params: [
                        obj.material.metallic,
                        obj.material.roughness,
                        obj.material.shininess,
                        obj.color[3].clamp(0.0, 1.0),
                    ],
                    alpha_cutoff: obj.alpha_cutoff.clamp(0.0, 1.0),
                    uv_transform: obj.uv_transform,
                    uv_rotation: obj.uv_rotation,
                    texture: obj.texture,
                    maps: obj.maps,
                    double_sided: obj.double_sided,
                    local_bounds,
                    triangle_sort: obj.triangle_sort,
                    world_matrix: None,
                    world_bounds: None,
                }
                .with_cached_world(),
            ));
        }
        // Stable sort keeps equal renderOrder in insertion order. P3-7 additionally
        // groups equal orders by program + mesh, which is what turns the
        // per-frame state cache into a handful of switches instead of one per
        // draw. Opaque rendering is depth-tested, so the order is free.
        sort_scene_instances(&mut self.instance_scratch, self.draw_sorting);

        self.scene_instances.clear();
        for (_, instance) in self.instance_scratch.drain(..) {
            self.scene_instances.push(instance);
        }
        self.scene_cache_graph_revision = graph_revision;
        self.scene_cache_object_revision = object_revision;
        self.scene_cache_layers = self.active_layers;
        self.scene_cache_sorting = self.draw_sorting;
        self.scene_cache_valid = true;
        self.last_rebuild_ms = now_ms() - started;

        // Instanced groups (P3-1): refresh the group transform, material and
        // visibility from the object they were created for. Instance-level
        // matrices are untouched — they only change through `set_instance_*`.
        for index in 0..self.instance_groups.len() {
            let name = self.instance_groups[index].name.clone();
            let (Some(object), Some(node)) = (
                self.objects.get(&name),
                self.objects.get(&name).and_then(|o| self.objects.graph().node(o.node)),
            ) else {
                self.instance_groups[index].visible = false;
                continue;
            };
            let meta = *node.meta();
            let mesh = match object.mesh_slot {
                Some(slot) => SceneMesh::Custom(slot),
                None => SceneMesh::from_name(&object.mesh_type),
            };
            let group = &mut self.instance_groups[index];
            group.visible = meta.visible && (meta.layers & active_layers) != 0;
            group.frustum_culled = meta.frustum_culled;
            group.model = node.world_matrix();
            group.mesh = mesh;
            group.color = [object.color[0], object.color[1], object.color[2]];
            group.emissive = object.material.emissive;
            group.material = object.material.program_key();
            group.material_params = [
                object.material.metallic,
                object.material.roughness,
                object.material.shininess,
                object.color[3].clamp(0.0, 1.0),
            ];
            group.alpha_cutoff = object.alpha_cutoff.clamp(-1.0, 1.0);
            group.uv_transform = object.uv_transform;
            group.uv_rotation = object.uv_rotation;
            group.texture = object.texture;
            group.maps = object.maps;
            group.double_sided = object.double_sided;
        }
    }

    /// 根据对象网格类型与缩放推导碰撞体，保证视觉与物理一致。
    fn inferred_collider(&self, name: &str) -> (Collider, glam::Vec3) {
        let Some(obj) = self.objects.get(name) else {
            return (Collider::sphere(0.5), glam::Vec3::ZERO);
        };
        let Some(node) = self.objects.graph().node(obj.node) else {
            return (Collider::sphere(0.5), glam::Vec3::ZERO);
        };
        let scale = node.scale();
        let position = node.position();
        let sx = scale.x.abs().max(1.0e-3);
        let sy = scale.y.abs().max(1.0e-3);
        let sz = scale.z.abs().max(1.0e-3);
        let collider = match obj.mesh_type.as_str() {
            "sphere" => Collider::sphere(sx * 0.5),
            "plane" => Collider::plane(glam::Vec3::Y, position.y),
            // 胶囊图元：半径 0.25、圆柱段长 0.5（再乘缩放）。
            "capsule" => Collider::capsule(0.25 * sx, 0.5 * sy),
            // v1 圆柱仍用包围盒近似（docs/spikes/004-physics.md）。
            _ => Collider::cuboid(sx * 0.5, sy * 0.5, sz * 0.5),
        };
        (collider, position)
    }
}

impl Drop for BoxEngineWasm {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Convert a stored light spec + node world transform into a renderer light.
///
/// The direction is the spec's local direction rotated by the node's world
/// rotation, so parenting a spotlight to a rig rotates it with the rig.
fn build_scene_light(
    spec: object_store::LightSpec,
    color: [f32; 4],
    node: &boxengine_core::SceneNode,
) -> SceneLight {
    let world = node.world_matrix();
    let position = world.w_axis.truncate();
    let (_, rotation, _) = world.to_scale_rotation_translation();
    let direction = rotation * glam::Vec3::from(spec.local_direction);
    let radiance = [
        color[0] * spec.intensity,
        color[1] * spec.intensity,
        color[2] * spec.intensity,
    ];

    match spec.kind {
        object_store::LightKind::Directional => SceneLight {
            kind: SceneLightKind::Directional,
            position: [position.x, position.y, position.z],
            direction: [direction.x, direction.y, direction.z],
            color: radiance,
            range: 0.0,
            inner_cos: 1.0,
            outer_cos: 1.0,
        },
        object_store::LightKind::Point => SceneLight {
            kind: SceneLightKind::Point,
            position: [position.x, position.y, position.z],
            direction: [direction.x, direction.y, direction.z],
            color: radiance,
            range: spec.range,
            inner_cos: 1.0,
            outer_cos: 1.0,
        },
        object_store::LightKind::Spot => SceneLight {
            kind: SceneLightKind::Spot,
            position: [position.x, position.y, position.z],
            direction: [direction.x, direction.y, direction.z],
            color: radiance,
            range: spec.range,
            inner_cos: spec.inner_rad.cos(),
            outer_cos: spec.outer_rad.cos(),
        },
        object_store::LightKind::Hemisphere => SceneLight::hemisphere(
            radiance,
            [
                spec.ground[0] * spec.intensity,
                spec.ground[1] * spec.intensity,
                spec.ground[2] * spec.intensity,
            ],
        ),
    }
}

/// Read `XRWebGLLayer.framebuffer` (P4-8).
///
/// A real session always exposes a `WebGLFramebuffer` (or `null` when the
/// compositor cannot provide one); the e2e shim also returns `null` so the
/// stereo path can bind the default framebuffer and stay testable headless.
fn xr_framebuffer(layer: &JsValue) -> Result<Option<WebGlFramebuffer>, JsValue> {
    if layer.is_null() || layer.is_undefined() {
        return Err(JsValue::from_str("XR layer is missing"));
    }
    let framebuffer = js_sys::Reflect::get(layer, &JsValue::from_str("framebuffer"))?;
    if framebuffer.is_null() || framebuffer.is_undefined() {
        return Ok(None);
    }
    framebuffer
        .dyn_into::<WebGlFramebuffer>()
        .map(Some)
        .map_err(|_| JsValue::from_str("XRWebGLLayer.framebuffer is not a WebGLFramebuffer"))
}

/// Replace a non-finite value with `fallback` (UV transforms must never carry
/// NaNs into the vertex shader).
fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

/// Pack `(rotation, center)` into the shader's
/// `(cos, sin, center.x, center.y)` UV-rotation uniform.
fn uv_rotation_uniform(rotation: f32, center_x: f32, center_y: f32) -> [f32; 4] {
    let angle = finite_or(rotation, 0.0);
    [
        angle.cos(),
        angle.sin(),
        finite_or(center_x, 0.0),
        finite_or(center_y, 0.0),
    ]
}

#[cfg(test)]
mod uv_transform_tests {
    use super::{finite_or, uv_rotation_uniform};

    #[test]
    fn non_finite_values_fall_back_to_defaults() {
        assert_eq!(finite_or(f32::NAN, 1.0), 1.0);
        assert_eq!(finite_or(f32::INFINITY, 0.0), 0.0);
        assert_eq!(finite_or(f32::NEG_INFINITY, 0.0), 0.0);
        assert_eq!(finite_or(-2.5, 1.0), -2.5);
    }

    #[test]
    fn uv_rotation_uniform_packs_cos_sin_and_center() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let packed = uv_rotation_uniform(quarter, 0.5, 0.25);
        assert!((packed[0] - quarter.cos()).abs() < 1e-6, "{packed:?}");
        assert!((packed[1] - quarter.sin()).abs() < 1e-6, "{packed:?}");
        assert_eq!(packed[2], 0.5);
        assert_eq!(packed[3], 0.25);

        let identity = uv_rotation_uniform(0.0, 0.0, 0.0);
        assert_eq!(identity, [1.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn uv_rotation_uniform_sanitizes_non_finite_inputs() {
        assert_eq!(
            uv_rotation_uniform(f32::NAN, f32::INFINITY, f32::NEG_INFINITY),
            [1.0, 0.0, 0.0, 0.0]
        );
        let packed = uv_rotation_uniform(f32::NAN, 0.5, f32::NAN);
        assert_eq!(packed, [1.0, 0.0, 0.5, 0.0]);
    }
}

/// High-resolution clock in milliseconds, used to time individual draws.
///
/// Falls back to `0.0` outside the browser so `cargo test` stays deterministic.
fn now_ms() -> f64 {
    window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or(0.0)
}

/// Size of the WASM linear memory in bytes (P3-9).
///
/// The linear memory only ever grows, so callers compare *deltas* against a
/// budget rather than expecting it to shrink back.
fn wasm_heap_bytes() -> u64 {
    let memory = wasm_bindgen::memory();
    let buffer = js_sys::Reflect::get(&memory, &JsValue::from_str("buffer"))
        .unwrap_or(JsValue::NULL);
    buffer
        .dyn_into::<js_sys::ArrayBuffer>()
        .map(|buffer| buffer.byte_length() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod light_tests {
    use super::*;
    use boxengine_core::{EventMask, SceneGraph};

    fn node_with(graph: &mut SceneGraph, position: [f32; 3], yaw: f32) -> boxengine_core::NodeId {
        let node = graph.add_node(None, EventMask::NONE).unwrap();
        graph
            .set_position(node, glam::Vec3::from(position))
            .unwrap();
        graph
            .set_rotation(node, glam::Quat::from_rotation_y(yaw))
            .unwrap();
        graph.update_world_transforms();
        node
    }

    #[test]
    fn directional_light_uses_node_rotation_for_direction() {
        let mut graph = SceneGraph::new();
        // Node yawed +90° about Y: local -Z maps to world -X.
        let node = node_with(&mut graph, [1.0, 2.0, 3.0], std::f32::consts::FRAC_PI_2);
        let spec = LightSpec {
            kind: LightKind::Directional,
            ..LightSpec::default()
        };

        let light = build_scene_light(spec, [1.0, 0.5, 0.25, 1.0], graph.node(node).unwrap());

        assert_eq!(light.kind, SceneLightKind::Directional);
        assert!((light.position[0] - 1.0).abs() < 1e-5);
        assert!((light.position[1] - 2.0).abs() < 1e-5);
        assert!((light.position[2] - 3.0).abs() < 1e-5);
        // Default local direction is -Z; yaw +90° sends it to -X.
        assert!(light.direction[0] < -0.99, "dir {:?}", light.direction);
        assert!(light.direction[1].abs() < 1e-5);
        assert!(light.direction[2].abs() < 1e-5);
        // Colour already multiplied by intensity.
        assert!((light.color[0] - 1.0).abs() < 1e-6);
        assert!((light.color[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn intensity_scales_colour_but_not_direction() {
        let mut graph = SceneGraph::new();
        let node = node_with(&mut graph, [0.0; 3], 0.0);
        let spec = LightSpec {
            kind: LightKind::Point,
            intensity: 3.0,
            range: 12.0,
            ..LightSpec::default()
        };

        let light = build_scene_light(spec, [0.2, 0.4, 0.6, 1.0], graph.node(node).unwrap());
        assert_eq!(light.kind, SceneLightKind::Point);
        assert!((light.color[0] - 0.6).abs() < 1e-6, "0.2 * 3");
        assert!((light.color[2] - 1.8).abs() < 1e-6, "0.6 * 3");
        assert_eq!(light.range, 12.0);
    }

    #[test]
    fn spot_cone_converts_degrees_to_cosines() {
        let mut graph = SceneGraph::new();
        let node = node_with(&mut graph, [0.0; 3], 0.0);
        let spec = LightSpec {
            kind: LightKind::Spot,
            range: 20.0,
            inner_rad: Degrees(20.0).to_radians().0,
            outer_rad: Degrees(35.0).to_radians().0,
            ..LightSpec::default()
        };

        let light = build_scene_light(spec, [1.0; 4], graph.node(node).unwrap());
        assert_eq!(light.kind, SceneLightKind::Spot);
        assert!((light.inner_cos - Degrees(20.0).to_radians().0.cos()).abs() < 1e-6);
        assert!((light.outer_cos - Degrees(35.0).to_radians().0.cos()).abs() < 1e-6);
        assert!(
            light.outer_cos < light.inner_cos,
            "outer cone must be wider (smaller cosine)"
        );
    }

    #[test]
    fn hemisphere_light_carries_sky_and_ground() {
        let mut graph = SceneGraph::new();
        let node = node_with(&mut graph, [0.0; 3], 0.0);
        let spec = LightSpec {
            kind: LightKind::Hemisphere,
            intensity: 2.0,
            ground: [0.1, 0.2, 0.3],
            ..LightSpec::default()
        };

        let light = build_scene_light(spec, [0.5, 0.5, 0.5, 1.0], graph.node(node).unwrap());
        assert_eq!(light.kind, SceneLightKind::Hemisphere);
        assert!((light.color[0] - 1.0).abs() < 1e-6, "sky scaled by intensity");
        assert!((light.direction[1] - 0.4).abs() < 1e-6, "ground stored in direction");
    }

    #[test]
    fn light_kind_parse_rejects_unknown_names() {
        assert_eq!(LightKind::parse("directional"), Some(LightKind::Directional));
        assert_eq!(LightKind::parse("point"), Some(LightKind::Point));
        assert_eq!(LightKind::parse("spot"), Some(LightKind::Spot));
        assert_eq!(LightKind::parse("hemisphere"), Some(LightKind::Hemisphere));
        assert_eq!(LightKind::parse("area"), None);
        assert_eq!(LightKind::parse(""), None);
    }

    #[test]
    fn light_count_defaults_and_caps_match_the_shader() {
        assert!(MAX_SCENE_LIGHTS >= 8, "shader declares 8 slots");
        assert_eq!(SceneLight::DEFAULT_SKY, [0.0, 0.0, 0.0]);
        let spec = LightSpec::default();
        assert_eq!(spec.kind, LightKind::Directional);
        assert_eq!(spec.intensity, 1.0);
        assert_eq!(spec.range, 0.0, "0 means inverse-squared only");
        assert!(spec.outer_rad >= spec.inner_rad);
    }
}
