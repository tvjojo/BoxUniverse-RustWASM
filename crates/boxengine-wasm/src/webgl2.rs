//! Rust WebGL2 renderer (P0 smoke path).
//!
//! This module owns the GL context, shader programs, vertex buffers and
//! draw calls. The TypeScript layer never touches `gl.*` — it only hands a
//! canvas id to WASM and calls [`WebGl2Renderer::draw`] once per frame.
//!
//! Three demos are implemented because they are the smallest set that proves
//! a real render path exists:
//!   * `triangle`   — vertex buffers + per-frame uniforms
//!   * `lit-cube`   — depth test, normals, directional light, matrices
//!   * `textured-cube` — indexed drawing, UVs, texture sampling

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{console, window, HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlQuery, WebGlRenderbuffer, WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject};

use boxengine_render::{LoadOp, RenderGraph, StoreOp, TextureDesc, TextureFormat, TextureUsage};

use crate::material::{CacheStats, ProgramCache, ProgramKey, ShadeModel};
use crate::capabilities::DeviceCapabilities;
use crate::performance::{AdaptiveResolution, QualityPreset};
use crate::environment::{
    EnvironmentSource, BRDF_SIZE, IRRADIANCE_SIZE, SPECULAR_BASE_SIZE, SPECULAR_LEVELS,
};
use crate::environment_gpu::Environment;
use crate::xr::{XrFrame, XrOverlay, XrReticle};

/// Default viewport used when the canvas reports no size.
const DEFAULT_WIDTH: u32 = 800;
const DEFAULT_HEIGHT: u32 = 600;

/// Frame-graph pass tags (P4-1). The graph itself is backend-neutral; the
/// WebGL2 adapter maps these tags back to its pass executors.
const PASS_WORLD: u32 = 1;
const PASS_RESOLVE: u32 = 2;
const PASS_SSAO: u32 = 3;
const PASS_BLOOM: u32 = 4;
const PASS_POST: u32 = 5;
const PASS_FXAA: u32 = 6;
const PASS_FILTER: u32 = 7;

/// Result of the compound world stage (shadows + depth + geometry + particles).
struct WorldStageOutput {
    stats: SceneStats,
    state: StateStats,
    proj: Mat4,
    rendered: bool,
}

// ---------------------------------------------------------------------------
// Geometry (pure Rust, unit-testable without a browser)
// ---------------------------------------------------------------------------

/// An indexed mesh plus its interleaved vertex layout.
///
/// `stride` is the number of floats per vertex and is explicit because the
/// triangle and the cube do not share a layout:
///   * triangle: `pos(3) + colour(3)`  -> stride 6
///   * cube:     `pos(3) + normal(3) + uv(2)` -> stride 8
#[derive(Debug, Clone)]
pub struct MeshData {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
    pub stride: usize,
}

impl MeshData {
    pub fn vertex_count(&self) -> usize {
        debug_assert!(self.stride > 0);
        self.vertices.len() / self.stride
    }

    /// Byte stride for `vertexAttribPointer`.
    pub fn byte_stride(&self) -> i32 {
        (self.stride * 4) as i32
    }
}

/// Maximum triangles re-sorted per transparent draw.
///
/// Sorting is O(n log n) per frame on the CPU plus an index upload; 20k
/// triangles covers character/prop-level self-overlap while keeping the
/// per-frame cost bounded. Larger meshes fall back to their authored order.
pub const MAX_SORTED_TRIANGLES: usize = 20_000;

/// Reorder a mesh's triangles back-to-front for one view.
///
/// The sort key is the triangle centroid in view space (camera looks down
/// `-Z`), so ascending `z` draws the farthest triangle first. Ties keep the
/// authored order, which makes the output deterministic and testable.
///
/// Returns `None` when the mesh exceeds [`MAX_SORTED_TRIANGLES`] or its index
/// buffer does not address whole triangles; callers then draw the original
/// index buffer.
pub(crate) fn triangle_order(mesh: &MeshData, model: &Mat4, view: &Mat4) -> Option<Vec<u32>> {
    let triangles = mesh.indices.len() / 3;
    if triangles == 0
        || mesh.indices.len() % 3 != 0
        || triangles > MAX_SORTED_TRIANGLES
        || mesh.stride < 3
    {
        return None;
    }
    let vertices = mesh.vertex_count();
    let stride = mesh.stride;
    let mvp = *view * *model;
    // The sort key is only view-space Z, so evaluate the third row instead of
    // transforming the full centroid (16 mults → 4 per vertex).
    let row = mvp.row(2);
    let mut order = Vec::with_capacity(triangles);
    for triangle in 0..triangles {
        let base = triangle * 3;
        let mut depth = 0.0f32;
        for corner in 0..3 {
            let index = mesh.indices[base + corner] as usize;
            if index >= vertices {
                return None;
            }
            let offset = index * stride;
            let x = mesh.vertices[offset];
            let y = mesh.vertices[offset + 1];
            let z = mesh.vertices[offset + 2];
            depth += row.x * x + row.y * y + row.z * z + row.w;
        }
        order.push((depth / 3.0, triangle as u32));
    }
    order.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });
    let mut indices = Vec::with_capacity(mesh.indices.len());
    for (_, triangle) in order {
        let base = triangle as usize * 3;
        indices.extend_from_slice(&mesh.indices[base..base + 3]);
    }
    Some(indices)
}

/// Rotating triangle used by the `triangle` demo: `pos(3) + colour(3)`.
pub fn triangle_mesh() -> MeshData {
    #[rustfmt::skip]
    let vertices: Vec<f32> = vec![
        -0.60, -0.50, 0.0,   1.00, 0.32, 0.32,
         0.60, -0.50, 0.0,   0.32, 1.00, 0.42,
         0.00,  0.62, 0.0,   0.35, 0.55, 1.00,
    ];
    MeshData {
        vertices,
        indices: vec![0, 1, 2],
        stride: 6,
    }
}

/// Unit cube centred on the origin: 24 vertices (4 per face), 36 indices.
///
/// Winding is counter-clockwise seen from outside, matching the renderer's
/// `FRONT_FACE_CCW` + `CULL_FACE_BACK` state.
pub fn cube_mesh() -> MeshData {
    let h = 0.5f32;

    // (normal, four CCW corners, four uvs)
    let faces: [([f32; 3], [[f32; 3]; 4], [[f32; 2]; 4]); 6] = [
        // +Z
        (
            [0.0, 0.0, 1.0],
            [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        ),
        // -Z
        (
            [0.0, 0.0, -1.0],
            [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        ),
        // +X
        (
            [1.0, 0.0, 0.0],
            [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        ),
        // -X
        (
            [-1.0, 0.0, 0.0],
            [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        ),
        // +Y
        (
            [0.0, 1.0, 0.0],
            [[h, h, h], [h, h, -h], [-h, h, -h], [-h, h, h]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        ),
        // -Y
        (
            [0.0, -1.0, 0.0],
            [[h, -h, -h], [h, -h, h], [-h, -h, h], [-h, -h, -h]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        ),
    ];

    let mut vertices = Vec::with_capacity(24 * 8);
    let mut indices = Vec::with_capacity(36);

    for (face_index, (normal, corners, uvs)) in faces.iter().enumerate() {
        let base = (face_index * 4) as u32;
        for corner_index in 0..4 {
            vertices.extend_from_slice(&corners[corner_index]);
            vertices.extend_from_slice(normal);
            vertices.extend_from_slice(&uvs[corner_index]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    MeshData {
        vertices,
        indices,
        stride: 8,
    }
}

/// UV sphere with the same `pos(3) + normal(3) + uv(2)` layout as the cube.
///
/// Radius is 0.5 so a `scale` of 1 produces a unit-diameter sphere, matching
/// the cube's 1×1×1 bounds. Poles are duplicated per column (a standard UV
/// sphere trade-off) so no special-case seam code is needed.
pub fn sphere_mesh(segments: usize, rings: usize) -> MeshData {
    let segments = segments.max(3);
    let rings = rings.max(2);
    let radius = 0.5f32;

    let mut vertices = Vec::with_capacity((segments + 1) * (rings + 1) * 8);
    let mut indices = Vec::with_capacity(segments * rings * 6);

    for ring in 0..=rings {
        let v = ring as f32 / rings as f32;
        let theta = v * std::f32::consts::PI;
        let (sin_theta, cos_theta) = theta.sin_cos();
        for segment in 0..=segments {
            let u = segment as f32 / segments as f32;
            let phi = u * std::f32::consts::TAU;
            let (sin_phi, cos_phi) = phi.sin_cos();
            let normal = [sin_theta * cos_phi, cos_theta, sin_theta * sin_phi];
            vertices.extend_from_slice(&[
                normal[0] * radius,
                normal[1] * radius,
                normal[2] * radius,
                normal[0],
                normal[1],
                normal[2],
                u,
                1.0 - v,
            ]);
        }
    }

    for ring in 0..rings {
        for segment in 0..segments {
            let a = (ring * (segments + 1) + segment) as u32;
            let b = a + segments as u32 + 1;
            // CCW seen from outside, matching FRONT_FACE_CCW + back-face culling.
            indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }

    MeshData {
        vertices,
        indices,
        stride: 8,
    }
}

/// Mesh kind a scene instance is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SceneMesh {
    #[default]
    Cube,
    Sphere,
    Plane,
    Cylinder,
    Cone,
    Torus,
    Capsule,
    /// Caller-uploaded geometry (glTF, P2-A3), indexed into the renderer's
    /// custom mesh table.
    Custom(u32),
}

impl SceneMesh {
    /// Number of built-in primitives; custom meshes start at this slot.
    pub const PRIMITIVE_COUNT: usize = 7;

    /// All variants in slot order (the renderer's VAO table follows this).
    pub const ALL: [SceneMesh; 7] = [
        SceneMesh::Cube,
        SceneMesh::Sphere,
        SceneMesh::Plane,
        SceneMesh::Cylinder,
        SceneMesh::Cone,
        SceneMesh::Torus,
        SceneMesh::Capsule,
    ];

    /// Index into the renderer's mesh tables (primitives first, then custom).
    pub fn slot(self) -> usize {
        match self {
            SceneMesh::Cube => 0,
            SceneMesh::Sphere => 1,
            SceneMesh::Plane => 2,
            SceneMesh::Cylinder => 3,
            SceneMesh::Cone => 4,
            SceneMesh::Torus => 5,
            SceneMesh::Capsule => 6,
            SceneMesh::Custom(id) => Self::PRIMITIVE_COUNT + id as usize,
        }
    }

    /// `true` for a caller-uploaded mesh rather than a built-in primitive.
    pub fn is_custom(self) -> bool {
        matches!(self, SceneMesh::Custom(_))
    }

    /// Map the JS `create_mesh(name, type)` string onto a primitive.
    ///
    /// Unknown types fall back to a cube, which keeps old scenes drawing
    /// something instead of silently vanishing.
    pub fn from_name(name: &str) -> Self {
        match name {
            "sphere" => SceneMesh::Sphere,
            "plane" => SceneMesh::Plane,
            "cylinder" => SceneMesh::Cylinder,
            "cone" => SceneMesh::Cone,
            "torus" => SceneMesh::Torus,
            "capsule" => SceneMesh::Capsule,
            _ => SceneMesh::Cube,
        }
    }

    /// CPU geometry for picking and other non-GPU queries (P1-E4).
    ///
    /// The tessellation must match [`build_scene_meshes`] so a pick tests the
    /// exact triangles that were drawn.
    pub fn mesh_data(self) -> MeshData {
        debug_assert!(
            !self.is_custom(),
            "custom meshes must supply their own CPU copy"
        );
        match self {
            SceneMesh::Cube => cube_mesh(),
            SceneMesh::Sphere => sphere_mesh(24, 16),
            SceneMesh::Plane => crate::geometry::plane_mesh(1),
            SceneMesh::Cylinder => crate::geometry::cylinder_mesh(32),
            SceneMesh::Cone => crate::geometry::cone_mesh(32),
            SceneMesh::Torus => crate::geometry::torus_mesh(32, 16),
            SceneMesh::Capsule => crate::geometry::capsule_mesh(24, 12),
            // Guarded by the debug_assert above; the picker passes the
            // uploaded geometry for custom slots.
            SceneMesh::Custom(_) => cube_mesh(),
        }
    }
}

/// Axis-aligned bounds in world space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }

    /// Empty bounds that union correctly with anything.
    pub fn empty() -> Self {
        Self {
            min: Vec3::splat(f32::INFINITY),
            max: Vec3::splat(f32::NEG_INFINITY),
        }
    }

    /// Smallest AABB containing both inputs.
    pub fn union(&self, other: &Aabb) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Transform the eight corners and wrap the result (P1-E4 picking).
    pub fn transformed(&self, model: &Mat4) -> Self {
        let mut out = Self::empty();
        for x in [self.min.x, self.max.x] {
            for y in [self.min.y, self.max.y] {
                for z in [self.min.z, self.max.z] {
                    let point = model.transform_point3(Vec3::new(x, y, z));
                    out.min = out.min.min(point);
                    out.max = out.max.max(point);
                }
            }
        }
        out
    }

    /// Slab ray test. Returns the entry/exit parameters, or `None` when the ray
    /// misses or the box is entirely behind the origin.
    pub fn ray_intersection(&self, origin: Vec3, direction: Vec3) -> Option<(f32, f32)> {
        let mut t_min = 0.0f32;
        let mut t_max = f32::INFINITY;

        for axis in 0..3 {
            let o = origin[axis];
            let d = direction[axis];
            if d.abs() < 1e-12 {
                if o < self.min[axis] || o > self.max[axis] {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / d;
            let mut t1 = (self.min[axis] - o) * inv;
            let mut t2 = (self.max[axis] - o) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return None;
            }
        }

        Some((t_min, t_max))
    }
}

/// View frustum extracted from a view-projection matrix (Gribb/Hartmann).
#[derive(Debug, Clone, Copy)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    /// Extract the six clip planes. Planes point inward and are normalised so
    /// `dot(plane, point) >= 0` means "inside or on the boundary".
    pub fn from_view_projection(view_projection: Mat4) -> Self {
        let m = view_projection.to_cols_array_2d();
        // Rows of the column-major matrix: row[i] = (m[0][i], m[1][i], ...).
        let row = |i: usize| Vec4::new(m[0][i], m[1][i], m[2][i], m[3][i]);
        let r0 = row(0);
        let r1 = row(1);
        let r2 = row(2);
        let r3 = row(3);

        let planes = [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r3 + r2, r3 - r2];
        let planes = planes.map(|plane| {
            let length = plane.truncate().length();
            if length > 0.0 {
                plane / length
            } else {
                plane
            }
        });
        Self { planes }
    }

    /// Conservative AABB test: true when any part may be inside the frustum.
    ///
    /// Uses the p-vertex (the corner farthest along each plane normal), so it
    /// never rejects a visible box; it may keep a box that only touches the
    /// frustum, which is the safe direction for culling.
    pub fn intersects_aabb(&self, aabb: &Aabb) -> bool {
        for plane in &self.planes {
            let p = Vec3::new(
                if plane.x >= 0.0 { aabb.max.x } else { aabb.min.x },
                if plane.y >= 0.0 { aabb.max.y } else { aabb.min.y },
                if plane.z >= 0.0 { aabb.max.z } else { aabb.min.z },
            );
            if plane.truncate().dot(p) + plane.w < 0.0 {
                return false;
            }
        }
        true
    }
}

/// Per-frame scene draw counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SceneStats {
    pub drawn: usize,
    pub culled: usize,
    /// Instances drawn across the GPU-instanced groups (P3-1). Zero when the
    /// scene contains none.
    pub instances: usize,
    /// Blended draws this frame (regular + instanced groups, alpha < 1).
    pub transparent: usize,
}

/// Per-frame WebXR draw counters (P4-8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XrStats {
    /// Eyes rendered this frame (1 or 2 for WebXR).
    pub eyes: usize,
    /// Regular scene draw calls (summed over both eyes).
    pub draws: usize,
    /// Scene + controller/reticle overlay instances.
    pub instances: usize,
    /// Blended scene draws (summed over both eyes).
    pub transparent: usize,
    /// Frustum-culled instances/groups (summed over both eyes).
    pub culled: usize,
}

/// Sort the pending draw list (P3-6 / P3-7).
///
/// `by_state` groups equal `renderOrder` runs by program + mesh so the
/// per-frame state cache sees as few switches as possible; `false` keeps the
/// original (stable, creation-order) sequence. Both paths are stable, so
/// objects that share a key still draw in insertion order.
///
/// Kept as a free function so the ordering contract is unit-testable without
/// a GL context.
pub fn sort_scene_instances(items: &mut [(i32, SceneInstance)], by_state: bool) {
    if by_state {
        items.sort_by_key(|(order, instance)| {
            (*order, instance.material.bits(), instance.mesh.slot())
        });
    } else {
        items.sort_by_key(|(order, _)| *order);
    }
}

/// Order blended instances back-to-front (descending squared view distance).
///
/// `items` holds `(distance_squared, instance_index)`; opaque instances never
/// enter this list. Ties fall back to the original index so the order is
/// deterministic (and therefore unit-testable).
pub fn sort_transparent_instances(items: &mut [(f32, u32)]) {
    items.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
}

/// Whether an RGBA8 buffer contains a texel that is not fully opaque.
///
/// A texture with only 255 alphas stays on the opaque path even when it is
/// bound; one semi-transparent texel moves every draw using it into the
/// back-to-front blend pass, because the fragment shader now multiplies the
/// sampled alpha into the output.
fn rgba_has_alpha(pixels: &[u8]) -> bool {
    pixels.chunks_exact(4).any(|texel| texel[3] != 255)
}

fn texture_slot_has_alpha(slot: Option<u32>, textures: &[Option<TextureSlot>]) -> bool {
    slot.and_then(|slot| textures.get(slot as usize))
        .and_then(Option::as_ref)
        .is_some_and(|slot| slot.has_alpha)
}

/// Material alpha or a non-opaque base-colour texture puts an instance in the
/// blended pass. Textures are looked up live so replacing a texture updates the
/// classification on the next frame.
pub(crate) fn instance_is_transparent(
    instance: &SceneInstance,
    textures: &[Option<TextureSlot>],
) -> bool {
    // Alpha test keeps the object on the opaque path: fragments below the
    // cutoff are discarded, the rest write depth (and cast cutout shadows).
    // Negative values are the glTF OPAQUE sentinel (force alpha 1).
    if instance.alpha_cutoff != 0.0 {
        return false;
    }
    instance.is_transparent()
        || (instance.material.textured() && texture_slot_has_alpha(instance.texture, textures))
}

/// Group counterpart of [`instance_is_transparent`].
pub(crate) fn group_is_transparent(
    group: &SceneInstanceGroup,
    textures: &[Option<TextureSlot>],
) -> bool {
    // A group-level cutoff, or any per-instance override > 0, keeps the whole
    // group on the opaque cutout path (one draw call cannot mix blend modes).
    if group.alpha_cutoff != 0.0 || group.max_instance_cutoff() > 0.0 {
        return false;
    }
    group.is_transparent()
        || (group.material.textured() && texture_slot_has_alpha(group.texture, textures))
}

/// `EXT_disjoint_timer_query_webgl2`: measures GPU time between `beginQuery`
/// and `endQuery` (P3-8). The WebGL2 extension reuses the core query API, so
/// only the target constant comes from the extension.
const TIME_ELAPSED_EXT: u32 = 0x35007;
/// Extension flag: the most recent query result is unreliable (context switch,
/// tab throttle, …) and must be discarded rather than reported.
const GPU_DISJOINT_EXT: u32 = 0x36795;

/// GPU frame timer (P3-8).
///
/// One query object is recycled: `begin` at the start of the scene pass,
/// `end` when it finishes, and the result is polled a frame later (queries are
/// asynchronous by design). Contexts without the extension — and drivers that
/// keep reporting disjoint results — degrade to `supported = false`, which the
/// panel renders as "n/a" instead of inventing a number.
struct GpuTimer {
    supported: bool,
    query: Option<WebGlQuery>,
    /// A `beginQuery` is open and must be paired with `endQuery`.
    recording: bool,
    /// A query is waiting for its result.
    in_flight: bool,
    last_ns: Option<f64>,
    disjoint_count: u32,
}

impl GpuTimer {
    fn new(gl: &Gl) -> Self {
        let supported = matches!(
            gl.get_extension("EXT_disjoint_timer_query_webgl2"),
            Ok(Some(_))
        );
        Self {
            supported,
            query: None,
            recording: false,
            in_flight: false,
            last_ns: None,
            disjoint_count: 0,
        }
    }

    fn begin(&mut self, gl: &Gl) {
        self.recording = false;
        if !self.supported || self.in_flight {
            return; // one query in flight at a time keeps the pairing trivial
        }
        if self.query.is_none() {
            self.query = gl.create_query();
        }
        let Some(query) = self.query.clone() else {
            self.supported = false;
            return;
        };
        // Drain stale errors so we only blame our own call.
        while gl.get_error() != Gl::NO_ERROR {}
        gl.begin_query(TIME_ELAPSED_EXT, &query);
        if gl.get_error() != Gl::NO_ERROR {
            // The extension advertised itself but the target is refused.
            self.supported = false;
            gl.delete_query(Some(&query));
            self.query = None;
            return;
        }
        self.recording = true;
    }

    fn end(&mut self, gl: &Gl) {
        if !self.recording {
            return;
        }
        gl.end_query(TIME_ELAPSED_EXT);
        self.recording = false;
        self.in_flight = true;
    }

    fn poll(&mut self, gl: &Gl) {
        if !self.in_flight {
            return;
        }
        let Some(query) = self.query.clone() else {
            self.in_flight = false;
            return;
        };
        let available = gl
            .get_query_parameter(&query, Gl::QUERY_RESULT_AVAILABLE)
            .as_bool()
            .unwrap_or(false);
        if !available {
            return; // still running; try again next frame
        }

        let disjoint = gl
            .get_parameter(GPU_DISJOINT_EXT)
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        if disjoint {
            self.disjoint_count += 1;
        } else {
            self.last_ns = gl
                .get_query_parameter(&query, Gl::QUERY_RESULT)
                .as_f64();
        }
        self.in_flight = false;
    }

    /// Last completed GPU frame time in milliseconds; `None` while unsupported
    /// or before the first result lands.
    fn last_ms(&self) -> Option<f64> {
        self.last_ns.map(|ns| ns / 1_000_000.0)
    }

    fn dispose(&mut self, gl: &Gl) {
        if self.recording {
            gl.end_query(TIME_ELAPSED_EXT);
            self.recording = false;
        }
        if let Some(query) = self.query.take() {
            gl.delete_query(Some(&query));
        }
        self.in_flight = false;
    }

    /// The GL context was lost: every query handle is gone without having been
    /// freed, so only our bookkeeping resets. `supported` stays as measured.
    fn reset_after_restore(&mut self) {
        self.query = None;
        self.recording = false;
        self.in_flight = false;
        self.last_ns = None;
    }
}

/// Draw-submission counters for the most recent `draw_scene` (P3-7).///
/// They answer "how much state did this frame actually change?" — the cache
/// is working when the switches stay far below `draws`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StateStats {
    /// Times the program was re-bound.
    pub program_switches: usize,
    /// Times a VAO / mesh was re-bound.
    pub mesh_switches: usize,
    /// Base-colour texture bindings.
    pub texture_binds: usize,
    /// Draw calls issued (regular + instanced).
    pub draws: usize,
    /// Transparent draws whose index buffer was re-sorted back-to-front.
    pub triangle_sorts: usize,
    /// Transparent draws that requested triangle sorting but were skipped
    /// (mesh above the budget, or a deformed custom mesh).
    pub triangle_sort_skips: usize,
}

/// Maximum number of simultaneous lights in the scene pass (shader array size).
pub const MAX_SCENE_LIGHTS: usize = 8;

/// Light kinds the scene shader understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneLightKind {
    Directional,
    Point,
    Spot,
    /// Ambient from a sky/ground pair; contributes no entry to the light
    /// array and is uploaded to the dedicated hemisphere uniforms instead.
    Hemisphere,
}

impl SceneLightKind {
    fn as_uniform(self) -> i32 {
        match self {
            SceneLightKind::Directional => 0,
            SceneLightKind::Point => 1,
            SceneLightKind::Spot => 2,
            // Never reaches the array: hemisphere lights are peeled off first.
            SceneLightKind::Hemisphere => 3,
        }
    }
}

/// One light consumed by [`WebGl2Renderer::draw_scene`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLight {
    pub kind: SceneLightKind,
    /// World position (point / spot; unused for directional).
    pub position: [f32; 3],
    /// **Propagation** direction — the vector the light travels along, so a
    /// directional light pointing "down" has a negative Y. Matches three.js.
    pub direction: [f32; 3],
    /// Linear RGB colour, already multiplied by intensity.
    pub color: [f32; 3],
    /// Attenuation range in world units; `0` means "no cutoff" (inverse
    /// squared only). Only used by point / spot lights.
    pub range: f32,
    /// Spot cone: cosines of the inner and outer half-angles (radians in,
    /// cosines out). Only used by spot lights.
    pub inner_cos: f32,
    pub outer_cos: f32,
}

impl SceneLight {
    pub fn directional(direction: [f32; 3], color: [f32; 3]) -> Self {
        Self {
            kind: SceneLightKind::Directional,
            position: [0.0; 3],
            direction,
            color,
            range: 0.0,
            inner_cos: 1.0,
            outer_cos: 1.0,
        }
    }

    pub fn point(position: [f32; 3], color: [f32; 3], range: f32) -> Self {
        Self {
            kind: SceneLightKind::Point,
            position,
            direction: [0.0, -1.0, 0.0],
            color,
            range,
            inner_cos: 1.0,
            outer_cos: 1.0,
        }
    }

    pub fn spot(position: [f32; 3], direction: [f32; 3], color: [f32; 3], range: f32, inner_rad: f32, outer_rad: f32) -> Self {
        Self {
            kind: SceneLightKind::Spot,
            position,
            direction,
            color,
            range,
            inner_cos: inner_rad.cos(),
            outer_cos: outer_rad.cos(),
        }
    }

    /// Hemisphere light: sky colour is `color`, ground colour is `direction`
    /// (kept as `[f32; 3]` so the struct stays uniform).
    pub fn hemisphere(sky: [f32; 3], ground: [f32; 3]) -> Self {
        Self {
            kind: SceneLightKind::Hemisphere,
            position: [0.0; 3],
            direction: ground,
            color: sky,
            range: 0.0,
            inner_cos: 1.0,
            outer_cos: 1.0,
        }
    }

    /// Default hemisphere pair used when no hemisphere light is present.
    pub const DEFAULT_SKY: [f32; 3] = [0.0, 0.0, 0.0];
    pub const DEFAULT_GROUND: [f32; 3] = [0.0, 0.0, 0.0];
}

/// Per-slot shadow state uploaded to the fragment shader (P3-12).
///
/// `modes[i]` selects what slot `i` samples: 0 = no punctual shadow, 1 = the
/// spot tile, 2 = the six-face point cube. `tiles[i]` is the atlas base tile.
struct LightShadowSlots {
    modes: [i32; MAX_SCENE_LIGHTS],
    tiles: [i32; MAX_SCENE_LIGHTS],
    point_faces: [Mat4; 6],
    spot_matrix: Mat4,
    /// Whether the directional cascade map rendered this frame.
    directional: bool,
    /// P3-13 cascade data; `None` when no directional caster rendered.
    cascades: Option<CascadeShadows>,
}

impl Default for LightShadowSlots {
    fn default() -> Self {
        Self {
            modes: [0; MAX_SCENE_LIGHTS],
            tiles: [0; MAX_SCENE_LIGHTS],
            point_faces: [Mat4::IDENTITY; 6],
            spot_matrix: Mat4::IDENTITY,
            directional: false,
            cascades: None,
        }
    }
}

impl LightShadowSlots {
    fn has_punctual(&self) -> bool {
        self.modes.iter().any(|mode| *mode != 0)
    }
}

/// Pick the lights that actually reach the shader's eight slots.
///
/// Point/spot lights are position-sensitive, so nearest-to-camera wins the
/// limited slots; directionals are order-independent and fill the rest. The
/// same list drives both lighting and shadow-slot assignment, which is what
/// keeps `u_light_shadow[i]` aligned with `u_light_pos[i]`.
pub fn select_scene_lights(
    lights: &[SceneLight],
    camera: &SceneCamera,
) -> (Vec<SceneLight>, Option<SceneLight>) {
    let mut hemisphere: Option<SceneLight> = None;
    let mut directional: Vec<&SceneLight> = Vec::new();
    let mut positional: Vec<&SceneLight> = Vec::new();
    for light in lights {
        match light.kind {
            SceneLightKind::Hemisphere => {
                if hemisphere.is_none() {
                    hemisphere = Some(*light);
                }
            }
            SceneLightKind::Directional => directional.push(light),
            SceneLightKind::Point | SceneLightKind::Spot => positional.push(light),
        }
    }

    let camera_position = Vec3::from(camera.position);
    positional.sort_by(|a, b| {
        let da = Vec3::from(a.position).distance_squared(camera_position);
        let db = Vec3::from(b.position).distance_squared(camera_position);
        da.partial_cmp(&db)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.color[0]
                    .partial_cmp(&b.color[0])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    let selected: Vec<SceneLight> = positional
        .into_iter()
        .chain(directional)
        .copied()
        .take(MAX_SCENE_LIGHTS)
        .collect();
    (selected, hemisphere)
}

/// Indices of the point and spot lights that cast punctual shadows (P3-12).
///
/// `select_scene_lights` already orders positional lights nearest-first, so
/// the first of each kind is the nearest caster. At most one point and one
/// spot are shadowed per frame; other lights stay unshadowed rather than
/// exhausting the atlas.
pub fn punctual_shadow_indices(lights: &[SceneLight]) -> (Option<usize>, Option<usize>) {
    let point = lights.iter().position(|l| l.kind == SceneLightKind::Point);
    let spot = lights.iter().position(|l| l.kind == SceneLightKind::Spot);
    (point, spot)
}

/// One drawable object in the scene renderer's instance list.
///
/// Rotation is Euler XYZ in radians (three.js convention). v1 physics only
/// translates bodies, but the renderer already accepts rotation so the API
/// does not change when OBB support lands.
#[derive(Debug, Clone, Copy)]
pub struct SceneInstance {
    pub mesh: SceneMesh,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    /// Linear RGB in 0..1; opacity lives in `material_params[3]`.
    pub color: [f32; 3],
    /// Self-lit RGB (P2-B2); only the emissive shader variant reads it.
    pub emissive: [f32; 3],
    /// When false the renderer draws the instance even if it is outside the
    /// view frustum (three.js `Object3D.frustumCulled = false`).
    pub frustum_culled: bool,
    /// Per-object shadow casting (three.js `castShadow`). Defaults to `true`;
    /// hiding the flag only removes the caster from the shadow maps, not the
    /// main pass.
    pub cast_shadows: bool,
    /// Which compiled shader variant draws this instance (P1-C5).
    pub material: ProgramKey,
    /// `(metallic, roughness, shininess, alpha)` — the non-structural half
    /// of the material, uploaded as `u_material` (P1-C6). Alpha < 1 moves the
    /// instance into the back-to-front blend pass.
    pub material_params: [f32; 4],
    /// Alpha-test threshold (three.js `material.alphaTest`). `0` keeps the
    /// blend path; `> 0` discards sub-threshold texels and forces the object
    /// onto the opaque/depth-writing path.
    pub alpha_cutoff: f32,
    /// `(repeat.x, repeat.y, offset.x, offset.y)` for the base-colour map
    /// (three.js `texture.repeat` / `texture.offset`). The identity is
    /// `[1, 1, 0, 0]`; the vertex and shadow shaders apply it.
    pub uv_transform: [f32; 4],
    /// `(cos(rotation), sin(rotation), center.x, center.y)` for the base-colour
    /// map (three.js `texture.rotation` / `texture.center`). The identity is
    /// `[1, 0, 0, 0]`; applied before `uv_transform` so both match three.js.
    pub uv_rotation: [f32; 4],
    /// Base-colour texture slot in the renderer registry (`None` = flat
    /// colour). Set together with `ProgramKey::with_texture` (P2-A2).
    pub texture: Option<u32>,
    /// Secondary glTF PBR map slots + UV selection/transforms.
    pub maps: crate::object_store::MaterialMapSlots,
    /// glTF `doubleSided`: back-face culling is disabled for this draw.
    pub double_sided: bool,
    /// Local-space bounds for frustum culling; `None` means the unit cube
    /// (the built-in primitives are unit-sized).
    pub local_bounds: Option<Aabb>,
    /// Opt-in: sort this transparent object's triangles back-to-front per view
    /// (three.js-style `material.transparent` self-overlap handling).
    pub triangle_sort: bool,
    /// Cached `T * R * S` for this frame (P4-performance). `None` derives it
    /// from the transform fields; the engine precomputes it once per rebuild
    /// so the main/shadow/depth passes do not rebuild it per draw.
    pub world_matrix: Option<Mat4>,
    /// Cached world-space AABB matching [`Self::world_matrix`]. `None` derives
    /// it from [`Self::bounds`]. Only valid while the transform is unchanged.
    pub world_bounds: Option<Aabb>,
}

impl SceneInstance {
    pub fn cube(position: [f32; 3], scale: [f32; 3], color: [f32; 3]) -> Self {
        Self {
            mesh: SceneMesh::Cube,
            position,
            rotation: [0.0; 3],
            scale,
            color,
            emissive: [0.0; 3],
            frustum_culled: true,
            cast_shadows: true,
            material: ProgramKey::default(),
            material_params: [0.0, 0.5, 32.0, 1.0],
            alpha_cutoff: 0.0,
            uv_transform: [1.0, 1.0, 0.0, 0.0],
            uv_rotation: [1.0, 0.0, 0.0, 0.0],
            texture: None,
            maps: crate::object_store::MaterialMapSlots::default(),
            double_sided: false,
            local_bounds: None,
            triangle_sort: false,
            world_matrix: None,
            world_bounds: None,
        }
    }

    /// `T * R * S`, matching three.js `Object3D.matrix` composition order.
    pub fn model_matrix(&self) -> Mat4 {
        self.world_matrix.unwrap_or_else(|| self.compute_model_matrix())
    }

    /// Fragment alpha for this draw (`material_params.w`, clamped).
    pub fn alpha(&self) -> f32 {
        self.material_params[3].clamp(0.0, 1.0)
    }

    /// Whether the instance belongs to the back-to-front blend pass.
    pub fn is_transparent(&self) -> bool {
        self.alpha() < 0.999
    }

    fn compute_model_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::from(self.scale),
            Quat::from_euler(
                EulerRot::XYZ,
                self.rotation[0],
                self.rotation[1],
                self.rotation[2],
            ),
            Vec3::from(self.position),
        )
    }

    /// Precompute the world matrix and AABB once for this frame.
    ///
    /// The engine calls this right after building a [`SceneInstance`]. Without
    /// it every shadow cascade, the depth prepass and the main pass rebuild the
    /// same matrix and transform eight corners again. The transform fields are
    /// treated as immutable after this call; a later rebuild produces a new
    /// instance snapshot.
    pub fn with_cached_world(mut self) -> Self {
        let matrix = self.compute_model_matrix();
        self.world_matrix = Some(matrix);
        self.world_bounds = Some(self.compute_bounds(matrix));
        self
    }

    /// World-space AABB of the transformed mesh (unit cube / unit sphere,
    /// or the custom mesh's own bounds for uploaded geometry).
    pub fn bounds(&self) -> Aabb {
        self.world_bounds
            .unwrap_or_else(|| self.compute_bounds(self.model_matrix()))
    }

    fn compute_bounds(&self, matrix: Mat4) -> Aabb {
        let (mut min, mut max) = match self.local_bounds {
            Some(bounds) => (bounds.min, bounds.max),
            None => (Vec3::splat(-0.5), Vec3::splat(0.5)),
        };
        // Scale can be negative (mirrors), so re-sort after scaling.
        let mut world_min = Vec3::splat(f32::INFINITY);
        let mut world_max = Vec3::splat(f32::NEG_INFINITY);
        if min.x > max.x {
            std::mem::swap(&mut min.x, &mut max.x);
        }
        if min.y > max.y {
            std::mem::swap(&mut min.y, &mut max.y);
        }
        if min.z > max.z {
            std::mem::swap(&mut min.z, &mut max.z);
        }
        for corner in 0..8 {
            let sign = Vec3::new(
                if corner & 1 == 0 { min.x } else { max.x },
                if corner & 2 == 0 { min.y } else { max.y },
                if corner & 4 == 0 { min.z } else { max.z },
            );
            let world = matrix.transform_point3(sign);
            world_min = world_min.min(world);
            world_max = world_max.max(world);
        }
        Aabb {
            min: world_min,
            max: world_max,
        }
    }
}

/// One GPU-instanced draw (P3-1): `count` copies of `mesh`, each with its own
/// transform and tint, rendered by a single `drawElementsInstanced` call.
///
/// The CPU owns the instance data; the renderer keeps a VAO + instance buffer
/// per group id and re-uploads only when [`Self::version`] changes.
#[derive(Debug, Clone)]
pub struct SceneInstanceGroup {
    /// Stable id the renderer keys its GPU resources on.
    pub id: u32,
    /// Object name this group was created for (diagnostics only).
    pub name: String,
    pub mesh: SceneMesh,
    /// Transform of the *group*; instances hang off it (parenting still works).
    pub model: Mat4,
    /// Base colour multiplied by the per-instance tint.
    pub color: [f32; 3],
    pub emissive: [f32; 3],
    /// Variant including the `instanced` bit (P3-1).
    pub material: ProgramKey,
    /// `(metallic, roughness, shininess, alpha)`; alpha < 1 blends the group.
    pub material_params: [f32; 4],
    /// Alpha-test threshold for the whole group (`material.alphaTest`).
    pub alpha_cutoff: f32,
    /// `(repeat.x, repeat.y, offset.x, offset.y)` applied to every instance's
    /// UVs (three.js `texture.repeat` / `texture.offset`).
    pub uv_transform: [f32; 4],
    /// `(cos(rotation), sin(rotation), center.x, center.y)` applied to every
    /// instance's UVs (three.js `texture.rotation` / `texture.center`).
    pub uv_rotation: [f32; 4],
    pub texture: Option<u32>,
    /// Secondary glTF PBR map slots + UV selection/transforms.
    pub maps: crate::object_store::MaterialMapSlots,
    /// glTF `doubleSided`: back-face culling is disabled for this group.
    pub double_sided: bool,
    pub frustum_culled: bool,
    /// `false` hides the whole group without touching any buffer.
    pub visible: bool,
    /// Opt-in: draw this group into the directional/punctual shadow maps.
    /// Defaults to `false`; large groups can be expensive in every cascade.
    pub cast_shadows: bool,
    /// Union of the per-instance bounds in group space (P3-2).
    pub local_bounds: Aabb,
    /// Instances actually drawn; `<= matrices.len() / 16`.
    pub count: usize,
    /// Per-instance matrices, column-major, 16 floats each.
    pub matrices: Vec<f32>,
    /// Per-instance tint + visibility, 4 floats each (`rgb`, `a = visible`).
    pub colors: Vec<f32>,
    /// Per-instance alpha cutoff override, 1 float each. A negative value means
    /// "use the group's [`Self::alpha_cutoff`]"; `0` disables cutout for that
    /// instance; `0 < cutoff <= 1` discards its sub-threshold texels.
    pub cutoffs: Vec<f32>,
    /// Cached maximum of `cutoffs[..count]` (`-1` when every instance inherits).
    /// Kept up to date by `instanced::set_cutoff(s)` so per-frame classification
    /// and shadow binds stay O(1) even for 100k-instance groups.
    pub max_cutoff: f32,
    /// Bumped whenever matrices / colours / cutoffs / count change.
    pub version: u32,
    /// Per-buffer versions so a colour-only change does not re-upload the
    /// matrices of a 100k-instance group (and vice versa).
    pub matrix_version: u32,
    pub tint_version: u32,
    pub cutoff_version: u32,
    /// Pending dirty span per buffer `(start, end)` in instances, cleared by the
    /// renderer after the partial upload. `Cell` keeps the group immutable in
    /// the draw loop while still allowing single-instance edits to coalesce.
    pub(crate) matrix_dirty: std::cell::Cell<Option<(usize, usize)>>,
    pub(crate) tint_dirty: std::cell::Cell<Option<(usize, usize)>>,
    pub(crate) cutoff_dirty: std::cell::Cell<Option<(usize, usize)>>,
}

impl SceneInstanceGroup {
    /// Fragment alpha for the whole group (`material_params.w`, clamped).
    pub fn alpha(&self) -> f32 {
        self.material_params[3].clamp(0.0, 1.0)
    }

    /// Whether the group belongs to the back-to-front blend pass.
    pub fn is_transparent(&self) -> bool {
        self.alpha() < 0.999
    }
    /// World-space AABB covering every instance (group transform applied).
    pub fn bounds(&self) -> Aabb {
        self.local_bounds.transformed(&self.model)
    }

    /// Bytes of interleaved instance data to upload (`mat4` + `vec4` tint).
    pub fn instance_bytes(&self) -> usize {
        self.count * INSTANCE_FLOATS * 4
    }

    /// Highest per-instance cutoff override (negative when there is none).
    ///
    /// Used to keep the group on the opaque cutout path and to bind the
    /// texture in the shadow pass even when the group-level cutoff is zero.
    pub fn max_instance_cutoff(&self) -> f32 {
        self.max_cutoff
    }

    /// Whether at least one instance overrides the group cutoff.
    pub fn has_instance_cutoff(&self) -> bool {
        self.max_instance_cutoff() >= 0.0
    }

    /// Rebuild the union of instance bounds from `matrices` (P3-2).
    ///
    /// `local` is the base mesh's bounds in mesh space; each instance matrix
    /// transforms it, and the results are unioned.
    pub fn recompute_local_bounds(&mut self, local: Aabb) {
        let mut union = Aabb::empty();
        for index in 0..self.count {
            let offset = index * 16;
            let mut columns = [0.0f32; 16];
            columns.copy_from_slice(&self.matrices[offset..offset + 16]);
            let matrix = Mat4::from_cols_array(&columns);
            union = union.union(&local.transformed(&matrix));
        }
        self.local_bounds = if self.count == 0 { Aabb::empty() } else { union };
        self.version = self.version.wrapping_add(1);
    }
}

/// Floats per interleaved instance record: 16 (mat4 column-major) + 4 (tint).
pub const INSTANCE_FLOATS: usize = 20;

/// Camera state consumed by the scene renderer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneCamera {
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fov_degrees: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for SceneCamera {
    fn default() -> Self {
        Self {
            position: [7.0, 6.0, 12.0],
            target: [0.0, 3.0, 0.0],
            up: [0.0, 1.0, 0.0],
            fov_degrees: 45.0,
            near: 0.1,
            far: 500.0,
        }
    }
}

impl SceneCamera {
    /// View and projection matrices for a viewport.
    pub fn view_projection(&self, width: u32, height: u32) -> (Mat4, Mat4) {
        let aspect = (width as f32 / height.max(1) as f32).max(0.01);
        let eye = Vec3::from(self.position);
        let mut target = Vec3::from(self.target);
        if eye.distance_squared(target) < 1.0e-8 {
            // Degenerate camera: look down -Z instead of producing NaN.
            target = eye + Vec3::NEG_Z;
        }
        let view = Mat4::look_at_rh(eye, target, Vec3::from(self.up));
        let proj = Mat4::perspective_rh_gl(
            self.fov_degrees.to_radians(),
            aspect,
            self.near.max(1.0e-4),
            self.far.max(self.near + 1.0),
        );
        (view, proj)
    }
}

/// Procedural checkerboard so the textured demo needs no external asset.
pub fn checkerboard_pixels(size: usize, cell: usize, a: [u8; 4], b: [u8; 4]) -> Vec<u8> {
    let cell = cell.max(1);
    let mut pixels = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let colour = if ((x / cell) + (y / cell)) % 2 == 0 { a } else { b };
            pixels.extend_from_slice(&colour);
        }
    }
    pixels
}

// ---------------------------------------------------------------------------
// Shader helpers
// ---------------------------------------------------------------------------

fn compile_shader(gl: &Gl, kind: u32, source: &str) -> Result<WebGlShader, String> {
    let shader = gl
        .create_shader(kind)
        .ok_or_else(|| "create_shader returned None".to_string())?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);

    let ok = gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false);
    if !ok {
        let log = gl.get_shader_info_log(&shader).unwrap_or_default();
        let kind_name = if kind == Gl::VERTEX_SHADER { "vertex" } else { "fragment" };
        return Err(format!("{kind_name} shader compile failed: {log}"));
    }
    Ok(shader)
}

pub(crate) fn link_program(gl: &Gl, vertex_src: &str, fragment_src: &str) -> Result<WebGlProgram, String> {
    let vs = compile_shader(gl, Gl::VERTEX_SHADER, vertex_src)?;
    let fs = compile_shader(gl, Gl::FRAGMENT_SHADER, fragment_src)?;

    let program = gl
        .create_program()
        .ok_or_else(|| "create_program returned None".to_string())?;
    gl.attach_shader(&program, &vs);
    gl.attach_shader(&program, &fs);
    gl.link_program(&program);

    // Shaders are owned by the program once linked; free the intermediates.
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));

    let ok = gl
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()
        .unwrap_or(false);
    if !ok {
        let log = gl.get_program_info_log(&program).unwrap_or_default();
        return Err(format!("program link failed: {log}"));
    }
    Ok(program)
}

pub(crate) fn uniform(gl: &Gl, program: &WebGlProgram, name: &str) -> Option<WebGlUniformLocation> {
    gl.get_uniform_location(program, name)
}

// ---------------------------------------------------------------------------
// Shaders (GLSL ES 3.00)
// ---------------------------------------------------------------------------

const TRIANGLE_VS: &str = r#"#version 300 es
in vec3 a_position;
in vec3 a_color;
uniform float u_time;
uniform float u_aspect;
out vec3 v_color;
void main() {
    float c = cos(u_time);
    float s = sin(u_time);
    mat2 rot = mat2(c, -s, s, c);
    vec2 p = rot * a_position.xy;
    p.x /= u_aspect;
    gl_Position = vec4(p, 0.0, 1.0);
    v_color = a_color;
}
"#;

const TRIANGLE_FS: &str = r#"#version 300 es
precision highp float;
in vec3 v_color;
uniform float u_time;
out vec4 out_color;
void main() {
    float pulse = 0.85 + 0.15 * sin(u_time * 2.0);
    out_color = vec4(v_color * pulse, 1.0);
}
"#;

const CUBE_VS: &str = r#"#version 300 es
layout(location = 0) in vec3 a_position;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_uv;
uniform mat4 u_model;
uniform mat4 u_view;
uniform mat4 u_proj;
uniform mat3 u_normal_matrix;
out vec3 v_normal;
out vec2 v_uv;
void main() {
    vec4 world = u_model * vec4(a_position, 1.0);
    v_normal = u_normal_matrix * a_normal;
    v_uv = a_uv;
    gl_Position = u_proj * u_view * world;
}
"#;


const LIT_CUBE_FS: &str = r#"#version 300 es
precision highp float;
in vec3 v_normal;
in vec2 v_uv;
uniform vec3 u_light_dir;
uniform vec3 u_base_color;
out vec4 out_color;
void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(-u_light_dir);
    float diffuse = max(dot(n, l), 0.0);
    float fill = max(dot(n, normalize(vec3(-l.x, 0.3, -l.z))), 0.0) * 0.3;
    float ambient = 0.16;
    vec3 colour = u_base_color * (ambient + diffuse + fill);
    out_color = vec4(colour, 1.0);
}
"#;

const TEXTURED_CUBE_FS: &str = r#"#version 300 es
precision highp float;
in vec3 v_normal;
in vec2 v_uv;
uniform vec3 u_light_dir;
uniform sampler2D u_sampler;
out vec4 out_color;
void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(-u_light_dir);
    float diffuse = max(dot(n, l), 0.0);
    vec3 albedo = texture(u_sampler, v_uv).rgb;
    vec3 colour = albedo * (0.22 + 0.78 * diffuse);
    out_color = vec4(colour, 1.0);
}
"#;

// ---------------------------------------------------------------------------
// Renderer
// ---------------------------------------------------------------------------

struct TriangleProgram {
    program: WebGlProgram,
    mesh: UploadedMesh,
    u_time: Option<WebGlUniformLocation>,
    u_aspect: Option<WebGlUniformLocation>,
}

struct CubeProgram {
    program: WebGlProgram,
    mesh: UploadedMesh,
    u_model: Option<WebGlUniformLocation>,
    u_normal_matrix: Option<WebGlUniformLocation>,
    u_view: Option<WebGlUniformLocation>,
    u_proj: Option<WebGlUniformLocation>,
    u_light_dir: Option<WebGlUniformLocation>,
    u_base_color: Option<WebGlUniformLocation>,
}

struct TexturedProgram {
    program: WebGlProgram,
    mesh: UploadedMesh,
    u_model: Option<WebGlUniformLocation>,
    u_normal_matrix: Option<WebGlUniformLocation>,
    u_view: Option<WebGlUniformLocation>,
    u_proj: Option<WebGlUniformLocation>,
    u_light_dir: Option<WebGlUniformLocation>,
    u_sampler: Option<WebGlUniformLocation>,
    texture: WebGlTexture,
}

/// One uploaded base-colour texture (P2-A2).
///
/// The RGBA bytes stay alive so `poll_context` can rebuild the GPU object
/// after a context loss without asking the caller to upload again.
struct TextureSlot {
    /// `None` while the context is lost (the handle is already invalid).
    gl: Option<WebGlTexture>,
    width: u32,
    height: u32,
    /// GL wrap enums, kept for re-upload.
    wrap_s: u32,
    wrap_t: u32,
    /// GL min/mag filter enums; a mip min-filter triggers `generateMipmap`.
    min_filter: u32,
    mag_filter: u32,
    /// Tightly packed RGBA8, `width * height * 4` bytes.
    pixels: Vec<u8>,
    /// Precomputed mip levels (base excluded) when the file provided them.
    mips: Vec<MipLevel>,
    /// True when any base-level texel has alpha < 255. The renderer uses this
    /// to move textured materials into the back-to-front blend pass.
    has_alpha: bool,
    /// Effective `TEXTURE_MAX_ANISOTROPY_EXT` (0 = off / extension missing).
    anisotropy: u32,
}

/// One precomputed mip level of an uploaded texture.
#[derive(Debug, Clone)]
struct MipLevel {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

/// Caller-uploaded geometry for the scene pass (P2-A3).
///
/// Keeps the CPU copy so a context restore can rebuild the GPU objects, and
/// the local bounds used for frustum culling and picking.
pub(crate) struct CustomMesh {
    uploaded: UploadedMesh,
    pub(crate) data: MeshData,
    pub(crate) bounds: Aabb,
    /// Skin binding for CPU deformation (P2-A4); `None` for static meshes.
    pub(crate) skin: Option<SkinMeshData>,
    /// Morph targets for CPU blending (P2-A5); `None` for static meshes.
    pub(crate) morph: Option<MorphMeshData>,
    /// True when the mesh carries authored glTF TANGENT data.
    pub(crate) has_tangent: bool,
}

/// Rest-pose data plus deltas a morph-target mesh rebuilds each frame.
#[derive(Debug, Clone)]
pub(crate) struct MorphMeshData {
    /// Interleaved `pos + normal + uv` rest pose, before any morph.
    base_vertices: Vec<f32>,
    /// One entry per target, in glTF target order.
    targets: Vec<crate::geometry::MorphTarget>,
}

/// Rest-pose data a skinned mesh needs to rebuild its vertices each frame.
#[derive(Debug, Clone)]
pub(crate) struct SkinMeshData {
    /// Interleaved `pos + normal + uv` rest pose, same layout as `MeshData`.
    rest_vertices: Vec<f32>,
    /// Four joint indices per vertex (indexes into the skin's joint list).
    joints: Vec<[u16; 4]>,
    /// Four weights per vertex, matching `joints`.
    weights: Vec<[f32; 4]>,
}

/// Program + VAOs shared by the generic scene pass.
///
/// One program serves every primitive because they all share the
/// `pos(3) + normal(3) + uv(2)` layout; only the bound VAO changes per draw.
/// Built-ins live in the vector indexed by [`SceneMesh::slot`]; uploaded
/// geometry lives in [`WebGl2Renderer::custom_meshes`].
struct SceneMeshes {
    meshes: Vec<UploadedMesh>,
    /// CPU copies in the same slot order, kept for per-view triangle sorting.
    data: Vec<MeshData>,
}

/// A compiled scene program for one [`ProgramKey`].
///
/// Uniform locations differ per program (the GLSL compiler may optimise an
/// unused uniform away), so each variant resolves its own.
struct SceneProgram {
    program: WebGlProgram,
    u_model: Option<WebGlUniformLocation>,
    u_normal_matrix: Option<WebGlUniformLocation>,
    u_view: Option<WebGlUniformLocation>,
    u_proj: Option<WebGlUniformLocation>,
    u_base_color: Option<WebGlUniformLocation>,
    u_material: Option<WebGlUniformLocation>,
    /// Alpha-test threshold (runtime; 0 = blend mode).
    u_alpha_cutoff: Option<WebGlUniformLocation>,
    /// `(repeat.x, repeat.y, offset.x, offset.y)` for the base-colour map.
    u_uv_transform: Option<WebGlUniformLocation>,
    /// `(cos, sin, center.x, center.y)` for the base-colour map.
    u_uv_rotation: Option<WebGlUniformLocation>,
    /// Self-lit RGB (P2-B2); `None` for non-emissive variants.
    u_emissive: Option<WebGlUniformLocation>,
    u_view_pos: Option<WebGlUniformLocation>,
    u_ambient: Option<WebGlUniformLocation>,
    u_light_count: Option<WebGlUniformLocation>,
    u_light_type: Option<WebGlUniformLocation>,
    u_light_pos: Option<WebGlUniformLocation>,
    u_light_dir: Option<WebGlUniformLocation>,
    u_light_color: Option<WebGlUniformLocation>,
    u_light_param: Option<WebGlUniformLocation>,
    u_hemi_sky: Option<WebGlUniformLocation>,
    u_hemi_ground: Option<WebGlUniformLocation>,
    u_hemi_intensity: Option<WebGlUniformLocation>,
    u_shadow_map: Option<WebGlUniformLocation>,
    /// P3-13 CSM: four matrices, split distances, active count, atlas grid
    /// and the camera-forward axis used for cascade selection.
    u_cascade_matrices: Option<WebGlUniformLocation>,
    u_cascade_splits: Option<WebGlUniformLocation>,
    u_cascade_count: Option<WebGlUniformLocation>,
    u_cascade_grid: Option<WebGlUniformLocation>,
    u_cascade_forward: Option<WebGlUniformLocation>,
    u_cascade_blend: Option<WebGlUniformLocation>,
    /// P3-12 punctual shadow atlas (unit 6) and its per-light slot table.
    u_shadow_atlas: Option<WebGlUniformLocation>,
    u_light_shadow: Option<WebGlUniformLocation>,
    u_point_shadow_matrix: Option<WebGlUniformLocation>,
    u_spot_shadow_matrix: Option<WebGlUniformLocation>,
    u_dir_shadow_enabled: Option<WebGlUniformLocation>,
    u_shadow_atlas_grid: Option<WebGlUniformLocation>,
    /// Textured variants only (`key.textured()`); bound to texture unit 2.
    u_base_color_texture: Option<WebGlUniformLocation>,
    /// glTF PBR map slots (units 7-10) + compat roughness/metalness/alpha
    /// maps (units 11/14/15) in textured variants.
    u_metallic_roughness_texture: Option<WebGlUniformLocation>,
    u_normal_texture: Option<WebGlUniformLocation>,
    u_occlusion_texture: Option<WebGlUniformLocation>,
    u_emissive_texture: Option<WebGlUniformLocation>,
    u_roughness_texture: Option<WebGlUniformLocation>,
    u_metalness_texture: Option<WebGlUniformLocation>,
    u_alpha_texture: Option<WebGlUniformLocation>,
    u_map_flags: Option<WebGlUniformLocation>,
    u_extra_map_flags: Option<WebGlUniformLocation>,
    u_map_uv_mask: Option<WebGlUniformLocation>,
    u_map_uv_a: Vec<Option<WebGlUniformLocation>>,
    u_map_uv_b: Vec<Option<WebGlUniformLocation>>,
    u_normal_scale: Option<WebGlUniformLocation>,
    u_occlusion_strength: Option<WebGlUniformLocation>,
    u_tangent_ready: Option<WebGlUniformLocation>,
    /// P3-10 IBL textures: irradiance cube (unit 3), prefiltered specular
    /// cube (unit 4), split-sum BRDF LUT (unit 5). `None` on Basic variants.
    u_env_irradiance: Option<WebGlUniformLocation>,
    u_env_specular: Option<WebGlUniformLocation>,
    u_env_brdf: Option<WebGlUniformLocation>,
    u_env_enabled: Option<WebGlUniformLocation>,
    u_env_intensity: Option<WebGlUniformLocation>,
    u_env_specular_lods: Option<WebGlUniformLocation>,
}

/// Depth-only program used to render the shadow map (P1-D5).
struct ShadowProgram {
    program: WebGlProgram,
    u_model: Option<WebGlUniformLocation>,
    u_light_view_proj: Option<WebGlUniformLocation>,
    /// Alpha cutout: base-colour texture (unit 2) + threshold + material alpha.
    u_base_color_texture: Option<WebGlUniformLocation>,
    u_alpha_cutoff: Option<WebGlUniformLocation>,
    u_material_alpha: Option<WebGlUniformLocation>,
    /// Same UV transform as the colour pass, so cutout texels line up.
    u_uv_transform: Option<WebGlUniformLocation>,
    /// Same UV rotation as the colour pass (`cos`, `sin`, `center.xy`).
    u_uv_rotation: Option<WebGlUniformLocation>,
}

/// Legacy single-map orthographic light fit (P1-D5), still used by the
/// regression tests and available to callers that want one map.
///
/// The renderer itself uses [`cascade_shadow_matrices`] (P3-13). This helper
/// fits a sphere of `radius` around `centre` as seen along `-direction` (the
/// direction the light *travels*), with enough depth padding that casters
/// slightly behind the receiver still land inside the map.
///
/// Returns `(view, projection)`; their product is what the shader uses.
pub fn shadow_view_projection(
    centre: glam::Vec3,
    radius: f32,
    direction: glam::Vec3,
) -> (Mat4, Mat4) {
    let forward = {
        let f = -direction; // towards the light
        if f.length_squared() < 1e-12 {
            glam::Vec3::Z
        } else {
            f.normalize()
        }
    };
    // Pick an up vector that is not parallel to the light direction.
    let up = if forward.y.abs() > 0.99 {
        glam::Vec3::X
    } else {
        glam::Vec3::Y
    };
    let eye = centre + forward * (radius + 1.0);
    let view = Mat4::look_at_rh(eye, centre, up);
    let far = 2.0 * (radius + 1.0) + 1.0;
    let projection = Mat4::orthographic_rh(-radius, radius, -radius, radius, 0.1, far);
    (view, projection)
}

/// Union of every instance's world AABB, as `(centre, radius)`.
///
/// Returns `None` when the list is empty so callers can skip the shadow pass
/// entirely instead of projecting a degenerate sphere.
pub fn scene_bounds(instances: &[SceneInstance]) -> Option<(Vec3, f32)> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut any = false;
    for instance in instances {
        let bounds = instance.bounds();
        min = min.min(bounds.min);
        max = max.max(bounds.max);
        any = true;
    }
    if !any {
        return None;
    }
    let centre = (min + max) * 0.5;
    let radius = (max - centre).length().max(0.5);
    Some((centre, radius))
}

/// Number of cascades the renderer can hold (P3-13).
pub const MAX_SHADOW_CASCADES: usize = 4;

/// Default far distance covered by the cascade chain. Geometry beyond this is
/// lit but unshadowed; demos can raise it for larger worlds.
pub const SHADOW_DISTANCE_DEFAULT: f32 = 200.0;

/// Cascade atlas layout: four 1024² tiles in a 2×2 grid.
const CASCADE_GRID_COLUMNS: u32 = 2;
const CASCADE_GRID_ROWS: u32 = 2;
const CASCADE_TILE_PREFERRED: u32 = 1024;
/// Practical split scheme: 70% logarithmic, 30% uniform.
const CASCADE_SPLIT_LAMBDA: f32 = 0.7;
/// How far towards the light a cascade keeps casters that are just outside the
/// camera slice. Without it, tall objects above the near cascade vanish.
const CASCADE_CASTER_PADDING: f32 = 50.0;

/// Offscreen depth atlas the directional cascade pass renders into.
///
/// Four view-projections share one 2D depth texture (2×2 tiles), so the
/// fragment shader keeps the same `sampler2D` depth path as P1-D5.
struct CascadeShadowMap {
    fbo: WebGlFramebuffer,
    texture: WebGlTexture,
    width: u32,
    height: u32,
    /// Side of one square cascade tile, in texels.
    tile: u32,
}

/// Borrowed description of an atlas the shadow pass renders into.
///
/// Bundling the handle and tile geometry keeps `render_shadow_views` from
/// growing a long parameter list as shadow types are added.
struct ShadowRenderTarget<'a> {
    fbo: &'a WebGlFramebuffer,
    width: u32,
    height: u32,
    tile: u32,
    columns: u32,
}

/// Inputs for the SSAO depth prepass.
struct DepthPrepassCtx<'a> {
    view_proj: Mat4,
    culling: bool,
    frustum: &'a Frustum,
    target: &'a PostDepth,
}

/// Pick a cascade tile size that fits the device's texture limit.
fn cascade_shadow_layout(caps: &GlCapabilities) -> (u32, u32, u32) {
    let tile = (caps.max_texture_size / CASCADE_GRID_COLUMNS).clamp(128, CASCADE_TILE_PREFERRED);
    (
        tile,
        tile * CASCADE_GRID_COLUMNS,
        tile * CASCADE_GRID_ROWS,
    )
}

/// Per-frame cascade matrices, split distances and camera forward axis.
#[derive(Debug, Clone, Copy)]
pub struct CascadeShadows {
    pub matrices: [Mat4; MAX_SHADOW_CASCADES],
    /// Far distance of each cascade in camera-forward space.
    pub splits: [f32; MAX_SHADOW_CASCADES],
    pub count: u32,
    pub forward: Vec3,
}

/// Fit `count` light-space orthographic cascades to the camera frustum (P3-13).
///
/// Each cascade covers one slice of the camera frustum. The light-space AABB of
/// the slice's eight corners is padded slightly for nearby casters and snapped
/// to whole shadow texels, which keeps edges stable while the camera moves.
/// `splits` holds the far distance of every slice in camera-forward space; the
/// fragment shader picks the first split past the fragment's depth.
pub fn cascade_shadow_matrices(
    camera: &SceneCamera,
    aspect: f32,
    light_direction: Vec3,
    count: u32,
    max_distance: f32,
    tile_size: u32,
) -> CascadeShadows {
    let eye = Vec3::from(camera.position);
    let target = Vec3::from(camera.target);
    let mut forward = target - eye;
    if forward.length_squared() < 1e-12 {
        forward = Vec3::NEG_Z;
    } else {
        forward = forward.normalize();
    }
    let up_hint = Vec3::from(camera.up);
    let mut right = forward.cross(up_hint);
    if right.length_squared() < 1e-12 {
        right = Vec3::X;
    } else {
        right = right.normalize();
    }
    let up = right.cross(forward);
    let tan_half = (camera.fov_degrees.clamp(1.0, 179.0).to_radians() * 0.5).tan();
    let aspect = aspect.max(0.01);

    let near = camera.near.max(0.05);
    let far = max_distance
        .max(near + 1.0)
        .min(camera.far.max(near + 1.0));
    let count = count.clamp(1, MAX_SHADOW_CASCADES as u32) as usize;

    let mut splits = [far; MAX_SHADOW_CASCADES];
    for (index, split) in splits.iter_mut().take(count).enumerate() {
        let t = (index + 1) as f32 / count as f32;
        let logarithmic = near * (far / near).powf(t);
        let uniform = near + (far - near) * t;
        *split = CASCADE_SPLIT_LAMBDA * logarithmic + (1.0 - CASCADE_SPLIT_LAMBDA) * uniform;
    }
    for index in count..MAX_SHADOW_CASCADES {
        splits[index] = splits[count - 1];
    }

    let to_light = {
        let direction = -light_direction;
        if direction.length_squared() < 1e-12 {
            Vec3::Y
        } else {
            direction.normalize()
        }
    };
    let light_up = if to_light.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    // The light camera looks from the light towards the scene, i.e. along
    // `-to_light`; use the same orientation for the local AABB.
    let light_rotation = Mat4::look_at_rh(Vec3::ZERO, -to_light, light_up);
    let tile_size = tile_size.max(16) as f32;

    let mut matrices = [Mat4::IDENTITY; MAX_SHADOW_CASCADES];
    for (index, matrix) in matrices.iter_mut().take(count).enumerate() {
        let slice_near = if index == 0 { near } else { splits[index - 1] };
        let slice_far = splits[index];

        // Eight corners of the camera frustum slice in world space.
        let mut corners = [Vec3::ZERO; 8];
        let mut corner = 0;
        for distance in [slice_near, slice_far] {
            let half_height = distance * tan_half;
            let half_width = half_height * aspect;
            let centre = eye + forward * distance;
            for sx in [-1.0f32, 1.0] {
                for sy in [-1.0f32, 1.0] {
                    corners[corner] =
                        centre + right * (sx * half_width) + up * (sy * half_height);
                    corner += 1;
                }
            }
        }
        let centre = corners.iter().fold(Vec3::ZERO, |acc, corner| acc + *corner) / 8.0;
        let (mut min, mut max) = (
            Vec3::splat(f32::INFINITY),
            Vec3::splat(f32::NEG_INFINITY),
        );
        for corner in &corners {
            let local = light_rotation.transform_point3(*corner - centre);
            min = min.min(local);
            max = max.max(local);
        }

        let radius = corners
            .iter()
            .map(|corner| corner.distance(centre))
            .fold(0.0f32, f32::max);
        let light_distance = radius + 10.0;
        let light_eye = centre + to_light * light_distance;
        let view = Mat4::look_at_rh(light_eye, centre, light_up);

        // Extend the near plane towards the light so casters just above the
        // slice still render depth into it.
        let near_plane = (light_distance - max.z - CASCADE_CASTER_PADDING).max(0.05);
        let far_plane = (light_distance - min.z + 1.0).max(near_plane + 0.1);

        // Use the slice's bounding sphere for a square, translation-invariant
        // ortho box. The centre is snapped in **global light space**, so the
        // world-to-texel grid is anchored and the shadow cannot shimmer as
        // the camera moves; the projection offset compensates exactly.
        let half = radius * 1.02 + 2.0 * radius / tile_size;
        let half = half.max(0.01);
        let texel = (half * 2.0 / tile_size).max(1.0e-5);
        let centre_global = light_rotation.transform_point3(centre);
        let snapped_x = (centre_global.x / texel).round() * texel;
        let snapped_y = (centre_global.y / texel).round() * texel;
        let offset_x = snapped_x - centre_global.x;
        let offset_y = snapped_y - centre_global.y;
        let projection = Mat4::orthographic_rh_gl(
            offset_x - half,
            offset_x + half,
            offset_y - half,
            offset_y + half,
            near_plane,
            far_plane,
        );
        *matrix = projection * view;
    }
    for index in count..MAX_SHADOW_CASCADES {
        matrices[index] = matrices[count - 1];
    }

    CascadeShadows {
        matrices,
        splits,
        count: count as u32,
        forward,
    }
}

/// P3-12 punctual shadow atlas: 4×2 tiles. Tiles 0-5 are the six faces of the
/// shadow-casting point light (in +X,-X,+Y,-Y,+Z,-Z order), tile 6 is the
/// shadow-casting spot light, and tile 7 is currently unused.
const SHADOW_ATLAS_COLUMNS: u32 = 4;
const SHADOW_ATLAS_ROWS: u32 = 2;
const SHADOW_ATLAS_TILE_PREFERRED: u32 = 512;
const POINT_SHADOW_TILE_BASE: u32 = 0;
const SPOT_SHADOW_TILE: u32 = 6;

/// Offscreen depth atlas for spot/point shadows (P3-12).
///
/// One 2D depth texture holds every punctual view, so the fragment shader only
/// needs a second `sampler2D` instead of a `samplerCubeShadow` (which naga does
/// not emit for WebGL2). It is allocated once and reused every frame.
struct ShadowAtlas {
    fbo: WebGlFramebuffer,
    texture: WebGlTexture,
    width: u32,
    height: u32,
    /// Side of one square tile, in texels.
    tile: u32,
}

/// Pick an atlas tile size that fits the device's texture limit.
fn shadow_atlas_layout(caps: &GlCapabilities) -> (u32, u32, u32) {
    let tile = (caps.max_texture_size / SHADOW_ATLAS_COLUMNS)
        .clamp(64, SHADOW_ATLAS_TILE_PREFERRED);
    (tile, tile * SHADOW_ATLAS_COLUMNS, tile * SHADOW_ATLAS_ROWS)
}

/// Six perspective view-projections for a point light, one per cube face.
///
/// Face order matches the shader's dominant-axis selection and the tile order
/// in [`ShadowAtlas`]: +X, -X, +Y, -Y, +Z, -Z. The up vectors make each face's
/// NDC map onto the conventional cube-map orientation, so the projected UV the
/// shader computes and the viewport it was rendered with agree.
pub fn point_shadow_view_projections(position: Vec3, near: f32, far: f32) -> [Mat4; 6] {
    let near = near.max(1e-4);
    let far = far.max(near + 1e-3);
    let projection = Mat4::perspective_rh_gl(std::f32::consts::FRAC_PI_2, 1.0, near, far);
    let faces = [
        (Vec3::X, Vec3::NEG_Y),
        (Vec3::NEG_X, Vec3::NEG_Y),
        (Vec3::Y, Vec3::Z),
        (Vec3::NEG_Y, Vec3::NEG_Z),
        (Vec3::Z, Vec3::NEG_Y),
        (Vec3::NEG_Z, Vec3::NEG_Y),
    ];
    faces.map(|(forward, up)| {
        let view = Mat4::look_at_rh(position, position + forward, up);
        projection * view
    })
}

/// Perspective view-projection for a spot light.
///
/// The vertical FOV is twice the outer cone half-angle so the cone fits exactly
/// in the square map. It is capped just below 180° because a wider projection
/// is degenerate.
pub fn spot_shadow_view_projection(
    position: Vec3,
    direction: Vec3,
    outer_radians: f32,
    near: f32,
    far: f32,
) -> Mat4 {
    let forward = if direction.length_squared() < 1e-12 {
        Vec3::NEG_Y
    } else {
        direction.normalize()
    };
    let up = if forward.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let view = Mat4::look_at_rh(position, position + forward, up);
    let fov = (2.0 * outer_radians)
        .clamp(1.0f32.to_radians(), 170.0f32.to_radians());
    let projection = Mat4::perspective_rh_gl(fov, 1.0, near.max(1e-4), far.max(near.max(1e-4) + 1e-3));
    projection * view
}

/// Near/far depth range that contains the lit scene for a punctual light.
///
/// A finite `range` is authoritative because nothing beyond it contributes.
/// With `range == 0` the light has no cutoff, so the scene bounds supply a far
/// plane that still contains every caster.
fn punctual_shadow_near_far(
    position: Vec3,
    bounds: Option<(Vec3, f32)>,
    range: f32,
) -> (f32, f32) {
    let near = 0.05;
    let far = if range > 0.0 {
        range.max(near + 0.5)
    } else {
        bounds
            .map(|(centre, radius)| position.distance(centre) + radius + 1.0)
            .unwrap_or(100.0)
            .max(near + 0.5)
    };
    (near, far)
}

/// Cache key for the post pass: the operator pair that changes its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PostKey(ToneMapping, OutputColorSpace);

fn post_key(tone: ToneMapping, space: OutputColorSpace) -> PostKey {
    PostKey(tone, space)
}

/// Release every GL object owned by a scene target.
fn destroy_scene_target(gl: &Gl, target: SceneTarget) {
    if let Some(fbo) = &target.ms_fbo {
        gl.delete_framebuffer(Some(fbo));
    }
    if let Some(rb) = &target.ms_color {
        gl.delete_renderbuffer(Some(rb));
    }
    if let Some(rb) = &target.ms_depth {
        gl.delete_renderbuffer(Some(rb));
    }
    gl.delete_framebuffer(Some(&target.resolve_fbo));
    gl.delete_renderbuffer(Some(&target.resolve_depth));
    gl.delete_texture(Some(&target.color_tex));
}

/// Device limits queried from the WebGL2 context (P1-D10).
///
/// Everything the renderer sizes or scales against lives here so a weak
/// device degrades in one place instead of failing at draw time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlCapabilities {
    pub max_texture_size: u32,
    pub max_renderbuffer_size: u32,
    pub max_texture_units: u32,
    pub max_vertex_attribs: u32,
    pub max_samples: u32,
    /// `WEBGL_depth_texture` / core depth textures are required for shadows.
    pub supports_depth_texture: bool,
}

impl Default for GlCapabilities {
    fn default() -> Self {
        // Conservative floor used when the query itself fails.
        Self {
            max_texture_size: 2048,
            max_renderbuffer_size: 2048,
            max_texture_units: 8,
            max_vertex_attribs: 16,
            max_samples: 0,
            supports_depth_texture: false,
        }
    }
}

/// Read the device limits, falling back to [`GlCapabilities::default`] per
/// field so one missing parameter does not discard the rest.
fn query_capabilities(gl: &Gl) -> GlCapabilities {
    let read = |name: u32, fallback: u32| -> u32 {
        gl.get_parameter(name)
            .ok()
            .and_then(|value| value.as_f64())
            .map(|value| value.max(0.0) as u32)
            .unwrap_or(fallback)
    };

    GlCapabilities {
        max_texture_size: read(Gl::MAX_TEXTURE_SIZE, 2048),
        max_renderbuffer_size: read(Gl::MAX_RENDERBUFFER_SIZE, 2048),
        max_texture_units: read(Gl::MAX_TEXTURE_IMAGE_UNITS, 8),
        max_vertex_attribs: read(Gl::MAX_VERTEX_ATTRIBS, 16),
        max_samples: read(Gl::MAX_SAMPLES, 0),
        // Depth textures are core in WebGL2. The WebGL1 extension name
        // (`WEBGL_depth_texture`) is absent there, so probing for it would
        // wrongly report shadows as unsupported (caught by P4-10).
        supports_depth_texture: true,
    }
}

/// Extension name for anisotropic filtering (WebGL2 does not expose a constant).
const EXT_TEXTURE_FILTER_ANISOTROPIC: &str = "EXT_texture_filter_anisotropic";
/// `MAX_TEXTURE_MAX_ANISOTROPY_EXT` (only meaningful with the extension above).
const MAX_TEXTURE_MAX_ANISOTROPY_EXT: u32 = 0x84FF;

/// Read the raw device fact sheet used by the fallback policy (P4-10).
fn query_device_capabilities(gl: &Gl, caps: &GlCapabilities) -> DeviceCapabilities {
    let has_extension = |name: &str| gl.get_extension(name).ok().flatten().is_some();
    let has_anisotropy = has_extension(EXT_TEXTURE_FILTER_ANISOTROPIC);
    let max_anisotropy = if has_anisotropy {
        gl.get_parameter(MAX_TEXTURE_MAX_ANISOTROPY_EXT)
            .ok()
            .and_then(|value| value.as_f64())
            .map(|value| value.max(0.0) as u32)
            .unwrap_or(1)
    } else {
        0
    };
    DeviceCapabilities {
        max_texture_size: caps.max_texture_size,
        max_samples: caps.max_samples,
        supports_depth_texture: caps.supports_depth_texture,
        supports_float_color: has_extension("EXT_color_buffer_float"),
        supports_gpu_timer: has_extension("EXT_disjoint_timer_query_webgl2"),
        max_anisotropy,
    }
}

/// Everything the renderer allocates on the GPU, factored out of
/// [`WebGl2Renderer::new`] so a restored GL context can rebuild it wholesale
/// (P1-D7).
struct Resources {
    triangle: TriangleProgram,
    lit_cube: CubeProgram,
    textured_cube: TexturedProgram,
    scene_meshes: SceneMeshes,
    scene_programs: ProgramCache<ProgramKey, SceneProgram>,
    shadow_program: ShadowProgram,
    cascade_map: Option<CascadeShadowMap>,
    shadow_atlas: Option<ShadowAtlas>,
    scene_target: Option<SceneTarget>,
    post_programs: ProgramCache<PostKey, PostProgram>,
}

/// Allocate every GPU object the renderer needs.
///
/// Used both at startup and after `webglcontextrestored`, where all previous
/// handles have been invalidated by the driver and must be dropped, not freed.
fn build_resources(
    gl: &Gl,
    width: u32,
    height: u32,
    msaa_samples: u32,
    hdr: bool,
    caps: &GlCapabilities,
) -> Result<Resources, String> {
    // Degrade in one place: a device with a small depth texture gets
    // smaller cascade tiles rather than an incomplete framebuffer.
    let (cascade_tile, cascade_width, cascade_height) = cascade_shadow_layout(caps);

    let triangle = build_triangle_program(gl)?;
    let lit_cube = build_cube_program(gl)?;
    let textured_cube = build_textured_program(gl)?;
    let (meshes, data) = build_scene_meshes(gl)?;
    let scene_meshes = SceneMeshes { meshes, data };

    // Pre-compile the default variant so the first frame does not hitch;
    // other shades compile on first use and are then cached. Every render key
    // now carries the shadow bit (the block is runtime-gated), so the warm-up
    // key must match it or the first frame compiles a duplicate.
    let mut scene_programs: ProgramCache<ProgramKey, SceneProgram> = ProgramCache::with_capacity(4);
    scene_programs
        .get_or_insert_with(ProgramKey::default().with_shadow(true), |key| build_scene_program(gl, key))?;

    let shadow_program = build_shadow_program(gl)?;
    // Depth renderbuffers are core WebGL2; the builders still return `None` on a
    // context that refuses them, which disables shadows.
    let cascade_map = build_cascade_shadow_map(gl, cascade_tile, cascade_width, cascade_height);
    let (atlas_tile, atlas_width, atlas_height) = shadow_atlas_layout(caps);
    let shadow_atlas = build_shadow_atlas(gl, atlas_tile, atlas_width, atlas_height);

    let scene_target = build_scene_target(gl, width, height, msaa_samples, hdr);
    let mut post_programs: ProgramCache<PostKey, PostProgram> = ProgramCache::with_capacity(4);
    if scene_target.is_some() {
        post_programs
            .get_or_insert_with(post_key(ToneMapping::None, OutputColorSpace::Linear), |key| {
                build_post_program(gl, key.0, key.1)
            })?;
    }

    Ok(Resources {
        triangle,
        lit_cube,
        textured_cube,
        scene_meshes,
        scene_programs,
        shadow_program,
        cascade_map,
        shadow_atlas,
        scene_target,
        post_programs,
    })
}

/// GPU resource counts the renderer currently owns (P1-D8).///
/// Reported through `info()` so a test can prove that create/dispose cycles
/// return to baseline instead of leaking handles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RendererInfo {
    /// Linked shader programs (scene variants + post passes + fixed demos).
    pub programs: usize,
    /// Textures, including the shadow map and the scene target colour.
    pub textures: usize,
    /// Vertex buffer objects + element buffer objects.
    pub buffers: usize,
    /// Vertex array objects.
    pub vaos: usize,
    /// Framebuffers (scene target, shadow map, resolve).
    pub framebuffers: usize,
    /// Renderbuffers (depth + MSAA colour).
    pub renderbuffers: usize,
}

impl RendererInfo {
    /// Total handle count — the number a dispose cycle must drive to 0.
    pub fn total(&self) -> usize {
        self.programs + self.textures + self.buffers + self.vaos + self.framebuffers
            + self.renderbuffers
    }
}

/// Tone mapping operator applied by the post pass (P1-D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToneMapping {
    /// Passthrough — the value written is the value read.
    #[default]
    None,
    /// Reinhard: `x / (1 + x)`. Cheap, never clips, flattens highlights.
    Reinhard,
    /// Narkowicz ACES fit: the filmic curve most engines ship by default.
    Aces,
}

impl ToneMapping {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "none" | "off" => Some(Self::None),
            "reinhard" => Some(Self::Reinhard),
            "aces" | "filmic" => Some(Self::Aces),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Reinhard => "reinhard",
            Self::Aces => "aces",
        }
    }

    /// Shader id selected by the post pass's tone-mapping branch.
    fn shader_id(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Reinhard => 1,
            Self::Aces => 2,
        }
    }
}

/// Colour space the post pass writes to the canvas in (P1-D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OutputColorSpace {
    /// No conversion — matches the P0 behaviour where authored values were
    /// already treated as display-referred.
    #[default]
    Linear,
    /// Encode linear light to sRGB before display.
    Srgb,
}

impl OutputColorSpace {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "linear" | "none" => Some(Self::Linear),
            "srgb" | "srgb-encoded" => Some(Self::Srgb),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Srgb => "srgb",
        }
    }
}

/// Ambient-occlusion algorithm selector (adapted from BoxUniverse V1014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AoMode {
    Off,
    #[default]
    Ssao,
    /// Horizon-based depth ambient occlusion (`hdao_fs.wgsl`).
    Hdao,
}

impl AoMode {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "off" | "none" | "0" => Some(Self::Off),
            "ssao" | "1" => Some(Self::Ssao),
            "hdao" | "2" => Some(Self::Hdao),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Ssao => "ssao",
            Self::Hdao => "hdao",
        }
    }
}

/// Offscreen colour+depth target the scene pass renders into.
///
/// When `samples > 1` the scene draws into multisampled renderbuffers and is
/// resolved with a blit; otherwise it draws straight into the single-sample
/// framebuffer. Either way the post pass samples `color_tex`.
struct SceneTarget {
    /// Multisampled draw target (`None` when `samples <= 1`).
    ms_fbo: Option<WebGlFramebuffer>,
    ms_color: Option<WebGlRenderbuffer>,
    ms_depth: Option<WebGlRenderbuffer>,
    /// Single-sample target holding the resolved colour.
    resolve_fbo: WebGlFramebuffer,
    resolve_depth: WebGlRenderbuffer,
    color_tex: WebGlTexture,
    width: u32,
    height: u32,
    samples: u32,
    /// True when the colour attachment is RGBA16F (linear HDR).
    hdr: bool,
}

/// Fullscreen post pass: tone mapping + output colour space conversion.
struct PostProgram {
    program: WebGlProgram,
    /// Empty VAO: the vertex shader uses `gl_VertexID`, no attributes.
    vao: WebGlVertexArrayObject,
    u_source: Option<WebGlUniformLocation>,
    u_exposure: Option<WebGlUniformLocation>,
    /// P3-14: blurred SSAO (unit 7) and its runtime strength.
    u_ao: Option<WebGlUniformLocation>,
    u_ao_strength: Option<WebGlUniformLocation>,
    /// P3-15: bloom (unit 10), depth (unit 11) and effect parameters.
    u_bloom: Option<WebGlUniformLocation>,
    u_bloom_intensity: Option<WebGlUniformLocation>,
    u_depth: Option<WebGlUniformLocation>,
    u_dof: Option<WebGlUniformLocation>,
    u_dof_depth: Option<WebGlUniformLocation>,
    u_outline: Option<WebGlUniformLocation>,
    u_vignette: Option<WebGlUniformLocation>,
    u_resolution: Option<WebGlUniformLocation>,
}

/// SSAO fullscreen program (P3-14).
struct SsaoProgram {
    program: WebGlProgram,
    u_depth: Option<WebGlUniformLocation>,
    u_inv_proj: Option<WebGlUniformLocation>,
    u_proj: Option<WebGlUniformLocation>,
    u_resolution: Option<WebGlUniformLocation>,
    u_radius: Option<WebGlUniformLocation>,
    u_bias: Option<WebGlUniformLocation>,
    u_power: Option<WebGlUniformLocation>,
}

/// Full-resolution single-sample camera depth used by AO, DOF and outline.
struct PostDepth {
    fbo: WebGlFramebuffer,
    tex: WebGlTexture,
    width: u32,
    height: u32,
}

/// SSAO/HDAO 5×5 depth-aware bilateral blur program.
struct SsaoBlurProgram {
    program: WebGlProgram,
    u_ao: Option<WebGlUniformLocation>,
    u_texel: Option<WebGlUniformLocation>,
    u_depth: Option<WebGlUniformLocation>,
    u_depth_range: Option<WebGlUniformLocation>,
}

/// GPU resources for AO: half-resolution AO / blur buffers and programs.
struct SsaoResources {
    ao_fbo: WebGlFramebuffer,
    ao_tex: WebGlTexture,
    blur_fbo: WebGlFramebuffer,
    blur_tex: WebGlTexture,
    ao_width: u32,
    ao_height: u32,
    ssao_program: SsaoProgram,
    hdao_program: SsaoProgram,
    blur_program: SsaoBlurProgram,
    /// Empty VAO shared by all fullscreen AO programs.
    vao: WebGlVertexArrayObject,
}

/// Bloom bright-pass program (P3-15).
struct BloomExtractProgram {
    program: WebGlProgram,
    u_source: Option<WebGlUniformLocation>,
    u_threshold: Option<WebGlUniformLocation>,
    u_source_texel: Option<WebGlUniformLocation>,
}

/// Bloom separable blur program (P3-15).
struct BloomBlurProgram {
    program: WebGlProgram,
    u_source: Option<WebGlUniformLocation>,
    u_blur: Option<WebGlUniformLocation>,
}

/// Half-resolution bloom buffers and programs (P3-15).
struct BloomResources {
    fbo_a: WebGlFramebuffer,
    tex_a: WebGlTexture,
    fbo_b: WebGlFramebuffer,
    tex_b: WebGlTexture,
    width: u32,
    height: u32,
    /// True when both ping-pong textures are RGBA16F.
    hdr: bool,
    extract_program: BloomExtractProgram,
    blur_program: BloomBlurProgram,
    vao: WebGlVertexArrayObject,
}

/// FXAA display-space program (P3-16).
struct FxaaProgram {
    program: WebGlProgram,
    u_source: Option<WebGlUniformLocation>,
    u_inv_resolution: Option<WebGlUniformLocation>,
}

/// Full-resolution LDR target between tone mapping and FXAA (P3-16).
struct FxaaResources {
    fbo: WebGlFramebuffer,
    tex: WebGlTexture,
    width: u32,
    height: u32,
    program: FxaaProgram,
    vao: WebGlVertexArrayObject,
}

/// Display-space filter program (color grading / LUT / chromatic / grain).
struct FilterProgram {
    program: WebGlProgram,
    u_source: Option<WebGlUniformLocation>,
    u_grading_a: Option<WebGlUniformLocation>,
    u_grading_b: Option<WebGlUniformLocation>,
    u_lut_params: Option<WebGlUniformLocation>,
    u_lut: Option<WebGlUniformLocation>,
}

/// Full-resolution LDR target for the final filter pass.
struct FilterResources {
    fbo: WebGlFramebuffer,
    tex: WebGlTexture,
    program: FilterProgram,
    vao: WebGlVertexArrayObject,
}

/// GPU particle simulation program (P3-17).
struct ParticleSimProgram {
    program: WebGlProgram,
    u_position: Option<WebGlUniformLocation>,
    u_velocity: Option<WebGlUniformLocation>,
    u_dt: Option<WebGlUniformLocation>,
    u_emitter: Option<WebGlUniformLocation>,
    u_physics: Option<WebGlUniformLocation>,
    u_time: Option<WebGlUniformLocation>,
}

/// Instanced particle quad program (P3-17).
struct ParticleRenderProgram {
    program: WebGlProgram,
    u_position: Option<WebGlUniformLocation>,
    u_velocity: Option<WebGlUniformLocation>,
    u_view_proj: Option<WebGlUniformLocation>,
    u_camera_right: Option<WebGlUniformLocation>,
    u_camera_up: Option<WebGlUniformLocation>,
    u_render: Option<WebGlUniformLocation>,
    /// Naga emits this for `instance_index` on WebGL; always zero here.
    u_first_instance: Option<WebGlUniformLocation>,
}

/// Ping-pong RGBA32F particle state and the two fullscreen/instanced programs.
struct ParticleSystem {
    fbo_a: WebGlFramebuffer,
    fbo_b: WebGlFramebuffer,
    pos_a: WebGlTexture,
    vel_a: WebGlTexture,
    pos_b: WebGlTexture,
    vel_b: WebGlTexture,
    sim_program: ParticleSimProgram,
    render_program: ParticleRenderProgram,
    vao: WebGlVertexArrayObject,
    grid_width: u32,
    grid_height: u32,
    count: u32,
    /// `true` means the current state is in the `_a` textures.
    read_a: bool,
    time: f32,
}

/// Fixed particle grid width; height follows the requested count.
const PARTICLE_GRID_WIDTH: u32 = 400;
/// Hard cap keeps the float textures bounded (400×500 ≈ 3.2 MB each).
pub const PARTICLE_MAX: u32 = 200_000;
/// Frame delta is clamped so a tab resume cannot teleport every particle.
const PARTICLE_DT_MAX: f32 = 0.05;
const PARTICLE_EMITTER_DEFAULT: [f32; 4] = [0.0, 0.0, 0.0, 2.5];
/// (gravity y, initial speed, horizontal spread, maximum life)
const PARTICLE_PHYSICS_DEFAULT: [f32; 4] = [-9.8, 6.0, 0.45, 3.0];
const PARTICLE_SIZE_DEFAULT: f32 = 0.07;

/// Default bloom intensity.
const BLOOM_INTENSITY_DEFAULT: f32 = 0.7;
/// Default bright-pass threshold.
const BLOOM_THRESHOLD_DEFAULT: f32 = 0.72;
/// Default DOF focus distance.
const DOF_FOCUS_DEFAULT: f32 = 10.0;
/// Default DOF focus range.
const DOF_RANGE_DEFAULT: f32 = 18.0;
/// Default maximum DOF blur radius in pixels.
const DOF_MAX_BLUR_DEFAULT: f32 = 4.0;
/// Default outline depth threshold.
const OUTLINE_THRESHOLD_DEFAULT: f32 = 0.0005;
/// Default vignette strength.
const VIGNETTE_STRENGTH_DEFAULT: f32 = 0.55;
/// Default vignette inner radius.
const VIGNETTE_INNER: f32 = 0.45;
/// Default vignette outer radius.
const VIGNETTE_OUTER: f32 = 1.0;

/// Default SSAO strength (0 disables it at runtime).
const SSAO_STRENGTH_DEFAULT: f32 = 1.0;
/// Default world-space sampling radius.
const SSAO_RADIUS_DEFAULT: f32 = 0.6;
/// View-space depth bias that keeps flat surfaces from self-occluding.
const SSAO_BIAS: f32 = 0.03;
/// Contrast curve applied to the raw AO factor.
const SSAO_POWER: f32 = 1.5;
/// Neutral 5-parameter color grading: temperature, tint, contrast,
/// saturation, brightness.
const COLOR_GRADING_DEFAULT: [f32; 5] = [0.0, 0.0, 1.0, 1.0, 0.0];
const CHROMATIC_ABERRATION_DEFAULT: f32 = 0.0;
const FILM_GRAIN_DEFAULT: f32 = 0.0;
const LUT_INTENSITY_DEFAULT: f32 = 1.0;

/// Owns the WebGL2 context and every GPU resource used by the P0 demos.
pub struct WebGl2Renderer {
    gl: Gl,
    canvas: HtmlCanvasElement,
    width: u32,
    height: u32,
    triangle: TriangleProgram,
    lit_cube: CubeProgram,
    textured_cube: TexturedProgram,
    /// VAOs for the scene pass; shared by every cached program.
    scene_meshes: SceneMeshes,
    /// One compiled program per material variant (P1-C5).
    scene_programs: ProgramCache<ProgramKey, SceneProgram>,
    /// Depth-only program for the shadow pass.
    shadow_program: ShadowProgram,
    /// Lazily built when a shadow-casting instance group appears.
    instanced_shadow_program: Option<ShadowProgram>,
    /// P3-13 directional cascade atlas; `None` when the browser refused it.
    cascade_map: Option<CascadeShadowMap>,
    /// P3-12 punctual shadow atlas; `None` when the browser refused it.
    shadow_atlas: Option<ShadowAtlas>,
    /// Number of directional cascades requested (1-4).
    shadow_cascades: u32,
    /// Camera-forward distance covered by the cascade chain.
    shadow_distance: f32,
    /// Master switch (P1-D5). Off by default so demos without a directional
    /// light pay nothing.
    shadows_enabled: bool,
    /// Shadow-map reuse: last inputs that actually produced shadow views.
    shadow_cache_valid: bool,
    shadow_cache_revision: u64,
    shadow_cache_camera: SceneCamera,
    shadow_cache_lights: Vec<SceneLight>,
    shadow_cache_cascades: u32,
    shadow_cache_distance: f32,
    shadow_cache_aspect: f32,
    shadow_cache_groups: u64,
    /// Texture uploads/removals can change which casters are transparent.
    shadow_cache_textures: u64,
    shadow_cache_enabled: bool,
    /// P3-13 follow-up: blend adjacent cascades near split boundaries.
    shadow_blend: bool,
    /// Diagnostics: how many times shadow views were actually rendered.
    shadow_updates: u64,
    /// Offscreen scene target (P1-D6); `None` falls back to drawing on the
    /// canvas directly.
    scene_target: Option<SceneTarget>,
    /// Compiled post passes, keyed by (tone map, colour space).
    post_programs: ProgramCache<PostKey, PostProgram>,
    /// P3-14 SSAO buffers/programs; allocated on first enable.
    ssao: Option<SsaoResources>,
    /// Shared single-sample depth prepass for SSAO/DOF/outline.
    post_depth: Option<PostDepth>,
    /// P3-15 bloom buffers/programs; allocated on first enable.
    bloom: Option<BloomResources>,
    /// P3-16 FXAA LDR target/program; allocated on first enable.
    fxaa: Option<FxaaResources>,
    fxaa_enabled: bool,
    /// Display-space filter target/program (color grading / LUT / filters).
    filter: Option<FilterResources>,
    color_grading_enabled: bool,
    color_grading: [f32; 5],
    chromatic_aberration: f32,
    film_grain: f32,
    lut_texture: Option<WebGlTexture>,
    lut_size: u32,
    lut_rgba: Vec<u8>,
    lut_intensity: f32,
    default_lut_texture: Option<WebGlTexture>,
    last_lut_error: String,
    /// P3-17 GPU particle state; allocated on first enable.
    particles: Option<ParticleSystem>,
    particles_enabled: bool,
    particle_count: u32,
    particle_emitter: [f32; 4],
    particle_physics: [f32; 4],
    particle_size: f32,
    /// Whether the SSAO depth prepass and AO pass run.
    ssao_enabled: bool,
    /// Active AO algorithm (kept across enable/disable like V1014).
    ao_algorithm: AoMode,
    /// AO multiplier applied by the post pass (0 = off).
    ssao_strength: f32,
    /// World-space hemisphere radius.
    ssao_radius: f32,
    bloom_enabled: bool,
    /// Whether bloom ping-pong targets are RGBA16F when supported.
    bloom_hdr: bool,
    bloom_intensity: f32,
    bloom_threshold: f32,
    dof_enabled: bool,
    dof_focus: f32,
    dof_range: f32,
    dof_max_blur: f32,
    outline_enabled: bool,
    outline_strength: f32,
    outline_threshold: f32,
    vignette_enabled: bool,
    vignette_strength: f32,
    /// Current post-pass settings.
    tone_mapping: ToneMapping,
    output_space: OutputColorSpace,
    exposure: f32,
    /// MSAA sample count requested at target creation time.
    msaa_samples: u32,
    /// Whether the scene target uses RGBA16F (linear HDR) when supported.
    hdr_target: bool,
    /// Backing-store scale applied after CSS × DPR resolution (P3-19).
    render_scale: f32,
    /// Active quality tier name ("custom" until a preset is applied).
    quality_preset: String,
    /// Frame-time driven scale controller.
    adaptive: AdaptiveResolution,
    auto_scale: bool,
    /// Shared with the `webglcontextlost` listener.
    context_lost: Rc<Cell<bool>>,
    /// Shared with the `webglcontextrestored` listener.
    context_restored: Rc<Cell<bool>>,
    /// Kept alive: dropping a `Closure` invalidates its JS callback.
    lost_closure: Option<Closure<dyn FnMut(web_sys::Event)>>,
    restored_closure: Option<Closure<dyn FnMut(web_sys::Event)>>,
    /// Set by `dispose()`; the renderer no longer draws.
    disposed: bool,
    /// Device limits read once at construction (P1-D10).
    capabilities: GlCapabilities,
    /// Extension flags + fallback plan inputs (P4-10).
    device_capabilities: DeviceCapabilities,
    /// Framebuffer clear colour (linear RGBA); survives context restore.
    clear_color: [f32; 4],
    /// Ambient term added to every shaded fragment (linear RGB).
    ambient: [f32; 3],
    /// Uploaded base-colour textures keyed by stable slot (P2-A2). Pixels are
    /// kept so a context restore can re-upload them without a round trip.
    textures: Vec<Option<TextureSlot>>,
    /// Bumped on every upload/removal; shadow reuse and tests observe it.
    textures_revision: u64,
    /// Texture name → slot, the same addressing scheme objects use.
    texture_names: HashMap<String, u32>,
    /// 1×1 white fallback bound when a textured variant has no slot.
    default_texture: Option<WebGlTexture>,
    /// Uploaded geometry (glTF, P2-A3) keyed by stable slot.
    custom_meshes: Vec<Option<CustomMesh>>,
    /// Mesh name → slot, the addressing scheme objects use.
    custom_names: HashMap<String, u32>,
    /// GPU resources for the instanced groups, keyed by
    /// [`SceneInstanceGroup::id`] (P3-1). Absent until first drawn.
    instanced: HashMap<u32, InstancedBinding>,
    /// Scalar transparent draws may request per-view triangle sorting.
    sorted_index: Option<SortedIndex>,
    /// Instance-buffer bytes uploaded during the last frame (diagnostics).
    instance_upload_bytes: usize,
    /// Global frustum-culling switch (P3-4). Per-object `frustum_culled` only
    /// opts an object *in*; this turns the whole test on or off for A/B runs.
    frustum_culling: bool,
    /// Draw-state counters for the last frame (P3-7).
    last_state_stats: StateStats,
    /// Comma-separated pass order from the last validated frame graph (P4-1).
    last_graph_passes: String,
    /// GPU frame timer (P3-8); `supported = false` without the extension.
    gpu_timer: GpuTimer,
    /// Baked IBL environment (P3-10); `None` until a source is set.
    environment: Option<Environment>,
    /// CPU copy of the equirect source so a context restore can re-bake.
    environment_source: Option<EnvironmentSource>,
    /// IBL master switch; demos can A/B with reflections on/off.
    environment_enabled: bool,
    /// Multiplier applied to both diffuse and specular IBL.
    environment_intensity: f32,
    /// Draw the equirect source as the sky.
    environment_background: bool,
}

/// Dynamic index buffer reused by transparent triangle-sorted draws.
///
/// One buffer is enough: every sorted draw uploads its indices and draws
/// immediately. It is rebound over the mesh VAO's element buffer for the draw
/// and the authored EBO is restored right after.
struct SortedIndex {
    buffer: WebGlBuffer,
    /// Index capacity in elements.
    capacity: usize,
}

/// Per-group GPU state for an instanced draw (P3-1).
struct InstancedBinding {    /// Mesh VAO plus the two instance buffers, so attributes 0-2 and 4-8
    /// coexist in one array.
    vao: WebGlVertexArrayObject,
    /// `mat4` columns, 16 floats per instance (locations 4-7).
    matrix_vbo: WebGlBuffer,
    /// Tint + visibility, 4 floats per instance (location 8).
    tint_vbo: WebGlBuffer,
    /// Per-instance alpha cutoff, 1 float per instance (location 9).
    cutoff_vbo: WebGlBuffer,
    /// Instance capacity both buffers were allocated for.
    capacity: usize,
    /// Aggregate `SceneInstanceGroup::version` last synced (shadow checks).
    version: u32,
    /// Per-buffer versions last uploaded.
    matrix_version: u32,
    tint_version: u32,
    cutoff_version: u32,
    /// Instances covered by the uploaded ranges.
    uploaded_count: usize,
    /// Index count of the bound mesh (instancing does not change it).
    index_count: i32,
}

impl WebGl2Renderer {
    /// Create a renderer for an existing `<canvas>` element.
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let raw = canvas
            .get_context("webgl2")
            .map_err(|e| JsValue::from_str(&format!("get_context failed: {e:?}")))?
            .ok_or_else(|| JsValue::from_str("WebGL2 is not supported by this browser"))?;
        let gl: Gl = raw
            .dyn_into()
            .map_err(|_| JsValue::from_str("context is not a WebGL2RenderingContext"))?;

        let (width, height) = resolve_size(&canvas);
        canvas.set_width(width);
        canvas.set_height(height);

        gl.viewport(0, 0, width as i32, height as i32);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        gl.enable(Gl::CULL_FACE);
        gl.cull_face(Gl::BACK);
        gl.front_face(Gl::CCW);
        // Neutral generic attributes for meshes that do not carry the
        // optional glTF vertex streams (colour white, tangent +X, UV1 zero).
        gl.vertex_attrib4f(3, 1.0, 1.0, 1.0, 1.0);
        gl.vertex_attrib4f(10, 1.0, 0.0, 0.0, 1.0);
        gl.vertex_attrib4f(11, 0.0, 0.0, 0.0, 1.0);
        let clear_color = [0.043, 0.055, 0.086, 1.0];
        gl.clear_color(clear_color[0], clear_color[1], clear_color[2], clear_color[3]);

        // Query before `gl` moves into the struct.
        let capabilities = query_capabilities(&gl);
        let device_capabilities = query_device_capabilities(&gl, &capabilities);
        // Start from the capability plan instead of a hard-coded 4× so a weak
        // device never asks for samples it cannot create.
        let initial_samples = device_capabilities.plan().msaa_samples.max(1);
        let initial_hdr = device_capabilities.supports_float_color;
        let resources = build_resources(
            &gl,
            width,
            height,
            initial_samples,
            initial_hdr,
            &capabilities,
        )?;
        let Resources {
            triangle,
            lit_cube,
            textured_cube,
            scene_meshes,
            scene_programs,
            shadow_program,
            cascade_map,
            shadow_atlas,
            scene_target,
            post_programs,
        } = resources;

        let hdr_target = scene_target.as_ref().is_some_and(|target| target.hdr);

        if cascade_map.is_none() || shadow_atlas.is_none() {
            console::warn_1(
                &"shadow targets unavailable; rendering without shadows".into(),
            );
        }

        // P1-D7: the browser may revoke every handle at any time (GPU reset,
        // driver switch, tab suspension). `preventDefault()` on the lost event
        // is what makes `webglcontextrestored` fire at all.
        let lost_flag = Rc::new(Cell::new(false));
        let restored_flag = Rc::new(Cell::new(false));
        let lost_for_closure = Rc::clone(&lost_flag);
        let lost_closure: Closure<dyn FnMut(web_sys::Event)> =
            Closure::new(move |event: web_sys::Event| {
                event.prevent_default();
                lost_for_closure.set(true);
            });
        let restored_for_closure = Rc::clone(&restored_flag);
        let restored_closure: Closure<dyn FnMut(web_sys::Event)> =
            Closure::new(move |_event: web_sys::Event| restored_for_closure.set(true));

        canvas
            .add_event_listener_with_callback(
                "webglcontextlost",
                lost_closure.as_ref().unchecked_ref(),
            )
            .map_err(|e| format!("adding webglcontextlost listener failed: {e:?}"))?;
        canvas
            .add_event_listener_with_callback(
                "webglcontextrestored",
                restored_closure.as_ref().unchecked_ref(),
            )
            .map_err(|e| format!("adding webglcontextrestored listener failed: {e:?}"))?;

        console::log_1(
            &format!("WebGL2 renderer ready: {}x{} ({})", width, height, renderer_name(&gl)).into(),
        );

        // Fallback for textured variants whose instance has no slot yet.
        let default_texture = match create_default_texture(&gl) {
            Ok(texture) => Some(texture),
            Err(error) => {
                console::warn_1(&format!("default texture unavailable: {error}").into());
                None
            }
        };
        let default_lut_texture = match create_default_lut_texture(&gl) {
            Ok(texture) => Some(texture),
            Err(error) => {
                console::warn_1(&format!("default LUT texture unavailable: {error}").into());
                None
            }
        };

        // Probe the GPU timer while `gl` is still ours to borrow (P3-8).
        let gpu_timer = GpuTimer::new(&gl);

        Ok(Self {
            gl,
            canvas,
            width,
            height,
            triangle,
            lit_cube,
            textured_cube,
            scene_meshes,
            scene_programs,
            shadow_program,
            instanced_shadow_program: None,
            cascade_map,
            shadow_atlas,
            shadow_cascades: MAX_SHADOW_CASCADES as u32,
            shadow_distance: SHADOW_DISTANCE_DEFAULT,
            // Off by default: demos without a shadow-casting light pay nothing.
            shadows_enabled: false,
            shadow_cache_valid: false,
            shadow_cache_revision: u64::MAX,
            shadow_cache_camera: SceneCamera::default(),
            shadow_cache_lights: Vec::new(),
            shadow_cache_cascades: 0,
            shadow_cache_distance: 0.0,
            shadow_cache_aspect: 0.0,
            shadow_cache_groups: 0,
            shadow_cache_textures: u64::MAX,
            shadow_cache_enabled: false,
            shadow_blend: true,
            shadow_updates: 0,
            scene_target,
            post_programs,
            ssao: None,
            post_depth: None,
            bloom: None,
            fxaa: None,
            fxaa_enabled: false,
            filter: None,
            color_grading_enabled: false,
            color_grading: COLOR_GRADING_DEFAULT,
            chromatic_aberration: CHROMATIC_ABERRATION_DEFAULT,
            film_grain: FILM_GRAIN_DEFAULT,
            lut_texture: None,
            lut_size: 0,
            lut_rgba: Vec::new(),
            lut_intensity: LUT_INTENSITY_DEFAULT,
            default_lut_texture,
            last_lut_error: String::new(),
            particles: None,
            particles_enabled: false,
            particle_count: 0,
            particle_emitter: PARTICLE_EMITTER_DEFAULT,
            particle_physics: PARTICLE_PHYSICS_DEFAULT,
            particle_size: PARTICLE_SIZE_DEFAULT,
            ssao_enabled: false,
            ao_algorithm: AoMode::Ssao,
            ssao_strength: SSAO_STRENGTH_DEFAULT,
            ssao_radius: SSAO_RADIUS_DEFAULT,
            bloom_enabled: false,
            bloom_hdr: device_capabilities.supports_float_color,
            bloom_intensity: BLOOM_INTENSITY_DEFAULT,
            bloom_threshold: BLOOM_THRESHOLD_DEFAULT,
            dof_enabled: false,
            dof_focus: DOF_FOCUS_DEFAULT,
            dof_range: DOF_RANGE_DEFAULT,
            dof_max_blur: DOF_MAX_BLUR_DEFAULT,
            outline_enabled: false,
            outline_strength: 0.6,
            outline_threshold: OUTLINE_THRESHOLD_DEFAULT,
            vignette_enabled: false,
            vignette_strength: VIGNETTE_STRENGTH_DEFAULT,
            tone_mapping: ToneMapping::None,
            output_space: OutputColorSpace::Linear,
            exposure: 1.0,
            msaa_samples: initial_samples,
            hdr_target,
            render_scale: 1.0,
            quality_preset: "custom".to_string(),
            adaptive: AdaptiveResolution::new(),
            auto_scale: false,
            context_lost: lost_flag,
            context_restored: restored_flag,
            lost_closure: Some(lost_closure),
            restored_closure: Some(restored_closure),
            disposed: false,
            capabilities,
            device_capabilities,
            clear_color,
            ambient: [0.16, 0.16, 0.16],
            textures: Vec::new(),
            textures_revision: 0,
            texture_names: HashMap::new(),
            default_texture,
            custom_meshes: Vec::new(),
            custom_names: HashMap::new(),
            instanced: HashMap::new(),
            sorted_index: None,
            instance_upload_bytes: 0,
            frustum_culling: true,
            last_state_stats: StateStats::default(),
            last_graph_passes: String::new(),
            gpu_timer,
            environment: None,
            environment_source: None,
            environment_enabled: true,
            environment_intensity: 1.0,
            environment_background: false,
        })
    }

    /// Set the colour the framebuffer is cleared to (linear RGBA).
    ///
    /// The compat layer maps `scene.background` / `renderer.setClearColor`
    /// onto this. Re-applied after a context restore.
    pub fn set_clear_color(&mut self, color: [f32; 4]) {
        self.clear_color = color;
        self.gl
            .clear_color(color[0], color[1], color[2], color[3]);
    }

    pub fn clear_color(&self) -> [f32; 4] {
        self.clear_color
    }

    /// Set the ambient term (linear RGB). The compat `AmbientLight` sums its
    /// visible lights into this single uniform.
    pub fn set_ambient_color(&mut self, color: [f32; 3]) {
        self.ambient = color;
    }

    pub fn ambient_color(&self) -> [f32; 3] {
        self.ambient
    }

    // --- Base-colour textures (P2-A2) ------------------------------------

    /// Upload (or replace) an RGBA8 base-colour texture.
    ///
    /// `wrap_s`/`wrap_t` accept `repeat` | `clamp` | `mirror`; `filter`
    /// accepts `nearest` | `linear` | `mipmap` (the glTF default). Re-using a
    /// name re-uses its slot, so material assignments stay valid.
    ///
    /// Returns the stable slot id to hand to
    /// [`Self::set_object_texture`] via the engine.
    pub fn upload_texture(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
        wrap_s: &str,
        wrap_t: &str,
        filter: &str,
    ) -> Result<u32, String> {
        self.upload_texture_mips(name, width, height, pixels, &[], wrap_s, wrap_t, filter)
    }

    /// Upload RGBA8 with an optional precomputed mip chain (P2-A7).
    ///
    /// `mips` excludes the base level and must be tightly packed RGBA8 at
    /// half the previous dimensions (clamped to 1). KTX2 textures supply one;
    /// PNG/JPEG leave it empty and the GPU builds mipmaps.
    #[allow(clippy::too_many_arguments)]
    pub fn upload_texture_mips(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
        mips: &[Vec<u8>],
        wrap_s: &str,
        wrap_t: &str,
        filter: &str,
    ) -> Result<u32, String> {
        let (min_filter, mag_filter) = parse_filter(filter)?;
        let min_name = filter_name_from_gl(min_filter);
        let mag_name = if mag_filter == Gl::NEAREST {
            "nearest"
        } else {
            "linear"
        };
        self.upload_texture_mips_sampled(
            name, width, height, pixels, mips, wrap_s, wrap_t, min_name, mag_name,
        )
    }

    /// Upload RGBA8 with independent glTF min/mag filter names
    /// (`nearest` | `linear` | `mipmap` for min; `nearest` | `linear` for mag).
    #[allow(clippy::too_many_arguments)]
    pub fn upload_texture_mips_sampled(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
        mips: &[Vec<u8>],
        wrap_s: &str,
        wrap_t: &str,
        min_filter_name: &str,
        mag_filter_name: &str,
    ) -> Result<u32, String> {
        if width == 0 || height == 0 {
            return Err(format!("texture `{name}`: zero-sized ({width}x{height})"));
        }
        if width > self.capabilities.max_texture_size || height > self.capabilities.max_texture_size
        {
            return Err(format!(
                "texture `{name}`: {width}x{height} exceeds MAX_TEXTURE_SIZE {}",
                self.capabilities.max_texture_size
            ));
        }
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(format!(
                "texture `{name}`: expected {expected} bytes (RGBA8), got {}",
                pixels.len()
            ));
        }

        let mut levels = Vec::with_capacity(mips.len());
        let (mut level_width, mut level_height) = (width, height);
        for (level, data) in mips.iter().enumerate() {
            level_width = (level_width / 2).max(1);
            level_height = (level_height / 2).max(1);
            let expected = level_width as usize * level_height as usize * 4;
            if data.len() != expected {
                return Err(format!(
                    "texture `{name}` mip {}: expected {expected} bytes ({level_width}x{level_height}), got {}",
                    level + 1,
                    data.len()
                ));
            }
            levels.push(MipLevel {
                width: level_width,
                height: level_height,
                pixels: data.clone(),
            });
        }
        if levels.len() > 32 {
            return Err(format!(
                "texture `{name}`: {} mip levels is unreasonable",
                levels.len()
            ));
        }

        let wrap_s = parse_wrap(wrap_s, "wrap_s")?;
        let wrap_t = parse_wrap(wrap_t, "wrap_t")?;
        let (min_filter, mag_filter) =
            parse_filter_pair(min_filter_name, mag_filter_name)?;

        let texture = upload_rgba_texture_with_mips(
            &self.gl, width, height, pixels, &levels, wrap_s, wrap_t, min_filter, mag_filter,
        )?;
        let anisotropy = if is_mip_filter(min_filter) {
            apply_texture_anisotropy(
                &self.gl,
                &texture,
                self.device_capabilities.plan().anisotropy,
                self.device_capabilities.max_anisotropy,
            )
        } else {
            0
        };

        let slot = match self.texture_names.get(name) {
            Some(&slot) => {
                if let Some(old) = self.textures[slot as usize].take() {
                    if let Some(handle) = old.gl {
                        self.gl.delete_texture(Some(&handle));
                    }
                }
                slot
            }
            None => {
                let slot = self.textures.len() as u32;
                self.textures.push(None);
                self.texture_names.insert(name.to_string(), slot);
                slot
            }
        };
        self.textures[slot as usize] = Some(TextureSlot {
            gl: Some(texture),
            width,
            height,
            wrap_s,
            wrap_t,
            min_filter,
            mag_filter,
            pixels: pixels.to_vec(),
            mips: levels,
            has_alpha: rgba_has_alpha(pixels),
            anisotropy,
        });
        self.textures_revision = self.textures_revision.wrapping_add(1);
        Ok(slot)
    }

    /// Delete an uploaded texture. Objects that still reference its slot fall
    /// back to the white default instead of sampling a dead handle.
    pub fn remove_texture(&mut self, name: &str) -> bool {
        let Some(slot) = self.texture_names.remove(name) else {
            return false;
        };
        if let Some(old) = self.textures[slot as usize].take() {
            if let Some(handle) = old.gl {
                self.gl.delete_texture(Some(&handle));
            }
        }
        self.textures_revision = self.textures_revision.wrapping_add(1);
        true
    }

    /// Slot of an uploaded texture by name.
    pub fn texture_slot(&self, name: &str) -> Option<u32> {
        self.texture_names.get(name).copied()
    }

    /// Number of live textures (`renderer_info` / tests).
    pub fn texture_count(&self) -> usize {
        self.textures.iter().filter(|slot| slot.is_some()).count()
    }

    /// Effective anisotropy applied to an uploaded texture (0 = off).
    pub fn texture_anisotropy(&self, name: &str) -> Option<u32> {
        let slot = *self.texture_names.get(name)?;
        self.textures
            .get(slot as usize)
            .and_then(|slot| slot.as_ref())
            .map(|slot| slot.anisotropy)
    }

    /// Whether an uploaded texture has any texel with alpha < 255.
    ///
    /// `None` means the name is unknown. A textured material using a
    /// non-opaque map is automatically drawn in the transparent pass.
    pub fn texture_has_alpha(&self, name: &str) -> Option<bool> {
        let slot = *self.texture_names.get(name)?;
        self.textures
            .get(slot as usize)
            .and_then(|slot| slot.as_ref())
            .map(|slot| slot.has_alpha)
    }

    /// Monotonic counter bumped by texture uploads/removals.
    pub fn textures_revision(&self) -> u64 {
        self.textures_revision
    }

    /// Re-upload every kept texture after a context restore (P1-D7/P2-A2).
    fn restore_textures(&mut self) {
        let gl = &self.gl;
        let caps = self.device_capabilities;
        for slot in self.textures.iter_mut().flatten() {
            slot.gl = upload_rgba_texture_with_mips(
                gl,
                slot.width,
                slot.height,
                &slot.pixels,
                &slot.mips,
                slot.wrap_s,
                slot.wrap_t,
                slot.min_filter,
                slot.mag_filter,
            )
            .ok();
            slot.anisotropy = match &slot.gl {
                Some(texture) if is_mip_filter(slot.min_filter) => apply_texture_anisotropy(
                    gl,
                    texture,
                    caps.plan().anisotropy,
                    caps.max_anisotropy,
                ),
                _ => 0,
            };
        }
    }

    // --- Uploaded geometry (P2-A3) ---------------------------------------

    /// Upload arbitrary triangle geometry for the scene pass.
    ///
    /// Layout is forced to `pos(3) + normal(3) + uv(2)` so one VAO layout
    /// serves primitives and uploaded meshes alike. Missing normals are
    /// recomputed (area-weighted) and missing UVs default to zero. Returns
    /// the stable slot used by [`SceneMesh::Custom`].
    pub fn upload_mesh_data(
        &mut self,
        name: &str,
        positions: &[f32],
        normals: &[f32],
        uvs: &[f32],
        indices: &[u32],
    ) -> Result<u32, String> {
        self.upload_mesh_data_with_attributes(
            name, positions, normals, uvs, &[], &[], &[], indices,
        )
    }

    /// Upload glTF geometry with optional second UV, vertex colours and
    /// tangents. When any optional stream is present the mesh uses the
    /// extended stride-20 layout
    /// `pos(3) normal(3) uv0(2) color(4) tangent(4) uv1(2)` so attributes line
    /// up with shader locations 0/1/2/3/10/11; otherwise the legacy stride-8
    /// layout is kept.
    #[allow(clippy::too_many_arguments)]
    pub fn upload_mesh_data_with_attributes(
        &mut self,
        name: &str,
        positions: &[f32],
        normals: &[f32],
        uvs: &[f32],
        uvs1: &[f32],
        colors: &[f32],
        tangents: &[f32],
        indices: &[u32],
    ) -> Result<u32, String> {
        if positions.len() % 3 != 0 {
            return Err(format!(
                "mesh `{name}`: positions must be a multiple of 3, got {}",
                positions.len()
            ));
        }
        let vertex_count = positions.len() / 3;
        if vertex_count == 0 {
            return Err(format!("mesh `{name}`: no vertices"));
        }
        if indices.is_empty() {
            return Err(format!("mesh `{name}`: no indices"));
        }
        if indices.len() % 3 != 0 {
            return Err(format!(
                "mesh `{name}`: indices must be a multiple of 3, got {}",
                indices.len()
            ));
        }
        if let Some(&max) = indices.iter().max() {
            if max as usize >= vertex_count {
                return Err(format!(
                    "mesh `{name}`: index {max} out of range ({vertex_count} vertices)"
                ));
            }
        }
        if !uvs1.is_empty() && uvs1.len() != vertex_count * 2 {
            return Err(format!(
                "mesh `{name}`: uvs1 count {} does not match {vertex_count} vertices",
                uvs1.len() / 2
            ));
        }
        if !colors.is_empty() && colors.len() != vertex_count * 4 {
            return Err(format!(
                "mesh `{name}`: colors count {} does not match {vertex_count} vertices",
                colors.len() / 4
            ));
        }
        if !tangents.is_empty() && tangents.len() != vertex_count * 4 {
            return Err(format!(
                "mesh `{name}`: tangents count {} does not match {vertex_count} vertices",
                tangents.len() / 4
            ));
        }

        let extended = !uvs1.is_empty() || !colors.is_empty() || !tangents.is_empty();
        let stride = if extended { EXTENDED_STRIDE } else { 8 };

        let mut final_normals = if normals.len() == positions.len() && !normals.is_empty() {
            normals.to_vec()
        } else {
            vec![0.0; positions.len()]
        };
        let final_uvs = if uvs.len() == vertex_count * 2 && !uvs.is_empty() {
            uvs.to_vec()
        } else {
            vec![0.0; vertex_count * 2]
        };
        if final_normals.iter().all(|value| *value == 0.0) {
            // glTF samples are allowed to omit NORMAL; recompute rather than
            // shading every fragment black.
            let vertices = if extended {
                interleave_extended(
                    positions,
                    &final_normals,
                    &final_uvs,
                    uvs1,
                    colors,
                    tangents,
                    vertex_count,
                )
            } else {
                interleave(positions, &final_normals, &final_uvs, vertex_count)
            };
            let mut data = MeshData {
                vertices,
                indices: indices.to_vec(),
                stride,
            };
            crate::geometry::recompute_normals(&mut data);
            final_normals = data
                .vertices
                .chunks_exact(stride)
                .flat_map(|vertex| [vertex[3], vertex[4], vertex[5]])
                .collect();
        }

        let vertices = if extended {
            interleave_extended(
                positions,
                &final_normals,
                &final_uvs,
                uvs1,
                colors,
                tangents,
                vertex_count,
            )
        } else {
            interleave(positions, &final_normals, &final_uvs, vertex_count)
        };
        let has_tangent = !tangents.is_empty();
        let data = MeshData {
            vertices,
            indices: indices.to_vec(),
            stride,
        };
        let slot = self.store_custom_mesh(name, data)?;
        if let Some(mesh) = self
            .custom_meshes
            .get_mut(slot as usize)
            .and_then(|entry| entry.as_mut())
        {
            mesh.has_tangent = has_tangent;
        }
        Ok(slot)
    }

    /// Upload an already-interleaved `pos(3) + normal(3) + uv(2)` mesh.
    ///
    /// Used by `BatchedMesh` (P3-3) to push a merged geometry without
    /// splitting it back into separate arrays. Reuses the same named slot
    /// table, so a rebuild replaces the previous GPU buffers instead of
    /// leaking slots.
    pub fn upload_mesh_interleaved(
        &mut self,
        name: &str,
        data: MeshData,
    ) -> Result<u32, String> {
        if data.stride != 8 {
            return Err(format!(
                "mesh `{name}`: expected stride 8 (pos+normal+uv), got {}",
                data.stride
            ));
        }
        if data.vertex_count() == 0 {
            return Err(format!("mesh `{name}`: no vertices"));
        }
        if data.indices.is_empty() || data.indices.len() % 3 != 0 {
            return Err(format!(
                "mesh `{name}`: indices must be a non-empty multiple of 3, got {}",
                data.indices.len()
            ));
        }
        if let Some(&max) = data.indices.iter().max() {
            if max as usize >= data.vertex_count() {
                return Err(format!(
                    "mesh `{name}`: index {max} out of range ({} vertices)",
                    data.vertex_count()
                ));
            }
        }
        self.store_custom_mesh(name, data)
    }

    /// Upload `data` into the named custom-mesh slot (reusing/freeing an
    /// existing slot with the same name).
    fn store_custom_mesh(&mut self, name: &str, data: MeshData) -> Result<u32, String> {
        let bounds = crate::geometry::local_bounds(&data);
        let uploaded = upload_mesh(&self.gl, &data, mesh_attrs(data.stride))?;

        let slot = match self.custom_names.get(name) {
            Some(&slot) => {
                if let Some(old) = self.custom_meshes[slot as usize].take() {
                    destroy_uploaded_mesh(&self.gl, &old.uploaded);
                }
                slot
            }
            None => {
                let slot = self.custom_meshes.len() as u32;
                self.custom_meshes.push(None);
                self.custom_names.insert(name.to_string(), slot);
                slot
            }
        };
        self.custom_meshes[slot as usize] = Some(CustomMesh {
            uploaded,
            data,
            bounds,
            skin: None,
            morph: None,
            has_tangent: false,
        });
        Ok(slot)
    }

    /// Upload a skinned mesh: the same layout as [`Self::upload_mesh_data`]
    /// plus four joints and weights per vertex (P2-A4).
    ///
    /// Skinned meshes must not share a slot between nodes: each instance has
    /// its own joint matrices and therefore its own deformed vertex buffer.
    pub fn upload_skinned_mesh_data(
        &mut self,
        name: &str,
        positions: &[f32],
        normals: &[f32],
        uvs: &[f32],
        indices: &[u32],
        joints: &[[u16; 4]],
        weights: &[[f32; 4]],
    ) -> Result<u32, String> {
        self.upload_skinned_mesh_data_with_attributes(
            name, positions, normals, uvs, &[], &[], &[], indices, joints, weights,
        )
    }

    /// Skinned upload with optional glTF vertex attribute streams (stride-20
    /// layout when any extra stream is present).
    #[allow(clippy::too_many_arguments)]
    pub fn upload_skinned_mesh_data_with_attributes(
        &mut self,
        name: &str,
        positions: &[f32],
        normals: &[f32],
        uvs: &[f32],
        uvs1: &[f32],
        colors: &[f32],
        tangents: &[f32],
        indices: &[u32],
        joints: &[[u16; 4]],
        weights: &[[f32; 4]],
    ) -> Result<u32, String> {
        let vertex_count = positions.len() / 3;
        if joints.len() != vertex_count || weights.len() != vertex_count {
            return Err(format!(
                "mesh `{name}`: {} joints / {} weights for {vertex_count} vertices",
                joints.len(),
                weights.len()
            ));
        }

        let slot = self.upload_mesh_data_with_attributes(
            name, positions, normals, uvs, uvs1, colors, tangents, indices,
        )?;
        let mesh = self.custom_meshes[slot as usize]
            .as_mut()
            .expect("upload_mesh_data_with_attributes stores the slot");
        mesh.skin = Some(SkinMeshData {
            rest_vertices: mesh.data.vertices.clone(),
            joints: joints.to_vec(),
            weights: weights.to_vec(),
        });
        Ok(slot)
    }

    /// Attach morph targets to an existing uploaded mesh (P2-A5).
    ///
    /// The target deltas are kept on the CPU; [`Self::update_deformed_mesh`]
    /// blends them into the rest pose every frame. Returns `false` when the
    /// slot is not an uploaded mesh or a delta count mismatches.
    pub fn set_morph_targets(
        &mut self,
        slot: u32,
        targets: Vec<crate::geometry::MorphTarget>,
    ) -> bool {
        let Some(mesh) = self
            .custom_meshes
            .get_mut(slot as usize)
            .and_then(|mesh| mesh.as_mut())
        else {
            return false;
        };
        let vertex_count = mesh.data.vertex_count();
        if targets.is_empty()
            || targets
                .iter()
                .any(|target| target.positions.len() != vertex_count)
        {
            return false;
        }
        mesh.morph = Some(MorphMeshData {
            base_vertices: mesh.data.vertices.clone(),
            targets,
        });
        true
    }

    /// Number of morph targets on an uploaded mesh, if any.
    pub fn morph_target_count(&self, slot: u32) -> Option<usize> {
        self.custom_mesh(slot)
            .and_then(|mesh| mesh.morph.as_ref())
            .map(|morph| morph.targets.len())
    }

    /// Deform a skinned mesh on the CPU and push it to the GPU (P2-A4).
    ///
    /// `joint_matrices` are `jointWorld × inverseBind`, one per joint in the
    /// skin's joint list. Returns `false` when the slot is not a skinned mesh
    /// or the shapes disagree.
    pub fn update_skinned_mesh(&mut self, slot: u32, joint_matrices: &[glam::Mat4]) -> bool {
        self.update_deformed_mesh(slot, None, Some(joint_matrices))
    }

    /// Blend morph targets and/or skin a mesh on the CPU, then re-upload it
    /// (P2-A5). Morphing runs first so skinning deforms the morphed rest pose,
    /// which matches glTF's `morph → skin` order.
    pub fn update_deformed_mesh(
        &mut self,
        slot: u32,
        morph_weights: Option<&[f32]>,
        joint_matrices: Option<&[glam::Mat4]>,
    ) -> bool {
        let Some(mesh) = self
            .custom_meshes
            .get_mut(slot as usize)
            .and_then(|mesh| mesh.as_mut())
        else {
            return false;
        };
        if mesh.skin.is_none() && mesh.morph.is_none() {
            return false;
        }
        if mesh.skin.is_some() && joint_matrices.is_none() {
            return false;
        }

        if let Some(morph) = mesh.morph.as_ref() {
            let weights = morph_weights.unwrap_or(&[]);
            if !crate::geometry::apply_morph(
                &mut mesh.data,
                &morph.base_vertices,
                &morph.targets,
                weights,
            ) {
                return false;
            }
        }

        if let Some(skin) = mesh.skin.as_ref() {
            // `skin_vertices` takes the rest pose separately; after morphing
            // the current buffer *is* the rest pose, so hand it a copy.
            let rest = if mesh.morph.is_some() {
                mesh.data.vertices.clone()
            } else {
                skin.rest_vertices.clone()
            };
            if !crate::geometry::skin_vertices(
                &mut mesh.data,
                &rest,
                &skin.joints,
                &skin.weights,
                joint_matrices.expect("checked above"),
            ) {
                return false;
            }
        }
        mesh.bounds = crate::geometry::local_bounds(&mesh.data);

        let gl = &self.gl;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&mesh.uploaded.vbo));
        let view = js_sys::Float32Array::from(mesh.data.vertices.as_slice());
        gl.buffer_sub_data_with_i32_and_array_buffer_view(Gl::ARRAY_BUFFER, 0, &view);
        gl.bind_buffer(Gl::ARRAY_BUFFER, None);
        true
    }

    /// Delete an uploaded mesh; instances fall back to… nothing — they keep
    /// their slot but draw nothing until re-uploaded.
    pub fn remove_mesh(&mut self, name: &str) -> bool {
        let Some(slot) = self.custom_names.remove(name) else {
            return false;
        };
        if let Some(old) = self.custom_meshes[slot as usize].take() {
            destroy_uploaded_mesh(&self.gl, &old.uploaded);
        }
        true
    }

    /// Slot of an uploaded mesh by name.
    pub fn mesh_slot(&self, name: &str) -> Option<u32> {
        self.custom_names.get(name).copied()
    }

    /// Number of live uploaded meshes.
    pub fn mesh_count(&self) -> usize {
        self.custom_meshes.iter().filter(|mesh| mesh.is_some()).count()
    }

    /// CPU copy + bounds of an uploaded mesh (picking / culling).
    pub(crate) fn custom_mesh(&self, slot: u32) -> Option<&CustomMesh> {
        self.custom_meshes
            .get(slot as usize)
            .and_then(|mesh| mesh.as_ref())
    }

    /// Local bounds of an uploaded mesh, if that slot is live.
    pub fn custom_mesh_bounds(&self, slot: u32) -> Option<Aabb> {
        self.custom_mesh(slot).map(|mesh| mesh.bounds)
    }

    /// Re-upload every kept mesh after a context restore (P1-D7/P2-A3).
    fn restore_custom_meshes(&mut self) {
        let gl = &self.gl;
        for slot in self.custom_meshes.iter_mut().flatten() {
            slot.uploaded = match upload_mesh(gl, &slot.data, mesh_attrs(slot.data.stride)) {
                Ok(uploaded) => uploaded,
                Err(_) => continue, // keep CPU data; next restore retries
            };
        }
    }

    /// Device limits read from the context (P1-D10).
    pub fn capabilities(&self) -> GlCapabilities {
        self.capabilities
    }

    /// Extension flags and fallback inputs read at context creation (P4-10).
    pub fn device_capabilities(&self) -> DeviceCapabilities {
        self.device_capabilities
    }

    /// Service pending context-lost / context-restored events (P1-D7).
    ///
    /// Returns `true` when it is safe to draw. A lost context is not an error
    /// — the canvas keeps showing the last frame — but every GL call would
    /// spam `INVALID_OPERATION`, so drawing is skipped until the browser
    /// restores the context, at which point all resources are rebuilt.
    pub fn poll_context(&mut self) -> bool {
        if self.disposed {
            return false;
        }
        if self.context_lost.get() {
            if !self.context_restored.get() {
                return false;
            }
            // The driver invalidated every old handle: drop them without
            // deleting (they are already gone) and allocate fresh ones.
            self.context_lost.set(false);
            self.context_restored.set(false);
            // Restored context starts with default generic attributes; keep the
            // neutral white colour / +X tangent / zero UV1 defaults for stride-8
            // meshes whose VAOs do not enable locations 3/10/11.
            self.gl.vertex_attrib4f(3, 1.0, 1.0, 1.0, 1.0);
            self.gl.vertex_attrib4f(10, 1.0, 0.0, 0.0, 1.0);
            self.gl.vertex_attrib4f(11, 0.0, 0.0, 0.0, 1.0);
            self.device_capabilities = query_device_capabilities(&self.gl, &self.capabilities);
            match build_resources(
                &self.gl,
                self.width,
                self.height,
                self.msaa_samples,
                self.hdr_target,
                &self.capabilities,
            ) {
                Ok(resources) => {
                    let Resources {
                        triangle,
                        lit_cube,
                        textured_cube,
                        scene_meshes,
                        scene_programs,
                        shadow_program,
                        cascade_map,
                        shadow_atlas,
                        scene_target,
                        post_programs,
                    } = resources;
                    self.triangle = triangle;
                    self.lit_cube = lit_cube;
                    self.textured_cube = textured_cube;
                    self.scene_meshes = scene_meshes;
                    self.scene_programs = scene_programs;
                    self.shadow_program = shadow_program;
                    self.instanced_shadow_program = None;
                    self.cascade_map = cascade_map;
                    self.shadow_atlas = shadow_atlas;
                    self.shadow_cache_valid = false;
                    self.shadows_enabled = self.shadows_enabled
                        && self.cascade_map.is_some()
                        && self.shadow_atlas.is_some();
                    self.scene_target = scene_target;
                    self.hdr_target = self
                        .scene_target
                        .as_ref()
                        .is_some_and(|target| target.hdr);
                    self.post_programs = post_programs;
                    // P3-14/P3-15: post-effect handles died with the context;
                    // rebuild what had been allocated and keep an effect
                    // enabled only when its rebuild succeeds.
                    let had_depth = self.post_depth.is_some();
                    let had_ssao = self.ssao.is_some();
                    let had_bloom = self.bloom.is_some();
                    let had_fxaa = self.fxaa.is_some();
                    let had_particles = self.particles.is_some();
                    let particle_count = self.particle_count;
                    self.post_depth = None;
                    self.ssao = None;
                    self.bloom = None;
                    self.fxaa = None;
                    self.particles = None;
                    if had_depth || self.ssao_enabled || self.dof_enabled || self.outline_enabled {
                        self.post_depth = build_post_depth(&self.gl, self.width, self.height);
                    }
                    if had_ssao || self.ssao_enabled {
                        self.ssao = build_ssao_resources(&self.gl, self.width, self.height);
                    }
                    if had_bloom || self.bloom_enabled {
                        self.bloom = build_bloom_resources(
                            &self.gl,
                            self.width,
                            self.height,
                            self.bloom_hdr,
                        );
                        if let Some(bloom) = &self.bloom {
                            self.bloom_hdr = bloom.hdr;
                        }
                    }
                    if had_fxaa || self.fxaa_enabled {
                        self.fxaa = build_fxaa_resources(&self.gl, self.width, self.height);
                    }
                    if had_particles {
                        self.particles = build_particle_system(
                            &self.gl,
                            particle_count.max(1),
                            self.particle_emitter,
                            self.particle_physics,
                        );
                    }
                    if self.post_depth.is_none() || self.scene_target.is_none() {
                        self.ssao_enabled = false;
                        self.dof_enabled = false;
                        self.outline_enabled = false;
                    }
                    self.ssao_enabled = self.ssao_enabled && self.ssao.is_some();
                    self.bloom_enabled =
                        self.bloom_enabled && self.bloom.is_some() && self.scene_target.is_some();
                    self.fxaa_enabled =
                        self.fxaa_enabled && self.fxaa.is_some() && self.scene_target.is_some();
                    self.particles_enabled =
                        self.particles_enabled && self.particles.is_some();
                    self.gl.clear_color(
                        self.clear_color[0],
                        self.clear_color[1],
                        self.clear_color[2],
                        self.clear_color[3],
                    );
                    // Old texture handles died with the context: rebuild the
                    // fallback and every uploaded slot from the kept pixels.
                    self.default_texture = match create_default_texture(&self.gl) {
                        Ok(texture) => Some(texture),
                        Err(error) => {
                            console::warn_1(&format!("default texture unavailable: {error}").into());
                            None
                        }
                    };
                    self.default_lut_texture = create_default_lut_texture(&self.gl).ok();
                    self.filter = None;
                    self.lut_texture = None;
                    if !self.lut_rgba.is_empty() && self.lut_size >= 2 {
                        if let Ok(texture) =
                            upload_lut_texture(&self.gl, self.lut_size, &self.lut_rgba)
                        {
                            self.lut_texture = Some(texture);
                        }
                    }
                    self.restore_textures();
                    self.restore_custom_meshes();
                    // P3-1 / P3-8: the instanced VAOs and the GPU query
                    // belonged to the dead context — drop them, don't free.
                    self.instanced.clear();
                    self.gpu_timer.reset_after_restore();
                    // P3-10: cube maps died with the context; re-bake from
                    // the CPU source the renderer kept for exactly this case.
                    self.environment = None;
                    if let Some(source) = self.environment_source.take() {
                        match Environment::create(&self.gl, &source) {
                            Ok(environment) => {
                                self.environment = Some(environment);
                                self.environment_source = Some(source);
                            }
                            Err(error) => {
                                console::error_1(
                                    &format!("environment re-bake failed: {error}").into(),
                                );
                            }
                        }
                    }
                    console::log_1(&"WebGL context restored; resources rebuilt".into());
                }
                Err(error) => {
                    console::error_1(&format!("resource rebuild failed: {error}").into());
                    self.disposed = true;
                    return false;
                }
            }
            return true;
        }
        true
    }

    /// Whether the GL context is currently lost (drawing is suspended).
    pub fn is_context_lost(&self) -> bool {
        self.context_lost.get() && !self.context_restored.get()
    }

    /// Set the tone mapping operator (P1-D6). Returns `false` for an
    /// unknown name; the current setting is left untouched.
    pub fn set_tone_mapping(&mut self, tone: ToneMapping) -> bool {
        self.tone_mapping = tone;
        true
    }

    pub fn tone_mapping(&self) -> ToneMapping {
        self.tone_mapping
    }

    /// Set the output colour space (P1-D6).
    pub fn set_output_color_space(&mut self, space: OutputColorSpace) {
        self.output_space = space;
    }

    pub fn output_color_space(&self) -> OutputColorSpace {
        self.output_space
    }

    /// Exposure multiplier applied before tone mapping.
    pub fn set_exposure(&mut self, exposure: f32) {
        self.exposure = if exposure.is_finite() && exposure > 0.0 {
            exposure
        } else {
            1.0
        };
    }

    pub fn exposure(&self) -> f32 {
        self.exposure
    }

    /// Actual MSAA samples the current target was created with (1 = off).
    pub fn msaa_samples(&self) -> u32 {
        self.scene_target
            .as_ref()
            .map(|t| t.samples)
            .unwrap_or(0)
    }

    /// Whether the scene target is RGBA16F linear HDR.
    pub fn hdr_enabled(&self) -> bool {
        self.hdr_target
    }

    /// Toggle the RGBA16F scene target; returns the actual state.
    ///
    /// A device without `EXT_color_buffer_float` stays on RGBA8. Recreating the
    /// target preserves MSAA and drops effects that cannot survive the switch
    /// (handled by the same path as a resize).
    pub fn set_hdr_enabled(&mut self, enabled: bool) -> bool {
        let requested = enabled && self.device_capabilities.supports_float_color;
        if requested == self.hdr_target {
            return self.hdr_target;
        }
        self.hdr_target = requested;
        self.recreate_scene_target(self.width, self.height, self.msaa_samples);
        self.hdr_target
    }

    /// GPU resources currently owned (P1-D8).
    ///
    /// Counts are derived from the structs the renderer holds rather than
    /// from `gl.getError` polling, so they are exact and free.
    pub fn info(&self) -> RendererInfo {
        let mut info = RendererInfo::default();

        // Fixed demos: one program + one VAO each.
        info.programs += 3;
        info.vaos += 3;
        // The textured demo owns a checkerboard texture.
        info.textures += 1;
        // upload_mesh allocates a VBO and an EBO per VAO.
        info.buffers += 6;

        // Scene meshes: one VAO (+VBO/EBO) per primitive.
        let scene_meshes = self.scene_meshes.meshes.len();
        info.vaos += scene_meshes;
        info.buffers += scene_meshes * 2;

        info.programs += self.scene_programs.len();
        info.programs += self.post_programs.len();
        // The shadow pass has its own depth-only program.
        info.programs += 1;
        if self.instanced_shadow_program.is_some() {
            info.programs += 1;
        }

        // P3-14/P3-15: shared depth prepass, SSAO AO/blur target, bloom
        // ping-pong targets. Each effect owns its programs and VAO.
        if self.post_depth.is_some() {
            info.textures += 1;
            info.framebuffers += 1;
        }
        if self.ssao.is_some() {
            // SSAO + HDAO + bilateral blur programs.
            info.programs += 3;
            info.textures += 2;
            info.framebuffers += 2;
            info.vaos += 1;
        }
        if self.bloom.is_some() {
            info.programs += 2;
            info.textures += 2;
            info.framebuffers += 2;
            info.vaos += 1;
        }
        if self.fxaa.is_some() {
            info.programs += 1;
            info.textures += 1;
            info.framebuffers += 1;
            info.vaos += 1;
        }
        if self.filter.is_some() {
            info.programs += 1;
            info.textures += 1;
            info.framebuffers += 1;
            info.vaos += 1;
        }
        if self.lut_texture.is_some() {
            info.textures += 1;
        }
        // P3-17: two ping-pong state textures (each FBO has two attachments)
        // plus simulation/render programs and one shared empty VAO.
        if self.particles.is_some() {
            info.programs += 2;
            info.textures += 4;
            info.framebuffers += 2;
            info.vaos += 1;
        }

        // Instanced groups: one VAO + one instance buffer each (P3-1).
        info.vaos += self.instanced.len();
        info.buffers += self.instanced.len();

        if self.cascade_map.is_some() {
            info.textures += 1;
            info.framebuffers += 1;
        }

        // P3-12: one depth atlas + its framebuffer for spot/point shadows.
        if self.shadow_atlas.is_some() {
            info.textures += 1;
            info.framebuffers += 1;
        }

        if let Some(target) = &self.scene_target {
            info.textures += 1;
            info.framebuffers += 1;
            info.renderbuffers += 1; // resolve depth
            if target.ms_fbo.is_some() {
                info.framebuffers += 1;
                info.renderbuffers += 2; // ms colour + ms depth
            }
        }

        // P3-10: baked environment — 4 textures (source + 3 maps), the sky
        // program and one empty VAO. The bake programs are deleted right
        // after use, so they never show up here.
        if self.environment.is_some() {
            info.textures += 4;
            info.programs += 1;
            info.vaos += 1;
        }

        info
    }

    /// Free every GPU object this renderer owns (P1-D8).
    ///
    /// After this call `info()` reports zeros and the renderer draws nothing;
    /// the canvas keeps whatever was last presented. Used by teardown tests
    /// to prove handles do not outlive the engine.
    pub fn dispose(&mut self) {
        let gl = &self.gl;
        self.disposed = true;

        // Detach the context listeners first: they would otherwise fire
        // against a renderer that no longer owns any resources.
        if let Some(closure) = self.lost_closure.take() {
            let _ = self
                .canvas
                .remove_event_listener_with_callback(
                    "webglcontextlost",
                    closure.as_ref().unchecked_ref(),
                );
        }
        if let Some(closure) = self.restored_closure.take() {
            let _ = self
                .canvas
                .remove_event_listener_with_callback(
                    "webglcontextrestored",
                    closure.as_ref().unchecked_ref(),
                );
        }
        self.context_lost.set(false);
        self.context_restored.set(false);

        // Base-colour textures (P2-A2).
        if let Some(texture) = self.default_texture.take() {
            gl.delete_texture(Some(&texture));
        }
        self.gpu_timer.dispose(gl);
        for slot in self.textures.iter_mut().flatten() {
            if let Some(handle) = slot.gl.take() {
                gl.delete_texture(Some(&handle));
            }
        }
        self.textures.clear();
        self.texture_names.clear();

        // Fixed demos.
        gl.delete_program(Some(&self.triangle.program));
        gl.delete_vertex_array(Some(&self.triangle.mesh.vao));
        gl.delete_buffer(Some(&self.triangle.mesh.vbo));
        gl.delete_buffer(Some(&self.triangle.mesh.ebo));
        gl.delete_program(Some(&self.lit_cube.program));
        gl.delete_vertex_array(Some(&self.lit_cube.mesh.vao));
        gl.delete_buffer(Some(&self.lit_cube.mesh.vbo));
        gl.delete_buffer(Some(&self.lit_cube.mesh.ebo));
        gl.delete_program(Some(&self.textured_cube.program));
        gl.delete_vertex_array(Some(&self.textured_cube.mesh.vao));
        gl.delete_buffer(Some(&self.textured_cube.mesh.vbo));
        gl.delete_buffer(Some(&self.textured_cube.mesh.ebo));
        gl.delete_texture(Some(&self.textured_cube.texture));

        // Scene meshes: each VAO owns a VBO and an EBO, tracked explicitly so
        // they can be freed (WebGL gives no way to query a VAO's buffers).
        for uploaded in &self.scene_meshes.meshes {
            gl.delete_buffer(Some(&uploaded.vbo));
            gl.delete_buffer(Some(&uploaded.ebo));
            gl.delete_vertex_array(Some(&uploaded.vao));
        }
        gl.bind_vertex_array(None);
        self.scene_meshes.meshes.clear();
        self.scene_meshes.data.clear();
        if let Some(sorted) = self.sorted_index.take() {
            gl.delete_buffer(Some(&sorted.buffer));
        }

        // Uploaded geometry (P2-A3).
        for mesh in self.custom_meshes.iter_mut().flatten() {
            destroy_uploaded_mesh(gl, &mesh.uploaded);
        }
        self.custom_meshes.clear();
        self.custom_names.clear();

        // Cached scene variants and post passes.
        for key in self.program_keys() {
            if let Some(program) = self.scene_programs.get(key) {
                gl.delete_program(Some(&program.program));
            }
        }
        self.scene_programs.clear();

        for key in self.post_keys() {
            if let Some(program) = self.post_programs.get(key) {
                gl.delete_program(Some(&program.program));
                gl.delete_vertex_array(Some(&program.vao));
            }
        }
        self.post_programs.clear();

        // P3-14/P3-15 post-effect targets/programs.
        if let Some(ssao) = self.ssao.take() {
            destroy_ssao_resources(gl, ssao);
        }
        if let Some(bloom) = self.bloom.take() {
            destroy_bloom_resources(gl, bloom);
        }
        if let Some(fxaa) = self.fxaa.take() {
            destroy_fxaa_resources(gl, fxaa);
        }
        if let Some(filter) = self.filter.take() {
            destroy_filter_resources(gl, filter);
        }
        if let Some(texture) = self.lut_texture.take() {
            gl.delete_texture(Some(&texture));
        }
        if let Some(texture) = self.default_lut_texture.take() {
            gl.delete_texture(Some(&texture));
        }
        if let Some(particles) = self.particles.take() {
            destroy_particle_system(gl, particles);
        }
        if let Some(depth) = self.post_depth.take() {
            destroy_post_depth(gl, depth);
        }
        self.ssao_enabled = false;
        self.bloom_enabled = false;
        self.fxaa_enabled = false;
        self.particles_enabled = false;
        self.dof_enabled = false;
        self.outline_enabled = false;
        self.vignette_enabled = false;

        gl.delete_program(Some(&self.shadow_program.program));
        if let Some(program) = self.instanced_shadow_program.take() {
            gl.delete_program(Some(&program.program));
        }

        if let Some(map) = self.cascade_map.take() {
            gl.delete_framebuffer(Some(&map.fbo));
            gl.delete_texture(Some(&map.texture));
        }

        if let Some(atlas) = self.shadow_atlas.take() {
            gl.delete_framebuffer(Some(&atlas.fbo));
            gl.delete_texture(Some(&atlas.texture));
        }

        if let Some(target) = self.scene_target.take() {
            destroy_scene_target(gl, target);
        }

        // P3-10: environment cube maps + background program.
        if let Some(environment) = self.environment.take() {
            environment.dispose(gl);
        }
        self.environment_source = None;

        debug_assert_eq!(self.info().total(), 0, "dispose leaked GPU handles");
    }

    /// Keys currently held by the scene program cache.
    fn program_keys(&self) -> Vec<ProgramKey> {
        self.scene_programs.keys().copied().collect()
    }

    /// Keys currently held by the post program cache.
    fn post_keys(&self) -> Vec<PostKey> {
        self.post_programs.keys().copied().collect()
    }

    /// Resize the offscreen target; returns the sample count now in use.
    pub fn recreate_scene_target(&mut self, width: u32, height: u32, samples: u32) -> u32 {
        if let Some(old) = self.scene_target.take() {
            destroy_scene_target(&self.gl, old);
        }
        self.msaa_samples = samples;
        self.scene_target = build_scene_target(&self.gl, width, height, samples, self.hdr_target);
        self.hdr_target = self
            .scene_target
            .as_ref()
            .is_some_and(|target| target.hdr);
        if self.scene_target.is_none() {
            // SSAO has no colour target to composite into.
            self.ssao_enabled = false;
        }
        self.msaa_samples()
    }

    /// Enable or disable shadow mapping (P1-D5).
    ///
    /// Returns `false` when the shadow map could not be created, so callers
    /// know the request was not honoured rather than silently ignored.
    pub fn set_shadows_enabled(&mut self, enabled: bool) -> bool {
        self.shadows_enabled =
            enabled && self.cascade_map.is_some() && self.shadow_atlas.is_some();
        self.shadows_enabled
    }

    pub fn shadows_enabled(&self) -> bool {
        self.shadows_enabled
    }

    /// Diagnostics: shadow views actually rendered (reuse skips this).
    pub fn shadow_updates(&self) -> u64 {
        self.shadow_updates
    }

    /// Diagnostics: whether the current shadow inputs may reuse the maps.
    pub fn shadow_cache_valid(&self) -> bool {
        self.shadow_cache_valid
    }

    /// P3-13: blend adjacent cascades near split boundaries.
    pub fn set_shadow_blend(&mut self, enabled: bool) -> bool {
        self.shadow_blend = enabled;
        self.shadow_blend
    }

    pub fn shadow_blend(&self) -> bool {
        self.shadow_blend
    }

    /// Set the number of directional cascades (1-4); returns the applied count.
    pub fn set_shadow_cascades(&mut self, count: u32) -> u32 {
        self.shadow_cascades = count.clamp(1, MAX_SHADOW_CASCADES as u32);
        self.shadow_cascades
    }

    pub fn shadow_cascades(&self) -> u32 {
        self.shadow_cascades
    }

    /// Set the camera-forward distance covered by the cascade chain.
    pub fn set_shadow_distance(&mut self, distance: f32) -> f32 {
        self.shadow_distance = if distance.is_finite() {
            distance.clamp(1.0, 10_000.0)
        } else {
            SHADOW_DISTANCE_DEFAULT
        };
        self.shadow_distance
    }

    pub fn shadow_distance(&self) -> f32 {
        self.shadow_distance
    }

    // ========== Screen-space ambient occlusion (P3-14) ==========

    /// Enable or disable SSAO. Enabling allocates the depth prepass and AO
    /// buffers on first use; returns `false` when the offscreen target or the
    /// GPU resources are unavailable.
    pub fn set_ssao_enabled(&mut self, enabled: bool) -> bool {
        if !enabled {
            self.ssao_enabled = false;
            return false;
        }
        if self.scene_target.is_none() || !self.ensure_post_depth() {
            return false;
        }
        if self.ssao.is_none() {
            self.ssao = build_ssao_resources(&self.gl, self.width, self.height);
        }
        self.ssao_enabled = self.ssao.is_some();
        self.ssao_enabled
    }

    /// Allocate the shared depth prepass on first use.
    fn ensure_post_depth(&mut self) -> bool {
        if self.post_depth.is_none() {
            self.post_depth = build_post_depth(&self.gl, self.width, self.height);
        }
        self.post_depth.is_some()
    }

    /// Whether any effect needs the single-sample depth prepass.
    fn depth_effects_enabled(&self) -> bool {
        (self.ssao_enabled && self.ssao_strength > 0.0)
            || self.dof_enabled
            || self.outline_enabled
    }

    pub fn ssao_enabled(&self) -> bool {
        self.ssao_enabled
    }

    /// AO blend factor in `0..=1` (0 = off, 1 = full occlusion).
    pub fn set_ssao_strength(&mut self, strength: f32) -> f32 {
        self.ssao_strength = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            SSAO_STRENGTH_DEFAULT
        };
        self.ssao_strength
    }

    pub fn ssao_strength(&self) -> f32 {
        self.ssao_strength
    }

    /// World-space hemisphere radius in `0.05..=4.0`.
    pub fn set_ssao_radius(&mut self, radius: f32) -> f32 {
        self.ssao_radius = if radius.is_finite() {
            radius.clamp(0.05, 4.0)
        } else {
            SSAO_RADIUS_DEFAULT
        };
        self.ssao_radius
    }

    pub fn ssao_radius(&self) -> f32 {
        self.ssao_radius
    }

    /// Select the AO algorithm: `Off`, `Ssao` or `Hdao` (V1014 semantics).
    /// `Off` disables AO; `Ssao`/`Hdao` enable it and remember the algorithm
    /// across later `set_ssao_enabled(false)` / `(true)` toggles.
    pub fn set_ao_mode(&mut self, mode: AoMode) -> bool {
        match mode {
            AoMode::Off => {
                self.ssao_enabled = false;
                false
            }
            AoMode::Ssao | AoMode::Hdao => {
                self.ao_algorithm = mode;
                self.set_ssao_enabled(true)
            }
        }
    }

    pub fn ao_mode(&self) -> AoMode {
        if self.ssao_enabled {
            self.ao_algorithm
        } else {
            AoMode::Off
        }
    }

    // ========== Display filter: grading / LUT / chromatic / grain ==========

    /// Whether at least one display filter is requested.
    fn filter_requested(&self) -> bool {
        self.color_grading_enabled
            || self.chromatic_aberration > 0.0001
            || self.film_grain > 0.0
            || (self.lut_texture.is_some() && self.lut_intensity > 0.0)
    }

    fn filter_active(&self) -> bool {
        self.filter_requested() && self.filter.is_some()
    }

    fn sync_filter_resource(&mut self) {
        if self.filter_requested() && self.filter.is_none() {
            self.filter = build_filter_resources(&self.gl, self.width, self.height);
        }
    }

    pub fn set_color_grading(
        &mut self,
        temperature: f32,
        tint: f32,
        contrast: f32,
        saturation: f32,
        brightness: f32,
    ) -> [f32; 5] {
        self.color_grading = crate::grading::clamp_grading([
            temperature,
            tint,
            contrast,
            saturation,
            brightness,
        ]);
        self.color_grading
    }

    pub fn color_grading(&self) -> [f32; 5] {
        self.color_grading
    }

    pub fn set_color_grading_enabled(&mut self, enabled: bool) -> bool {
        self.color_grading_enabled = enabled;
        if enabled {
            self.sync_filter_resource();
        }
        self.color_grading_enabled
    }

    pub fn color_grading_enabled(&self) -> bool {
        self.color_grading_enabled
    }

    pub fn set_chromatic_aberration(&mut self, amount: f32) -> f32 {
        self.chromatic_aberration = if amount.is_finite() {
            amount.clamp(0.0, 0.01)
        } else {
            CHROMATIC_ABERRATION_DEFAULT
        };
        if self.chromatic_aberration > 0.0001 {
            self.sync_filter_resource();
        }
        self.chromatic_aberration
    }

    pub fn chromatic_aberration(&self) -> f32 {
        self.chromatic_aberration
    }

    pub fn set_film_grain(&mut self, intensity: f32) -> f32 {
        self.film_grain = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            FILM_GRAIN_DEFAULT
        };
        if self.film_grain > 0.0 {
            self.sync_filter_resource();
        }
        self.film_grain
    }

    pub fn film_grain(&self) -> f32 {
        self.film_grain
    }

    /// Upload an RGBA8 3D LUT (`size` in 2..=64, red fastest).
    pub fn set_lut_rgba8(&mut self, size: u32, rgba: &[u8]) -> bool {
        self.last_lut_error.clear();
        if !(2..=64).contains(&size) {
            self.last_lut_error = format!("LUT size {size} outside 2..=64");
            return false;
        }
        let expected = (size as usize).pow(3) * 4;
        if rgba.len() != expected {
            self.last_lut_error = format!(
                "LUT RGBA size {} does not match {size}³×4 = {expected}",
                rgba.len()
            );
            return false;
        }
        let texture = match upload_lut_texture(&self.gl, size, rgba) {
            Ok(texture) => texture,
            Err(error) => {
                self.last_lut_error = error;
                return false;
            }
        };
        if let Some(old) = self.lut_texture.replace(texture) {
            self.gl.delete_texture(Some(&old));
        }
        self.lut_size = size;
        self.lut_rgba.clear();
        self.lut_rgba.extend_from_slice(rgba);
        self.sync_filter_resource();
        true
    }

    /// Load a `.cube` LUT from text (parsed by `crate::lut::parse_cube`).
    pub fn set_lut_cube(&mut self, text: &str) -> bool {
        self.last_lut_error.clear();
        match crate::lut::parse_cube(text) {
            Ok(lut) => {
                let ok = self.set_lut_rgba8(lut.size, &lut.rgba);
                if ok {
                    self.lut_intensity = 1.0;
                }
                ok
            }
            Err(error) => {
                self.last_lut_error = error;
                false
            }
        }
    }

    pub fn set_lut_preset(&mut self, name: &str) -> bool {
        self.last_lut_error.clear();
        match crate::grading::builtin_lut(name) {
            Some(lut) => {
                let ok = self.set_lut_rgba8(lut.size, &lut.rgba);
                if ok {
                    self.lut_intensity = 1.0;
                }
                ok
            }
            None => {
                self.last_lut_error = format!("unknown LUT preset `{name}`");
                false
            }
        }
    }

    pub fn clear_lut(&mut self) {
        if let Some(texture) = self.lut_texture.take() {
            self.gl.delete_texture(Some(&texture));
        }
        self.lut_size = 0;
        self.lut_rgba.clear();
        self.lut_intensity = 0.0;
        self.last_lut_error.clear();
    }

    pub fn set_lut_intensity(&mut self, intensity: f32) -> f32 {
        self.lut_intensity = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.lut_intensity > 0.0 && self.lut_texture.is_some() {
            self.sync_filter_resource();
        }
        self.lut_intensity
    }

    pub fn lut_intensity(&self) -> f32 {
        self.lut_intensity
    }

    pub fn lut_active(&self) -> bool {
        self.lut_texture.is_some() && self.lut_intensity > 0.0
    }

    pub fn lut_error(&self) -> &str {
        &self.last_lut_error
    }

    // ========== Post effects: bloom / DOF / outline / vignette (P3-15) ==========

    pub fn set_bloom_enabled(&mut self, enabled: bool) -> bool {
        if !enabled {
            self.bloom_enabled = false;
            return false;
        }
        if self.scene_target.is_none() {
            return false;
        }
        if self.bloom.is_none() {
            self.bloom = build_bloom_resources(&self.gl, self.width, self.height, self.bloom_hdr);
            if let Some(bloom) = &self.bloom {
                self.bloom_hdr = bloom.hdr;
            }
        }
        self.bloom_enabled = self.bloom.is_some();
        self.bloom_enabled
    }

    pub fn bloom_enabled(&self) -> bool {
        self.bloom_enabled
    }

    /// Whether bloom ping-pong targets are RGBA16F after the last build.
    pub fn bloom_hdr_enabled(&self) -> bool {
        self.bloom_hdr
    }

    /// Toggle RGBA16F bloom buffers; returns the actual state.
    ///
    /// Rebuilds the ping-pong targets in place when bloom is already allocated;
    /// otherwise the choice is applied on the next `set_bloom_enabled(true)`.
    pub fn set_bloom_hdr_enabled(&mut self, enabled: bool) -> bool {
        let requested = enabled && self.device_capabilities.supports_float_color;
        if requested == self.bloom_hdr {
            return self.bloom_hdr;
        }
        self.bloom_hdr = requested;
        if let Some(old) = self.bloom.take() {
            destroy_bloom_resources(&self.gl, old);
            self.bloom = build_bloom_resources(&self.gl, self.width, self.height, self.bloom_hdr);
            if let Some(bloom) = &self.bloom {
                self.bloom_hdr = bloom.hdr;
            }
            self.bloom_enabled = self.bloom_enabled && self.bloom.is_some();
        }
        self.bloom_hdr
    }

    pub fn set_bloom_intensity(&mut self, intensity: f32) -> f32 {
        self.bloom_intensity = if intensity.is_finite() {
            intensity.clamp(0.0, 4.0)
        } else {
            BLOOM_INTENSITY_DEFAULT
        };
        self.bloom_intensity
    }

    pub fn bloom_intensity(&self) -> f32 {
        self.bloom_intensity
    }

    pub fn set_bloom_threshold(&mut self, threshold: f32) -> f32 {
        self.bloom_threshold = if threshold.is_finite() {
            threshold.clamp(0.0, 4.0)
        } else {
            BLOOM_THRESHOLD_DEFAULT
        };
        self.bloom_threshold
    }

    pub fn bloom_threshold(&self) -> f32 {
        self.bloom_threshold
    }

    pub fn set_dof_enabled(&mut self, enabled: bool) -> bool {
        if !enabled {
            self.dof_enabled = false;
            return false;
        }
        if self.scene_target.is_none() || !self.ensure_post_depth() {
            return false;
        }
        self.dof_enabled = true;
        true
    }

    pub fn dof_enabled(&self) -> bool {
        self.dof_enabled
    }

    pub fn set_dof_focus(&mut self, focus: f32) -> f32 {
        self.dof_focus = if focus.is_finite() {
            focus.clamp(0.1, 10_000.0)
        } else {
            DOF_FOCUS_DEFAULT
        };
        self.dof_focus
    }

    pub fn dof_focus(&self) -> f32 {
        self.dof_focus
    }

    pub fn set_dof_range(&mut self, range: f32) -> f32 {
        self.dof_range = if range.is_finite() {
            range.clamp(0.1, 10_000.0)
        } else {
            DOF_RANGE_DEFAULT
        };
        self.dof_range
    }

    pub fn dof_range(&self) -> f32 {
        self.dof_range
    }

    pub fn set_dof_max_blur(&mut self, pixels: f32) -> f32 {
        self.dof_max_blur = if pixels.is_finite() {
            pixels.clamp(0.0, 32.0)
        } else {
            DOF_MAX_BLUR_DEFAULT
        };
        self.dof_max_blur
    }

    pub fn dof_max_blur(&self) -> f32 {
        self.dof_max_blur
    }

    pub fn set_outline_enabled(&mut self, enabled: bool) -> bool {
        if !enabled {
            self.outline_enabled = false;
            return false;
        }
        if self.scene_target.is_none() || !self.ensure_post_depth() {
            return false;
        }
        self.outline_enabled = true;
        true
    }

    pub fn outline_enabled(&self) -> bool {
        self.outline_enabled
    }

    pub fn set_outline_strength(&mut self, strength: f32) -> f32 {
        self.outline_strength = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            0.6
        };
        self.outline_strength
    }

    pub fn outline_strength(&self) -> f32 {
        self.outline_strength
    }

    pub fn set_outline_threshold(&mut self, threshold: f32) -> f32 {
        self.outline_threshold = if threshold.is_finite() {
            threshold.clamp(0.0001, 0.5)
        } else {
            OUTLINE_THRESHOLD_DEFAULT
        };
        self.outline_threshold
    }

    pub fn outline_threshold(&self) -> f32 {
        self.outline_threshold
    }

    pub fn set_vignette_enabled(&mut self, enabled: bool) -> bool {
        self.vignette_enabled = enabled;
        enabled
    }

    pub fn vignette_enabled(&self) -> bool {
        self.vignette_enabled
    }

    pub fn set_vignette_strength(&mut self, strength: f32) -> f32 {
        self.vignette_strength = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            VIGNETTE_STRENGTH_DEFAULT
        };
        self.vignette_strength
    }

    pub fn vignette_strength(&self) -> f32 {
        self.vignette_strength
    }

    // ========== FXAA (P3-16) ==========

    /// Enable or disable the final display-space FXAA pass.
    pub fn set_fxaa_enabled(&mut self, enabled: bool) -> bool {
        if !enabled {
            self.fxaa_enabled = false;
            return false;
        }
        if self.scene_target.is_none() {
            return false;
        }
        if self.fxaa.is_none() {
            self.fxaa = build_fxaa_resources(&self.gl, self.width, self.height);
        }
        self.fxaa_enabled = self.fxaa.is_some();
        self.fxaa_enabled
    }

    pub fn fxaa_enabled(&self) -> bool {
        self.fxaa_enabled
    }

    // ========== Mobile quality / adaptive resolution (P3-19) ==========

    /// Apply a named quality tier (`high` / `balanced` / `mobile` / `low`).
    pub fn set_quality_preset(&mut self, name: &str) -> bool {
        let Some(preset) = QualityPreset::parse(name) else {
            return false;
        };
        self.quality_preset = preset.name.to_string();
        self.render_scale = preset.render_scale;
        self.msaa_samples = preset.msaa.max(1);
        let before = (self.width, self.height);
        self.resize();
        if (self.width, self.height) == before {
            // The scale did not alter the pixel size; apply the new MSAA.
            self.recreate_scene_target(self.width, self.height, self.msaa_samples);
        }

        self.shadow_cascades = preset.cascades.clamp(1, MAX_SHADOW_CASCADES as u32);
        self.shadow_distance = preset.shadow_distance;
        if preset.ssao {
            let _ = self.set_ssao_enabled(true);
            self.set_ssao_strength(preset.ssao_strength);
            self.set_ssao_radius(preset.ssao_radius);
        } else {
            self.ssao_enabled = false;
        }
        if preset.bloom {
            let _ = self.set_bloom_enabled(true);
            self.set_bloom_intensity(preset.bloom_intensity);
            self.set_bloom_threshold(preset.bloom_threshold);
        } else {
            self.bloom_enabled = false;
        }
        if preset.dof {
            let _ = self.set_dof_enabled(true);
        } else {
            self.dof_enabled = false;
        }
        let _ = self.set_fxaa_enabled(preset.fxaa);
        self.vignette_enabled = preset.vignette;

        self.adaptive.reset(self.render_scale);
        true
    }

    pub fn quality_preset(&self) -> &str {
        &self.quality_preset
    }

    /// Set the backing-store scale (`0.4..=1.0`) and return the applied value.
    pub fn set_render_scale(&mut self, scale: f32) -> f32 {
        let applied = self.apply_render_scale(scale);
        self.adaptive.reset(applied);
        applied
    }

    pub fn render_scale(&self) -> f32 {
        self.render_scale
    }

    /// Internal scale application used by the adaptive controller, which must
    /// not reset its own cooldown/counters.
    fn apply_render_scale(&mut self, scale: f32) -> f32 {
        let scale = if scale.is_finite() {
            scale.clamp(0.4, 1.0)
        } else {
            1.0
        };
        if (scale - self.render_scale).abs() < 1.0e-4 {
            return self.render_scale;
        }
        self.render_scale = scale;
        self.resize();
        self.render_scale
    }

    pub fn set_auto_scale(&mut self, enabled: bool) -> bool {
        self.auto_scale = enabled;
        self.adaptive.set_enabled(enabled);
        if enabled {
            self.adaptive.reset(self.render_scale);
        }
        self.auto_scale
    }

    pub fn auto_scale_enabled(&self) -> bool {
        self.auto_scale
    }

    pub fn set_target_fps(&mut self, fps: f32) -> f32 {
        self.adaptive.set_target_fps(fps);
        self.adaptive.target_fps()
    }

    pub fn target_fps(&self) -> f32 {
        self.adaptive.target_fps()
    }

    /// Feed one frame time (ms) to the adaptive controller; returns the
    /// current render scale. Used by the render loop and diagnostics.
    pub fn adapt_resolution(&mut self, frame_ms: f32) -> f32 {
        if self.auto_scale {
            if let Some(next) = self.adaptive.update(frame_ms) {
                self.apply_render_scale(next);
            }
        }
        self.render_scale
    }

    /// `[render_scale×1000, target_fps×10, auto, msaa, cascades, ssao,
    /// bloom, dof, fxaa]`.
    pub fn performance_info(&self) -> Vec<u32> {
        vec![
            (self.render_scale * 1000.0) as u32,
            (self.target_fps() * 10.0) as u32,
            self.auto_scale as u32,
            self.msaa_samples,
            self.shadow_cascades,
            self.ssao_enabled as u32,
            self.bloom_enabled as u32,
            self.dof_enabled as u32,
            self.fxaa_enabled as u32,
        ]
    }

    // ========== GPU particles (P3-17) ==========

    /// Allocate (or resize) the GPU particle system and enable it.
    ///
    /// Returns the applied count, or `0` when float render targets are
    /// unavailable. The state lives entirely in GPU textures.
    pub fn enable_particles(&mut self, count: u32) -> u32 {
        let count = count.clamp(1, PARTICLE_MAX);
        let same = self
            .particles
            .as_ref()
            .map(|system| system.count == count)
            .unwrap_or(false);
        if !same {
            if let Some(old) = self.particles.take() {
                destroy_particle_system(&self.gl, old);
            }
            self.particles = build_particle_system(
                &self.gl,
                count,
                self.particle_emitter,
                self.particle_physics,
            );
        }
        self.particle_count = count;
        self.particles_enabled = self.particles.is_some();
        if self.particles_enabled {
            count
        } else {
            0
        }
    }

    pub fn set_particles_enabled(&mut self, enabled: bool) -> bool {
        self.particles_enabled = enabled && self.particles.is_some();
        self.particles_enabled
    }

    pub fn particles_enabled(&self) -> bool {
        self.particles_enabled
    }

    pub fn particle_count(&self) -> u32 {
        self.particles
            .as_ref()
            .map(|system| system.count)
            .unwrap_or(0)
    }

    pub fn particles_supported(&self) -> bool {
        self.gl
            .get_extension("EXT_color_buffer_float")
            .ok()
            .flatten()
            .is_some()
    }

    /// `[supported, enabled, count, grid width, grid height]`.
    pub fn particle_info(&self) -> Vec<u32> {
        let (count, width, height) = self
            .particles
            .as_ref()
            .map(|system| (system.count, system.grid_width, system.grid_height))
            .unwrap_or((0, 0, 0));
        vec![
            self.particles_supported() as u32,
            self.particles_enabled as u32,
            count,
            width,
            height,
        ]
    }

    pub fn set_particle_emitter(&mut self, x: f32, y: f32, z: f32, radius: f32) {
        self.particle_emitter = [
            if x.is_finite() { x } else { 0.0 },
            if y.is_finite() { y } else { 0.0 },
            if z.is_finite() { z } else { 0.0 },
            if radius.is_finite() {
                radius.clamp(0.0, 100.0)
            } else {
                PARTICLE_EMITTER_DEFAULT[3]
            },
        ];
    }

    pub fn particle_emitter_values(&self) -> Vec<f32> {
        self.particle_emitter.to_vec()
    }

    pub fn set_particle_gravity(&mut self, gravity: f32) {
        self.particle_physics[0] = if gravity.is_finite() {
            gravity.clamp(-100.0, 100.0)
        } else {
            PARTICLE_PHYSICS_DEFAULT[0]
        };
    }

    pub fn set_particle_speed(&mut self, speed: f32) {
        self.particle_physics[1] = if speed.is_finite() {
            speed.clamp(0.0, 100.0)
        } else {
            PARTICLE_PHYSICS_DEFAULT[1]
        };
    }

    pub fn set_particle_spread(&mut self, spread: f32) {
        self.particle_physics[2] = if spread.is_finite() {
            spread.clamp(0.0, 10.0)
        } else {
            PARTICLE_PHYSICS_DEFAULT[2]
        };
    }

    pub fn set_particle_lifetime(&mut self, seconds: f32) {
        self.particle_physics[3] = if seconds.is_finite() {
            seconds.clamp(0.1, 30.0)
        } else {
            PARTICLE_PHYSICS_DEFAULT[3]
        };
    }

    pub fn particle_lifetime(&self) -> f32 {
        self.particle_physics[3]
    }

    pub fn set_particle_size(&mut self, size: f32) {
        self.particle_size = if size.is_finite() {
            size.clamp(0.005, 1.0)
        } else {
            PARTICLE_SIZE_DEFAULT
        };
    }

    pub fn particle_size(&self) -> f32 {
        self.particle_size
    }

    // ========== Environment / IBL (P3-10) ==========

    /// Bake an equirectangular HDR source into PMREM cubemaps and make it the
    /// active environment.
    ///
    /// The previous environment (if any) is released first, so calling this
    /// repeatedly cannot leak cube maps.
    pub fn set_environment(&mut self, source: EnvironmentSource) -> Result<(), String> {
        if self.disposed {
            return Err("renderer is disposed".to_string());
        }
        let environment = Environment::create(&self.gl, &source)?;
        if let Some(previous) = self.environment.take() {
            previous.dispose(&self.gl);
        }
        self.environment = Some(environment);
        self.environment_source = Some(source);
        Ok(())
    }

    /// Drop the environment and every cube map / program it owns.
    ///
    /// `environment_intensity` and the background toggle are kept: a demo
    /// that re-bakes a different preset should not lose its settings.
    pub fn clear_environment(&mut self) {
        if let Some(environment) = self.environment.take() {
            environment.dispose(&self.gl);
        }
        self.environment_source = None;
    }

    /// Toggle IBL without discarding the baked cube maps.
    pub fn set_environment_enabled(&mut self, enabled: bool) -> bool {
        self.environment_enabled = enabled;
        self.environment_enabled
    }

    pub fn environment_enabled(&self) -> bool {
        self.environment_enabled && self.environment.is_some()
    }

    /// Multiplier on both the diffuse and specular IBL term. Clamped to
    /// `[0, 32]` so a typo in a demo cannot blow up the tone mapper.
    pub fn set_environment_intensity(&mut self, intensity: f32) -> f32 {
        self.environment_intensity = intensity.clamp(0.0, 32.0);
        self.environment_intensity
    }

    pub fn environment_intensity(&self) -> f32 {
        self.environment_intensity
    }

    /// Draw the equirect source as the sky behind the scene.
    pub fn set_environment_background(&mut self, enabled: bool) -> bool {
        self.environment_background = enabled;
        self.environment_background
    }

    pub fn environment_background(&self) -> bool {
        self.environment_background && self.environment.is_some()
    }

    /// True once a source has been baked.
    pub fn environment_active(&self) -> bool {
        self.environment.is_some()
    }

    /// IBL is available on every live WebGL2 context (HDR targets are an
    /// enhancement, not a requirement).
    pub fn environment_supported(&self) -> bool {
        !self.disposed
    }

    /// `[supported, active, enabled, hdr, specular_levels, specular_base,
    ///   irradiance_size, brdf_size, source_width, source_height,
    ///   background, intensity×1000]`
    pub fn environment_info(&self) -> Vec<u32> {
        match &self.environment {
            Some(environment) => vec![
                self.environment_supported() as u32,
                1,
                self.environment_enabled as u32,
                environment.hdr as u32,
                environment.specular_levels,
                environment.specular_base_size,
                environment.irradiance_size,
                environment.brdf_size,
                environment.source_width,
                environment.source_height,
                self.environment_background as u32,
                (self.environment_intensity * 1000.0).round() as u32,
            ],
            None => vec![
                self.environment_supported() as u32,
                0,
                self.environment_enabled as u32,
                0,
                SPECULAR_LEVELS,
                SPECULAR_BASE_SIZE,
                IRRADIANCE_SIZE,
                BRDF_SIZE,
                0,
                0,
                self.environment_background as u32,
                (self.environment_intensity * 1000.0).round() as u32,
            ],
        }
    }

    /// Turn the frustum test on or off for the whole pass (P3-4).
    ///
    /// The rendered image is identical either way — culling only skips work —
    /// so this exists for A/B measurements and for tools that want every
    /// object submitted regardless of where the camera points.
    pub fn set_frustum_culling(&mut self, enabled: bool) {
        self.frustum_culling = enabled;
    }

    pub fn frustum_culling(&self) -> bool {
        self.frustum_culling
    }

    /// Draw-state counters from the last frame (P3-7).
    pub fn state_stats(&self) -> StateStats {
        self.last_state_stats
    }

    /// Instance-buffer bytes uploaded during the last rendered frame.
    pub fn instance_upload_bytes(&self) -> usize {
        self.instance_upload_bytes
    }

    /// Pass names from the last validated frame graph (P4-1 diagnostics).
    pub fn last_graph_passes(&self) -> &str {
        &self.last_graph_passes
    }

    /// Shader programs compiled so far and the cache hit/miss counters.
    ///
    /// Exposed so tests and HUDs can prove that adding materials does not
    /// recompile shaders (the whole point of [`ProgramKey`]).
    pub fn shader_stats(&self) -> (usize, CacheStats) {
        (self.scene_programs.len(), self.scene_programs.stats())
    }

    /// Re-read the canvas size and update the viewport.
    pub fn resize(&mut self) {
        let (base_width, base_height) = resolve_size(&self.canvas);
        // P3-19: render below native resolution and let CSS upscale. This is
        // the single lever that scales every size-bound target and pass.
        let scale = self.render_scale.clamp(0.4, 1.0);
        let width = ((base_width as f32 * scale).round() as u32).max(1);
        let height = ((base_height as f32 * scale).round() as u32).max(1);
        if width != self.width || height != self.height {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
            self.width = width;
            self.height = height;
            // The offscreen target is size-bound, so it must follow.
            self.recreate_scene_target(width, height, self.msaa_samples);
            // Post-effect targets are size-bound too; rebuild them so a live
            // window resize does not leave half-resolution garbage.
            if let Some(old) = self.post_depth.take() {
                destroy_post_depth(&self.gl, old);
                self.post_depth = build_post_depth(&self.gl, width, height);
            }
            if self.post_depth.is_none() {
                self.ssao_enabled = false;
                self.dof_enabled = false;
                self.outline_enabled = false;
            }
            if let Some(old) = self.ssao.take() {
                destroy_ssao_resources(&self.gl, old);
                self.ssao = build_ssao_resources(&self.gl, width, height);
                self.ssao_enabled = self.ssao_enabled && self.ssao.is_some();
            }
            if let Some(old) = self.bloom.take() {
                destroy_bloom_resources(&self.gl, old);
                self.bloom = build_bloom_resources(&self.gl, width, height, self.bloom_hdr);
                if let Some(bloom) = &self.bloom {
                    self.bloom_hdr = bloom.hdr;
                }
                self.bloom_enabled = self.bloom_enabled && self.bloom.is_some();
            }
            if let Some(old) = self.fxaa.take() {
                destroy_fxaa_resources(&self.gl, old);
                self.fxaa = build_fxaa_resources(&self.gl, width, height);
                self.fxaa_enabled = self.fxaa_enabled && self.fxaa.is_some();
            }
            if let Some(old) = self.filter.take() {
                destroy_filter_resources(&self.gl, old);
                self.filter = build_filter_resources(&self.gl, width, height);
            }
        }
        self.gl.viewport(0, 0, width as i32, height as i32);
    }

    /// Draw one frame of the named demo. `time_secs` drives animation.
    pub fn draw(&self, demo: &str, time_secs: f32) {
        let gl = &self.gl;
        gl.viewport(0, 0, self.width as i32, self.height as i32);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);

        match demo {
            "triangle" => self.draw_triangle(time_secs),
            "lit-cube" => self.draw_lit_cube(time_secs),
            "textured-cube" => self.draw_textured_cube(time_secs),
            other => {
                if !other.is_empty() {
                    console::warn_1(&format!("unknown demo '{other}', cleared only").into());
                }
            }
        }
    }

    fn draw_triangle(&self, time_secs: f32) {
        let gl = &self.gl;
        let p = &self.triangle;
        let aspect = (self.width as f32 / self.height.max(1) as f32).max(0.01);

        gl.use_program(Some(&p.program));
        gl.bind_vertex_array(Some(&p.mesh.vao));
        if let Some(loc) = &p.u_time {
            gl.uniform1f(Some(loc), time_secs);
        }
        if let Some(loc) = &p.u_aspect {
            gl.uniform1f(Some(loc), aspect);
        }
        gl.draw_elements_with_i32(Gl::TRIANGLES, 3, Gl::UNSIGNED_INT, 0);
        gl.bind_vertex_array(None);
    }

    fn draw_lit_cube(&self, time_secs: f32) {
        let gl = &self.gl;
        let p = &self.lit_cube;

        let model = Mat4::from_rotation_y(time_secs * 0.7) * Mat4::from_rotation_x(0.42);
        let (view, proj) = camera_matrices(self.width, self.height);

        gl.use_program(Some(&p.program));
        gl.bind_vertex_array(Some(&p.mesh.vao));
        set_model_and_normal(gl, &p.u_model, &p.u_normal_matrix, &model);
        set_mat4(gl, &p.u_view, &view);
        set_mat4(gl, &p.u_proj, &proj);
        if let Some(loc) = &p.u_light_dir {
            gl.uniform3f(Some(loc), -0.55, -1.0, -0.35);
        }
        if let Some(loc) = &p.u_base_color {
            gl.uniform3f(Some(loc), 0.24, 0.63, 1.0);
        }
        gl.draw_elements_with_i32(Gl::TRIANGLES, p.mesh.index_count, Gl::UNSIGNED_INT, 0);
        gl.bind_vertex_array(None);
    }

    fn draw_textured_cube(&self, time_secs: f32) {
        let gl = &self.gl;
        let p = &self.textured_cube;

        let model = Mat4::from_rotation_y(time_secs * 0.55) * Mat4::from_rotation_x(0.35);
        let (view, proj) = camera_matrices(self.width, self.height);

        gl.use_program(Some(&p.program));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&p.texture));
        gl.bind_vertex_array(Some(&p.mesh.vao));
        set_model_and_normal(gl, &p.u_model, &p.u_normal_matrix, &model);
        set_mat4(gl, &p.u_view, &view);
        set_mat4(gl, &p.u_proj, &proj);
        if let Some(loc) = &p.u_light_dir {
            gl.uniform3f(Some(loc), -0.5, -1.0, -0.4);
        }
        if let Some(loc) = &p.u_sampler {
            gl.uniform1i(Some(loc), 0);
        }
        gl.draw_elements_with_i32(Gl::TRIANGLES, p.mesh.index_count, Gl::UNSIGNED_INT, 0);
        gl.bind_vertex_array(None);
    }

    /// Draw an arbitrary instance list with the engine camera.
    ///
    /// This is the path the engine uses for real scenes (including physics
    /// bodies); the three legacy demos above stay as frozen smoke tests.
    /// Instances outside the view frustum are skipped; the returned counters
    /// are exposed through `scene_stats()` for tests and HUDs.
    pub fn draw_scene(
        &mut self,
        instances: &[SceneInstance],
        groups: &[SceneInstanceGroup],
        lights: &[SceneLight],
        camera: &SceneCamera,
        scene_revision: u64,
        delta_secs: f32,
    ) -> SceneStats {
        // P3-8: bracket the whole pass with the GPU query. `begin`/`end` are
        // no-ops when the extension is missing, so this costs nothing there.
        self.gpu_timer.begin(&self.gl);
        let stats =
            self.render_scene_pass(instances, groups, lights, camera, scene_revision, delta_secs);
        self.gpu_timer.end(&self.gl);
        self.gpu_timer.poll(&self.gl);
        stats
    }

    /// The raw context, for `XRWebGLLayer` construction only (P4-8).
    ///
    /// JS never calls `gl.*`; the XR layer is the one browser API that needs
    /// the context object itself, and it is handed straight back to Rust.
    pub fn gl_object(&self) -> JsValue {
        self.gl.clone().into()
    }

    /// Call `WebGL2RenderingContext.makeXRCompatible()`.
    ///
    /// Done through `Reflect` because web-sys gates its XR bindings behind
    /// `--cfg=web_sys_unstable_apis`; the call itself is part of stable WebXR.
    pub fn make_xr_compatible(&self) -> Result<js_sys::Promise, JsValue> {
        let gl = self.gl_object();
        let method = js_sys::Reflect::get(&gl, &JsValue::from_str("makeXRCompatible"))?;
        let function = method.dyn_into::<js_sys::Function>().map_err(|_| {
            JsValue::from_str("makeXRCompatible is unavailable on this WebGL2 context")
        })?;
        let promise = function.call0(&gl)?;
        promise
            .dyn_into::<js_sys::Promise>()
            .map_err(|_| JsValue::from_str("makeXRCompatible did not return a Promise"))
    }

    /// Construct an `XRWebGLLayer` bound to the renderer's context.
    ///
    /// The session and the layer stay JS-owned; frames come back through
    /// [`Self::draw_xr`] with the layer's framebuffer and per-eye viewports.
    pub fn create_xr_layer(&self, session: &JsValue, alpha: bool) -> Result<JsValue, JsValue> {
        let window = window().ok_or_else(|| JsValue::from_str("No window found"))?;
        let constructor = js_sys::Reflect::get(&window, &JsValue::from_str("XRWebGLLayer"))?;
        let constructor = constructor.dyn_into::<js_sys::Function>().map_err(|_| {
            JsValue::from_str("XRWebGLLayer is not available in this browser")
        })?;
        let init = js_sys::Object::new();
        for (name, value) in [
            ("alpha", JsValue::from_bool(alpha)),
            ("depth", JsValue::from_bool(true)),
            ("stencil", JsValue::from_bool(false)),
            ("antialias", JsValue::from_bool(false)),
            ("ignoreDepthValues", JsValue::from_bool(false)),
        ] {
            js_sys::Reflect::set(&init, &JsValue::from_str(name), &value)?;
        }
        let arguments = js_sys::Array::new();
        arguments.push(session);
        arguments.push(&self.gl_object());
        arguments.push(&init);
        js_sys::Reflect::construct(&constructor, &arguments)
    }

    /// Render one WebXR frame into `framebuffer` (P4-8, P4-9).
    ///
    /// This is a dedicated stereo path: it draws the current scene instances
    /// with the runtime's per-eye view/projection matrices, skips shadows,
    /// post effects and particles, then draws controller grip/ray overlays and
    /// — for AR — the hit-test reticle. Each eye clears only its own scissored
    /// viewport, required for `XRWebGLLayer`, whose framebuffer is shared by
    /// the headset compositor. `transparent` clears the alpha channel to zero
    /// so an `immersive-ar` layer shows the camera passthrough behind the
    /// scene.
    pub fn draw_xr(
        &mut self,
        framebuffer: Option<&WebGlFramebuffer>,
        frame: &XrFrame,
        reticle: Option<&XrReticle>,
        transparent: bool,
        instances: &[SceneInstance],
        groups: &[SceneInstanceGroup],
        lights: &[SceneLight],
        _delta_secs: f32,
    ) -> XrStats {
        // Instanced bindings keep their own VAOs; refresh them before `gl`
        // borrows `self` immutably. Missing/zero-count groups are skipped.
        self.prune_instanced_bindings(groups);
        self.instance_upload_bytes = 0;
        for group in groups {
            if !group.visible || group.count == 0 {
                continue;
            }
            match sync_instanced_binding(
                &mut self.instanced,
                &self.scene_meshes,
                &self.custom_meshes,
                &self.gl,
                group,
            ) {
                Ok((_, _, bytes)) => self.instance_upload_bytes += bytes,
                Err(error) => {
                    console::error_1(
                        &format!("XR group '{}' skipped: {error}", group.name).into(),
                    );
                }
            }
        }

        // Compile every variant this frame needs before borrowing the cache
        // immutably in the draw loop.
        let gl = &self.gl;
        let mut keys: Vec<ProgramKey> = Vec::new();
        for instance in instances {
            let key = xr_instance_key(instance);
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        for group in groups {
            if !group.visible || group.count == 0 {
                continue;
            }
            let key = xr_group_key(group);
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        for key in keys {
            if let Err(error) = self
                .scene_programs
                .get_or_insert_with(key, |k| build_scene_program(gl, k))
            {
                console::error_1(&format!("XR program compile failed: {error}").into());
            }
        }
        let overlay_key = ProgramKey::new(ShadeModel::Basic)
            .with_shadow(false)
            .with_texture(false)
            .with_emissive(true);
        if let Err(error) = self
            .scene_programs
            .get_or_insert_with(overlay_key, |k| build_scene_program(gl, k))
        {
            console::error_1(&format!("XR overlay program compile failed: {error}").into());
        }

        gl.bind_framebuffer(Gl::FRAMEBUFFER, framebuffer);
        gl.enable(Gl::SCISSOR_TEST);
        gl.disable(Gl::BLEND);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        gl.depth_mask(true);
        gl.enable(Gl::CULL_FACE);
        gl.cull_face(Gl::BACK);
        gl.front_face(Gl::CCW);
        gl.color_mask(true, true, true, true);
        let clear = if transparent {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            self.clear_color
        };
        gl.clear_color(clear[0], clear[1], clear[2], clear[3]);

        let anchor_camera = frame.camera().unwrap_or_default();
        let (selected, hemisphere) = select_scene_lights(lights, &anchor_camera);
        let mut stats = XrStats::default();

        for eye in &frame.eyes {
            let viewport = eye.viewport.as_array();
            gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
            gl.scissor(viewport[0], viewport[1], viewport[2], viewport[3]);
            gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);

            let eye_camera = crate::xr::eye_camera(eye).unwrap_or(anchor_camera);
            let frustum = Frustum::from_view_projection(eye.projection * eye.view);
            let eye_position = Vec3::from(eye_camera.position);
            let mut blended: Vec<(f32, u8, u32)> = Vec::new();
            for (index, instance) in instances.iter().enumerate() {
                if !instance_is_transparent(instance, &self.textures) {
                    continue;
                }
                if instance.frustum_culled && !frustum.intersects_aabb(&instance.bounds()) {
                    stats.culled += 1;
                    continue;
                }
                blended.push((
                    eye_position.distance_squared(instance.bounds().center()),
                    0,
                    index as u32,
                ));
            }
            for (index, group) in groups.iter().enumerate() {
                if !group.visible
                    || group.count == 0
                    || !group_is_transparent(group, &self.textures)
                {
                    continue;
                }
                if group.frustum_culled && !frustum.intersects_aabb(&group.bounds()) {
                    stats.culled += 1;
                    continue;
                }
                blended.push((
                    eye_position.distance_squared(group.bounds().center()),
                    1,
                    index as u32,
                ));
            }
            blended.sort_by(|a, b| {
                b.0.total_cmp(&a.0)
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| a.2.cmp(&b.2))
            });

            let mut bound_key: Option<ProgramKey> = None;
            for instance in instances {
                // Blended instances are drawn after every opaque draw below.
                if instance_is_transparent(instance, &self.textures) {
                    continue;
                }
                if instance.frustum_culled && !frustum.intersects_aabb(&instance.bounds()) {
                    stats.culled += 1;
                    continue;
                }
                let key = xr_instance_key(instance);
                if bound_key != Some(key) {
                    let Some(program) = self.scene_programs.get(key) else {
                        continue;
                    };
                    gl.use_program(Some(&program.program));
                    set_mat4(gl, &program.u_view, &eye.view);
                    set_mat4(gl, &program.u_proj, &eye.projection);
                    set_lights(
                        gl,
                        program,
                        &selected,
                        hemisphere.as_ref(),
                        &eye_camera,
                        self.ambient,
                    );
                    // No IBL in the XR path: unbind the gate and avoid sampling
                    // cube maps that the normal scene pass may have left bound.
                    apply_environment(gl, program, None, false, 1.0);
                    // Base colour lives on unit 2, matching the desktop pass.
                    if let Some(loc) = &program.u_base_color_texture {
                        gl.uniform1i(Some(loc), 2);
                    }
                    bound_key = Some(key);
                }
                let Some(program) = self.scene_programs.get(key) else {
                    continue;
                };
                if draw_xr_instance(
                    gl,
                    program,
                    instance,
                    &self.scene_meshes,
                    &self.custom_meshes,
                    &self.textures,
                    self.default_texture.as_ref(),
                ) {
                    stats.draws += 1;
                    stats.instances += 1;
                }
            }

            // Opaque GPU-instanced groups: one draw call per group per eye.
            let mut group_bound: Option<ProgramKey> = None;
            for group in groups {
                if !group.visible
                    || group.count == 0
                    || group_is_transparent(group, &self.textures)
                {
                    continue;
                }
                if group.frustum_culled && !frustum.intersects_aabb(&group.bounds()) {
                    stats.culled += 1;
                    continue;
                }
                let key = xr_group_key(group);
                if group_bound != Some(key) {
                    let Some(program) = self.scene_programs.get(key) else {
                        continue;
                    };
                    gl.use_program(Some(&program.program));
                    set_mat4(gl, &program.u_view, &eye.view);
                    set_mat4(gl, &program.u_proj, &eye.projection);
                    set_lights(
                        gl,
                        program,
                        &selected,
                        hemisphere.as_ref(),
                        &eye_camera,
                        self.ambient,
                    );
                    apply_environment(gl, program, None, false, 1.0);
                    if let Some(loc) = &program.u_base_color_texture {
                        gl.uniform1i(Some(loc), 2);
                    }
                    group_bound = Some(key);
                }
                let Some(program) = self.scene_programs.get(key) else {
                    continue;
                };
                let Some(binding) = self.instanced.get(&group.id) else {
                    continue;
                };
                if let Some(usable) = draw_xr_instance_group(
                    gl,
                    program,
                    group,
                    binding,
                    &self.textures,
                    self.default_texture.as_ref(),
                ) {
                    stats.draws += 1;
                    stats.instances += usable;
                }
            }

            // Same back-to-front rule as the desktop pass: depth write off,
            // alpha blend on, then restore state for the controller overlays.
            if !blended.is_empty() {
                gl.enable(Gl::BLEND);
                gl.blend_equation(Gl::FUNC_ADD);
                gl.blend_func_separate(
                    Gl::SRC_ALPHA,
                    Gl::ONE_MINUS_SRC_ALPHA,
                    Gl::ONE,
                    Gl::ONE_MINUS_SRC_ALPHA,
                );
                gl.depth_mask(false);
                let mut blended_key: Option<ProgramKey> = None;
                for (_, kind, index) in &blended {
                    let (key, drawn) = if *kind == 0 {
                        let instance = &instances[*index as usize];
                        let key = xr_instance_key(instance);
                        if blended_key != Some(key) {
                            let Some(program) = self.scene_programs.get(key) else {
                                continue;
                            };
                            gl.use_program(Some(&program.program));
                            set_mat4(gl, &program.u_view, &eye.view);
                            set_mat4(gl, &program.u_proj, &eye.projection);
                            set_lights(
                                gl,
                                program,
                                &selected,
                                hemisphere.as_ref(),
                                &eye_camera,
                                self.ambient,
                            );
                            apply_environment(gl, program, None, false, 1.0);
                            if let Some(loc) = &program.u_base_color_texture {
                                gl.uniform1i(Some(loc), 2);
                            }
                            blended_key = Some(key);
                        }
                        let Some(program) = self.scene_programs.get(key) else {
                            continue;
                        };
                        (
                            key,
                            if draw_xr_instance(
                                gl,
                                program,
                                instance,
                                &self.scene_meshes,
                                &self.custom_meshes,
                                &self.textures,
                                self.default_texture.as_ref(),
                            ) {
                                Some(1)
                            } else {
                                None
                            },
                        )
                    } else {
                        let group = &groups[*index as usize];
                        let key = xr_group_key(group);
                        if blended_key != Some(key) {
                            let Some(program) = self.scene_programs.get(key) else {
                                continue;
                            };
                            gl.use_program(Some(&program.program));
                            set_mat4(gl, &program.u_view, &eye.view);
                            set_mat4(gl, &program.u_proj, &eye.projection);
                            set_lights(
                                gl,
                                program,
                                &selected,
                                hemisphere.as_ref(),
                                &eye_camera,
                                self.ambient,
                            );
                            apply_environment(gl, program, None, false, 1.0);
                            if let Some(loc) = &program.u_base_color_texture {
                                gl.uniform1i(Some(loc), 2);
                            }
                            blended_key = Some(key);
                        }
                        let Some(program) = self.scene_programs.get(key) else {
                            continue;
                        };
                        let Some(binding) = self.instanced.get(&group.id) else {
                            continue;
                        };
                        (
                            key,
                            draw_xr_instance_group(
                                gl,
                                program,
                                group,
                                binding,
                                &self.textures,
                                self.default_texture.as_ref(),
                            ),
                        )
                    };
                    let _ = key;
                    if let Some(usable) = drawn {
                        stats.draws += 1;
                        stats.instances += usable;
                        stats.transparent += 1;
                    }
                }
                gl.depth_mask(true);
                gl.disable(Gl::BLEND);
            }

            if let Some(program) = self.scene_programs.get(overlay_key) {
                gl.use_program(Some(&program.program));
                set_mat4(gl, &program.u_view, &eye.view);
                set_mat4(gl, &program.u_proj, &eye.projection);
                apply_environment(gl, program, None, false, 1.0);
                for controller in &frame.controllers {
                    for overlay in crate::xr::controller_overlays(controller) {
                        draw_xr_overlay(gl, &self.scene_meshes, &self.custom_meshes, program, &overlay);
                        stats.draws += 1;
                        stats.instances += 1;
                    }
                }
                if let Some(reticle) = reticle {
                    for overlay in crate::xr::reticle_overlays(reticle) {
                        draw_xr_overlay(gl, &self.scene_meshes, &self.custom_meshes, program, &overlay);
                        stats.draws += 1;
                        stats.instances += 1;
                    }
                }
            }

            stats.eyes += 1;
        }

        // Restore the default target and a canvas-sized viewport. The XR
        // framebuffer itself stays owned by the browser.
        gl.disable(Gl::SCISSOR_TEST);
        gl.bind_vertex_array(None);
        gl.use_program(None);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.clear_color(
            self.clear_color[0],
            self.clear_color[1],
            self.clear_color[2],
            self.clear_color[3],
        );
        gl.viewport(
            0,
            0,
            gl.drawing_buffer_width().max(1),
            gl.drawing_buffer_height().max(1),
        );
        stats
    }

    /// Return the context to its pre-XR canvas state (called on session end).
    pub fn finish_xr(&self) {
        let gl = &self.gl;
        gl.disable(Gl::SCISSOR_TEST);
        gl.bind_vertex_array(None);
        gl.use_program(None);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.clear_color(
            self.clear_color[0],
            self.clear_color[1],
            self.clear_color[2],
            self.clear_color[3],
        );
        gl.viewport(
            0,
            0,
            gl.drawing_buffer_width().max(1),
            gl.drawing_buffer_height().max(1),
        );
    }

    /// Whether `EXT_disjoint_timer_query_webgl2` is usable on this context.
    pub fn gpu_timer_supported(&self) -> bool {
        self.gpu_timer.supported
    }

    /// Last completed GPU frame time in milliseconds (`None` until a result
    /// arrives, and permanently `None` when unsupported).
    pub fn gpu_frame_time_ms(&self) -> Option<f64> {
        self.gpu_timer.last_ms()
    }

    /// How many results were discarded as disjoint (P3-8 diagnostics).
    pub fn gpu_timer_disjoint_count(&self) -> u32 {
        self.gpu_timer.disjoint_count
    }

    /// Execute the frame as a backend-neutral graph (P4-1).
    ///
    /// The world stage is one compound node (shadows + depth prepass + geometry
    /// + particles); the graph orders/validates the resolve, SSAO, bloom, post
    /// and FXAA passes around it. WebGPU can consume the same descriptions.
    fn render_scene_pass(
        &mut self,
        instances: &[SceneInstance],
        groups: &[SceneInstanceGroup],
        lights: &[SceneLight],
        camera: &SceneCamera,
        scene_revision: u64,
        delta_secs: f32,
    ) -> SceneStats {
        self.sync_filter_resource();
        let graph = self.build_frame_graph();
        let order = match graph.validate() {
            Ok(plan) => plan.order().to_vec(),
            Err(error) => {
                console::error_1(&format!("frame graph validation failed: {error}").into());
                graph.declaration_order()
            }
        };
        self.last_graph_passes = order
            .iter()
            .filter_map(|id| graph.pass(*id).map(|pass| pass.name.clone()))
            .collect::<Vec<_>>()
            .join(",");

        let mut world: Option<WorldStageOutput> = None;
        for pass in order {
            let Some(node) = graph.pass(pass) else {
                continue;
            };
            match node.tag {
                PASS_WORLD => {
                    let output =
                        self.render_world_stage(
                            instances,
                            groups,
                            lights,
                            camera,
                            scene_revision,
                            delta_secs,
                        );
                    if !output.rendered {
                        self.last_state_stats = output.state;
                        return output.stats;
                    }
                    world = Some(output);
                }
                PASS_RESOLVE => self.resolve_scene_target(),
                PASS_SSAO => {
                    if let Some(output) = &world {
                        if let Some(depth) = &self.post_depth {
                            self.render_ssao(
                                &output.proj,
                                &depth.tex,
                                camera.near,
                                camera.far,
                            );
                        }
                    }
                }
                PASS_BLOOM => {
                    if let Some(target) = &self.scene_target {
                        self.render_bloom(&target.color_tex);
                    }
                }
                PASS_POST => self.render_post_stage(camera.near, camera.far),
                PASS_FXAA => self.render_fxaa_stage(),
                PASS_FILTER => self.render_filter_stage(),
                _ => {}
            }
        }

        let output = world.expect("frame graph must contain the world pass");
        self.last_state_stats = output.state;
        output.stats
    }

    /// Build the current frame graph from the enabled effects and resources.
    fn build_frame_graph(&self) -> RenderGraph {
        let mut graph = RenderGraph::new();
        let surface = graph.add_surface("surface");
        let has_target = self.scene_target.is_some();
        let msaa = self
            .scene_target
            .as_ref()
            .map(|target| target.ms_fbo.is_some())
            .unwrap_or(false);
        let sampled_colour = TextureUsage::COLOR_ATTACHMENT.union(TextureUsage::SAMPLED);
        let width = self.width.max(1);
        let height = self.height.max(1);

        let scene_colour = has_target.then(|| {
            graph.add_texture(TextureDesc::new(
                "scene_color",
                width,
                height,
                TextureFormat::Rgba8,
                sampled_colour,
            ))
        });
        let scene_msaa = (has_target && msaa).then(|| {
            graph.add_texture(TextureDesc::new(
                "scene_msaa",
                width,
                height,
                TextureFormat::Rgba8,
                sampled_colour,
            ))
        });
        let scene_depth = has_target.then(|| {
            graph.add_texture(TextureDesc::new(
                "scene_depth",
                width,
                height,
                TextureFormat::Depth24,
                TextureUsage::DEPTH_ATTACHMENT,
            ))
        });
        let post_depth = self
            .depth_effects_enabled()
            .then_some(self.post_depth.as_ref())
            .flatten()
            .map(|depth| {
                graph.add_texture(TextureDesc::new(
                    "post_depth",
                    depth.width,
                    depth.height,
                    TextureFormat::Depth24,
                    TextureUsage::DEPTH_ATTACHMENT.union(TextureUsage::SAMPLED),
                ))
            });
        let ssao = (self.ssao_enabled && self.ssao_strength > 0.0)
            .then_some(self.ssao.as_ref())
            .flatten()
            .map(|ssao| {
                graph.add_texture(TextureDesc::new(
                    "ssao",
                    ssao.ao_width,
                    ssao.ao_height,
                    TextureFormat::Rgba8,
                    sampled_colour,
                ))
            });
        let bloom = self
            .bloom_enabled
            .then_some(self.bloom.as_ref())
            .flatten()
            .map(|bloom| {
                graph.add_texture(TextureDesc::new(
                    "bloom",
                    bloom.width,
                    bloom.height,
                    TextureFormat::Rgba8,
                    sampled_colour,
                ))
            });
        let fxaa = self.fxaa_enabled && self.fxaa.is_some() && has_target;
        let filter = self.filter_active() && has_target;
        let post_output = (fxaa || filter).then(|| {
            graph.add_texture(TextureDesc::new(
                "post_output",
                width,
                height,
                TextureFormat::Rgba8,
                sampled_colour,
            ))
        });
        let filter_output = (fxaa && filter).then(|| {
            graph.add_texture(TextureDesc::new(
                "filter_output",
                width,
                height,
                TextureFormat::Rgba8,
                sampled_colour,
            ))
        });

        let world = graph.add_pass("World", PASS_WORLD);
        let world_colour = scene_msaa.or(scene_colour).unwrap_or(surface);
        graph
            .add_color(
                world,
                world_colour,
                LoadOp::Clear([0.0, 0.0, 0.0, 1.0]),
                StoreOp::Store,
            )
            .unwrap_or(());
        if let Some(depth) = scene_depth {
            graph
                .set_depth(world, depth, LoadOp::Clear([1.0; 4]), StoreOp::Store)
                .unwrap_or(());
        }
        if let Some(depth) = post_depth {
            graph.write(world, depth).unwrap_or(());
        }

        if let (Some(msaa), Some(colour)) = (scene_msaa, scene_colour) {
            let resolve = graph.add_pass("Resolve", PASS_RESOLVE);
            graph.read(resolve, msaa).unwrap_or(());
            graph.write(resolve, colour).unwrap_or(());
        }

        if let (Some(depth), Some(ssao)) = (post_depth, ssao) {
            let pass = graph.add_pass("SSAO", PASS_SSAO);
            graph.read(pass, depth).unwrap_or(());
            graph.write(pass, ssao).unwrap_or(());
        }

        if let (Some(colour), Some(bloom)) = (scene_colour, bloom) {
            let pass = graph.add_pass("Bloom", PASS_BLOOM);
            graph.read(pass, colour).unwrap_or(());
            graph.write(pass, bloom).unwrap_or(());
        }

        if let Some(colour) = scene_colour {
            let post = graph.add_pass("Post", PASS_POST);
            graph.read(post, colour).unwrap_or(());
            if self.dof_enabled || self.outline_enabled {
                if let Some(depth) = post_depth {
                    graph.read(post, depth).unwrap_or(());
                }
            }
            if let Some(ssao) = ssao {
                graph.read(post, ssao).unwrap_or(());
            }
            if let Some(bloom) = bloom {
                graph.read(post, bloom).unwrap_or(());
            }
            let output = post_output.unwrap_or(surface);
            graph
                .add_color(post, output, LoadOp::DontCare, StoreOp::Store)
                .unwrap_or(());
        }

        if let (Some(ldr), true) = (post_output, fxaa) {
            let pass = graph.add_pass("FXAA", PASS_FXAA);
            graph.read(pass, ldr).unwrap_or(());
            let output = filter_output.unwrap_or(surface);
            graph
                .add_color(pass, output, LoadOp::DontCare, StoreOp::Store)
                .unwrap_or(());
        }

        if filter {
            if let Some(ldr) = if fxaa { filter_output } else { post_output } {
                let pass = graph.add_pass("Filter", PASS_FILTER);
                graph.read(pass, ldr).unwrap_or(());
                graph
                    .add_color(pass, surface, LoadOp::DontCare, StoreOp::Store)
                    .unwrap_or(());
            }
        }

        graph
    }

    fn render_world_stage(
        &mut self,
        instances: &[SceneInstance],
        groups: &[SceneInstanceGroup],
        lights: &[SceneLight],
        camera: &SceneCamera,
        scene_revision: u64,
        delta_secs: f32,
    ) -> WorldStageOutput {
        // GPU state for groups that disappeared (remove_object / clear_scene)
        // must not outlive them. Runs before `gl` borrows `self`.
        self.prune_instanced_bindings(groups);
        self.instance_upload_bytes = 0;

        // Instance groups opt into shadow casting. Build the extra depth-only
        // program lazily and make sure their VAOs/instance buffers exist before
        // the shadow pass reads them.
        let has_shadow_groups = groups.iter().any(|group| {
            group.visible
                && group.count > 0
                && group.cast_shadows
                && !group_is_transparent(group, &self.textures)
        });
        if self.shadows_enabled && has_shadow_groups {
            if self.instanced_shadow_program.is_none() {
                match build_instanced_shadow_program(&self.gl) {
                    Ok(program) => self.instanced_shadow_program = Some(program),
                    Err(error) => {
                        console::error_1(
                            &format!("instanced shadow program compile failed: {error}").into(),
                        );
                    }
                }
            }
            for group in groups {
                if !group.visible || group.count == 0 || !group.cast_shadows {
                    continue;
                }
                match sync_instanced_binding(
                    &mut self.instanced,
                    &self.scene_meshes,
                    &self.custom_meshes,
                    &self.gl,
                    group,
                ) {
                    Ok((_, _, bytes)) => self.instance_upload_bytes += bytes,
                    Err(error) => {
                        console::error_1(
                            &format!("instanced shadow skipped for '{}': {error}", group.name)
                                .into(),
                        );
                    }
                }
            }
        }

        // P3-4: one switch for the whole pass; P3-7: state counters start fresh.
        let culling = self.frustum_culling;
        let mut state = StateStats::default();
        self.last_state_stats = StateStats::default();

        let gl = &self.gl;
        let mut stats = SceneStats::default();
        let (view, proj) = camera.view_projection(self.width, self.height);
        let frustum = Frustum::from_view_projection(proj * view);

        let environment = self.environment.as_ref();
        let environment_enabled = self.environment_enabled;
        let environment_intensity = self.environment_intensity;
        let environment_background = self.environment_background;

        if instances.is_empty()
            && groups.is_empty()
            && !(self.environment_background && self.environment.is_some())
        {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
            gl.viewport(0, 0, self.width as i32, self.height as i32);
            gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
            gl.bind_vertex_array(None);
            return WorldStageOutput {
                stats,
                state,
                proj,
                rendered: false,
            };
        }

        // P1-D5 / P3-12: the shader's eight light slots and the shadow-slot
        // table must agree, so both are derived from the same selection.
        let (selected_lights, hemisphere) = select_scene_lights(lights, camera);
        let bounds = scene_bounds(instances);
        let aspect = self.width as f32 / self.height.max(1) as f32;
        // Instance-group transforms/visibility/version affect the depth maps
        // now that groups can opt into shadow casting.
        let group_signature = groups.iter().fold(0u64, |hash, group| {
            let mut h = hash
                .wrapping_mul(1_099_511_628_211)
                .wrapping_add(group.id as u64)
                .wrapping_mul(31)
                .wrapping_add(group.version as u64)
                .wrapping_mul(31)
                .wrapping_add(group.count as u64)
                .wrapping_add((group.visible as u64) << 1)
                .wrapping_add((group.cast_shadows as u64) << 2);
            for value in group.model.to_cols_array() {
                h = h
                    .wrapping_mul(1_099_511_628_211)
                    .wrapping_add(value.to_bits() as u64);
            }
            h
        });

        // Shadow-map reuse: only camera, lights, casters (scene revision) and
        // shadow settings affect the depth views. When none changed, keep the
        // previous maps and skip every shadow draw; the main pass still binds
        // the same textures and matrices.
        let update_shadows = !self.shadow_cache_valid
            || self.shadow_cache_revision != scene_revision
            || self.shadow_cache_camera != *camera
            || self.shadow_cache_lights.as_slice() != selected_lights.as_slice()
            || self.shadow_cache_cascades != self.shadow_cascades
            || self.shadow_cache_distance != self.shadow_distance
            || self.shadow_cache_aspect != aspect
            || self.shadow_cache_groups != group_signature
            || self.shadow_cache_textures != self.textures_revision
            || self.shadow_cache_enabled != self.shadows_enabled;
        let mut rendered_shadow_views = false;

        // Directional light drives the directional shadow map; without one
        // the pass is skipped.
        let shadow_light = if self.shadows_enabled {
            selected_lights
                .iter()
                .find(|l| l.kind == SceneLightKind::Directional)
                .copied()
        } else {
            None
        };

        let cascade = match (&shadow_light, &self.cascade_map) {
            (Some(light), Some(map)) => {
                let cascades = cascade_shadow_matrices(
                    camera,
                    aspect,
                    Vec3::from(light.direction),
                    self.shadow_cascades,
                    self.shadow_distance,
                    map.tile,
                );
                let views: Vec<(u32, Mat4)> = cascades
                    .matrices
                    .iter()
                    .take(cascades.count as usize)
                    .enumerate()
                    .map(|(index, matrix)| (index as u32, *matrix))
                    .collect();
                if update_shadows {
                    Self::render_shadow_views(
                        gl,
                        &self.shadow_program,
                        self.instanced_shadow_program.as_ref(),
                        &self.scene_meshes,
                        &self.custom_meshes,
                        instances,
                        groups,
                        &self.textures,
                        self.default_texture.as_ref(),
                        &self.instanced,
                        &views,
                        &ShadowRenderTarget {
                            fbo: &map.fbo,
                            width: map.width,
                            height: map.height,
                            tile: map.tile,
                            columns: CASCADE_GRID_COLUMNS,
                        },
                    );
                    rendered_shadow_views = true;
                }
                Some(cascades)
            }
            _ => None,
        };

        // P3-12: one point and one spot caster — the nearest selected light of
        // each kind. Point lights render six cube faces into tiles 0-5; the
        // spot light renders one perspective view into tile 6.
        let mut light_shadows = LightShadowSlots {
            directional: cascade.is_some(),
            cascades: cascade,
            ..Default::default()
        };
        if self.shadows_enabled {
            let mut views: Vec<(u32, Mat4)> = Vec::new();
            let (point_index, spot_index) = punctual_shadow_indices(&selected_lights);
            if let Some(index) = point_index {
                let light = &selected_lights[index];
                let position = Vec3::from(light.position);
                let (near, far) = punctual_shadow_near_far(position, bounds, light.range);
                let faces = point_shadow_view_projections(position, near, far);
                light_shadows.modes[index] = 2;
                light_shadows.tiles[index] = POINT_SHADOW_TILE_BASE as i32;
                light_shadows.point_faces = faces;
                for (face, matrix) in faces.iter().enumerate() {
                    views.push((POINT_SHADOW_TILE_BASE + face as u32, *matrix));
                }
            }
            if let Some(index) = spot_index {
                let light = &selected_lights[index];
                let position = Vec3::from(light.position);
                let direction = Vec3::from(light.direction);
                let (near, far) = punctual_shadow_near_far(position, bounds, light.range);
                let outer = light.outer_cos.clamp(-1.0, 1.0).acos();
                let matrix = spot_shadow_view_projection(position, direction, outer, near, far);
                light_shadows.modes[index] = 1;
                light_shadows.tiles[index] = SPOT_SHADOW_TILE as i32;
                light_shadows.spot_matrix = matrix;
                views.push((SPOT_SHADOW_TILE, matrix));
            }
            match &self.shadow_atlas {
                Some(atlas) if !views.is_empty() => {
                    if update_shadows {
                        Self::render_shadow_views(
                            gl,
                            &self.shadow_program,
                            self.instanced_shadow_program.as_ref(),
                            &self.scene_meshes,
                            &self.custom_meshes,
                            instances,
                            groups,
                            &self.textures,
                            self.default_texture.as_ref(),
                            &self.instanced,
                            &views,
                            &ShadowRenderTarget {
                                fbo: &atlas.fbo,
                                width: atlas.width,
                                height: atlas.height,
                                tile: atlas.tile,
                                columns: SHADOW_ATLAS_COLUMNS,
                            },
                        );
                        rendered_shadow_views = true;
                    }
                }
                Some(_) => {}
                None => {
                    // No atlas: keep the directional cascades (they have
                    // their own map) but clear every punctual slot so
                    // nothing samples an unbound texture unit.
                    light_shadows.modes = [0; MAX_SCENE_LIGHTS];
                    light_shadows.tiles = [0; MAX_SCENE_LIGHTS];
                }
            }
        }

        self.shadow_cache_valid = true;
        self.shadow_cache_revision = scene_revision;
        self.shadow_cache_camera = *camera;
        self.shadow_cache_lights.clear();
        self.shadow_cache_lights.extend_from_slice(&selected_lights);
        self.shadow_cache_cascades = self.shadow_cascades;
        self.shadow_cache_distance = self.shadow_distance;
        self.shadow_cache_aspect = aspect;
        self.shadow_cache_groups = group_signature;
        self.shadow_cache_textures = self.textures_revision;
        self.shadow_cache_enabled = self.shadows_enabled;
        if rendered_shadow_views {
            self.shadow_updates = self.shadow_updates.wrapping_add(1);
        }

        // Every scene program carries the shadow block; whether it runs is
        // decided by `u_dir_shadow_enabled` / `u_light_shadow`, not by the
        // program key. Folding the old `s0`/`s1` split removed 16 duplicate
        // GLSL sources (~131 KB of embedded WASM).

        // Pass 1: make sure every *visible* variant is compiled. Doing this
        // up front keeps the draw loop free of `&mut` borrows of the cache
        // (and therefore free of mid-frame reallocation surprises).
        //
        // Every visible instance goes through `get_or_insert_with` rather
        // than a `contains` pre-check, so hits and misses both count real
        // requests — that is what `shader_cache_stats()` reports.
        for instance in instances {
            if culling && instance.frustum_culled && !frustum.intersects_aabb(&instance.bounds()) {
                continue;
            }
            let key = instance.material.with_shadow(true);
            if let Err(error) = self
                .scene_programs
                .get_or_insert_with(key, |k| build_scene_program(gl, k))
            {
                console::error_1(&format!("scene program compile failed: {error}").into());
                break;
            }
        }

        // …and the instanced variants too, for the same reason.
        for group in groups {
            if !group.visible || group.count == 0 {
                continue;
            }
            if culling && group.frustum_culled && !frustum.intersects_aabb(&group.bounds()) {
                continue;
            }
            let key = group
                .material
                .with_shadow(true)
                .with_instanced(true);
            if let Err(error) = self
                .scene_programs
                .get_or_insert_with(key, |k| build_scene_program(gl, k))
            {
                console::error_1(&format!("instanced program compile failed: {error}").into());
                break;
            }
        }

        // P3-14/P3-15: single-sample camera depth for SSAO, DOF and outline. The
        // colour pass below keeps its MSAA target; the prepass is independent.
        if self.depth_effects_enabled() {
            if let Some(depth) = &self.post_depth {
                Self::render_depth_prepass(
                    gl,
                    &self.shadow_program,
                    &self.scene_meshes,
                    &self.custom_meshes,
                    instances,
                    &self.textures,
                    self.default_texture.as_ref(),
                    &DepthPrepassCtx {
                        view_proj: proj * view,
                        culling,
                        frustum: &frustum,
                        target: depth,
                    },
                );
            }
        }

        // P3-17: advance the GPU particle state before the scene target is bound.
        if self.particles_enabled {
            if let Some(system) = self.particles.as_mut() {
                Self::update_particles(
                    gl,
                    system,
                    delta_secs,
                    self.particle_emitter,
                    self.particle_physics,
                );
            }
        }

        // Bind the offscreen target (P1-D6); fall back to the canvas when
        // the driver could not give us one.
        let target_width;
        let target_height;
        match &self.scene_target {
            Some(target) => {
                gl.bind_framebuffer(
                    Gl::FRAMEBUFFER,
                    Some(&target.ms_fbo.as_ref().unwrap_or(&target.resolve_fbo)),
                );
                target_width = target.width;
                target_height = target.height;
            }
            None => {
                gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
                target_width = self.width;
                target_height = self.height;
            }
        }
        gl.viewport(0, 0, target_width as i32, target_height as i32);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);

        // P3-10: sky first, so geometry depth-tests against it but the sky
        // itself never occludes anything.
        if environment_background {
            if let Some(environment) = environment {
                draw_environment_background(
                    gl,
                    environment,
                    &(proj * view).inverse(),
                    environment_intensity,
                );
                state.draws += 1;
            }
        }

        // Pass 2: draw. Every variant is present, so plain lookups suffice.
        let ambient = self.ambient;
        let mut bound_mesh: Option<SceneMesh> = None;
        let mut bound_key: Option<ProgramKey> = None;
        let mut active: Option<&SceneProgram> = None;

        for instance in instances {
            if culling && instance.frustum_culled && !frustum.intersects_aabb(&instance.bounds()) {
                stats.culled += 1;
                continue;
            }
            // Transparent instances are drawn after every opaque draw so the
            // blend sees the finished depth buffer. Texture alpha can also make
            // a textured material transparent.
            if instance_is_transparent(instance, &self.textures) {
                continue;
            }

            let key = instance.material.with_shadow(true);
            if bound_key != Some(key) {
                let Some(program) = self.scene_programs.get(key) else {
                    continue; // compile failed above; skip rather than crash
                };
                active = Some(program);
                bound_key = Some(key);
                state.program_switches += 1;
                setup_scene_program(
                    gl,
                    program,
                    &SceneProgramResources {
                        view: &view,
                        proj: &proj,
                        lights: &selected_lights,
                        hemisphere: hemisphere.as_ref(),
                        camera,
                        ambient,
                        shadow_slots: &light_shadows,
                        shadow_blend: self.shadow_blend,
                        cascade_map: self.cascade_map.as_ref(),
                        shadow_atlas: self.shadow_atlas.as_ref(),
                        environment,
                        environment_enabled,
                        environment_intensity,
                    },
                );
                bound_mesh = None; // VAO must be re-bound after a program switch
            }
            let Some(program) = active else { continue };

            // Textured variants bind their slot (or the white fallback) per
            // instance; the sampler uniform itself is set once per program.
            if bind_scene_texture(
                gl,
                program,
                instance.texture,
                &self.textures,
                self.default_texture.as_ref(),
            ) {
                state.texture_binds += 1;
            }
            state.texture_binds += bind_scene_material_maps(
                gl,
                program,
                &instance.maps,
                &self.textures,
                self.default_texture.as_ref(),
            );

            if bound_mesh != Some(instance.mesh) {
                let Some((vao, _)) = mesh_binding(&self.scene_meshes, &self.custom_meshes, instance.mesh)
                else {
                    continue; // slot removed mid-frame
                };
                gl.bind_vertex_array(Some(vao));
                bound_mesh = Some(instance.mesh);
                state.mesh_switches += 1;
            }
            let Some((_, index_count)) =
                mesh_binding(&self.scene_meshes, &self.custom_meshes, instance.mesh)
            else {
                continue;
            };
            let model = instance.model_matrix();
            set_scene_draw_uniforms(
                gl,
                program,
                &model,
                &instance.color,
                &instance.material_params,
                instance.alpha_cutoff,
                &instance.uv_transform,
                &instance.uv_rotation,
                &instance.emissive,
                &instance.maps,
                instance.texture,
                mesh_has_tangent(&self.scene_meshes, &self.custom_meshes, instance.mesh),
            );
            if instance.double_sided {
                gl.disable(Gl::CULL_FACE);
            }
            gl.draw_elements_with_i32(Gl::TRIANGLES, index_count, Gl::UNSIGNED_INT, 0);
            if instance.double_sided {
                gl.enable(Gl::CULL_FACE);
            }
            stats.drawn += 1;
            stats.instances += 1;
            state.draws += 1;
        }

        // Pass 3: GPU-instanced groups (P3-1) — one draw call per group, no
        // matter how many instances it holds.
        for group in groups {
            if !group.visible || group.count == 0 {
                continue;
            }
            if group.frustum_culled && !frustum.intersects_aabb(&group.bounds()) {
                stats.culled += 1;
                continue;
            }
            // Blended groups run in their own sorted pass below.
            if group_is_transparent(group, &self.textures) {
                continue;
            }

            let key = group
                .material
                .with_shadow(true)
                .with_instanced(true);
            if bound_key != Some(key) {
                let Some(program) = self.scene_programs.get(key) else {
                    continue; // compile failed above; skip rather than crash
                };
                active = Some(program);
                bound_key = Some(key);
                state.program_switches += 1;
                setup_scene_program(
                    gl,
                    program,
                    &SceneProgramResources {
                        view: &view,
                        proj: &proj,
                        lights: &selected_lights,
                        hemisphere: hemisphere.as_ref(),
                        camera,
                        ambient,
                        shadow_slots: &light_shadows,
                        shadow_blend: self.shadow_blend,
                        cascade_map: self.cascade_map.as_ref(),
                        shadow_atlas: self.shadow_atlas.as_ref(),
                        environment,
                        environment_enabled,
                        environment_intensity,
                    },
                );
                // Note: no `bound_mesh` reset here — the instanced pass binds
                // its own VAO on every draw and runs after the regular pass.
            }
            let Some(program) = active else { continue };

            if bind_scene_texture(
                gl,
                program,
                group.texture,
                &self.textures,
                self.default_texture.as_ref(),
            ) {
                state.texture_binds += 1;
            }
            state.texture_binds += bind_scene_material_maps(
                gl,
                program,
                &group.maps,
                &self.textures,
                self.default_texture.as_ref(),
            );

            // Create / refresh / upload the instance buffers on demand. The
            // explicit field accesses keep the borrow disjoint from `active`.
            let synced = sync_instanced_binding(
                &mut self.instanced,
                &self.scene_meshes,
                &self.custom_meshes,
                gl,
                group,
            );
            let (binding, usable, uploaded) = match synced {
                Ok(result) => result,
                Err(error) => {
                    console::error_1(
                        &format!("instanced draw skipped for '{}': {error}", group.name).into(),
                    );
                    continue;
                }
            };
            self.instance_upload_bytes += uploaded;

            set_scene_draw_uniforms(
                gl,
                program,
                &group.model,
                &group.color,
                &group.material_params,
                group.alpha_cutoff,
                &group.uv_transform,
                &group.uv_rotation,
                &group.emissive,
                &group.maps,
                group.texture,
                mesh_has_tangent(&self.scene_meshes, &self.custom_meshes, group.mesh),
            );

            gl.bind_vertex_array(Some(&binding.vao));
            state.mesh_switches += 1;
            if group.double_sided {
                gl.disable(Gl::CULL_FACE);
            }
            gl.draw_elements_instanced_with_i32(
                Gl::TRIANGLES,
                binding.index_count,
                Gl::UNSIGNED_INT,
                0,
                usable as i32,
            );
            if group.double_sided {
                gl.enable(Gl::CULL_FACE);
            }
            stats.drawn += 1;
            stats.instances += usable;
            state.draws += 1;
        }

        // Pass 4: blended geometry, back-to-front. Depth testing stays on so
        // opaque geometry still occludes it, but depth writes are off so the
        // sorted layers composite instead of fighting for the depth buffer.
        let mut blended_instances: Vec<(f32, u32)> = instances
            .iter()
            .enumerate()
            .filter(|(_, instance)| {
                instance_is_transparent(instance, &self.textures)
                    && !(culling
                        && instance.frustum_culled
                        && !frustum.intersects_aabb(&instance.bounds()))
            })
            .map(|(index, instance)| {
                (
                    Vec3::from(camera.position).distance_squared(instance.bounds().center()),
                    index as u32,
                )
            })
            .collect();
        let mut blended_groups: Vec<(f32, u32)> = groups
            .iter()
            .enumerate()
            .filter(|(_, group)| {
                group.visible
                    && group.count > 0
                    && group_is_transparent(group, &self.textures)
                    && !(group.frustum_culled && !frustum.intersects_aabb(&group.bounds()))
            })
            .map(|(index, group)| {
                (
                    Vec3::from(camera.position).distance_squared(group.bounds().center()),
                    index as u32,
                )
            })
            .collect();

        if !blended_instances.is_empty() || !blended_groups.is_empty() {
            sort_transparent_instances(&mut blended_instances);
            sort_transparent_instances(&mut blended_groups);
            gl.enable(Gl::BLEND);
            gl.blend_equation(Gl::FUNC_ADD);
            gl.blend_func_separate(
                Gl::SRC_ALPHA,
                Gl::ONE_MINUS_SRC_ALPHA,
                Gl::ONE,
                Gl::ONE_MINUS_SRC_ALPHA,
            );
            gl.depth_mask(false);

            let mut blended_key: Option<ProgramKey> = None;
            for (_, index) in &blended_instances {
                let instance = &instances[*index as usize];
                let key = instance.material.with_shadow(true);
                if blended_key != Some(key) {
                    let Some(program) = self.scene_programs.get(key) else {
                        continue;
                    };
                    setup_scene_program(
                        gl,
                        program,
                        &SceneProgramResources {
                            view: &view,
                            proj: &proj,
                            lights: &selected_lights,
                            hemisphere: hemisphere.as_ref(),
                            camera,
                            ambient,
                            shadow_slots: &light_shadows,
                            shadow_blend: self.shadow_blend,
                            cascade_map: self.cascade_map.as_ref(),
                            shadow_atlas: self.shadow_atlas.as_ref(),
                            environment,
                            environment_enabled,
                            environment_intensity,
                        },
                    );
                    blended_key = Some(key);
                    state.program_switches += 1;
                }
                let Some(program) = self.scene_programs.get(key) else {
                    continue;
                };
                if bind_scene_texture(
                    gl,
                    program,
                    instance.texture,
                    &self.textures,
                    self.default_texture.as_ref(),
                ) {
                    state.texture_binds += 1;
                }
                state.texture_binds += bind_scene_material_maps(
                    gl,
                    program,
                    &instance.maps,
                    &self.textures,
                    self.default_texture.as_ref(),
                );
                let Some((vao, index_count)) =
                    mesh_binding(&self.scene_meshes, &self.custom_meshes, instance.mesh)
                else {
                    continue;
                };
                gl.bind_vertex_array(Some(vao));
                state.mesh_switches += 1;
                let model = instance.model_matrix();
                set_scene_draw_uniforms(
                    gl,
                    program,
                    &model,
                    &instance.color,
                    &instance.material_params,
                    instance.alpha_cutoff,
                    &instance.uv_transform,
                    &instance.uv_rotation,
                    &instance.emissive,
                    &instance.maps,
                    instance.texture,
                    mesh_has_tangent(&self.scene_meshes, &self.custom_meshes, instance.mesh),
                );
                if instance.double_sided {
                    gl.disable(Gl::CULL_FACE);
                }

                // Opt-in per-view triangle sorting for transparent self-overlap.
                // The sorted indices replace the authored EBO for this draw
                // only; the VAO's own element buffer is restored afterwards.
                let mut drew_sorted = false;
                if instance.triangle_sort {
                    let deformed = mesh_is_deformed(&self.custom_meshes, instance.mesh);
                    let order = if deformed {
                        None
                    } else {
                        mesh_data_for(&self.scene_meshes, &self.custom_meshes, instance.mesh)
                            .and_then(|data| triangle_order(data, &model, &view))
                    };
                    match order {
                        Some(indices) => {
                            if let Some(buffer) =
                                ensure_sorted_index(gl, &mut self.sorted_index, indices.len())
                            {
                                gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&buffer));
                                gl.buffer_sub_data_with_i32_and_u8_array(
                                    Gl::ELEMENT_ARRAY_BUFFER,
                                    0,
                                    u32_bytes(&indices),
                                );
                                gl.draw_elements_with_i32(
                                    Gl::TRIANGLES,
                                    indices.len() as i32,
                                    Gl::UNSIGNED_INT,
                                    0,
                                );
                                if let Some(uploaded) = mesh_uploaded(
                                    &self.scene_meshes,
                                    &self.custom_meshes,
                                    instance.mesh,
                                ) {
                                    gl.bind_buffer(
                                        Gl::ELEMENT_ARRAY_BUFFER,
                                        Some(&uploaded.ebo),
                                    );
                                }
                                state.triangle_sorts += 1;
                                drew_sorted = true;
                            } else {
                                state.triangle_sort_skips += 1;
                            }
                        }
                        None => state.triangle_sort_skips += 1,
                    }
                }
                if !drew_sorted {
                    gl.draw_elements_with_i32(
                        Gl::TRIANGLES,
                        index_count,
                        Gl::UNSIGNED_INT,
                        0,
                    );
                }
                if instance.double_sided {
                    gl.enable(Gl::CULL_FACE);
                }
                stats.drawn += 1;
                stats.instances += 1;
                stats.transparent += 1;
                state.draws += 1;
            }

            for (_, index) in &blended_groups {
                let group = &groups[*index as usize];
                let key = group
                    .material
                    .with_shadow(true)
                    .with_instanced(true);
                if blended_key != Some(key) {
                    let Some(program) = self.scene_programs.get(key) else {
                        continue;
                    };
                    setup_scene_program(
                        gl,
                        program,
                        &SceneProgramResources {
                            view: &view,
                            proj: &proj,
                            lights: &selected_lights,
                            hemisphere: hemisphere.as_ref(),
                            camera,
                            ambient,
                            shadow_slots: &light_shadows,
                            shadow_blend: self.shadow_blend,
                            cascade_map: self.cascade_map.as_ref(),
                            shadow_atlas: self.shadow_atlas.as_ref(),
                            environment,
                            environment_enabled,
                            environment_intensity,
                        },
                    );
                    blended_key = Some(key);
                    state.program_switches += 1;
                }
                let Some(program) = self.scene_programs.get(key) else {
                    continue;
                };
                if bind_scene_texture(
                    gl,
                    program,
                    group.texture,
                    &self.textures,
                    self.default_texture.as_ref(),
                ) {
                    state.texture_binds += 1;
                }
                state.texture_binds += bind_scene_material_maps(
                    gl,
                    program,
                    &group.maps,
                    &self.textures,
                    self.default_texture.as_ref(),
                );
                let synced = sync_instanced_binding(
                    &mut self.instanced,
                    &self.scene_meshes,
                    &self.custom_meshes,
                    gl,
                    group,
                );
                let (binding, usable, uploaded) = match synced {
                    Ok(result) => result,
                    Err(error) => {
                        console::error_1(
                            &format!(
                                "blended instanced draw skipped for '{}': {error}",
                                group.name
                            )
                            .into(),
                        );
                        continue;
                    }
                };
                self.instance_upload_bytes += uploaded;
                set_scene_draw_uniforms(
                    gl,
                    program,
                    &group.model,
                    &group.color,
                    &group.material_params,
                    group.alpha_cutoff,
                    &group.uv_transform,
                    &group.uv_rotation,
                    &group.emissive,
                    &group.maps,
                    group.texture,
                    mesh_has_tangent(&self.scene_meshes, &self.custom_meshes, group.mesh),
                );
                gl.bind_vertex_array(Some(&binding.vao));
                state.mesh_switches += 1;
                if group.double_sided {
                    gl.disable(Gl::CULL_FACE);
                }
                gl.draw_elements_instanced_with_i32(
                    Gl::TRIANGLES,
                    binding.index_count,
                    Gl::UNSIGNED_INT,
                    0,
                    usable as i32,
                );
                if group.double_sided {
                    gl.enable(Gl::CULL_FACE);
                }
                stats.drawn += 1;
                stats.instances += usable;
                stats.transparent += 1;
                state.draws += 1;
            }

            gl.depth_mask(true);
            gl.disable(Gl::BLEND);
        }

        gl.bind_vertex_array(None);

        // P3-17: additive instanced particle quads into the scene target.
        if self.particles_enabled {
            if let Some(system) = &self.particles {
                let eye = Vec3::from(camera.position);
                let forward =
                    (Vec3::from(camera.target) - eye).normalize_or(Vec3::NEG_Z);
                let right = forward
                    .cross(Vec3::from(camera.up))
                    .normalize_or(Vec3::X);
                let up = right.cross(forward);
                Self::draw_particles(
                    gl,
                    system,
                    &(proj * view),
                    right,
                    up,
                    self.particle_size,
                    self.particle_physics[3],
                );
                state.draws += 1;
            }
        }

        WorldStageOutput {
            stats,
            state,
            proj,
            rendered: true,
        }
    }

    /// Drop GPU state for instanced groups that no longer exist.
    ///
    /// `remove_object` / `clear_scene` only drop the CPU-side group, so the
    /// renderer prunes here — the one place that already knows the live set.
    fn prune_instanced_bindings(&mut self, groups: &[SceneInstanceGroup]) {
        if self.instanced.is_empty() {
            return;
        }
        let live: HashSet<u32> = groups.iter().map(|group| group.id).collect();
        let stale: Vec<u32> = self
            .instanced
            .keys()
            .copied()
            .filter(|id| !live.contains(id))
            .collect();
        for id in stale {
            if let Some(binding) = self.instanced.remove(&id) {
                self.gl.delete_vertex_array(Some(&binding.vao));
                self.gl.delete_buffer(Some(&binding.matrix_vbo));
                self.gl.delete_buffer(Some(&binding.tint_vbo));
            }
        }
    }

    /// Resolve an MSAA scene target into its single-sample colour texture.
    fn resolve_scene_target(&self) {
        let Some(target) = &self.scene_target else {
            return;
        };
        let gl = &self.gl;
        if let Some(ms_fbo) = &target.ms_fbo {
            gl.bind_framebuffer(Gl::READ_FRAMEBUFFER, Some(ms_fbo));
            gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, Some(&target.resolve_fbo));
            gl.blit_framebuffer(
                0,
                0,
                target.width as i32,
                target.height as i32,
                0,
                0,
                target.width as i32,
                target.height as i32,
                Gl::COLOR_BUFFER_BIT,
                Gl::NEAREST,
            );
            gl.bind_framebuffer(Gl::READ_FRAMEBUFFER, None);
            gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, None);
        }
    }

    /// Tone map + post effects into the FXAA LDR target or directly onto the
    /// canvas. Bloom and FXAA are separate graph passes around this one.
    fn render_post_stage(&mut self, camera_near: f32, camera_far: f32) {
        let Some(target) = &self.scene_target else {
            return;
        };
        let gl = &self.gl;

        // P3-16: when FXAA is active the post pass renders into an LDR
        // intermediate; FXAA then resolves that onto the canvas.
        let fxaa_active = self.fxaa_enabled && self.fxaa.is_some();
        let filter_active = self.filter_active();
        if fxaa_active {
            gl.bind_framebuffer(
                Gl::FRAMEBUFFER,
                self.fxaa.as_ref().map(|fxaa| &fxaa.fbo),
            );
        } else if filter_active {
            gl.bind_framebuffer(
                Gl::FRAMEBUFFER,
                self.filter.as_ref().map(|filter| &filter.fbo),
            );
        } else {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        }
        gl.viewport(0, 0, self.width as i32, self.height as i32);
        gl.disable(Gl::DEPTH_TEST);

        let key = post_key(self.tone_mapping, self.output_space);
        let compile_result = self
            .post_programs
            .get_or_insert_with(key, |k| build_post_program(gl, k.0, k.1));
        match compile_result {
            Ok(program) => {
                gl.use_program(Some(&program.program));
                gl.active_texture(Gl::TEXTURE0);
                gl.bind_texture(Gl::TEXTURE_2D, Some(&target.color_tex));
                if let Some(loc) = &program.u_source {
                    gl.uniform1i(Some(loc), 0);
                }
                if let Some(loc) = &program.u_exposure {
                    gl.uniform1f(Some(loc), self.exposure);
                }
                // P3-14: bind the blurred AO (or the white fallback) and let
                // `u_ao_strength` gate it at runtime.
                let ao_texture = if self.ssao_enabled {
                    self.ssao.as_ref().map(|ssao| &ssao.blur_tex)
                } else {
                    None
                };
                gl.active_texture(Gl::TEXTURE7);
                gl.bind_texture(
                    Gl::TEXTURE_2D,
                    ao_texture.or(self.default_texture.as_ref()),
                );
                if let Some(loc) = &program.u_ao {
                    gl.uniform1i(Some(loc), 7);
                }
                if let Some(loc) = &program.u_ao_strength {
                    gl.uniform1f(Some(loc), if self.ssao_enabled { self.ssao_strength } else { 0.0 });
                }

                // P3-15: bloom (unit 10).
                let bloom_texture = if self.bloom_enabled {
                    self.bloom.as_ref().map(|bloom| &bloom.tex_a)
                } else {
                    None
                };
                let bloom_active = self.bloom_enabled && bloom_texture.is_some();
                gl.active_texture(Gl::TEXTURE10);
                gl.bind_texture(
                    Gl::TEXTURE_2D,
                    bloom_texture.or(self.default_texture.as_ref()),
                );
                if let Some(loc) = &program.u_bloom {
                    gl.uniform1i(Some(loc), 10);
                }
                if let Some(loc) = &program.u_bloom_intensity {
                    gl.uniform1f(
                        Some(loc),
                        if bloom_active { self.bloom_intensity } else { 0.0 },
                    );
                }

                // P3-15: scene depth (unit 11) for DOF and outline.
                let depth_texture = self.post_depth.as_ref().map(|depth| &depth.tex);
                let depth_active = depth_texture.is_some();
                gl.active_texture(Gl::TEXTURE11);
                gl.bind_texture(
                    Gl::TEXTURE_2D,
                    depth_texture.or(self.default_texture.as_ref()),
                );
                if let Some(loc) = &program.u_depth {
                    gl.uniform1i(Some(loc), 11);
                }
                if let Some(loc) = &program.u_dof {
                    let enabled = self.dof_enabled && depth_active;
                    gl.uniform4f(
                        Some(loc),
                        self.dof_focus,
                        self.dof_range,
                        self.dof_max_blur,
                        if enabled { 1.0 } else { 0.0 },
                    );
                }
                if let Some(loc) = &program.u_dof_depth {
                    gl.uniform4f(Some(loc), camera_near, camera_far, 0.0, 0.0);
                }
                if let Some(loc) = &program.u_outline {
                    let enabled = self.outline_enabled && depth_active;
                    gl.uniform4f(
                        Some(loc),
                        self.outline_strength,
                        self.outline_threshold,
                        1.0,
                        if enabled { 1.0 } else { 0.0 },
                    );
                }
                if let Some(loc) = &program.u_vignette {
                    gl.uniform4f(
                        Some(loc),
                        self.vignette_strength,
                        VIGNETTE_INNER,
                        VIGNETTE_OUTER,
                        if self.vignette_enabled { 1.0 } else { 0.0 },
                    );
                }
                if let Some(loc) = &program.u_resolution {
                    gl.uniform4f(
                        Some(loc),
                        self.width as f32,
                        self.height as f32,
                        1.0 / self.width.max(1) as f32,
                        1.0 / self.height.max(1) as f32,
                    );
                }
                gl.active_texture(Gl::TEXTURE0);
                // Tone mapping and colour space are baked into the generated
                // source (one program per combination), so there is nothing
                // left to upload for them.
                gl.bind_vertex_array(Some(&program.vao));
                gl.draw_arrays(Gl::TRIANGLES, 0, 3);
                gl.bind_vertex_array(None);
            }
            Err(error) => {
                // No post pass: at least show the resolved colour.
                console::error_1(&format!("post pass compile failed: {error}").into());
            }
        }

        gl.enable(Gl::DEPTH_TEST);
    }

    /// Final display-space FXAA pass (its own graph node).
    fn render_fxaa_stage(&self) {
        let Some(fxaa) = &self.fxaa else {
            return;
        };
        let gl = &self.gl;
        if self.filter_active() {
            gl.bind_framebuffer(
                Gl::FRAMEBUFFER,
                self.filter.as_ref().map(|filter| &filter.fbo),
            );
        } else {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        }
        gl.viewport(0, 0, self.width as i32, self.height as i32);
        gl.use_program(Some(&fxaa.program.program));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&fxaa.tex));
        if let Some(loc) = &fxaa.program.u_source {
            gl.uniform1i(Some(loc), 0);
        }
        if let Some(loc) = &fxaa.program.u_inv_resolution {
            gl.uniform4f(
                Some(loc),
                1.0 / fxaa.width.max(1) as f32,
                1.0 / fxaa.height.max(1) as f32,
                0.0,
                0.0,
            );
        }
        gl.bind_vertex_array(Some(&fxaa.vao));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
        gl.active_texture(Gl::TEXTURE0);
    }

    /// Final display filter pass: color grading, LUT, chromatic aberration and
    /// film grain, output to the canvas after post/FXAA.
    fn render_filter_stage(&self) {
        let Some(filter) = &self.filter else {
            return;
        };
        if !self.filter_requested() {
            return;
        }
        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, self.width as i32, self.height as i32);
        gl.disable(Gl::DEPTH_TEST);
        gl.use_program(Some(&filter.program.program));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&filter.tex));
        if let Some(loc) = &filter.program.u_source {
            gl.uniform1i(Some(loc), 0);
        }
        if let Some(loc) = &filter.program.u_grading_a {
            gl.uniform4f(
                Some(loc),
                self.color_grading[0],
                self.color_grading[1],
                self.color_grading[2],
                self.color_grading[3],
            );
        }
        if let Some(loc) = &filter.program.u_grading_b {
            gl.uniform4f(
                Some(loc),
                self.color_grading[4],
                if self.color_grading_enabled { 1.0 } else { 0.0 },
                self.chromatic_aberration,
                self.film_grain,
            );
        }
        let lut_active = self.lut_texture.is_some() && self.lut_intensity > 0.0;
        let lut_handle = if lut_active {
            self.lut_texture.as_ref()
        } else {
            self.default_lut_texture.as_ref()
        };
        gl.active_texture(Gl::TEXTURE12);
        gl.bind_texture(Gl::TEXTURE_3D, lut_handle);
        if let Some(loc) = &filter.program.u_lut {
            gl.uniform1i(Some(loc), 12);
        }
        if let Some(loc) = &filter.program.u_lut_params {
            gl.uniform4f(
                Some(loc),
                if lut_active { self.lut_intensity } else { 0.0 },
                0.0,
                0.0,
                0.0,
            );
        }
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_vertex_array(Some(&filter.vao));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
        gl.active_texture(Gl::TEXTURE0);
        gl.enable(Gl::DEPTH_TEST);
    }

    /// Advance the GPU particle simulation into the opposite ping-pong target.
    fn update_particles(
        gl: &Gl,
        system: &mut ParticleSystem,
        dt: f32,
        emitter: [f32; 4],
        physics: [f32; 4],
    ) {
        let dt = dt.clamp(0.0, PARTICLE_DT_MAX);
        let (read_pos, read_vel, write_fbo) = if system.read_a {
            (&system.pos_a, &system.vel_a, &system.fbo_b)
        } else {
            (&system.pos_b, &system.vel_b, &system.fbo_a)
        };

        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(write_fbo));
        gl.viewport(0, 0, system.grid_width as i32, system.grid_height as i32);
        gl.disable(Gl::DEPTH_TEST);
        gl.disable(Gl::CULL_FACE);
        gl.disable(Gl::BLEND);
        gl.use_program(Some(&system.sim_program.program));
        gl.active_texture(Gl::TEXTURE12);
        gl.bind_texture(Gl::TEXTURE_2D, Some(read_pos));
        if let Some(loc) = &system.sim_program.u_position {
            gl.uniform1i(Some(loc), 12);
        }
        gl.active_texture(Gl::TEXTURE13);
        gl.bind_texture(Gl::TEXTURE_2D, Some(read_vel));
        if let Some(loc) = &system.sim_program.u_velocity {
            gl.uniform1i(Some(loc), 13);
        }
        if let Some(loc) = &system.sim_program.u_dt {
            gl.uniform1f(Some(loc), dt);
        }
        if let Some(loc) = &system.sim_program.u_emitter {
            gl.uniform4f(Some(loc), emitter[0], emitter[1], emitter[2], emitter[3]);
        }
        if let Some(loc) = &system.sim_program.u_physics {
            gl.uniform4f(Some(loc), physics[0], physics[1], physics[2], physics[3]);
        }
        if let Some(loc) = &system.sim_program.u_time {
            gl.uniform1f(Some(loc), system.time);
        }
        gl.bind_vertex_array(Some(&system.vao));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);

        system.time += dt;
        system.read_a = !system.read_a;
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.enable(Gl::DEPTH_TEST);
        gl.enable(Gl::CULL_FACE);
    }

    /// Draw the current particle state into the bound scene target.
    fn draw_particles(
        gl: &Gl,
        system: &ParticleSystem,
        view_proj: &Mat4,
        right: Vec3,
        up: Vec3,
        size: f32,
        max_life: f32,
    ) {
        let (pos, vel) = if system.read_a {
            (&system.pos_a, &system.vel_a)
        } else {
            (&system.pos_b, &system.vel_b)
        };
        gl.use_program(Some(&system.render_program.program));
        gl.active_texture(Gl::TEXTURE12);
        gl.bind_texture(Gl::TEXTURE_2D, Some(pos));
        if let Some(loc) = &system.render_program.u_position {
            gl.uniform1i(Some(loc), 12);
        }
        gl.active_texture(Gl::TEXTURE13);
        gl.bind_texture(Gl::TEXTURE_2D, Some(vel));
        if let Some(loc) = &system.render_program.u_velocity {
            gl.uniform1i(Some(loc), 13);
        }
        if let Some(loc) = &system.render_program.u_view_proj {
            gl.uniform_matrix4fv_with_f32_array(Some(loc), false, &view_proj.to_cols_array());
        }
        if let Some(loc) = &system.render_program.u_camera_right {
            gl.uniform4f(Some(loc), right.x, right.y, right.z, 0.0);
        }
        if let Some(loc) = &system.render_program.u_camera_up {
            gl.uniform4f(Some(loc), up.x, up.y, up.z, 0.0);
        }
        if let Some(loc) = &system.render_program.u_render {
            gl.uniform4f(
                Some(loc),
                system.grid_width as f32,
                system.count as f32,
                size,
                max_life,
            );
        }

        gl.enable(Gl::BLEND);
        gl.blend_equation(Gl::FUNC_ADD);
        gl.blend_func(Gl::ONE, Gl::ONE);
        gl.disable(Gl::DEPTH_TEST);
        gl.depth_mask(false);
        gl.disable(Gl::CULL_FACE);
        gl.bind_vertex_array(Some(&system.vao));
        gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, system.count as i32);
        gl.bind_vertex_array(None);
        gl.disable(Gl::BLEND);
        gl.depth_mask(true);
        gl.enable(Gl::DEPTH_TEST);
        gl.enable(Gl::CULL_FACE);
        gl.active_texture(Gl::TEXTURE0);
    }

    /// Render scene depth from the camera for SSAO (P3-14).
    ///
    /// This is a depth-only prepass: the main colour pass can keep its MSAA
    /// target, while SSAO samples this single-sample depth texture. Instanced
    /// groups are not included yet (same limitation as the shadow pass).
    fn render_depth_prepass<'a>(
        gl: &Gl,
        program: &ShadowProgram,
        meshes: &'a SceneMeshes,
        custom_meshes: &'a [Option<CustomMesh>],
        instances: &[SceneInstance],
        textures: &[Option<TextureSlot>],
        default_texture: Option<&WebGlTexture>,
        ctx: &DepthPrepassCtx<'_>,
    ) {
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&ctx.target.fbo));
        gl.viewport(0, 0, ctx.target.width as i32, ctx.target.height as i32);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_mask(true);
        gl.cull_face(Gl::BACK);

        gl.use_program(Some(&program.program));
        if let Some(loc) = &program.u_light_view_proj {
            gl.uniform_matrix4fv_with_f32_array(
                Some(loc),
                false,
                &ctx.view_proj.to_cols_array(),
            );
        }

        let mut bound_mesh: Option<SceneMesh> = None;
        for instance in instances {
            if instance_is_transparent(instance, textures) {
                // Blended surfaces are not part of the depth buffer, so SSAO /
                // DOF / outline must not treat them as occluders.
                continue;
            }
            if ctx.culling
                && instance.frustum_culled
                && !ctx.frustum.intersects_aabb(&instance.bounds())
            {
                continue;
            }
            let Some((vao, index_count)) = mesh_binding(meshes, custom_meshes, instance.mesh)
            else {
                continue;
            };
            if bound_mesh != Some(instance.mesh) {
                gl.bind_vertex_array(Some(vao));
                bound_mesh = Some(instance.mesh);
            }
            if let Some(loc) = &program.u_model {
                gl.uniform_matrix4fv_with_f32_array(
                    Some(loc),
                    false,
                    &instance.model_matrix().to_cols_array(),
                );
            }
            bind_shadow_cutout(
                gl,
                program,
                instance.alpha_cutoff,
                instance.material_params[3],
                &instance.uv_transform,
                &instance.uv_rotation,
                -1.0,
                instance.texture,
                textures,
                default_texture,
            );
            gl.draw_elements_with_i32(Gl::TRIANGLES, index_count, Gl::UNSIGNED_INT, 0);
        }

        gl.bind_vertex_array(None);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    }

    /// Bright-pass + separable Gaussian bloom into the half-resolution buffers.
    ///
    /// The final result is left in `bloom.tex_a` for the post pass to add.
    fn render_bloom(&self, scene_color: &WebGlTexture) {
        let Some(bloom) = &self.bloom else {
            return;
        };
        let gl = &self.gl;
        gl.disable(Gl::DEPTH_TEST);
        gl.disable(Gl::CULL_FACE);
        gl.bind_vertex_array(Some(&bloom.vao));

        // Bright-pass downsample into tex_a.
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&bloom.fbo_a));
        gl.viewport(0, 0, bloom.width as i32, bloom.height as i32);
        gl.use_program(Some(&bloom.extract_program.program));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(scene_color));
        if let Some(loc) = &bloom.extract_program.u_source {
            gl.uniform1i(Some(loc), 0);
        }
        if let Some(loc) = &bloom.extract_program.u_threshold {
            gl.uniform1f(Some(loc), self.bloom_threshold);
        }
        if let Some(loc) = &bloom.extract_program.u_source_texel {
            gl.uniform4f(
                Some(loc),
                1.0 / self.width.max(1) as f32,
                1.0 / self.height.max(1) as f32,
                0.0,
                0.0,
            );
        }
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        // Horizontal blur: tex_a -> tex_b.
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&bloom.fbo_b));
        gl.use_program(Some(&bloom.blur_program.program));
        gl.bind_texture(Gl::TEXTURE_2D, Some(&bloom.tex_a));
        if let Some(loc) = &bloom.blur_program.u_source {
            gl.uniform1i(Some(loc), 0);
        }
        if let Some(loc) = &bloom.blur_program.u_blur {
            gl.uniform4f(
                Some(loc),
                1.0,
                0.0,
                1.0 / bloom.width.max(1) as f32,
                1.0 / bloom.height.max(1) as f32,
            );
        }
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        // Vertical blur: tex_b -> tex_a (the final result).
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&bloom.fbo_a));
        gl.bind_texture(Gl::TEXTURE_2D, Some(&bloom.tex_b));
        if let Some(loc) = &bloom.blur_program.u_blur {
            gl.uniform4f(
                Some(loc),
                0.0,
                1.0,
                1.0 / bloom.width.max(1) as f32,
                1.0 / bloom.height.max(1) as f32,
            );
        }
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        gl.bind_vertex_array(None);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.enable(Gl::DEPTH_TEST);
        gl.enable(Gl::CULL_FACE);
    }

    /// Run SSAO or HDAO and the 5×5 depth-aware bilateral blur into the
    /// half-resolution AO buffers.
    fn render_ssao(
        &self,
        projection: &Mat4,
        depth_tex: &WebGlTexture,
        near: f32,
        far: f32,
    ) {
        let Some(ssao) = &self.ssao else {
            return;
        };
        let gl = &self.gl;
        let inverse_projection = projection.inverse();
        let program = if self.ao_algorithm == AoMode::Hdao {
            &ssao.hdao_program
        } else {
            &ssao.ssao_program
        };

        gl.disable(Gl::DEPTH_TEST);
        gl.disable(Gl::CULL_FACE);
        gl.bind_vertex_array(Some(&ssao.vao));

        // AO into ao_tex.
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&ssao.ao_fbo));
        gl.viewport(0, 0, ssao.ao_width as i32, ssao.ao_height as i32);
        gl.use_program(Some(&program.program));
        gl.active_texture(Gl::TEXTURE8);
        gl.bind_texture(Gl::TEXTURE_2D, Some(depth_tex));
        if let Some(loc) = &program.u_depth {
            gl.uniform1i(Some(loc), 8);
        }
        if let Some(loc) = &program.u_inv_proj {
            gl.uniform_matrix4fv_with_f32_array(
                Some(loc),
                false,
                &inverse_projection.to_cols_array(),
            );
        }
        if let Some(loc) = &program.u_proj {
            gl.uniform_matrix4fv_with_f32_array(Some(loc), false, &projection.to_cols_array());
        }
        if let Some(loc) = &program.u_resolution {
            gl.uniform4f(
                Some(loc),
                ssao.ao_width as f32,
                ssao.ao_height as f32,
                1.0 / ssao.ao_width.max(1) as f32,
                1.0 / ssao.ao_height.max(1) as f32,
            );
        }
        if let Some(loc) = &program.u_radius {
            gl.uniform1f(Some(loc), self.ssao_radius);
        }
        if let Some(loc) = &program.u_bias {
            gl.uniform1f(Some(loc), SSAO_BIAS);
        }
        if let Some(loc) = &program.u_power {
            gl.uniform1f(Some(loc), SSAO_POWER);
        }
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        // Depth-aware bilateral blur: ao_tex -> blur_tex.
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&ssao.blur_fbo));
        gl.viewport(0, 0, ssao.ao_width as i32, ssao.ao_height as i32);
        gl.use_program(Some(&ssao.blur_program.program));
        gl.active_texture(Gl::TEXTURE8);
        gl.bind_texture(Gl::TEXTURE_2D, Some(depth_tex));
        if let Some(loc) = &ssao.blur_program.u_depth {
            gl.uniform1i(Some(loc), 8);
        }
        gl.active_texture(Gl::TEXTURE9);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&ssao.ao_tex));
        if let Some(loc) = &ssao.blur_program.u_ao {
            gl.uniform1i(Some(loc), 9);
        }
        if let Some(loc) = &ssao.blur_program.u_texel {
            gl.uniform4f(
                Some(loc),
                1.0 / ssao.ao_width.max(1) as f32,
                1.0 / ssao.ao_height.max(1) as f32,
                0.0,
                0.0,
            );
        }
        if let Some(loc) = &ssao.blur_program.u_depth_range {
            gl.uniform4f(Some(loc), near, far, 0.0, 0.0);
        }
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        gl.bind_vertex_array(None);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.enable(Gl::DEPTH_TEST);
        gl.enable(Gl::CULL_FACE);
    }

    /// Render one depth view per tile into a shadow atlas.
    ///
    /// Shared by the P3-13 directional cascades (2×2) and the P3-12 punctual
    /// atlas (4×2). Free function rather than a method so the caller can keep
    /// its immutable borrow of `self` while the pass runs. GL state (viewport,
    /// framebuffer, face culling) is restored before returning.
    fn render_shadow_views<'a>(
        gl: &Gl,
        shadow_program: &ShadowProgram,
        instanced_program: Option<&ShadowProgram>,
        meshes: &'a SceneMeshes,
        custom_meshes: &'a [Option<CustomMesh>],
        instances: &[SceneInstance],
        groups: &[SceneInstanceGroup],
        textures: &[Option<TextureSlot>],
        default_texture: Option<&WebGlTexture>,
        bindings: &HashMap<u32, InstancedBinding>,
        views: &[(u32, Mat4)],
        target: &ShadowRenderTarget<'_>,
    ) {
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(target.fbo));
        gl.disable(Gl::SCISSOR_TEST);
        gl.viewport(0, 0, target.width as i32, target.height as i32);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        // Front faces only: it hides the caster's lit face from the light and
        // reduces peter-panning.
        gl.cull_face(Gl::FRONT);

        gl.use_program(Some(&shadow_program.program));
        let mut bound_mesh: Option<SceneMesh> = None;
        for (tile_index, matrix) in views {
            let column = *tile_index % target.columns;
            let row = *tile_index / target.columns;
            gl.viewport(
                (column * target.tile) as i32,
                (row * target.tile) as i32,
                target.tile as i32,
                target.tile as i32,
            );
            if let Some(loc) = &shadow_program.u_light_view_proj {
                gl.uniform_matrix4fv_with_f32_array(Some(loc), false, &matrix.to_cols_array());
            }
            // Per-view culling matters for CSM: a caster outside a near
            // cascade should not be submitted for it.
            let frustum = Frustum::from_view_projection(*matrix);
            for instance in instances {
                // Per-object castShadow: the caster stays in the colour pass
                // but contributes nothing to any shadow map.
                if !instance.cast_shadows {
                    continue;
                }
                // Blended surfaces do not write depth, so they must not cast
                // opaque shadows either.
                if instance_is_transparent(instance, textures) {
                    continue;
                }
                if !frustum.intersects_aabb(&instance.bounds()) {
                    continue;
                }
                let Some((vao, index_count)) = mesh_binding(meshes, custom_meshes, instance.mesh)
                else {
                    continue; // slot removed mid-frame
                };
                if bound_mesh != Some(instance.mesh) {
                    gl.bind_vertex_array(Some(vao));
                    bound_mesh = Some(instance.mesh);
                }
                if let Some(loc) = &shadow_program.u_model {
                    gl.uniform_matrix4fv_with_f32_array(
                        Some(loc),
                        false,
                        &instance.model_matrix().to_cols_array(),
                    );
                }
                bind_shadow_cutout(
                    gl,
                    shadow_program,
                    instance.alpha_cutoff,
                    instance.material_params[3],
                    &instance.uv_transform,
                    &instance.uv_rotation,
                    -1.0,
                    instance.texture,
                    textures,
                    default_texture,
                );
                gl.draw_elements_with_i32(Gl::TRIANGLES, index_count, Gl::UNSIGNED_INT, 0);
            }

            if let Some(instanced) = instanced_program {
                gl.use_program(Some(&instanced.program));
                if let Some(loc) = &instanced.u_light_view_proj {
                    gl.uniform_matrix4fv_with_f32_array(
                        Some(loc),
                        false,
                        &matrix.to_cols_array(),
                    );
                }
                for group in groups {
                    if !group.visible
                        || group.count == 0
                        || !group.cast_shadows
                        || group_is_transparent(group, textures)
                    {
                        continue;
                    }
                    if !frustum.intersects_aabb(&group.bounds()) {
                        continue;
                    }
                    let Some(binding) = bindings.get(&group.id) else {
                        continue;
                    };
                    if binding.version != group.version {
                        continue;
                    }
                    let count = group
                        .count
                        .min(group.matrices.len() / 16)
                        .min(group.colors.len() / 4)
                        .min(group.cutoffs.len());
                    if count == 0 {
                        continue;
                    }
                    if let Some(loc) = &instanced.u_model {
                        gl.uniform_matrix4fv_with_f32_array(
                            Some(loc),
                            false,
                            &group.model.to_cols_array(),
                        );
                    }
                    bind_shadow_cutout(
                        gl,
                        instanced,
                        group.alpha_cutoff,
                        group.material_params[3],
                        &group.uv_transform,
                        &group.uv_rotation,
                        group.max_instance_cutoff(),
                        group.texture,
                        textures,
                        default_texture,
                    );
                    gl.bind_vertex_array(Some(&binding.vao));
                    gl.draw_elements_instanced_with_i32(
                        Gl::TRIANGLES,
                        binding.index_count,
                        Gl::UNSIGNED_INT,
                        0,
                        count as i32,
                    );
                }
                gl.use_program(Some(&shadow_program.program));
                // The instanced VAO is not the scalar mesh VAO `bound_mesh`
                // tracks, so force a rebind on the next scalar draw.
                bound_mesh = None;
            }
        }

        gl.bind_vertex_array(None);
        gl.cull_face(Gl::BACK);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    }

    /// WebGL2 renderer name as reported by the driver (useful in reports).
    pub fn renderer_name(&self) -> String {
        renderer_name(&self.gl)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }
}

// ---------------------------------------------------------------------------
// Program builders
// ---------------------------------------------------------------------------

/// A mesh uploaded to the GPU: the VAO plus the two buffer handles it reads
/// from, so `dispose` can free all three (P1-D8).
struct UploadedMesh {
    vao: WebGlVertexArrayObject,
    vbo: WebGlBuffer,
    ebo: WebGlBuffer,
    index_count: i32,
    /// Vertex byte stride, reused when a VAO is rebuilt for instancing (P3-1).
    stride: i32,
}

/// Upload an interleaved mesh and describe its attributes.
///
/// `attrs` is `(location, component_count, byte_offset)`; the byte stride is
/// taken from the mesh so CPU and GPU layout cannot drift apart.
fn upload_mesh(
    gl: &Gl,
    mesh: &MeshData,
    attrs: &[(u32, i32, i32)],
) -> Result<UploadedMesh, String> {
    let vao = gl
        .create_vertex_array()
        .ok_or_else(|| "create_vertex_array returned None".to_string())?;
    gl.bind_vertex_array(Some(&vao));

    let vbo = gl
        .create_buffer()
        .ok_or_else(|| "create_buffer returned None".to_string())?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&vbo));
    let vertex_view = js_sys::Float32Array::from(mesh.vertices.as_slice());
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &vertex_view, Gl::STATIC_DRAW);

    let stride = mesh.byte_stride();
    for &(location, size, offset) in attrs {
        gl.enable_vertex_attrib_array(location);
        gl.vertex_attrib_pointer_with_i32(location, size, Gl::FLOAT, false, stride, offset);
    }

    let ebo = gl
        .create_buffer()
        .ok_or_else(|| "create_buffer returned None".to_string())?;
    gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&ebo));
    let index_view = js_sys::Uint32Array::from(mesh.indices.as_slice());
    gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &index_view, Gl::STATIC_DRAW);

    gl.bind_vertex_array(None);
    Ok(UploadedMesh {
        vao,
        vbo,
        ebo,
        index_count: mesh.indices.len() as i32,
        stride,
    })
}

/// The uploaded mesh behind a slot — the VAO rebuild path needs its buffers
/// when it clones the layout and appends the instance attributes (P3-1).
fn mesh_uploaded<'a>(
    scene: &'a SceneMeshes,
    custom: &'a [Option<CustomMesh>],
    mesh: SceneMesh,
) -> Option<&'a UploadedMesh> {
    let slot = mesh.slot();
    if slot < SceneMesh::PRIMITIVE_COUNT {
        return Some(&scene.meshes[slot]);
    }
    custom
        .get(slot - SceneMesh::PRIMITIVE_COUNT)?
        .as_ref()
        .map(|entry| &entry.uploaded)
}

/// Build a VAO that draws `uploaded` with per-instance attributes:
/// locations 4-7 = matrix columns (divisor 1), location 8 = tint/visibility
/// (divisor 1) and location 9 = alpha cutoff (divisor 1). Locations 0-2 keep
/// the mesh's own layout untouched.
fn create_instanced_vao(
    gl: &Gl,
    uploaded: &UploadedMesh,
    matrix_vbo: &WebGlBuffer,
    tint_vbo: &WebGlBuffer,
    cutoff_vbo: &WebGlBuffer,
) -> Result<WebGlVertexArrayObject, String> {
    let vao = gl
        .create_vertex_array()
        .ok_or_else(|| "create_vertex_array returned None".to_string())?;
    gl.bind_vertex_array(Some(&vao));

    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&uploaded.vbo));
    for &(location, size, offset) in attrs_for_byte_stride(uploaded.stride).iter() {
        gl.enable_vertex_attrib_array(location);
        gl.vertex_attrib_pointer_with_i32(
            location,
            size,
            Gl::FLOAT,
            false,
            uploaded.stride,
            offset,
        );
    }

    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(matrix_vbo));
    for column in 0..4u32 {
        let location = 4 + column;
        gl.enable_vertex_attrib_array(location);
        gl.vertex_attrib_pointer_with_i32(
            location,
            4,
            Gl::FLOAT,
            false,
            (16 * 4) as i32,
            (column * 16) as i32,
        );
        gl.vertex_attrib_divisor(location, 1);
    }

    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(tint_vbo));
    gl.enable_vertex_attrib_array(8);
    gl.vertex_attrib_pointer_with_i32(8, 4, Gl::FLOAT, false, (4 * 4) as i32, 0);
    gl.vertex_attrib_divisor(8, 1);

    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(cutoff_vbo));
    gl.enable_vertex_attrib_array(9);
    gl.vertex_attrib_pointer_with_i32(9, 1, Gl::FLOAT, false, 4, 0);
    gl.vertex_attrib_divisor(9, 1);

    gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&uploaded.ebo));
    gl.bind_vertex_array(None);
    gl.bind_buffer(Gl::ARRAY_BUFFER, None);
    Ok(vao)
}

/// View an `f32` slice as bytes without copying (WebGL takes `&[u8]`).
fn f32_bytes(data: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4) }
}

/// View a `u32` slice as bytes without copying.
fn u32_bytes(data: &[u32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4) }
}

/// CPU geometry behind a mesh slot (built-ins are cached by `SceneMeshes`).
fn mesh_data_for<'a>(
    scene: &'a SceneMeshes,
    custom: &'a [Option<CustomMesh>],
    mesh: SceneMesh,
) -> Option<&'a MeshData> {
    let slot = mesh.slot();
    if slot < SceneMesh::PRIMITIVE_COUNT {
        return scene.data.get(slot);
    }
    custom
        .get(slot - SceneMesh::PRIMITIVE_COUNT)?
        .as_ref()
        .map(|entry| &entry.data)
}

/// Whether a custom mesh is deformed on the CPU each frame, which makes its
/// cached CPU copy unusable as a sorting source.
pub(crate) fn mesh_is_deformed(custom: &[Option<CustomMesh>], mesh: SceneMesh) -> bool {
    let slot = mesh.slot();
    if slot < SceneMesh::PRIMITIVE_COUNT {
        return false;
    }
    custom
        .get(slot - SceneMesh::PRIMITIVE_COUNT)
        .and_then(Option::as_ref)
        .is_some_and(|entry| entry.skin.is_some() || entry.morph.is_some())
}

/// Grow (or create) the shared dynamic index buffer and return it.
fn ensure_sorted_index(
    gl: &Gl,
    slot: &mut Option<SortedIndex>,
    needed: usize,
) -> Option<WebGlBuffer> {
    if needed == 0 {
        return None;
    }
    if slot.as_ref().is_none_or(|sorted| sorted.capacity < needed) {
        let capacity = needed
            .max(slot.as_ref().map_or(0, |sorted| sorted.capacity.saturating_mul(2)))
            .max(4096);
        if let Some(sorted) = slot.as_mut() {
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&sorted.buffer));
            gl.buffer_data_with_i32(
                Gl::ELEMENT_ARRAY_BUFFER,
                (capacity * 4) as i32,
                Gl::DYNAMIC_DRAW,
            );
            sorted.capacity = capacity;
        } else {
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&buffer));
            gl.buffer_data_with_i32(
                Gl::ELEMENT_ARRAY_BUFFER,
                (capacity * 4) as i32,
                Gl::DYNAMIC_DRAW,
            );
            *slot = Some(SortedIndex { buffer, capacity });
        }
    }
    slot.as_ref().map(|sorted| sorted.buffer.clone())
}

/// Create (or refresh) the GPU state behind one instanced group and upload the
/// instance buffers when the CPU data changed.
///
/// Returns the binding plus the number of instances that are actually safe to
/// draw (both arrays must cover it).
fn sync_instanced_binding<'a>(
    bindings: &'a mut HashMap<u32, InstancedBinding>,
    scene_meshes: &SceneMeshes,
    custom_meshes: &[Option<CustomMesh>],
    gl: &Gl,
    group: &SceneInstanceGroup,
) -> Result<(&'a mut InstancedBinding, usize, usize), String> {
    let usable = group
        .count
        .min(group.matrices.len() / 16)
        .min(group.colors.len() / 4)
        .min(group.cutoffs.len());
    if usable == 0 {
        return Err("group has no usable instances".to_string());
    }

    let uploaded = mesh_uploaded(scene_meshes, custom_meshes, group.mesh)
        .ok_or_else(|| format!("mesh for '{}' is gone", group.name))?;

    if !bindings.contains_key(&group.id) {
        let matrix_vbo = gl
            .create_buffer()
            .ok_or_else(|| "create_buffer(matrix) returned None".to_string())?;
        let tint_vbo = gl
            .create_buffer()
            .ok_or_else(|| "create_buffer(tint) returned None".to_string())?;
        let cutoff_vbo = gl
            .create_buffer()
            .ok_or_else(|| "create_buffer(cutoff) returned None".to_string())?;
        let vao = create_instanced_vao(gl, uploaded, &matrix_vbo, &tint_vbo, &cutoff_vbo)?;
        bindings.insert(
            group.id,
            InstancedBinding {
                vao,
                matrix_vbo,
                tint_vbo,
                cutoff_vbo,
                capacity: 0,
                version: u32::MAX,
                matrix_version: u32::MAX,
                tint_version: u32::MAX,
                cutoff_version: u32::MAX,
                uploaded_count: 0,
                index_count: uploaded.index_count,
            },
        );
    }

    let binding = bindings
        .get_mut(&group.id)
        .expect("binding was just inserted");

    if binding.capacity < usable {
        let new_capacity = usable.max(binding.capacity.saturating_mul(2)).max(32);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.matrix_vbo));
        gl.buffer_data_with_i32(
            Gl::ARRAY_BUFFER,
            (new_capacity * 16 * 4) as i32,
            Gl::DYNAMIC_DRAW,
        );
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.tint_vbo));
        gl.buffer_data_with_i32(
            Gl::ARRAY_BUFFER,
            (new_capacity * 4 * 4) as i32,
            Gl::DYNAMIC_DRAW,
        );
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.cutoff_vbo));
        gl.buffer_data_with_i32(
            Gl::ARRAY_BUFFER,
            (new_capacity * 4) as i32,
            Gl::DYNAMIC_DRAW,
        );
        gl.bind_buffer(Gl::ARRAY_BUFFER, None);
        binding.capacity = new_capacity;
        binding.version = u32::MAX; // force the full upload below
        binding.matrix_version = u32::MAX;
        binding.tint_version = u32::MAX;
        binding.cutoff_version = u32::MAX;
        binding.uploaded_count = 0;
    }

    let count_changed = binding.uploaded_count != usable;
    let mut uploaded_bytes = 0usize;
    let matrix_dirty = group
        .matrix_dirty
        .get()
        .map(|(start, end)| (start.min(usable), end.min(usable)))
        .filter(|(start, end)| end > start);
    let tint_dirty = group
        .tint_dirty
        .get()
        .map(|(start, end)| (start.min(usable), end.min(usable)))
        .filter(|(start, end)| end > start);
    let cutoff_dirty = group
        .cutoff_dirty
        .get()
        .map(|(start, end)| (start.min(usable), end.min(usable)))
        .filter(|(start, end)| end > start);

    if count_changed {
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.matrix_vbo));
        gl.buffer_sub_data_with_i32_and_u8_array(
            Gl::ARRAY_BUFFER,
            0,
            f32_bytes(&group.matrices[..usable * 16]),
        );
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.tint_vbo));
        gl.buffer_sub_data_with_i32_and_u8_array(
            Gl::ARRAY_BUFFER,
            0,
            f32_bytes(&group.colors[..usable * 4]),
        );
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.cutoff_vbo));
        gl.buffer_sub_data_with_i32_and_u8_array(
            Gl::ARRAY_BUFFER,
            0,
            f32_bytes(&group.cutoffs[..usable]),
        );
        uploaded_bytes += usable * (16 + 4 + 1) * 4;
        binding.matrix_version = group.matrix_version;
        binding.tint_version = group.tint_version;
        binding.cutoff_version = group.cutoff_version;
        group.matrix_dirty.set(None);
        group.tint_dirty.set(None);
        group.cutoff_dirty.set(None);
    } else {
        if binding.matrix_version != group.matrix_version {
            let (start, end) = matrix_dirty.unwrap_or((0, usable));
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.matrix_vbo));
            gl.buffer_sub_data_with_i32_and_u8_array(
                Gl::ARRAY_BUFFER,
                (start * 16 * 4) as i32,
                f32_bytes(&group.matrices[start * 16..end * 16]),
            );
            binding.matrix_version = group.matrix_version;
            uploaded_bytes += (end - start) * 16 * 4;
            group.matrix_dirty.set(None);
        }
        if binding.tint_version != group.tint_version {
            let (start, end) = tint_dirty.unwrap_or((0, usable));
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.tint_vbo));
            gl.buffer_sub_data_with_i32_and_u8_array(
                Gl::ARRAY_BUFFER,
                (start * 4 * 4) as i32,
                f32_bytes(&group.colors[start * 4..end * 4]),
            );
            binding.tint_version = group.tint_version;
            uploaded_bytes += (end - start) * 4 * 4;
            group.tint_dirty.set(None);
        }
        if binding.cutoff_version != group.cutoff_version {
            let (start, end) = cutoff_dirty.unwrap_or((0, usable));
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&binding.cutoff_vbo));
            gl.buffer_sub_data_with_i32_and_u8_array(
                Gl::ARRAY_BUFFER,
                (start * 4) as i32,
                f32_bytes(&group.cutoffs[start..end]),
            );
            binding.cutoff_version = group.cutoff_version;
            uploaded_bytes += (end - start) * 4;
            group.cutoff_dirty.set(None);
        }
    }
    if uploaded_bytes > 0 {
        gl.bind_buffer(Gl::ARRAY_BUFFER, None);
    }
    binding.uploaded_count = usable;
    binding.version = group.version;

    Ok((binding, usable, uploaded_bytes))
}

/// Attributes of the triangle layout: `pos(3)` + `colour(3)`.
const TRIANGLE_ATTRS: [(u32, i32, i32); 2] = [(0, 3, 0), (1, 3, 12)];

/// Attributes of the cube layout: `pos(3)` + `normal(3)` + `uv(2)`.
const CUBE_ATTRS: [(u32, i32, i32); 3] = [(0, 3, 0), (1, 3, 12), (2, 2, 24)];
/// Extended glTF vertex layout: `pos(3) normal(3) uv0(2) color(4) tangent(4)
/// uv1(2)` (stride 20 floats / 80 bytes). Locations 3/10/11 stay clear of the
/// instanced matrix/tint/cutoff attributes on 4-9.
const EXTENDED_STRIDE: usize = 20;
const EXTENDED_ATTRS: [(u32, i32, i32); 6] = [
    (0, 3, 0),
    (1, 3, 12),
    (2, 2, 24),
    (3, 4, 32),
    (10, 4, 48),
    (11, 2, 64),
];

fn mesh_attrs(stride: usize) -> &'static [(u32, i32, i32)] {
    if stride >= EXTENDED_STRIDE {
        &EXTENDED_ATTRS
    } else {
        &CUBE_ATTRS
    }
}

fn attrs_for_byte_stride(byte_stride: i32) -> &'static [(u32, i32, i32)] {
    if byte_stride >= (EXTENDED_STRIDE * 4) as i32 {
        &EXTENDED_ATTRS
    } else {
        &CUBE_ATTRS
    }
}

fn build_triangle_program(gl: &Gl) -> Result<TriangleProgram, String> {
    let program = link_program(gl, TRIANGLE_VS, TRIANGLE_FS)?;
    let mesh = triangle_mesh();
    let uploaded = upload_mesh(gl, &mesh, &TRIANGLE_ATTRS)?;

    let u_time = uniform(gl, &program, "u_time");
    let u_aspect = uniform(gl, &program, "u_aspect");

    Ok(TriangleProgram {
        program,
        mesh: uploaded,
        u_time,
        u_aspect,
    })
}

fn build_cube_program(gl: &Gl) -> Result<CubeProgram, String> {
    let program = link_program(gl, CUBE_VS, LIT_CUBE_FS)?;
    let mesh = cube_mesh();
    let uploaded = upload_mesh(gl, &mesh, &CUBE_ATTRS)?;

    let u_model = uniform(gl, &program, "u_model");
    let u_normal_matrix = uniform(gl, &program, "u_normal_matrix");
    let u_view = uniform(gl, &program, "u_view");
    let u_proj = uniform(gl, &program, "u_proj");
    let u_light_dir = uniform(gl, &program, "u_light_dir");
    let u_base_color = uniform(gl, &program, "u_base_color");

    Ok(CubeProgram {
        program,
        mesh: uploaded,
        u_model,
        u_normal_matrix,
        u_view,
        u_proj,
        u_light_dir,
        u_base_color,
    })
}

/// Per-program state shared by the opaque and blended draw loops.
struct SceneProgramResources<'a> {
    view: &'a Mat4,
    proj: &'a Mat4,
    lights: &'a [SceneLight],
    hemisphere: Option<&'a SceneLight>,
    camera: &'a SceneCamera,
    ambient: [f32; 3],
    shadow_slots: &'a LightShadowSlots,
    shadow_blend: bool,
    cascade_map: Option<&'a CascadeShadowMap>,
    shadow_atlas: Option<&'a ShadowAtlas>,
    environment: Option<&'a Environment>,
    environment_enabled: bool,
    environment_intensity: f32,
}

/// Bind a scene program and upload every per-frame uniform it owns.
///
/// Shared by the opaque regular/instanced loops and the transparent pass so
/// blended draws cannot silently drift from the opaque state (shadow slots,
/// IBL gate and texture units must match exactly).
fn setup_scene_program(gl: &Gl, program: &SceneProgram, res: &SceneProgramResources<'_>) {
    gl.use_program(Some(&program.program));
    set_mat4(gl, &program.u_view, res.view);
    set_mat4(gl, &program.u_proj, res.proj);
    set_lights(
        gl,
        program,
        res.lights,
        res.hemisphere,
        res.camera,
        res.ambient,
    );
    upload_shadow_slots(gl, program, res.shadow_slots, res.shadow_blend);
    if let Some(loc) = &program.u_shadow_map {
        gl.active_texture(Gl::TEXTURE1);
        if let Some(map) = res.cascade_map {
            gl.bind_texture(Gl::TEXTURE_2D, Some(&map.texture));
        }
        gl.uniform1i(Some(loc), 1);
        gl.active_texture(Gl::TEXTURE0);
    }
    if let Some(loc) = &program.u_shadow_atlas {
        gl.active_texture(Gl::TEXTURE6);
        if let Some(atlas) = res.shadow_atlas {
            gl.bind_texture(Gl::TEXTURE_2D, Some(&atlas.texture));
        }
        gl.uniform1i(Some(loc), 6);
        gl.active_texture(Gl::TEXTURE0);
    }
    if let Some(loc) = &program.u_base_color_texture {
        // Unit 2 keeps the base colour clear of the shadow map (unit 1) and
        // the legacy P0 path (unit 0).
        gl.uniform1i(Some(loc), 2);
    }
    apply_environment(
        gl,
        program,
        res.environment,
        res.environment_enabled,
        res.environment_intensity,
    );
}

fn build_scene_meshes(gl: &Gl) -> Result<(Vec<UploadedMesh>, Vec<MeshData>), String> {
    // Built in `SceneMesh::slot` order so `meshes[slot]` lines up.
    let mut meshes = Vec::with_capacity(SceneMesh::ALL.len());
    let mut data = Vec::with_capacity(SceneMesh::ALL.len());
    for mesh in SceneMesh::ALL {
        let cpu = mesh.mesh_data();
        meshes.push(upload_mesh(gl, &cpu, &CUBE_ATTRS)?);
        data.push(cpu);
    }
    Ok((meshes, data))
}

/// Compile one scene program for `key`.
///
/// The GLSL comes from the WGSL material library (`boxengine-shader`), which
/// transpiles and validates the source at build time — so a shader error is a
/// build failure carrying a WGSL line number, not a silent black screen.
/// Bind the P3-10 IBL resources to a scene program and set the gate.
///
/// Sampler units 3/4/5 are free in the scene pass (0 = legacy demo texture,
/// 1 = shadow map, 2 = base-colour texture). The gate uniform is written even
/// when no environment exists, so a program compiled before the environment
/// was baked starts working as soon as one appears.
fn apply_environment(
    gl: &Gl,
    program: &SceneProgram,
    environment: Option<&Environment>,
    enabled: bool,
    intensity: f32,
) {
    if let Some(loc) = &program.u_env_enabled {
        gl.uniform1i(Some(loc), (enabled && environment.is_some()) as i32);
    }
    let Some(environment) = environment else {
        return;
    };
    if let Some(loc) = &program.u_env_intensity {
        gl.uniform1f(Some(loc), intensity);
    }
    if let Some(loc) = &program.u_env_specular_lods {
        gl.uniform1f(Some(loc), (environment.specular_levels.max(1) - 1) as f32);
    }
    if let Some(loc) = &program.u_env_irradiance {
        gl.active_texture(Gl::TEXTURE3);
        gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(&environment.irradiance));
        gl.uniform1i(Some(loc), 3);
    }
    if let Some(loc) = &program.u_env_specular {
        gl.active_texture(Gl::TEXTURE4);
        gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(&environment.specular));
        gl.uniform1i(Some(loc), 4);
    }
    if let Some(loc) = &program.u_env_brdf {
        gl.active_texture(Gl::TEXTURE5);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&environment.brdf));
        gl.uniform1i(Some(loc), 5);
    }
    gl.active_texture(Gl::TEXTURE0);
}

/// Draw the sky with the fullscreen triangle before any geometry.
///
/// Depth test/writes are disabled so the sky cannot occlude the scene, and
/// restored afterwards because `render_scene_pass` expects the renderer's
/// default state.
fn draw_environment_background(
    gl: &Gl,
    environment: &Environment,
    inverse_view_projection: &Mat4,
    intensity: f32,
) {
    gl.disable(Gl::DEPTH_TEST);
    gl.depth_mask(false);
    gl.disable(Gl::CULL_FACE);
    gl.use_program(Some(&environment.background_program));
    gl.bind_vertex_array(Some(&environment.vao));
    gl.active_texture(Gl::TEXTURE3);
    gl.bind_texture(Gl::TEXTURE_2D, Some(&environment.source));
    if let Some(loc) = &environment.u_background_equirect {
        gl.uniform1i(Some(loc), 3);
    }
    if let Some(loc) = &environment.u_background_inv_view_proj {
        gl.uniform_matrix4fv_with_f32_array(
            Some(loc),
            false,
            &inverse_view_projection.to_cols_array(),
        );
    }
    if let Some(loc) = &environment.u_background_intensity {
        gl.uniform1f(Some(loc), intensity);
    }
    gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    gl.bind_vertex_array(None);
    gl.active_texture(Gl::TEXTURE0);
    gl.depth_mask(true);
    gl.enable(Gl::DEPTH_TEST);
    gl.enable(Gl::CULL_FACE);
    gl.use_program(None);
}

fn build_scene_program(gl: &Gl, key: ProgramKey) -> Result<SceneProgram, String> {
    // One fragment library for both paths: `u_instanced` gates the per-instance
    // tint at runtime (P3-1), so only the vertex stage is swapped.
    let fragment_source = boxengine_shader::scene_fragment_source(
        key.shade().shader_id(),
        key.emissive(),
        key.shadow(),
        key.textured(),
    );
    let vertex_source = if key.instanced() {
        boxengine_shader::scene_vertex_source_instanced()
    } else {
        boxengine_shader::scene_vertex_source()
    };
    let program = link_program(gl, vertex_source, fragment_source)?;

    let u_model = uniform(gl, &program, "u_model");
    let u_normal_matrix = uniform(gl, &program, "u_normal_matrix");
    let u_view = uniform(gl, &program, "u_view");
    let u_proj = uniform(gl, &program, "u_proj");
    let u_base_color = uniform(gl, &program, "u_base_color");
    let u_material = uniform(gl, &program, "u_material");
    let u_alpha_cutoff = uniform(gl, &program, "u_alpha_cutoff");
    let u_uv_transform = uniform(gl, &program, "u_uv_transform");
    let u_uv_rotation = uniform(gl, &program, "u_uv_rotation");
    let u_emissive = uniform(gl, &program, "u_emissive");
    let u_instanced = uniform(gl, &program, "u_instanced");
    let u_view_pos = uniform(gl, &program, "u_view_pos");
    let u_ambient = uniform(gl, &program, "u_ambient");
    let u_light_count = uniform(gl, &program, "u_light_count");
    let u_light_type = uniform(gl, &program, "u_light_type");
    let u_light_pos = uniform(gl, &program, "u_light_pos");
    let u_light_dir = uniform(gl, &program, "u_light_dir");
    let u_light_color = uniform(gl, &program, "u_light_color");
    let u_light_param = uniform(gl, &program, "u_light_param");
    let u_hemi_sky = uniform(gl, &program, "u_hemi_sky");
    let u_hemi_ground = uniform(gl, &program, "u_hemi_ground");
    let u_hemi_intensity = uniform(gl, &program, "u_hemi_intensity");
    let u_shadow_map = uniform(gl, &program, "u_shadow_map");
    let u_cascade_matrices = uniform(gl, &program, "u_cascade_matrices");
    let u_cascade_splits = uniform(gl, &program, "u_cascade_splits");
    let u_cascade_count = uniform(gl, &program, "u_cascade_count");
    let u_cascade_grid = uniform(gl, &program, "u_cascade_grid");
    let u_cascade_forward = uniform(gl, &program, "u_cascade_forward");
    let u_cascade_blend = uniform(gl, &program, "u_cascade_blend");
    let u_shadow_atlas = uniform(gl, &program, "u_shadow_atlas");
    let u_light_shadow = uniform(gl, &program, "u_light_shadow");
    let u_point_shadow_matrix = uniform(gl, &program, "u_point_shadow_matrix");
    let u_spot_shadow_matrix = uniform(gl, &program, "u_spot_shadow_matrix");
    let u_dir_shadow_enabled = uniform(gl, &program, "u_dir_shadow_enabled");
    let u_shadow_atlas_grid = uniform(gl, &program, "u_shadow_atlas_grid");
    let u_base_color_texture = uniform(gl, &program, "u_base_color_texture");
    let u_metallic_roughness_texture = uniform(gl, &program, "u_metallic_roughness_texture");
    let u_normal_texture = uniform(gl, &program, "u_normal_texture");
    let u_occlusion_texture = uniform(gl, &program, "u_occlusion_texture");
    let u_emissive_texture = uniform(gl, &program, "u_emissive_texture");
    let u_roughness_texture = uniform(gl, &program, "u_roughness_texture");
    let u_metalness_texture = uniform(gl, &program, "u_metalness_texture");
    let u_alpha_texture = uniform(gl, &program, "u_alpha_texture");
    let u_map_flags = uniform(gl, &program, "u_map_flags");
    let u_extra_map_flags = uniform(gl, &program, "u_extra_map_flags");
    let u_map_uv_mask = uniform(gl, &program, "u_map_uv_mask");
    let u_map_uv_a: Vec<Option<WebGlUniformLocation>> = (0..8)
        .map(|index| uniform(gl, &program, &format!("u_map_uv_a[{index}]")))
        .collect();
    let u_map_uv_b: Vec<Option<WebGlUniformLocation>> = (0..8)
        .map(|index| uniform(gl, &program, &format!("u_map_uv_b[{index}]")))
        .collect();
    let u_normal_scale = uniform(gl, &program, "u_normal_scale");
    let u_occlusion_strength = uniform(gl, &program, "u_occlusion_strength");
    let u_tangent_ready = uniform(gl, &program, "u_tangent_ready");
    let u_env_irradiance = uniform(gl, &program, "u_env_irradiance");
    let u_env_specular = uniform(gl, &program, "u_env_specular");
    let u_env_brdf = uniform(gl, &program, "u_env_brdf");
    let u_env_enabled = uniform(gl, &program, "u_env_enabled");
    let u_env_intensity = uniform(gl, &program, "u_env_intensity");
    let u_env_specular_lods = uniform(gl, &program, "u_env_specular_lods");

    // Uniform values live on the program object, so gating the per-instance
    // tint once here is enough — the value never changes for a given key.
    // `uniform*` only applies to the *current* program, hence the bind.
    //
    // The IBL sampler units are *also* assigned here, not just in
    // `apply_environment`: WebGL2 rejects a draw when two active samplers of
    // different types point at the same unit, and unassigned samplers default
    // to unit 0. A textured program (base colour on 2, shadow map on 1) would
    // otherwise collide with the cube/2D environment samplers on unit 0 even
    // when `u_env_enabled` is 0 — the branch is runtime, the samplers are
    // still active. Reserving 3/4/5 up front keeps every program drawable
    // with or without a baked environment.
    gl.use_program(Some(&program));
    if let Some(loc) = &u_instanced {
        gl.uniform1i(Some(loc), key.instanced() as i32);
    }
    if let Some(loc) = &u_alpha_cutoff {
        gl.uniform1f(Some(loc), 0.0);
    }
    if let Some(loc) = &u_env_irradiance {
        gl.uniform1i(Some(loc), 3);
    }
    if let Some(loc) = &u_env_specular {
        gl.uniform1i(Some(loc), 4);
    }
    if let Some(loc) = &u_env_brdf {
        gl.uniform1i(Some(loc), 5);
    }
    if let Some(loc) = &u_env_enabled {
        gl.uniform1i(Some(loc), 0);
    }
    if let Some(loc) = &u_env_intensity {
        gl.uniform1f(Some(loc), 1.0);
    }
    if let Some(loc) = &u_env_specular_lods {
        gl.uniform1f(Some(loc), 1.0);
    }
    // Shadow sampler units are reserved here for the same reason as the IBL
    // units above: every active sampler must point at a distinct, complete
    // unit even on frames where its branch is not taken.
    if let Some(loc) = &u_shadow_map {
        gl.uniform1i(Some(loc), 1);
    }
    if let Some(loc) = &u_shadow_atlas {
        gl.uniform1i(Some(loc), 6);
    }
    if let Some(loc) = &u_dir_shadow_enabled {
        gl.uniform1i(Some(loc), 0);
    }
    if let Some(loc) = &u_cascade_count {
        gl.uniform1i(Some(loc), 0);
    }
    if let Some(loc) = &u_cascade_splits {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_cascade_forward {
        gl.uniform4f(Some(loc), 0.0, 0.0, -1.0, 0.0);
    }
    if let Some(loc) = &u_cascade_grid {
        gl.uniform4f(
            Some(loc),
            CASCADE_GRID_COLUMNS as f32,
            CASCADE_GRID_ROWS as f32,
            0.0,
            0.0,
        );
    }
    if let Some(loc) = &u_shadow_atlas_grid {
        gl.uniform4f(
            Some(loc),
            SHADOW_ATLAS_COLUMNS as f32,
            SHADOW_ATLAS_ROWS as f32,
            0.0,
            0.0,
        );
    }
    // PBR map samplers reserve units 7-10 and 11/14/15 (disjoint from legacy
    // base colour 2, shadows 1/6, IBL cube/BRDF 3/4/5 and the 16-unit WebGL2
    // guarantee).
    for (loc, unit) in [
        (&u_metallic_roughness_texture, 7),
        (&u_normal_texture, 8),
        (&u_occlusion_texture, 9),
        (&u_emissive_texture, 10),
        (&u_roughness_texture, 11),
        (&u_metalness_texture, 14),
        (&u_alpha_texture, 15),
    ] {
        if let Some(loc) = loc {
            gl.uniform1i(Some(loc), unit);
        }
    }
    if let Some(loc) = &u_map_flags {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_extra_map_flags {
        gl.uniform3f(Some(loc), 0.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_map_uv_mask {
        gl.uniform1i(Some(loc), 0);
    }
    for loc in &u_map_uv_a {
        if let Some(loc) = loc {
            gl.uniform4f(Some(loc), 1.0, 1.0, 0.0, 0.0);
        }
    }
    for loc in &u_map_uv_b {
        if let Some(loc) = loc {
            gl.uniform4f(Some(loc), 1.0, 0.0, 0.0, 0.0);
        }
    }
    if let Some(loc) = &u_normal_scale {
        gl.uniform2f(Some(loc), 1.0, 1.0);
    }
    if let Some(loc) = &u_occlusion_strength {
        gl.uniform1f(Some(loc), 1.0);
    }
    if let Some(loc) = &u_tangent_ready {
        gl.uniform1f(Some(loc), 0.0);
    }
    gl.use_program(None);

    Ok(SceneProgram {
        program,
        u_model,
        u_normal_matrix,
        u_view,
        u_proj,
        u_base_color,
        u_material,
        u_alpha_cutoff,
        u_uv_transform,
        u_uv_rotation,
        u_emissive,
        u_view_pos,
        u_ambient,
        u_light_count,
        u_light_type,
        u_light_pos,
        u_light_dir,
        u_light_color,
        u_light_param,
        u_hemi_sky,
        u_hemi_ground,
        u_hemi_intensity,
        u_shadow_map,
        u_cascade_matrices,
        u_cascade_splits,
        u_cascade_count,
        u_cascade_grid,
        u_cascade_forward,
        u_cascade_blend,
        u_shadow_atlas,
        u_light_shadow,
        u_point_shadow_matrix,
        u_spot_shadow_matrix,
        u_dir_shadow_enabled,
        u_shadow_atlas_grid,
        u_base_color_texture,
        u_metallic_roughness_texture,
        u_normal_texture,
        u_occlusion_texture,
        u_emissive_texture,
        u_roughness_texture,
        u_metalness_texture,
        u_alpha_texture,
        u_map_flags,
        u_extra_map_flags,
        u_map_uv_mask,
        u_map_uv_a,
        u_map_uv_b,
        u_normal_scale,
        u_occlusion_strength,
        u_tangent_ready,
        u_env_irradiance,
        u_env_specular,
        u_env_brdf,
        u_env_enabled,
        u_env_intensity,
        u_env_specular_lods,
    })
}

/// Compile the depth-only program used by the shadow pass.
fn build_shadow_program(gl: &Gl) -> Result<ShadowProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::shadow_vertex_source(),
        boxengine_shader::shadow_fragment_source(),
    )?;
    let u_base_color_texture = uniform(gl, &program, "u_base_color_texture");
    let u_alpha_cutoff = uniform(gl, &program, "u_alpha_cutoff");
    let u_material_alpha = uniform(gl, &program, "u_material_alpha");
    let u_uv_transform = uniform(gl, &program, "u_uv_transform");
    let u_uv_rotation = uniform(gl, &program, "u_uv_rotation");
    gl.use_program(Some(&program));
    if let Some(loc) = &u_base_color_texture {
        gl.uniform1i(Some(loc), 2);
    }
    if let Some(loc) = &u_alpha_cutoff {
        gl.uniform1f(Some(loc), 0.0);
    }
    if let Some(loc) = &u_material_alpha {
        gl.uniform1f(Some(loc), 1.0);
    }
    if let Some(loc) = &u_uv_transform {
        gl.uniform4f(Some(loc), 1.0, 1.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_uv_rotation {
        gl.uniform4f(Some(loc), 1.0, 0.0, 0.0, 0.0);
    }
    gl.use_program(None);
    Ok(ShadowProgram {
        u_model: uniform(gl, &program, "u_model"),
        u_light_view_proj: uniform(gl, &program, "u_light_view_proj"),
        u_base_color_texture,
        u_alpha_cutoff,
        u_material_alpha,
        u_uv_transform,
        u_uv_rotation,
        program,
    })
}

/// Compile the depth-only program for GPU-instanced shadow casters.
fn build_instanced_shadow_program(gl: &Gl) -> Result<ShadowProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::shadow_vertex_source_instanced(),
        boxengine_shader::shadow_fragment_source(),
    )?;
    let u_base_color_texture = uniform(gl, &program, "u_base_color_texture");
    let u_alpha_cutoff = uniform(gl, &program, "u_alpha_cutoff");
    let u_material_alpha = uniform(gl, &program, "u_material_alpha");
    let u_uv_transform = uniform(gl, &program, "u_uv_transform");
    let u_uv_rotation = uniform(gl, &program, "u_uv_rotation");
    gl.use_program(Some(&program));
    if let Some(loc) = &u_base_color_texture {
        gl.uniform1i(Some(loc), 2);
    }
    if let Some(loc) = &u_alpha_cutoff {
        gl.uniform1f(Some(loc), 0.0);
    }
    if let Some(loc) = &u_material_alpha {
        gl.uniform1f(Some(loc), 1.0);
    }
    if let Some(loc) = &u_uv_transform {
        gl.uniform4f(Some(loc), 1.0, 1.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_uv_rotation {
        gl.uniform4f(Some(loc), 1.0, 0.0, 0.0, 0.0);
    }
    gl.use_program(None);
    Ok(ShadowProgram {
        u_model: uniform(gl, &program, "u_model"),
        u_light_view_proj: uniform(gl, &program, "u_light_view_proj"),
        u_base_color_texture,
        u_alpha_cutoff,
        u_material_alpha,
        u_uv_transform,
        u_uv_rotation,
        program,
    })
}

/// Create the offscreen cascade depth atlas (P3-13).
///
/// Returns `None` (instead of an error) when the browser lacks depth-texture
/// support, so the renderer can fall back to unshadowed rendering.
fn build_cascade_shadow_map(
    gl: &Gl,
    tile: u32,
    width: u32,
    height: u32,
) -> Option<CascadeShadowMap> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        Gl::DEPTH_COMPONENT24 as i32,
        width as i32,
        height as i32,
        0,
        Gl::DEPTH_COMPONENT,
        Gl::UNSIGNED_INT,
        None,
    )
    .ok()?;

    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::DEPTH_ATTACHMENT,
        Gl::TEXTURE_2D,
        Some(&texture),
        0,
    );
    // No colour attachment: only the depth test matters here.
    let no_color = js_sys::Array::new();
    no_color.push(&Gl::NONE.into());
    gl.draw_buffers(&no_color);
    gl.read_buffer(Gl::NONE);

    let complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    gl.bind_texture(Gl::TEXTURE_2D, None);

    if complete {
        Some(CascadeShadowMap {
            fbo,
            texture,
            width,
            height,
            tile,
        })
    } else {
        gl.delete_framebuffer(Some(&fbo));
        gl.delete_texture(Some(&texture));
        None
    }
}

/// Create the P3-12 punctual shadow depth atlas.
///
/// Same contract as [`build_cascade_shadow_map`]: `None` disables shadows
/// rather than failing renderer construction.
fn build_shadow_atlas(gl: &Gl, tile: u32, width: u32, height: u32) -> Option<ShadowAtlas> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        Gl::DEPTH_COMPONENT24 as i32,
        width as i32,
        height as i32,
        0,
        Gl::DEPTH_COMPONENT,
        Gl::UNSIGNED_INT,
        None,
    )
    .ok()?;

    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::DEPTH_ATTACHMENT,
        Gl::TEXTURE_2D,
        Some(&texture),
        0,
    );
    let no_color = js_sys::Array::new();
    no_color.push(&Gl::NONE.into());
    gl.draw_buffers(&no_color);
    gl.read_buffer(Gl::NONE);

    let complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    gl.bind_texture(Gl::TEXTURE_2D, None);

    if complete {
        Some(ShadowAtlas {
            fbo,
            texture,
            width,
            height,
            tile,
        })
    } else {
        gl.delete_framebuffer(Some(&fbo));
        gl.delete_texture(Some(&texture));
        None
    }
}

/// Create the offscreen scene target (colour + depth, optional MSAA).
///
/// `samples` is clamped to the device's `MAX_SAMPLES`; `1` means no
/// multisample framebuffer is created at all. Returns `None` when the
/// framebuffer is incomplete, in which case the renderer draws straight to
/// the canvas.
fn build_scene_target(
    gl: &Gl,
    width: u32,
    height: u32,
    samples: u32,
    hdr: bool,
) -> Option<SceneTarget> {
    let hdr = hdr
        && gl
            .get_extension("EXT_color_buffer_float")
            .ok()
            .flatten()
            .is_some();
    if hdr {
        if let Some(target) = build_scene_target_format(gl, width, height, samples, true) {
            return Some(target);
        }
        // Float targets are optional: fall through to RGBA8 rather than losing
        // the whole offscreen path on a driver that advertises but rejects it.
    }
    build_scene_target_format(gl, width, height, samples, false)
}

fn build_scene_target_format(
    gl: &Gl,
    width: u32,
    height: u32,
    samples: u32,
    hdr: bool,
) -> Option<SceneTarget> {
    if width == 0 || height == 0 {
        return None;
    }

    let (internal_format, upload_type) = if hdr {
        (Gl::RGBA16F, Gl::HALF_FLOAT)
    } else {
        (Gl::RGBA8, Gl::UNSIGNED_BYTE)
    };
    let max_samples = gl
        .get_parameter(Gl::MAX_SAMPLES)
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as u32;
    let samples = samples.min(max_samples).max(1);

    // Single-sample resolve target: colour texture + depth renderbuffer.
    let color_tex = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&color_tex));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        internal_format as i32,
        width as i32,
        height as i32,
        0,
        Gl::RGBA,
        upload_type,
        None,
    )
    .ok()?;

    let resolve_depth = gl.create_renderbuffer()?;
    gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(&resolve_depth));
    gl.renderbuffer_storage(
        Gl::RENDERBUFFER,
        Gl::DEPTH_COMPONENT24,
        width as i32,
        height as i32,
    );
    gl.bind_renderbuffer(Gl::RENDERBUFFER, None);

    let resolve_fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&resolve_fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&color_tex),
        0,
    );
    gl.framebuffer_renderbuffer(
        Gl::FRAMEBUFFER,
        Gl::DEPTH_ATTACHMENT,
        Gl::RENDERBUFFER,
        Some(&resolve_depth),
    );
    let resolve_ok = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);

    if !resolve_ok {
        gl.delete_framebuffer(Some(&resolve_fbo));
        gl.delete_renderbuffer(Some(&resolve_depth));
        gl.delete_texture(Some(&color_tex));
        return None;
    }

    // Multisample target (only when the device actually supports it).
    let (ms_fbo, ms_color, ms_depth) = if samples > 1 {
        let color = gl.create_renderbuffer()?;
        gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(&color));
        gl.renderbuffer_storage_multisample(
            Gl::RENDERBUFFER,
            samples as i32,
            internal_format,
            width as i32,
            height as i32,
        );
        let depth = gl.create_renderbuffer()?;
        gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(&depth));
        gl.renderbuffer_storage_multisample(
            Gl::RENDERBUFFER,
            samples as i32,
            Gl::DEPTH_COMPONENT24,
            width as i32,
            height as i32,
        );
        gl.bind_renderbuffer(Gl::RENDERBUFFER, None);

        let fbo = gl.create_framebuffer()?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
        gl.framebuffer_renderbuffer(
            Gl::FRAMEBUFFER,
            Gl::COLOR_ATTACHMENT0,
            Gl::RENDERBUFFER,
            Some(&color),
        );
        gl.framebuffer_renderbuffer(
            Gl::FRAMEBUFFER,
            Gl::DEPTH_ATTACHMENT,
            Gl::RENDERBUFFER,
            Some(&depth),
        );
        let complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        if complete {
            (Some(fbo), Some(color), Some(depth))
        } else {
            gl.delete_framebuffer(Some(&fbo));
            gl.delete_renderbuffer(Some(&color));
            gl.delete_renderbuffer(Some(&depth));
            (None, None, None)
        }
    } else {
        (None, None, None)
    };

    let actual_samples = if ms_fbo.is_some() { samples } else { 1 };
    Some(SceneTarget {
        ms_fbo,
        ms_color,
        ms_depth,
        resolve_fbo,
        resolve_depth,
        color_tex,
        width,
        height,
        samples: actual_samples,
        hdr,
    })
}

/// Compile the fullscreen post pass for one (tone map, colour space) pair.
fn build_post_program(
    gl: &Gl,
    tone: ToneMapping,
    space: OutputColorSpace,
) -> Result<PostProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::post_vertex_source(),
        boxengine_shader::post_fragment_source(tone.shader_id(), space == OutputColorSpace::Srgb),
    )?;

    let vao = gl
        .create_vertex_array()
        .ok_or_else(|| "create_vertex_array returned None".to_string())?;

    let u_ao = uniform(gl, &program, "u_ao");
    let u_ao_strength = uniform(gl, &program, "u_ao_strength");
    let u_bloom = uniform(gl, &program, "u_bloom");
    let u_bloom_intensity = uniform(gl, &program, "u_bloom_intensity");
    let u_depth = uniform(gl, &program, "u_depth");
    let u_dof = uniform(gl, &program, "u_dof");
    let u_dof_depth = uniform(gl, &program, "u_dof_depth");
    let u_outline = uniform(gl, &program, "u_outline");
    let u_vignette = uniform(gl, &program, "u_vignette");
    let u_resolution = uniform(gl, &program, "u_resolution");
    // Reserve sampler units and start every optional effect disabled; the
    // post pass can then be linked before their targets exist.
    gl.use_program(Some(&program));
    if let Some(loc) = &u_ao {
        gl.uniform1i(Some(loc), 7);
    }
    if let Some(loc) = &u_ao_strength {
        gl.uniform1f(Some(loc), 0.0);
    }
    if let Some(loc) = &u_bloom {
        gl.uniform1i(Some(loc), 10);
    }
    if let Some(loc) = &u_bloom_intensity {
        gl.uniform1f(Some(loc), 0.0);
    }
    if let Some(loc) = &u_depth {
        gl.uniform1i(Some(loc), 11);
    }
    if let Some(loc) = &u_dof {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_dof_depth {
        gl.uniform4f(Some(loc), 0.1, 500.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_outline {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_vignette {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    if let Some(loc) = &u_resolution {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    gl.use_program(None);

    Ok(PostProgram {
        u_source: uniform(gl, &program, "u_source"),
        u_exposure: uniform(gl, &program, "u_exposure"),
        u_ao,
        u_ao_strength,
        u_bloom,
        u_bloom_intensity,
        u_depth,
        u_dof,
        u_dof_depth,
        u_outline,
        u_vignette,
        u_resolution,
        program,
        vao,
    })
}

fn build_ssao_program_with(
    gl: &Gl,
    source: &str,
) -> Result<SsaoProgram, String> {
    let program = link_program(gl, boxengine_shader::post_vertex_source(), source)?;
    let values = SsaoProgram {
        u_depth: uniform(gl, &program, "u_depth"),
        u_inv_proj: uniform(gl, &program, "u_inv_proj"),
        u_proj: uniform(gl, &program, "u_proj"),
        u_resolution: uniform(gl, &program, "u_resolution"),
        u_radius: uniform(gl, &program, "u_radius"),
        u_bias: uniform(gl, &program, "u_bias"),
        u_power: uniform(gl, &program, "u_power"),
        program,
    };
    // Reserve the depth sampler unit at link time so it never collides with
    // the post pass's unit 0 or the environment/shadow units.
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_depth {
        gl.uniform1i(Some(loc), 8);
    }
    gl.use_program(None);
    Ok(values)
}

fn build_ssao_program(gl: &Gl) -> Result<SsaoProgram, String> {
    build_ssao_program_with(gl, boxengine_shader::ssao_fragment_source())
}

fn build_hdao_program(gl: &Gl) -> Result<SsaoProgram, String> {
    build_ssao_program_with(gl, boxengine_shader::hdao_fragment_source())
}

fn build_ssao_blur_program(gl: &Gl) -> Result<SsaoBlurProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::post_vertex_source(),
        boxengine_shader::ssao_blur_fragment_source(),
    )?;
    let values = SsaoBlurProgram {
        u_ao: uniform(gl, &program, "u_ao"),
        u_texel: uniform(gl, &program, "u_texel"),
        u_depth: uniform(gl, &program, "u_depth"),
        u_depth_range: uniform(gl, &program, "u_depth_range"),
        program,
    };
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_ao {
        gl.uniform1i(Some(loc), 9);
    }
    if let Some(loc) = &values.u_depth {
        gl.uniform1i(Some(loc), 8);
    }
    gl.use_program(None);
    Ok(values)
}

/// Create one RGBA8 colour target for the AO buffers.
fn create_color_texture(
    gl: &Gl,
    width: u32,
    height: u32,
    hdr: bool,
) -> Option<WebGlTexture> {
    let (internal_format, upload_type) = if hdr {
        (Gl::RGBA16F, Gl::HALF_FLOAT)
    } else {
        (Gl::RGBA8, Gl::UNSIGNED_BYTE)
    };
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        internal_format as i32,
        width as i32,
        height as i32,
        0,
        Gl::RGBA,
        upload_type,
        None,
    )
    .ok()?;
    gl.bind_texture(Gl::TEXTURE_2D, None);
    Some(texture)
}

fn create_ssao_color_texture(gl: &Gl, width: u32, height: u32) -> Option<WebGlTexture> {
    create_color_texture(gl, width, height, false)
}

/// Build the SSAO depth prepass, half-resolution AO/blur targets and programs.
/// Build the shared full-resolution depth prepass (SSAO / DOF / outline).
fn build_post_depth(gl: &Gl, width: u32, height: u32) -> Option<PostDepth> {
    if width == 0 || height == 0 {
        return None;
    }
    let tex = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&tex));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        Gl::DEPTH_COMPONENT24 as i32,
        width as i32,
        height as i32,
        0,
        Gl::DEPTH_COMPONENT,
        Gl::UNSIGNED_INT,
        None,
    )
    .ok()?;
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::DEPTH_ATTACHMENT,
        Gl::TEXTURE_2D,
        Some(&tex),
        0,
    );
    let no_color = js_sys::Array::new();
    no_color.push(&Gl::NONE.into());
    gl.draw_buffers(&no_color);
    gl.read_buffer(Gl::NONE);
    let complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    gl.bind_texture(Gl::TEXTURE_2D, None);
    if complete {
        Some(PostDepth {
            fbo,
            tex,
            width,
            height,
        })
    } else {
        gl.delete_framebuffer(Some(&fbo));
        gl.delete_texture(Some(&tex));
        None
    }
}

fn destroy_post_depth(gl: &Gl, depth: PostDepth) {
    gl.delete_framebuffer(Some(&depth.fbo));
    gl.delete_texture(Some(&depth.tex));
}

/// Build the half-resolution AO / blur buffers and SSAO programs.
fn build_ssao_resources(gl: &Gl, width: u32, height: u32) -> Option<SsaoResources> {
    if width == 0 || height == 0 {
        return None;
    }
    let ao_width = (width / 2).max(1);
    let ao_height = (height / 2).max(1);

    let ao_tex = create_ssao_color_texture(gl, ao_width, ao_height)?;
    let ao_fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&ao_fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&ao_tex),
        0,
    );
    let ao_complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);

    let blur_tex = create_ssao_color_texture(gl, ao_width, ao_height)?;
    let blur_fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&blur_fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&blur_tex),
        0,
    );
    let blur_complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);

    if !ao_complete || !blur_complete {
        gl.delete_framebuffer(Some(&ao_fbo));
        gl.delete_texture(Some(&ao_tex));
        gl.delete_framebuffer(Some(&blur_fbo));
        gl.delete_texture(Some(&blur_tex));
        return None;
    }

    let ssao_program = match build_ssao_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_framebuffer(Some(&ao_fbo));
            gl.delete_texture(Some(&ao_tex));
            gl.delete_framebuffer(Some(&blur_fbo));
            gl.delete_texture(Some(&blur_tex));
            return None;
        }
    };
    let hdao_program = match build_hdao_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_program(Some(&ssao_program.program));
            gl.delete_framebuffer(Some(&ao_fbo));
            gl.delete_texture(Some(&ao_tex));
            gl.delete_framebuffer(Some(&blur_fbo));
            gl.delete_texture(Some(&blur_tex));
            return None;
        }
    };
    let blur_program = match build_ssao_blur_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_program(Some(&ssao_program.program));
            gl.delete_program(Some(&hdao_program.program));
            gl.delete_framebuffer(Some(&ao_fbo));
            gl.delete_texture(Some(&ao_tex));
            gl.delete_framebuffer(Some(&blur_fbo));
            gl.delete_texture(Some(&blur_tex));
            return None;
        }
    };
    let vao = gl.create_vertex_array()?;

    Some(SsaoResources {
        ao_fbo,
        ao_tex,
        blur_fbo,
        blur_tex,
        ao_width,
        ao_height,
        ssao_program,
        hdao_program,
        blur_program,
        vao,
    })
}

fn destroy_ssao_resources(gl: &Gl, resources: SsaoResources) {
    gl.delete_framebuffer(Some(&resources.ao_fbo));
    gl.delete_texture(Some(&resources.ao_tex));
    gl.delete_framebuffer(Some(&resources.blur_fbo));
    gl.delete_texture(Some(&resources.blur_tex));
    gl.delete_program(Some(&resources.ssao_program.program));
    gl.delete_program(Some(&resources.hdao_program.program));
    gl.delete_program(Some(&resources.blur_program.program));
    gl.delete_vertex_array(Some(&resources.vao));
}

fn build_bloom_extract_program(gl: &Gl) -> Result<BloomExtractProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::post_vertex_source(),
        boxengine_shader::bloom_extract_fragment_source(),
    )?;
    let values = BloomExtractProgram {
        u_source: uniform(gl, &program, "u_source"),
        u_threshold: uniform(gl, &program, "u_threshold"),
        u_source_texel: uniform(gl, &program, "u_source_texel"),
        program,
    };
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_source {
        gl.uniform1i(Some(loc), 0);
    }
    gl.use_program(None);
    Ok(values)
}

fn build_bloom_blur_program(gl: &Gl) -> Result<BloomBlurProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::post_vertex_source(),
        boxengine_shader::bloom_blur_fragment_source(),
    )?;
    let values = BloomBlurProgram {
        u_source: uniform(gl, &program, "u_source"),
        u_blur: uniform(gl, &program, "u_blur"),
        program,
    };
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_source {
        gl.uniform1i(Some(loc), 0);
    }
    gl.use_program(None);
    Ok(values)
}

/// Build the two half-resolution bloom ping-pong buffers.
///
/// Uses RGBA16F when the device exposes `EXT_color_buffer_float`, so the
/// bright pass and blur preserve values above 1.0 for HDR tone mapping.
fn build_bloom_resources(
    gl: &Gl,
    width: u32,
    height: u32,
    hdr: bool,
) -> Option<BloomResources> {
    let hdr = hdr
        && gl
            .get_extension("EXT_color_buffer_float")
            .ok()
            .flatten()
            .is_some();
    if hdr {
        if let Some(resources) = build_bloom_resources_format(gl, width, height, true) {
            return Some(resources);
        }
    }
    build_bloom_resources_format(gl, width, height, false)
}

fn build_bloom_resources_format(
    gl: &Gl,
    width: u32,
    height: u32,
    hdr: bool,
) -> Option<BloomResources> {
    if width == 0 || height == 0 {
        return None;
    }
    let half_width = (width / 2).max(1);
    let half_height = (height / 2).max(1);

    let tex_a = create_color_texture(gl, half_width, half_height, hdr)?;
    let fbo_a = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo_a));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&tex_a),
        0,
    );
    let a_complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);

    let tex_b = create_color_texture(gl, half_width, half_height, hdr)?;
    let fbo_b = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo_b));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&tex_b),
        0,
    );
    let b_complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);

    if !a_complete || !b_complete {
        gl.delete_framebuffer(Some(&fbo_a));
        gl.delete_texture(Some(&tex_a));
        gl.delete_framebuffer(Some(&fbo_b));
        gl.delete_texture(Some(&tex_b));
        return None;
    }

    let extract_program = match build_bloom_extract_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_framebuffer(Some(&fbo_a));
            gl.delete_texture(Some(&tex_a));
            gl.delete_framebuffer(Some(&fbo_b));
            gl.delete_texture(Some(&tex_b));
            return None;
        }
    };
    let blur_program = match build_bloom_blur_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_program(Some(&extract_program.program));
            gl.delete_framebuffer(Some(&fbo_a));
            gl.delete_texture(Some(&tex_a));
            gl.delete_framebuffer(Some(&fbo_b));
            gl.delete_texture(Some(&tex_b));
            return None;
        }
    };
    let vao = gl.create_vertex_array()?;

    Some(BloomResources {
        fbo_a,
        tex_a,
        fbo_b,
        tex_b,
        width: half_width,
        height: half_height,
        hdr,
        extract_program,
        blur_program,
        vao,
    })
}

fn destroy_bloom_resources(gl: &Gl, resources: BloomResources) {
    gl.delete_framebuffer(Some(&resources.fbo_a));
    gl.delete_texture(Some(&resources.tex_a));
    gl.delete_framebuffer(Some(&resources.fbo_b));
    gl.delete_texture(Some(&resources.tex_b));
    gl.delete_program(Some(&resources.extract_program.program));
    gl.delete_program(Some(&resources.blur_program.program));
    gl.delete_vertex_array(Some(&resources.vao));
}

fn build_fxaa_program(gl: &Gl) -> Result<FxaaProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::post_vertex_source(),
        boxengine_shader::fxaa_fragment_source(),
    )?;
    let values = FxaaProgram {
        u_source: uniform(gl, &program, "u_source"),
        u_inv_resolution: uniform(gl, &program, "u_inv_resolution"),
        program,
    };
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_source {
        gl.uniform1i(Some(loc), 0);
    }
    gl.use_program(None);
    Ok(values)
}

/// Build the full-resolution LDR target used between post and FXAA.
/// Upload a 3D LUT (`RGBA8`, size³ texels, red fastest) as a linear 3D texture.
fn upload_lut_texture(gl: &Gl, size: u32, rgba: &[u8]) -> Result<WebGlTexture, String> {
    let texture = gl
        .create_texture()
        .ok_or_else(|| "create_texture returned None".to_string())?;
    gl.active_texture(Gl::TEXTURE0);
    gl.bind_texture(Gl::TEXTURE_3D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_3D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_3D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_3D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_3D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_3D, Gl::TEXTURE_WRAP_R, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_image_3d_with_opt_u8_array(
        Gl::TEXTURE_3D,
        0,
        Gl::RGBA8 as i32,
        size as i32,
        size as i32,
        size as i32,
        0,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        Some(rgba),
    )
    .map_err(|error| format!("LUT tex_image_3d failed: {error:?}"))?;
    gl.bind_texture(Gl::TEXTURE_3D, None);
    Ok(texture)
}

/// 1×1×1 white identity fallback for the sampler3D uniform.
fn create_default_lut_texture(gl: &Gl) -> Result<WebGlTexture, String> {
    upload_lut_texture(gl, 1, &[255, 255, 255, 255])
}

fn build_filter_program(gl: &Gl) -> Result<FilterProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::post_vertex_source(),
        boxengine_shader::filter_fragment_source(),
    )?;
    let values = FilterProgram {
        u_source: uniform(gl, &program, "u_source"),
        u_grading_a: uniform(gl, &program, "u_grading_a"),
        u_grading_b: uniform(gl, &program, "u_grading_b"),
        u_lut_params: uniform(gl, &program, "u_lut_params"),
        u_lut: uniform(gl, &program, "u_lut"),
        program,
    };
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_source {
        gl.uniform1i(Some(loc), 0);
    }
    if let Some(loc) = &values.u_lut {
        gl.uniform1i(Some(loc), 12);
    }
    if let Some(loc) = &values.u_grading_a {
        gl.uniform4f(Some(loc), 0.0, 0.0, 1.0, 1.0);
    }
    if let Some(loc) = &values.u_grading_b {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    if let Some(loc) = &values.u_lut_params {
        gl.uniform4f(Some(loc), 0.0, 0.0, 0.0, 0.0);
    }
    gl.use_program(None);
    Ok(values)
}

fn build_filter_resources(gl: &Gl, width: u32, height: u32) -> Option<FilterResources> {
    if width == 0 || height == 0 {
        return None;
    }
    let tex = create_ssao_color_texture(gl, width, height)?;
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&tex),
        0,
    );
    let complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    if !complete {
        gl.delete_framebuffer(Some(&fbo));
        gl.delete_texture(Some(&tex));
        return None;
    }
    let program = match build_filter_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_framebuffer(Some(&fbo));
            gl.delete_texture(Some(&tex));
            return None;
        }
    };
    let vao = match gl.create_vertex_array() {
        Some(vao) => vao,
        None => {
            gl.delete_program(Some(&program.program));
            gl.delete_framebuffer(Some(&fbo));
            gl.delete_texture(Some(&tex));
            return None;
        }
    };
    Some(FilterResources {
        fbo,
        tex,
        program,
        vao,
    })
}

fn destroy_filter_resources(gl: &Gl, resources: FilterResources) {
    gl.delete_framebuffer(Some(&resources.fbo));
    gl.delete_texture(Some(&resources.tex));
    gl.delete_program(Some(&resources.program.program));
    gl.delete_vertex_array(Some(&resources.vao));
}

fn build_fxaa_resources(gl: &Gl, width: u32, height: u32) -> Option<FxaaResources> {
    if width == 0 || height == 0 {
        return None;
    }
    let tex = create_ssao_color_texture(gl, width, height)?;
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&tex),
        0,
    );
    let complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    if !complete {
        gl.delete_framebuffer(Some(&fbo));
        gl.delete_texture(Some(&tex));
        return None;
    }
    let program = match build_fxaa_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_framebuffer(Some(&fbo));
            gl.delete_texture(Some(&tex));
            return None;
        }
    };
    let vao = gl.create_vertex_array()?;
    Some(FxaaResources {
        fbo,
        tex,
        width,
        height,
        program,
        vao,
    })
}

fn destroy_fxaa_resources(gl: &Gl, resources: FxaaResources) {
    gl.delete_framebuffer(Some(&resources.fbo));
    gl.delete_texture(Some(&resources.tex));
    gl.delete_program(Some(&resources.program.program));
    gl.delete_vertex_array(Some(&resources.vao));
}

fn build_particle_sim_program(gl: &Gl) -> Result<ParticleSimProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::post_vertex_source(),
        boxengine_shader::particle_sim_fragment_source(),
    )?;
    let values = ParticleSimProgram {
        u_position: uniform(gl, &program, "u_position"),
        u_velocity: uniform(gl, &program, "u_velocity"),
        u_dt: uniform(gl, &program, "u_dt"),
        u_emitter: uniform(gl, &program, "u_emitter"),
        u_physics: uniform(gl, &program, "u_physics"),
        u_time: uniform(gl, &program, "u_time"),
        program,
    };
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_position {
        gl.uniform1i(Some(loc), 12);
    }
    if let Some(loc) = &values.u_velocity {
        gl.uniform1i(Some(loc), 13);
    }
    gl.use_program(None);
    Ok(values)
}

fn build_particle_render_program(gl: &Gl) -> Result<ParticleRenderProgram, String> {
    let program = link_program(
        gl,
        boxengine_shader::particle_vertex_source(),
        boxengine_shader::particle_fragment_source(),
    )?;
    let values = ParticleRenderProgram {
        u_position: uniform(gl, &program, "u_position"),
        u_velocity: uniform(gl, &program, "u_velocity"),
        u_view_proj: uniform(gl, &program, "u_view_proj"),
        u_camera_right: uniform(gl, &program, "u_camera_right"),
        u_camera_up: uniform(gl, &program, "u_camera_up"),
        u_render: uniform(gl, &program, "u_render"),
        u_first_instance: uniform(gl, &program, "naga_vs_first_instance"),
        program,
    };
    gl.use_program(Some(&values.program));
    if let Some(loc) = &values.u_position {
        gl.uniform1i(Some(loc), 12);
    }
    if let Some(loc) = &values.u_velocity {
        gl.uniform1i(Some(loc), 13);
    }
    if let Some(loc) = &values.u_first_instance {
        gl.uniform1ui(Some(loc), 0);
    }
    gl.use_program(None);
    Ok(values)
}

/// Create one RGBA32F particle state texture.
fn create_particle_texture(
    gl: &Gl,
    width: u32,
    height: u32,
    data: Option<&[f32]>,
) -> Option<WebGlTexture> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::NEAREST as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    let upload = data.map(js_sys::Float32Array::new_from_slice);
    let pixels: Option<&js_sys::Object> = upload.as_ref().map(|array| &**array);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA32F as i32,
        width as i32,
        height as i32,
        0,
        Gl::RGBA,
        Gl::FLOAT,
        pixels,
    )
    .ok()?;
    gl.bind_texture(Gl::TEXTURE_2D, None);
    Some(texture)
}

fn build_particle_state_fbo(
    gl: &Gl,
    pos: &WebGlTexture,
    vel: &WebGlTexture,
) -> Option<WebGlFramebuffer> {
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(pos),
        0,
    );
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT1,
        Gl::TEXTURE_2D,
        Some(vel),
        0,
    );
    let buffers = js_sys::Array::new();
    buffers.push(&Gl::COLOR_ATTACHMENT0.into());
    buffers.push(&Gl::COLOR_ATTACHMENT1.into());
    gl.draw_buffers(&buffers);
    let complete = gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    if complete {
        Some(fbo)
    } else {
        gl.delete_framebuffer(Some(&fbo));
        None
    }
}

/// Build the floating-point ping-pong particle state.
fn build_particle_system(
    gl: &Gl,
    count: u32,
    emitter: [f32; 4],
    physics: [f32; 4],
) -> Option<ParticleSystem> {
    if count == 0 || gl.get_extension("EXT_color_buffer_float").ok().flatten().is_none() {
        return None;
    }
    let grid_width = PARTICLE_GRID_WIDTH;
    let grid_height = (count + grid_width - 1) / grid_width;
    let texels = (grid_width * grid_height) as usize;

    // Deterministic initial state: a disk of upward-moving particles with
    // staggered life so the fountain is busy from frame one.
    let mut rng: u32 = 0x9e37_79b9;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        (rng as f32) / (u32::MAX as f32)
    };
    let mut positions = vec![0.0f32; texels * 4];
    let mut velocities = vec![0.0f32; texels * 4];
    for index in 0..texels {
        let angle = next() * std::f32::consts::TAU;
        let radius = next().sqrt() * emitter[3].max(0.0);
        let horizontal = [angle.cos() * physics[2], 1.0, angle.sin() * physics[2]];
        let length = (horizontal[0] * horizontal[0]
            + horizontal[1] * horizontal[1]
            + horizontal[2] * horizontal[2])
            .sqrt()
            .max(1.0e-4);
        let speed = physics[1].max(0.0) * (0.65 + 0.7 * next());
        let base = index * 4;
        positions[base] = emitter[0] + angle.cos() * radius;
        positions[base + 1] = emitter[1];
        positions[base + 2] = emitter[2] + angle.sin() * radius;
        positions[base + 3] = if index < count as usize {
            physics[3].max(0.01) * (0.55 + 0.45 * next())
        } else {
            0.0
        };
        velocities[base] = horizontal[0] / length * speed;
        velocities[base + 1] = horizontal[1] / length * speed;
        velocities[base + 2] = horizontal[2] / length * speed;
        velocities[base + 3] = next();
    }

    let pos_a = create_particle_texture(gl, grid_width, grid_height, Some(&positions))?;
    let vel_a = create_particle_texture(gl, grid_width, grid_height, Some(&velocities))?;
    let pos_b = create_particle_texture(gl, grid_width, grid_height, None)?;
    let vel_b = create_particle_texture(gl, grid_width, grid_height, None)?;
    let fbo_a = build_particle_state_fbo(gl, &pos_a, &vel_a)?;
    let fbo_b = match build_particle_state_fbo(gl, &pos_b, &vel_b) {
        Some(fbo) => fbo,
        None => {
            gl.delete_framebuffer(Some(&fbo_a));
            gl.delete_texture(Some(&pos_a));
            gl.delete_texture(Some(&vel_a));
            gl.delete_texture(Some(&pos_b));
            gl.delete_texture(Some(&vel_b));
            return None;
        }
    };
    let sim_program = match build_particle_sim_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_framebuffer(Some(&fbo_a));
            gl.delete_framebuffer(Some(&fbo_b));
            gl.delete_texture(Some(&pos_a));
            gl.delete_texture(Some(&vel_a));
            gl.delete_texture(Some(&pos_b));
            gl.delete_texture(Some(&vel_b));
            return None;
        }
    };
    let render_program = match build_particle_render_program(gl) {
        Ok(program) => program,
        Err(_) => {
            gl.delete_program(Some(&sim_program.program));
            gl.delete_framebuffer(Some(&fbo_a));
            gl.delete_framebuffer(Some(&fbo_b));
            gl.delete_texture(Some(&pos_a));
            gl.delete_texture(Some(&vel_a));
            gl.delete_texture(Some(&pos_b));
            gl.delete_texture(Some(&vel_b));
            return None;
        }
    };
    let vao = gl.create_vertex_array()?;

    Some(ParticleSystem {
        fbo_a,
        fbo_b,
        pos_a,
        vel_a,
        pos_b,
        vel_b,
        sim_program,
        render_program,
        vao,
        grid_width,
        grid_height,
        count,
        read_a: true,
        time: 0.0,
    })
}

fn destroy_particle_system(gl: &Gl, system: ParticleSystem) {
    gl.delete_framebuffer(Some(&system.fbo_a));
    gl.delete_framebuffer(Some(&system.fbo_b));
    gl.delete_texture(Some(&system.pos_a));
    gl.delete_texture(Some(&system.vel_a));
    gl.delete_texture(Some(&system.pos_b));
    gl.delete_texture(Some(&system.vel_b));
    gl.delete_program(Some(&system.sim_program.program));
    gl.delete_program(Some(&system.render_program.program));
    gl.delete_vertex_array(Some(&system.vao));
}

fn build_textured_program(gl: &Gl) -> Result<TexturedProgram, String> {
    let program = link_program(gl, CUBE_VS, TEXTURED_CUBE_FS)?;
    let mesh = cube_mesh();
    let uploaded = upload_mesh(gl, &mesh, &CUBE_ATTRS)?;

    let pixels = checkerboard_pixels(64, 8, [245, 245, 245, 255], [32, 41, 66, 255]);
    let texture = gl
        .create_texture()
        .ok_or_else(|| "create_texture returned None".to_string())?;
    gl.active_texture(Gl::TEXTURE0);
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::REPEAT as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::REPEAT as i32);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA as i32,
        64,
        64,
        0,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        Some(&pixels),
    )
    .map_err(|e| format!("tex_image_2d failed: {e:?}"))?;
    gl.bind_texture(Gl::TEXTURE_2D, None);

    let u_model = uniform(gl, &program, "u_model");
    let u_normal_matrix = uniform(gl, &program, "u_normal_matrix");
    let u_view = uniform(gl, &program, "u_view");
    let u_proj = uniform(gl, &program, "u_proj");
    let u_light_dir = uniform(gl, &program, "u_light_dir");
    let u_sampler = uniform(gl, &program, "u_sampler");

    Ok(TexturedProgram {
        program,
        mesh: uploaded,
        u_model,
        u_normal_matrix,
        u_view,
        u_proj,
        u_light_dir,
        u_sampler,
        texture,
    })
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn set_mat4(gl: &Gl, location: &Option<WebGlUniformLocation>, matrix: &Mat4) {
    if let Some(loc) = location {
        let cols = matrix.to_cols_array();
        gl.uniform_matrix4fv_with_f32_array(Some(loc), false, &cols);
    }
}

/// Parse a wrap-mode name into its GL enum.
fn parse_wrap(name: &str, what: &str) -> Result<u32, String> {
    match name {
        "repeat" => Ok(Gl::REPEAT),
        "clamp" => Ok(Gl::CLAMP_TO_EDGE),
        "mirror" => Ok(Gl::MIRRORED_REPEAT),
        other => Err(format!(
            "unknown {what} `{other}` (expected repeat|clamp|mirror)"
        )),
    }
}

/// Parse a filter name into (min, mag) GL enums.
fn parse_filter(name: &str) -> Result<(u32, u32), String> {
    match name {
        "nearest" => Ok((Gl::NEAREST, Gl::NEAREST)),
        "linear" => Ok((Gl::LINEAR, Gl::LINEAR)),
        // glTF's default: trilinear, which needs a mip chain.
        "mipmap" => Ok((Gl::LINEAR_MIPMAP_LINEAR, Gl::LINEAR)),
        other => Err(format!(
            "unknown filter `{other}` (expected nearest|linear|mipmap)"
        )),
    }
}

fn parse_filter_pair(min_name: &str, mag_name: &str) -> Result<(u32, u32), String> {
    let min = match min_name {
        "nearest" => Gl::NEAREST,
        "linear" => Gl::LINEAR,
        "mipmap" => Gl::LINEAR_MIPMAP_LINEAR,
        other => {
            return Err(format!(
                "unknown min filter `{other}` (expected nearest|linear|mipmap)"
            ))
        }
    };
    let mag = match mag_name {
        "nearest" => Gl::NEAREST,
        "linear" => Gl::LINEAR,
        other => {
            return Err(format!(
                "unknown mag filter `{other}` (expected nearest|linear)"
            ))
        }
    };
    Ok((min, mag))
}

fn filter_name_from_gl(filter: u32) -> &'static str {
    match filter {
        Gl::NEAREST => "nearest",
        Gl::LINEAR => "linear",
        _ => "mipmap",
    }
}

fn is_mip_filter(filter: u32) -> bool {
    matches!(
        filter,
        Gl::LINEAR_MIPMAP_LINEAR
            | Gl::LINEAR_MIPMAP_NEAREST
            | Gl::NEAREST_MIPMAP_LINEAR
            | Gl::NEAREST_MIPMAP_NEAREST
    )
}

/// Repack separate position/normal/uv streams into the scene layout
/// `pos(3) + normal(3) + uv(2)` (stride 8).
fn interleave(positions: &[f32], normals: &[f32], uvs: &[f32], vertex_count: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(vertex_count * 8);
    for index in 0..vertex_count {
        let p = index * 3;
        let t = index * 2;
        out.extend_from_slice(&[positions[p], positions[p + 1], positions[p + 2]]);
        out.extend_from_slice(&[normals[p], normals[p + 1], normals[p + 2]]);
        if t + 1 < uvs.len() {
            out.extend_from_slice(&[uvs[t], uvs[t + 1]]);
        } else {
            out.extend_from_slice(&[0.0, 0.0]);
        }
    }
    out
}

/// Repack glTF streams into the extended stride-20 layout:
/// `pos(3) normal(3) uv0(2) color(4) tangent(4) uv1(2)`.
#[allow(clippy::too_many_arguments)]
fn interleave_extended(
    positions: &[f32],
    normals: &[f32],
    uvs: &[f32],
    uvs1: &[f32],
    colors: &[f32],
    tangents: &[f32],
    vertex_count: usize,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(vertex_count * EXTENDED_STRIDE);
    for index in 0..vertex_count {
        let p = index * 3;
        let t = index * 2;
        let c = index * 4;
        out.extend_from_slice(&[positions[p], positions[p + 1], positions[p + 2]]);
        out.extend_from_slice(&[normals[p], normals[p + 1], normals[p + 2]]);
        if t + 1 < uvs.len() {
            out.extend_from_slice(&[uvs[t], uvs[t + 1]]);
        } else {
            out.extend_from_slice(&[0.0, 0.0]);
        }
        if c + 3 < colors.len() {
            out.extend_from_slice(&colors[c..c + 4]);
        } else {
            out.extend_from_slice(&[1.0, 1.0, 1.0, 1.0]);
        }
        if c + 3 < tangents.len() {
            out.extend_from_slice(&tangents[c..c + 4]);
        } else {
            out.extend_from_slice(&[1.0, 0.0, 0.0, 1.0]);
        }
        if t + 1 < uvs1.len() {
            out.extend_from_slice(&[uvs1[t], uvs1[t + 1]]);
        } else {
            out.extend_from_slice(&[0.0, 0.0]);
        }
    }
    out
}

/// Free the GPU objects of one uploaded mesh (the CPU copy stays).
fn destroy_uploaded_mesh(gl: &Gl, uploaded: &UploadedMesh) {
    gl.delete_buffer(Some(&uploaded.vbo));
    gl.delete_buffer(Some(&uploaded.ebo));
    gl.delete_vertex_array(Some(&uploaded.vao));
}

/// Shader variant used for a scene instance in the XR path.
///
/// XR deliberately ignores shadows and GPU instancing: the stereo pass has no
/// shadow map and draws scalar instances. Base-colour textures are kept so the
/// headset shows the same albedo as the desktop view; `false` on the shadow
/// flag keeps XR on its own program object so a preceding regular frame cannot
/// leave shadow-gate uniforms enabled in the program XR reuses.
fn xr_instance_key(instance: &SceneInstance) -> ProgramKey {
    instance
        .material
        .with_shadow(false)
        .with_instanced(false)
}

/// Shader variant for an instanced group in the XR path (no shadows).
fn xr_group_key(group: &SceneInstanceGroup) -> ProgramKey {
    group.material.with_shadow(false).with_instanced(true)
}

/// Draw one scene instance with the currently bound XR program.
///
/// Uploads the same per-draw uniforms as the desktop pass (including texture
/// alpha and `alphaTest`) so XR textures/cutout cannot drift from the canvas.
fn draw_xr_instance(
    gl: &Gl,
    program: &SceneProgram,
    instance: &SceneInstance,
    scene: &SceneMeshes,
    custom: &[Option<CustomMesh>],
    textures: &[Option<TextureSlot>],
    default_texture: Option<&WebGlTexture>,
) -> bool {
    let Some((vao, index_count)) = mesh_binding(scene, custom, instance.mesh) else {
        return false;
    };
    gl.bind_vertex_array(Some(vao));
    let model = instance.model_matrix();
    set_scene_draw_uniforms(
        gl,
        program,
        &model,
        &instance.color,
        &instance.material_params,
        instance.alpha_cutoff,
        &instance.uv_transform,
        &instance.uv_rotation,
        &instance.emissive,
        &instance.maps,
        instance.texture,
        mesh_has_tangent(scene, custom, instance.mesh),
    );
    bind_scene_texture(gl, program, instance.texture, textures, default_texture);
    bind_scene_material_maps(gl, program, &instance.maps, textures, default_texture);
    if instance.double_sided {
        gl.disable(Gl::CULL_FACE);
    }
    gl.draw_elements_with_i32(Gl::TRIANGLES, index_count, Gl::UNSIGNED_INT, 0);
    if instance.double_sided {
        gl.enable(Gl::CULL_FACE);
    }
    true
}

/// Draw one instanced group with the currently bound XR program.
///
/// Returns the number of instances submitted, or `None` when the binding is
/// gone/stale. Textures and `alphaTest` follow the desktop instanced path.
fn draw_xr_instance_group(
    gl: &Gl,
    program: &SceneProgram,
    group: &SceneInstanceGroup,
    binding: &InstancedBinding,
    textures: &[Option<TextureSlot>],
    default_texture: Option<&WebGlTexture>,
) -> Option<usize> {
    if binding.version != group.version {
        return None;
    }
    let usable = group
        .count
        .min(group.matrices.len() / 16)
        .min(group.colors.len() / 4)
        .min(group.cutoffs.len());
    if usable == 0 {
        return None;
    }
    bind_scene_texture(gl, program, group.texture, textures, default_texture);
    bind_scene_material_maps(gl, program, &group.maps, textures, default_texture);
    set_scene_draw_uniforms(
        gl,
        program,
        &group.model,
        &group.color,
        &group.material_params,
        group.alpha_cutoff,
        &group.uv_transform,
        &group.uv_rotation,
        &group.emissive,
        &group.maps,
        group.texture,
        false,
    );
    gl.bind_vertex_array(Some(&binding.vao));
    if group.double_sided {
        gl.disable(Gl::CULL_FACE);
    }
    gl.draw_elements_instanced_with_i32(
        Gl::TRIANGLES,
        binding.index_count,
        Gl::UNSIGNED_INT,
        0,
        usable as i32,
    );
    if group.double_sided {
        gl.enable(Gl::CULL_FACE);
    }
    Some(usable)
}

/// Draw one controller/reticle overlay with the unlit XR program.
fn draw_xr_overlay(
    gl: &Gl,
    scene: &SceneMeshes,
    custom: &[Option<CustomMesh>],
    program: &SceneProgram,
    overlay: &XrOverlay,
) {
    let Some((vao, index_count)) = mesh_binding(scene, custom, overlay.mesh) else {
        return;
    };
    gl.bind_vertex_array(Some(vao));
    set_model_and_normal(gl, &program.u_model, &program.u_normal_matrix, &overlay.model);
    if let Some(loc) = &program.u_base_color {
        gl.uniform3f(
            Some(loc),
            overlay.color[0],
            overlay.color[1],
            overlay.color[2],
        );
    }
    if let Some(loc) = &program.u_emissive {
        gl.uniform3f(
            Some(loc),
            overlay.emissive[0],
            overlay.emissive[1],
            overlay.emissive[2],
        );
    }
    gl.draw_elements_with_i32(Gl::TRIANGLES, index_count, Gl::UNSIGNED_INT, 0);
}

/// VAO + index count for one mesh kind: built-in primitives come from the
/// shared table, uploaded geometry from the custom table.
///
/// Kept as a free function taking both tables so draw loops can borrow the
/// fields disjointly while a cached program is still borrowed.
fn mesh_binding<'a>(
    scene: &'a SceneMeshes,
    custom: &'a [Option<CustomMesh>],
    mesh: SceneMesh,
) -> Option<(&'a WebGlVertexArrayObject, i32)> {
    let slot = mesh.slot();
    if slot < SceneMesh::PRIMITIVE_COUNT {
        let uploaded = &scene.meshes[slot];
        return Some((&uploaded.vao, uploaded.index_count));
    }
    let custom = custom.get(slot - SceneMesh::PRIMITIVE_COUNT)?.as_ref()?;
    Some((&custom.uploaded.vao, custom.uploaded.index_count))
}

/// Allocate and upload an RGBA8 2D texture with the requested sampler state.
fn upload_rgba_texture(
    gl: &Gl,
    width: u32,
    height: u32,
    pixels: &[u8],
    wrap_s: u32,
    wrap_t: u32,
    min_filter: u32,
    mag_filter: u32,
) -> Result<WebGlTexture, String> {
    upload_rgba_texture_with_mips(
        gl,
        width,
        height,
        pixels,
        &[],
        wrap_s,
        wrap_t,
        min_filter,
        mag_filter,
    )
}

/// Apply `TEXTURE_MAX_ANISOTROPY_EXT` to a mipmapped texture (P4-10 follow-up).
///
/// Returns the level the driver accepted (0 when the extension is absent or
/// the request is ≤1). Anisotropic filtering only affects mipmapped sampling,
/// so callers gate on `is_mip_filter`.
fn apply_texture_anisotropy(
    gl: &Gl,
    texture: &WebGlTexture,
    requested: u32,
    device_max: u32,
) -> u32 {
    if requested <= 1 || device_max <= 1 {
        return 0;
    }
    let level = requested.min(device_max);
    gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
    gl.tex_parameterf(
        Gl::TEXTURE_2D,
        MAX_TEXTURE_MAX_ANISOTROPY_EXT,
        level as f32,
    );
    gl.get_tex_parameter(Gl::TEXTURE_2D, MAX_TEXTURE_MAX_ANISOTROPY_EXT)
        .as_f64()
        .map(|value| value.max(0.0) as u32)
        .unwrap_or(level)
}

/// Upload a base level and, when provided, a complete precomputed mip chain.
#[allow(clippy::too_many_arguments)]
fn upload_rgba_texture_with_mips(
    gl: &Gl,
    width: u32,
    height: u32,
    pixels: &[u8],
    mips: &[MipLevel],
    wrap_s: u32,
    wrap_t: u32,
    min_filter: u32,
    mag_filter: u32,
) -> Result<WebGlTexture, String> {
    let texture = gl
        .create_texture()
        .ok_or_else(|| "create_texture returned None".to_string())?;
    gl.active_texture(Gl::TEXTURE0);
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, wrap_s as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, wrap_t as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, min_filter as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, mag_filter as i32);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA8 as i32,
        width as i32,
        height as i32,
        0,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        Some(pixels),
    )
    .map_err(|e| format!("tex_image_2d failed: {e:?}"))?;
    if mips.is_empty() {
        if is_mip_filter(min_filter) {
            gl.generate_mipmap(Gl::TEXTURE_2D);
        }
    } else {
        for (index, mip) in mips.iter().enumerate() {
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D,
                (index + 1) as i32,
                Gl::RGBA8 as i32,
                mip.width as i32,
                mip.height as i32,
                0,
                Gl::RGBA,
                Gl::UNSIGNED_BYTE,
                Some(&mip.pixels),
            )
            .map_err(|e| format!("tex_image_2d mip {} failed: {e:?}", index + 1))?;
        }
        // Tell WebGL the highest level that exists; sampling never asks for a
        // missing level (which would make the texture incomplete).
        gl.tex_parameteri(
            Gl::TEXTURE_2D,
            Gl::TEXTURE_MAX_LEVEL,
            mips.len() as i32,
        );
    }
    gl.bind_texture(Gl::TEXTURE_2D, None);
    Ok(texture)
}

/// 1×1 opaque white texture bound when a textured instance has no slot.
fn create_default_texture(gl: &Gl) -> Result<WebGlTexture, String> {
    upload_rgba_texture(
        gl,
        1,
        1,
        &[255, 255, 255, 255],
        Gl::REPEAT,
        Gl::REPEAT,
        Gl::LINEAR,
        Gl::LINEAR,
    )
}

/// Normal matrix for `model`: the inverse transpose of its upper-left 3×3.
///
/// Translating does not affect normals, so only the linear part matters. A
/// singular matrix (any axis scaled to 0) has no inverse; we fall back to the
/// identity rather than uploading `NaN`, which would black out the mesh.
pub fn normal_matrix(model: &Mat4) -> [f32; 9] {
    let linear = glam::Mat3::from_mat4(*model);
    if linear.determinant().abs() < 1e-12 {
        return glam::Mat3::IDENTITY.to_cols_array();
    }
    linear.inverse().transpose().to_cols_array()
}

fn set_mat3(gl: &Gl, location: &Option<WebGlUniformLocation>, values: &[f32; 9]) {
    if let Some(loc) = location {
        gl.uniform_matrix3fv_with_f32_array(Some(loc), false, values);
    }
}

/// Upload both the model matrix and its matching normal matrix.
fn set_model_and_normal(
    gl: &Gl,
    model: &Option<WebGlUniformLocation>,
    normal: &Option<WebGlUniformLocation>,
    matrix: &Mat4,
) {
    set_mat4(gl, model, matrix);
    set_mat3(gl, normal, &normal_matrix(matrix));
}

/// Upload the per-draw uniforms shared by regular and instanced scene draws.
///
/// `material_params.w` is the fragment alpha, so this is also the only place
/// that decides whether the fragment ends up opaque for the current draw.
fn set_scene_draw_uniforms(
    gl: &Gl,
    program: &SceneProgram,
    matrix: &Mat4,
    color: &[f32; 3],
    material_params: &[f32; 4],
    alpha_cutoff: f32,
    uv_transform: &[f32; 4],
    uv_rotation: &[f32; 4],
    emissive: &[f32; 3],
    maps: &crate::object_store::MaterialMapSlots,
    base_texture: Option<u32>,
    tangent_ready: bool,
) {
    set_model_and_normal(gl, &program.u_model, &program.u_normal_matrix, matrix);
    if let Some(loc) = &program.u_base_color {
        gl.uniform3f(Some(loc), color[0], color[1], color[2]);
    }
    if let Some(loc) = &program.u_material {
        gl.uniform4f(
            Some(loc),
            material_params[0],
            material_params[1],
            material_params[2],
            material_params[3],
        );
    }
    if let Some(loc) = &program.u_alpha_cutoff {
        gl.uniform1f(Some(loc), alpha_cutoff);
    }
    if let Some(loc) = &program.u_uv_transform {
        gl.uniform4f(
            Some(loc),
            uv_transform[0],
            uv_transform[1],
            uv_transform[2],
            uv_transform[3],
        );
    }
    if let Some(loc) = &program.u_uv_rotation {
        gl.uniform4f(
            Some(loc),
            uv_rotation[0],
            uv_rotation[1],
            uv_rotation[2],
            uv_rotation[3],
        );
    }
    if let Some(loc) = &program.u_emissive {
        gl.uniform3f(Some(loc), emissive[0], emissive[1], emissive[2]);
    }
    // glTF PBR map flags, UV slot selection / KHR_texture_transform and
    // tangent-source switch. Non-textured programs have none of these
    // uniforms, so the lookups are all no-ops there.
    if let Some(loc) = &program.u_map_flags {
        gl.uniform4f(
            Some(loc),
            maps.metallic_roughness.is_some() as i32 as f32,
            maps.normal.is_some() as i32 as f32,
            maps.occlusion.is_some() as i32 as f32,
            maps.emissive.is_some() as i32 as f32,
        );
    }
    if let Some(loc) = &program.u_extra_map_flags {
        gl.uniform3f(
            Some(loc),
            maps.roughness.is_some() as i32 as f32,
            maps.metalness.is_some() as i32 as f32,
            maps.alpha.is_some() as i32 as f32,
        );
    }
    if let Some(loc) = &program.u_map_uv_mask {
        gl.uniform1i(Some(loc), maps.uv_mask(base_texture));
    }
    let uv_a = maps.shader_uv_a();
    let uv_b = maps.shader_uv_b();
    for index in 0..8 {
        if let Some(loc) = program.u_map_uv_a.get(index).and_then(|loc| loc.as_ref()) {
            gl.uniform4f(
                Some(loc),
                uv_a[index][0],
                uv_a[index][1],
                uv_a[index][2],
                uv_a[index][3],
            );
        }
        if let Some(loc) = program.u_map_uv_b.get(index).and_then(|loc| loc.as_ref()) {
            gl.uniform4f(
                Some(loc),
                uv_b[index][0],
                uv_b[index][1],
                uv_b[index][2],
                uv_b[index][3],
            );
        }
    }
    if let Some(loc) = &program.u_normal_scale {
        gl.uniform2f(Some(loc), maps.normal_scale[0], maps.normal_scale[1]);
    }
    if let Some(loc) = &program.u_occlusion_strength {
        gl.uniform1f(Some(loc), maps.occlusion_strength);
    }
    if let Some(loc) = &program.u_tangent_ready {
        gl.uniform1f(Some(loc), if tangent_ready { 1.0 } else { 0.0 });
    }
}

/// Bind the secondary material maps (glTF units 7-10 + compat units
/// 11/14/15) for one draw.
fn bind_scene_material_maps(
    gl: &Gl,
    program: &SceneProgram,
    maps: &crate::object_store::MaterialMapSlots,
    textures: &[Option<TextureSlot>],
    default_texture: Option<&WebGlTexture>,
) -> usize {
    let entries = [
        (&program.u_metallic_roughness_texture, maps.metallic_roughness, Gl::TEXTURE7),
        (&program.u_normal_texture, maps.normal, Gl::TEXTURE8),
        (&program.u_occlusion_texture, maps.occlusion, Gl::TEXTURE9),
        (&program.u_emissive_texture, maps.emissive, Gl::TEXTURE10),
        (&program.u_roughness_texture, maps.roughness, Gl::TEXTURE11),
        (&program.u_metalness_texture, maps.metalness, Gl::TEXTURE14),
        (&program.u_alpha_texture, maps.alpha, Gl::TEXTURE15),
    ];
    let mut binds = 0usize;
    for (location, slot, unit) in entries {
        if location.is_none() {
            continue;
        }
        gl.active_texture(unit);
        let handle = slot
            .and_then(|slot| textures.get(slot as usize))
            .and_then(|entry| entry.as_ref())
            .and_then(|entry| entry.gl.as_ref())
            .or(default_texture);
        match handle {
            Some(handle) => gl.bind_texture(Gl::TEXTURE_2D, Some(handle)),
            None => gl.bind_texture(Gl::TEXTURE_2D, None),
        }
        binds += 1;
    }
    if binds > 0 {
        gl.active_texture(Gl::TEXTURE0);
    }
    binds
}

/// Whether an instance's mesh carries authored glTF TANGENT data.
fn mesh_has_tangent(
    _scene: &SceneMeshes,
    custom: &[Option<CustomMesh>],
    mesh: SceneMesh,
) -> bool {
    match mesh {
        SceneMesh::Custom(slot) => custom
            .get(slot as usize)
            .and_then(|entry| entry.as_ref())
            .map(|entry| entry.has_tangent)
            .unwrap_or(false),
        _ => false,
    }
}

/// CPU mirror of the vertex shader's UV transform (three.js
/// `Texture.updateMatrix`): rotate around `rotation.zw`, scale by
/// `transform.xy`, then add the pivot and `transform.zw` offset.
///
/// Kept in sync with the WGSL in `scene_vs*.wgsl` / `shadow_vs*.wgsl` so CPU
/// tools (UV lookups, tests) predict what the GPU samples.
pub fn transform_uv_point(uv: [f32; 2], transform: &[f32; 4], rotation: &[f32; 4]) -> [f32; 2] {
    let dx = uv[0] - rotation[2];
    let dy = uv[1] - rotation[3];
    let rotated_x = dx * rotation[0] + dy * rotation[1];
    let rotated_y = dy * rotation[0] - dx * rotation[1];
    [
        rotated_x * transform[0] + rotation[2] + transform[2],
        rotated_y * transform[1] + rotation[3] + transform[3],
    ]
}

#[cfg(test)]
mod uv_rotation_tests {
    use super::transform_uv_point;

    const IDENTITY_TRANSFORM: [f32; 4] = [1.0, 1.0, 0.0, 0.0];
    const IDENTITY_ROTATION: [f32; 4] = [1.0, 0.0, 0.0, 0.0];

    #[test]
    fn identity_keeps_uv_unchanged() {
        let uv = [0.25, 0.75];
        let mapped = transform_uv_point(uv, &IDENTITY_TRANSFORM, &IDENTITY_ROTATION);
        assert!((mapped[0] - uv[0]).abs() < 1e-6);
        assert!((mapped[1] - uv[1]).abs() < 1e-6);
    }

    #[test]
    fn repeat_and_offset_match_the_linear_formula() {
        let mapped = transform_uv_point(
            [0.5, 0.25],
            &[2.0, 4.0, 0.1, 0.2],
            &IDENTITY_ROTATION,
        );
        assert!((mapped[0] - 1.1).abs() < 1e-5, "{mapped:?}");
        assert!((mapped[1] - 1.2).abs() < 1e-5, "{mapped:?}");
    }

    #[test]
    fn rotation_pivots_around_center_and_then_repeats() {
        // 90° (three.js `setUvTransform`: v' = -s*dx + c*dy) around (0.5, 0.5):
        // (1, 0.5) -> (0.5, 0), then repeat 2 + pivot 0.5 + offset 0.25.
        let quarter = std::f32::consts::FRAC_PI_2;
        let mapped = transform_uv_point(
            [1.0, 0.5],
            &[2.0, 2.0, 0.25, 0.25],
            &[quarter.cos(), quarter.sin(), 0.5, 0.5],
        );
        assert!((mapped[0] - 0.75).abs() < 1e-5, "{mapped:?}");
        assert!((mapped[1] - -0.25).abs() < 1e-5, "{mapped:?}");
    }

    #[test]
    fn rotation_without_map_still_wraps_the_pivot() {
        // Pivot (0.5, 0.5), identity repeat: the center is the only fixed point.
        let half = std::f32::consts::PI;
        let mapped = transform_uv_point(
            [0.5, 0.5],
            &IDENTITY_TRANSFORM,
            &[half.cos(), half.sin(), 0.5, 0.5],
        );
        assert!((mapped[0] - 0.5).abs() < 1e-5, "{mapped:?}");
        assert!((mapped[1] - 0.5).abs() < 1e-5, "{mapped:?}");
    }
}

/// Bind the base-colour texture for one draw, or the white fallback.
///
/// Returns `true` when the program actually samples a texture (used by the
/// state counters). Unit 2 is reserved for base colour; unit 1 is shadows.
fn bind_scene_texture(
    gl: &Gl,
    program: &SceneProgram,
    slot: Option<u32>,
    textures: &[Option<TextureSlot>],
    default_texture: Option<&WebGlTexture>,
) -> bool {
    if program.u_base_color_texture.is_none() {
        return false;
    }
    gl.active_texture(Gl::TEXTURE2);
    let handle = slot
        .and_then(|slot| textures.get(slot as usize))
        .and_then(|entry| entry.as_ref())
        .and_then(|entry| entry.gl.as_ref())
        .or(default_texture);
    match handle {
        Some(handle) => gl.bind_texture(Gl::TEXTURE_2D, Some(handle)),
        None => gl.bind_texture(Gl::TEXTURE_2D, None),
    }
    gl.active_texture(Gl::TEXTURE0);
    true
}

/// Bind the cutout inputs for one depth/shadow draw.
///
/// `u_alpha_cutoff == 0` keeps the shadow shader's texture branch off; only
/// cutout objects touch unit 2, which keeps ordinary casters cheap.
fn bind_shadow_cutout(
    gl: &Gl,
    program: &ShadowProgram,
    cutoff: f32,
    material_alpha: f32,
    uv_transform: &[f32; 4],
    uv_rotation: &[f32; 4],
    instance_cutoff: f32,
    slot: Option<u32>,
    textures: &[Option<TextureSlot>],
    default_texture: Option<&WebGlTexture>,
) {
    if let Some(loc) = &program.u_alpha_cutoff {
        gl.uniform1f(Some(loc), cutoff);
    }
    if let Some(loc) = &program.u_material_alpha {
        gl.uniform1f(Some(loc), material_alpha);
    }
    if let Some(loc) = &program.u_uv_transform {
        gl.uniform4f(
            Some(loc),
            uv_transform[0],
            uv_transform[1],
            uv_transform[2],
            uv_transform[3],
        );
    }
    if let Some(loc) = &program.u_uv_rotation {
        gl.uniform4f(
            Some(loc),
            uv_rotation[0],
            uv_rotation[1],
            uv_rotation[2],
            uv_rotation[3],
        );
    }
    // Instanced groups may enable cutout per instance even when the group
    // threshold is 0, in which case the texture must still be bound.
    if cutoff <= 0.0 && instance_cutoff <= 0.0 {
        return;
    }
    gl.active_texture(Gl::TEXTURE2);
    let handle = slot
        .and_then(|slot| textures.get(slot as usize))
        .and_then(|entry| entry.as_ref())
        .and_then(|entry| entry.gl.as_ref())
        .or(default_texture);
    match handle {
        Some(handle) => gl.bind_texture(Gl::TEXTURE_2D, Some(handle)),
        None => gl.bind_texture(Gl::TEXTURE_2D, None),
    }
    gl.active_texture(Gl::TEXTURE0);
}

/// Upload the light arrays for the scene pass.
///
/// The shader declares fixed-size arrays, so all `MAX_SCENE_LIGHTS` slots are
/// always written; `u_light_count` is what limits the loop. Hemisphere lights
/// are peeled off into their own uniforms. With no lights at all a single
/// default directional light keeps unlit demos visible (same direction the
/// P0 hard-coded shader used).
fn set_lights(
    gl: &Gl,
    p: &SceneProgram,
    selected: &[SceneLight],
    hemisphere: Option<&SceneLight>,
    camera: &SceneCamera,
    ambient: [f32; 3],
) {
    if let Some(loc) = &p.u_view_pos {
        gl.uniform3f(
            Some(loc),
            camera.position[0],
            camera.position[1],
            camera.position[2],
        );
    }
    if let Some(loc) = &p.u_ambient {
        gl.uniform3f(Some(loc), ambient[0], ambient[1], ambient[2]);
    }

    if selected.is_empty() && hemisphere.is_none() {
        // Legacy fallback: the direction the P0 hard-coded shader used.
        if let Some(loc) = &p.u_light_count {
            gl.uniform1i(Some(loc), 1);
        }
        upload_light_slots(
            gl,
            p,
            &[SceneLight::directional([-0.45, -0.9, -0.35], [1.0, 1.0, 1.0])],
        );
        upload_hemisphere(gl, p, None);
        return;
    }

    if let Some(loc) = &p.u_light_count {
        gl.uniform1i(Some(loc), selected.len() as i32);
    }
    upload_light_slots(gl, p, selected);
    upload_hemisphere(gl, p, hemisphere);
}

/// Upload the P3-12 shadow slot table and matrices for the current program.
fn upload_shadow_slots(gl: &Gl, p: &SceneProgram, slots: &LightShadowSlots, blend: bool) {
    if let Some(loc) = &p.u_dir_shadow_enabled {
        gl.uniform1i(Some(loc), slots.directional as i32);
    }

    // P3-13: cascade matrices, splits, count and the camera-forward axis.
    let cascades = slots.cascades;
    if let Some(loc) = &p.u_cascade_count {
        gl.uniform1i(Some(loc), cascades.map(|c| c.count as i32).unwrap_or(0));
    }
    if let Some(loc) = &p.u_cascade_splits {
        let splits = cascades.map(|c| c.splits).unwrap_or([0.0; MAX_SHADOW_CASCADES]);
        gl.uniform4f(Some(loc), splits[0], splits[1], splits[2], splits[3]);
    }
    if let Some(loc) = &p.u_cascade_forward {
        let forward = cascades.map(|c| c.forward).unwrap_or(Vec3::NEG_Z);
        gl.uniform4f(Some(loc), forward.x, forward.y, forward.z, 0.0);
    }
    if let Some(loc) = &p.u_cascade_blend {
        gl.uniform1f(Some(loc), if blend { 1.0 } else { 0.0 });
    }
    if let Some(loc) = &p.u_cascade_grid {
        gl.uniform4f(
            Some(loc),
            CASCADE_GRID_COLUMNS as f32,
            CASCADE_GRID_ROWS as f32,
            0.0,
            0.0,
        );
    }
    if let Some(loc) = &p.u_cascade_matrices {
        let matrices = cascades
            .map(|c| c.matrices)
            .unwrap_or([Mat4::IDENTITY; MAX_SHADOW_CASCADES]);
        let mut values = [0.0f32; MAX_SHADOW_CASCADES * 16];
        for (index, matrix) in matrices.iter().enumerate() {
            values[index * 16..(index + 1) * 16].copy_from_slice(&matrix.to_cols_array());
        }
        gl.uniform_matrix4fv_with_f32_array(Some(loc), false, &values);
    }

    if let Some(loc) = &p.u_shadow_atlas_grid {
        gl.uniform4f(
            Some(loc),
            SHADOW_ATLAS_COLUMNS as f32,
            SHADOW_ATLAS_ROWS as f32,
            0.0,
            0.0,
        );
    }
    if let Some(loc) = &p.u_light_shadow {
        let mut values = [0i32; MAX_SCENE_LIGHTS * 4];
        for index in 0..MAX_SCENE_LIGHTS {
            values[index * 4] = slots.modes[index];
            values[index * 4 + 1] = slots.tiles[index];
        }
        gl.uniform4iv_with_i32_array(Some(loc), &values);
    }
    if let Some(loc) = &p.u_point_shadow_matrix {
        let mut values = [0.0f32; 6 * 16];
        for (index, matrix) in slots.point_faces.iter().enumerate() {
            values[index * 16..(index + 1) * 16].copy_from_slice(&matrix.to_cols_array());
        }
        gl.uniform_matrix4fv_with_f32_array(Some(loc), false, &values);
    }
    if let Some(loc) = &p.u_spot_shadow_matrix {
        gl.uniform_matrix4fv_with_f32_array(Some(loc), false, &slots.spot_matrix.to_cols_array());
    }
}

fn upload_light_slots(gl: &Gl, p: &SceneProgram, lights: &[SceneLight]) {
    let count = lights.len().min(MAX_SCENE_LIGHTS);
    // WGSL's uniform address space requires a 16-byte array stride, so each
    // light occupies one vec4 slot per attribute (type in .x of an ivec4).
    let mut types = vec![0i32; MAX_SCENE_LIGHTS * 4];
    let mut positions = vec![0.0f32; MAX_SCENE_LIGHTS * 4];
    let mut directions = vec![0.0f32; MAX_SCENE_LIGHTS * 4];
    let mut colors = vec![0.0f32; MAX_SCENE_LIGHTS * 4];
    let mut params = vec![0.0f32; MAX_SCENE_LIGHTS * 4];

    for (index, light) in lights.iter().take(count).enumerate() {
        types[index * 4] = light.kind.as_uniform();
        for axis in 0..3 {
            positions[index * 4 + axis] = light.position[axis];
            directions[index * 4 + axis] = light.direction[axis];
            colors[index * 4 + axis] = light.color[axis];
        }
        params[index * 4] = light.range;
        params[index * 4 + 1] = light.inner_cos;
        params[index * 4 + 2] = light.outer_cos;
    }

    if let Some(loc) = &p.u_light_type {
        gl.uniform4iv_with_i32_array(Some(loc), &types);
    }
    // These are `vec4[8]` in GLSL (16-byte stride), so they must be uploaded
    // with the 4-component entry points — `uniform3fv` on a vec4 array is a
    // type mismatch WebGL silently ignores, leaving every light at the origin.
    if let Some(loc) = &p.u_light_pos {
        gl.uniform4fv_with_f32_array(Some(loc), &positions);
    }
    if let Some(loc) = &p.u_light_dir {
        gl.uniform4fv_with_f32_array(Some(loc), &directions);
    }
    if let Some(loc) = &p.u_light_color {
        gl.uniform4fv_with_f32_array(Some(loc), &colors);
    }
    if let Some(loc) = &p.u_light_param {
        gl.uniform4fv_with_f32_array(Some(loc), &params);
    }
}

fn upload_hemisphere(gl: &Gl, p: &SceneProgram, hemisphere: Option<&SceneLight>) {
    match hemisphere {
        Some(light) => {
            if let Some(loc) = &p.u_hemi_sky {
                gl.uniform3f(Some(loc), light.color[0], light.color[1], light.color[2]);
            }
            if let Some(loc) = &p.u_hemi_ground {
                gl.uniform3f(
                    Some(loc),
                    light.direction[0],
                    light.direction[1],
                    light.direction[2],
                );
            }
            if let Some(loc) = &p.u_hemi_intensity {
                gl.uniform1f(Some(loc), 1.0);
            }
        }
        None => {
            if let Some(loc) = &p.u_hemi_sky {
                gl.uniform3f(Some(loc), 0.0, 0.0, 0.0);
            }
            if let Some(loc) = &p.u_hemi_ground {
                gl.uniform3f(Some(loc), 0.0, 0.0, 0.0);
            }
            if let Some(loc) = &p.u_hemi_intensity {
                gl.uniform1f(Some(loc), 0.0);
            }
        }
    }
}

fn camera_matrices(width: u32, height: u32) -> (Mat4, Mat4) {
    let aspect = (width as f32 / height.max(1) as f32).max(0.01);
    let view = Mat4::look_at_rh(
        Vec3::new(2.4, 1.8, 3.4),
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::Y,
    );
    let proj = Mat4::perspective_rh_gl(45f32.to_radians(), aspect, 0.1, 100.0);
    (view, proj)
}

/// Resolve the drawing-buffer size.
///
/// Preference order: CSS box × devicePixelRatio → attribute size → default.
/// Demos style the canvas with `width:100vw/height:100vh`, so the CSS box is
/// the authoritative size; the attribute defaults to 300×150 and would give a
/// tiny, blurry framebuffer.
fn resolve_size(canvas: &HtmlCanvasElement) -> (u32, u32) {
    let dpr = window()
        .map(|w| w.device_pixel_ratio())
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(1.0);

    let (css_w, css_h) = (canvas.client_width(), canvas.client_height());

    let (width, height) = if css_w > 0 && css_h > 0 {
        ((css_w as f64 * dpr) as u32, (css_h as f64 * dpr) as u32)
    } else if canvas.width() > 0 && canvas.height() > 0 {
        (canvas.width(), canvas.height())
    } else {
        (DEFAULT_WIDTH, DEFAULT_HEIGHT)
    };

    (width.max(1), height.max(1))
}

fn renderer_name(gl: &Gl) -> String {
    // Prefer the unmasked renderer string when the debug extension exists.
    if let Ok(Some(ext)) = gl.get_extension("WEBGL_debug_renderer_info") {
        let unmasked = js_sys::Reflect::get(&ext, &JsValue::from_str("UNMASKED_RENDERER_WEBGL"))
            .unwrap_or(JsValue::NULL);
        if let Some(name) = unmasked.as_string() {
            return name;
        }
    }
    gl.get_parameter(Gl::RENDERER)
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(test)]
mod texture_tests {
    use super::*;

    #[test]
    fn wrap_names_map_to_gl_enums() {
        assert_eq!(parse_wrap("repeat", "wrap_s"), Ok(Gl::REPEAT));
        assert_eq!(parse_wrap("clamp", "wrap_t"), Ok(Gl::CLAMP_TO_EDGE));
        assert_eq!(parse_wrap("mirror", "wrap_s"), Ok(Gl::MIRRORED_REPEAT));
        let error = parse_wrap("clamp_to_edge", "wrap_s").unwrap_err();
        assert!(error.contains("repeat|clamp|mirror"), "{error}");
    }

    #[test]
    fn filter_names_map_to_min_mag_pairs() {
        assert_eq!(parse_filter("nearest"), Ok((Gl::NEAREST, Gl::NEAREST)));
        assert_eq!(parse_filter("linear"), Ok((Gl::LINEAR, Gl::LINEAR)));
        assert_eq!(
            parse_filter("mipmap"),
            Ok((Gl::LINEAR_MIPMAP_LINEAR, Gl::LINEAR))
        );
        assert!(parse_filter("bilinear").is_err());
    }

    #[test]
    fn only_mip_filters_need_a_mip_chain() {
        assert!(is_mip_filter(Gl::LINEAR_MIPMAP_LINEAR));
        assert!(is_mip_filter(Gl::NEAREST_MIPMAP_NEAREST));
        assert!(!is_mip_filter(Gl::LINEAR));
        assert!(!is_mip_filter(Gl::NEAREST));
    }

    #[test]
    fn rgba_alpha_detection_marks_only_non_opaque_texels() {
        assert!(!rgba_has_alpha(&[]));
        assert!(!rgba_has_alpha(&[10, 20, 30, 255, 40, 50, 60, 255]));
        assert!(rgba_has_alpha(&[10, 20, 30, 255, 40, 50, 60, 254]));
        assert!(rgba_has_alpha(&[0, 0, 0, 0]));
        // Trailing bytes that do not form a texel are ignored.
        assert!(!rgba_has_alpha(&[1, 2, 3]));
    }

    #[test]
    fn textured_program_key_selects_the_texture_variant() {
        // The renderer picks the fragment source from the key, so a material
        // marked textured must not reuse the untextured program (P2-A2).
        let plain = ProgramKey::default();
        let textured = plain.with_texture(true);
        assert!(!plain.textured());
        assert!(textured.textured());
        assert_ne!(plain, textured);
        assert_ne!(
            boxengine_shader::scene_fragment_source(
                plain.shade().shader_id(),
                plain.emissive(),
                plain.shadow(),
                plain.textured()
            ),
            boxengine_shader::scene_fragment_source(
                textured.shade().shader_id(),
                textured.emissive(),
                textured.shadow(),
                textured.textured()
            )
        );
    }
}

#[cfg(test)]
mod draw_sort_tests {
    use super::*;
    fn item(order: i32, textured: bool, mesh: SceneMesh) -> (i32, SceneInstance) {
        let mut instance = SceneInstance::cube([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]);
        instance.material = ProgramKey::default().with_texture(textured);
        instance.mesh = mesh;
        (order, instance)
    }

    /// How many times the (program, mesh) key changes across the list — the
    /// number the per-frame state cache actually has to pay for.
    fn switches(items: &[(i32, SceneInstance)]) -> usize {
        let mut count = 0;
        let mut last: Option<(u32, usize)> = None;
        for (_, instance) in items {
            let key = (instance.material.bits(), instance.mesh.slot());
            if last != Some(key) {
                count += 1;
                last = Some(key);
            }
        }
        count
    }

    #[test]
    fn state_sorting_collapses_the_switch_count() {
        // 16 objects alternating texture and mesh: 4 distinct states, but the
        // creation order interleaves all of them.
        let mut items: Vec<_> = (0..16)
            .map(|i| item(0, i % 2 == 0, if (i / 2) % 2 == 0 { SceneMesh::Cube } else { SceneMesh::Sphere }))
            .collect();
        let before = switches(&items);
        assert!(before >= 8, "the fixture must start interleaved, got {before}");

        sort_scene_instances(&mut items, true);
        let after = switches(&items);
        assert!(
            after <= 4,
            "four states must collapse to at most four runs, got {after} (was {before})"
        );
        assert!(after < before, "sorting must strictly reduce switches");
    }

    #[test]
    fn render_order_stays_authoritative() {
        let mut items = vec![
            item(2, false, SceneMesh::Cube),
            item(0, true, SceneMesh::Sphere),
            item(1, false, SceneMesh::Cube),
        ];
        sort_scene_instances(&mut items, true);
        let orders: Vec<i32> = items.iter().map(|(order, _)| *order).collect();
        assert_eq!(orders, vec![0, 1, 2], "renderOrder outranks the state key");

        // …with sorting disabled too.
        let mut unsorted = vec![
            item(5, false, SceneMesh::Cube),
            item(1, true, SceneMesh::Sphere),
        ];
        sort_scene_instances(&mut unsorted, false);
        assert_eq!(unsorted[0].0, 1);
        assert_eq!(unsorted[1].0, 5);
    }

    #[test]
    fn disabled_sorting_keeps_creation_order() {
        let mut items: Vec<_> = (0..8)
            .map(|i| item(0, i % 2 == 0, SceneMesh::Cube))
            .collect();
        let before: Vec<bool> = items.iter().map(|(_, i)| i.material.textured()).collect();
        sort_scene_instances(&mut items, false);
        let after: Vec<bool> = items.iter().map(|(_, i)| i.material.textured()).collect();
        assert_eq!(before, after, "order-only sorting is a stable no-op");
    }

    #[test]
    fn sorting_is_stable_within_equal_keys() {
        let mut items = vec![item(0, true, SceneMesh::Cube), item(0, true, SceneMesh::Cube)];
        items[0].1.position = [1.0, 0.0, 0.0];
        items[1].1.position = [2.0, 0.0, 0.0];

        sort_scene_instances(&mut items, true);
        assert_eq!(items[0].1.position[0], 1.0, "equal keys keep insertion order");
        assert_eq!(items[1].1.position[0], 2.0);
    }
}


#[cfg(test)]
mod triangle_sort_tests {
    use super::*;

    /// Two axis-aligned quads at different view-space depths. Authored order
    /// is near-first, so an unsorted draw blends the wrong way.
    fn two_triangles() -> MeshData {
        MeshData {
            vertices: vec![
                // Triangle 0 (near, z = 1)
                -1.0, -1.0, 1.0,
                1.0, -1.0, 1.0,
                0.0, 1.0, 1.0,
                // Triangle 1 (far, z = -1)
                -1.0, -1.0, -1.0,
                1.0, -1.0, -1.0,
                0.0, 1.0, -1.0,
            ],
            indices: vec![0, 1, 2, 3, 4, 5],
            stride: 3,
        }
    }

    #[test]
    fn triangles_are_sorted_far_to_near() {
        let mesh = two_triangles();
        let order = triangle_order(&mesh, &Mat4::IDENTITY, &Mat4::IDENTITY).unwrap();
        assert_eq!(order, vec![3, 4, 5, 0, 1, 2]);
        assert_eq!(order.len(), mesh.indices.len());
    }

    #[test]
    fn model_and_view_move_the_sort_key() {
        let mesh = two_triangles();
        // Flip the object around X: z = 1 goes to -1 and vice versa, so the
        // authored first triangle becomes the far one.
        let model = Mat4::from_rotation_x(std::f32::consts::PI);
        let order = triangle_order(&mesh, &model, &Mat4::IDENTITY).unwrap();
        assert_eq!(order, vec![0, 1, 2, 3, 4, 5]);

        // A 180 degree Y view rotation produces the same swap.
        let view = Mat4::from_rotation_y(std::f32::consts::PI);
        let order = triangle_order(&mesh, &Mat4::IDENTITY, &view).unwrap();
        assert_eq!(order, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn ties_keep_authored_order_and_bad_meshes_are_rejected() {
        let mut mesh = two_triangles();
        // Put both triangles at the same depth: the stable tie-break keeps them.
        for vertex in 0..6 {
            mesh.vertices[vertex * 3 + 2] = 0.0;
        }
        assert_eq!(
            triangle_order(&mesh, &Mat4::IDENTITY, &Mat4::IDENTITY).unwrap(),
            vec![0, 1, 2, 3, 4, 5]
        );

        // Out-of-range index -> fall back.
        let mut broken = two_triangles();
        broken.indices[5] = 99;
        assert!(triangle_order(&broken, &Mat4::IDENTITY, &Mat4::IDENTITY).is_none());

        // Incomplete triangle -> fall back.
        let mut partial = two_triangles();
        partial.indices.pop();
        assert!(triangle_order(&partial, &Mat4::IDENTITY, &Mat4::IDENTITY).is_none());

        // Above the budget -> fall back without sorting.
        let mut huge = two_triangles();
        huge.indices = vec![0; (MAX_SORTED_TRIANGLES + 1) * 3];
        assert!(triangle_order(&huge, &Mat4::IDENTITY, &Mat4::IDENTITY).is_none());
    }
}
