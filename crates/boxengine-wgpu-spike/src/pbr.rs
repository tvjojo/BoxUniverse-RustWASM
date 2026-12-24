//! Backend-neutral PBR scene data for P4-3/P4-4.
//!
//! Geometry, uniform layouts, the procedural albedo texture and the WGSL
//! shader live here so both the WebGPU preview backend and host-side tests
//! share one definition. Nothing in this module touches a `wgpu` device.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};

/// One interleaved vertex: position + normal + uv.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

impl Vertex {
    pub const STRIDE: u64 = 32;

    pub fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position,
            normal,
            uv,
        }
    }
}

/// Per-frame uniforms (208 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub camera: [f32; 4],
    /// Direction the light travels (from light towards the scene).
    pub light_dir: [f32; 4],
    pub light_color: [f32; 4],
    pub ambient: [f32; 4],
    /// `[shadows_enabled, shadow_texel, unused, unused]`.
    pub flags: [f32; 4],
}

/// Per-object uniforms (96 bytes, padded to [`OBJECT_STRIDE`] for dynamic offsets).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct ObjectUniform {
    pub model: [[f32; 4]; 4],
    pub base_color: [f32; 4],
    /// `[metallic, roughness, uv_scale, unused]`.
    pub params: [f32; 4],
}

/// Dynamic uniform offsets must be 256-byte aligned on WebGPU.
pub const OBJECT_STRIDE: u64 = 256;
pub const GLOBALS_SIZE: u64 = std::mem::size_of::<Globals>() as u64;
pub const OBJECT_SIZE: u64 = std::mem::size_of::<ObjectUniform>() as u64;

pub const SHADOW_SIZE: u32 = 1024;
pub const ALBEDO_SIZE: u32 = 256;

pub const PBR_WGSL: &str = r#"
struct Globals {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera: vec4<f32>,
    light_dir: vec4<f32>,
    light_color: vec4<f32>,
    ambient: vec4<f32>,
    flags: vec4<f32>,
};

struct Object {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> object: Object;
@group(0) @binding(2) var albedo_texture: texture_2d<f32>;
@group(0) @binding(3) var albedo_sampler: sampler;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
) -> VertexOutput {
    var out: VertexOutput;
    let world = object.model * vec4<f32>(position, 1.0);
    out.world = world.xyz;
    out.clip = globals.view_proj * world;
    out.normal = normalize((object.model * vec4<f32>(normal, 0.0)).xyz);
    out.uv = uv;
    return out;
}

// Depth-only pass from the directional light.
@vertex
fn vs_shadow(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
) -> @builtin(position) vec4<f32> {
    let world = object.model * vec4<f32>(position, 1.0);
    return globals.light_view_proj * world;
}

const PI: f32 = 3.14159265359;

fn distribution_ggx(n_d_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let d = n_d_h * n_d_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * d * d, 1e-4);
}

fn geometry_schlick_ggx(n_d_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return n_d_v / max(n_d_v * (1.0 - k) + k, 1e-4);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn shadow_factor(world: vec3<f32>, normal: vec3<f32>, light_dir: vec3<f32>) -> f32 {
    if (globals.flags.x < 0.5) {
        return 1.0;
    }
    let clip = globals.light_view_proj * vec4<f32>(world, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z > 1.0) {
        return 1.0;
    }
    let bias = max(0.0025 * (1.0 - dot(normal, light_dir)), 0.0006);
    let texel = vec2<f32>(globals.flags.y, globals.flags.y);
    var sum = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel;
            sum = sum + textureSampleCompareLevel(
                shadow_map,
                shadow_sampler,
                uv + offset,
                ndc.z - bias,
            );
        }
    }
    return sum / 9.0;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(input.normal);
    let v = normalize(globals.camera.xyz - input.world);
    let l = normalize(-globals.light_dir.xyz);
    let h = normalize(v + l);

    let metallic = clamp(object.params.x, 0.0, 1.0);
    let roughness = clamp(object.params.y, 0.04, 1.0);
    let sample_uv = input.uv * object.params.z;
    let albedo = textureSample(albedo_texture, albedo_sampler, sample_uv).rgb
        * object.base_color.rgb;
    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    let n_d_l = max(dot(n, l), 0.0);
    let n_d_v = max(dot(n, v), 1e-4);
    let n_d_h = max(dot(n, h), 0.0);
    let h_d_v = max(dot(h, v), 0.0);

    let d = distribution_ggx(n_d_h, roughness);
    let g = geometry_schlick_ggx(n_d_v, roughness) * geometry_schlick_ggx(n_d_l, roughness);
    let f = fresnel_schlick(h_d_v, f0);
    let specular = (d * g) * f / max(4.0 * n_d_v * n_d_l, 1e-4);

    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    let radiance = globals.light_color.rgb * globals.light_color.w;
    let shadow = shadow_factor(input.world, n, l);
    let direct = (kd * albedo / PI + specular) * radiance * n_d_l * shadow;

    let up = max(dot(n, vec3<f32>(0.0, 1.0, 0.0)), 0.0);
    let ambient = globals.ambient.rgb * albedo * (0.35 + 0.65 * up);
    let emissive = albedo * object.params.w;
    // Linear HDR output; the post pass owns tone mapping + gamma.
    return vec4<f32>(direct + ambient + emissive, 1.0);
}
"#;

/// Bright extract (scene → half-res bloom target).
pub const BRIGHT_WGSL: &str = r#"
struct Settings {
    threshold: f32,
    intensity: f32,
    pad0: f32,
    pad1: f32,
};

@group(0) @binding(0) var source_texture: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> settings: Settings;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let position = positions[index];
    var out: VertexOutput;
    out.clip = vec4<f32>(position, 0.0, 1.0);
    out.uv = vec2<f32>(position.x * 0.5 + 0.5, 0.5 - position.y * 0.5);
    return out;
}

@fragment
fn fs_bright(input: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(source_texture, source_sampler, input.uv).rgb;
    let brightness = max(max(color.r, color.g), color.b);
    let contribution = max(brightness - settings.threshold, 0.0) / max(brightness, 1e-4);
    return vec4<f32>(color * contribution, 1.0);
}
"#;

/// Separable 9-tap Gaussian blur (direction + texel size in a uniform).
pub const BLUR_WGSL: &str = r#"
struct BlurParams {
    direction: vec2<f32>,
    texel: vec2<f32>,
};

@group(0) @binding(0) var source_texture: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> blur: BlurParams;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let position = positions[index];
    var out: VertexOutput;
    out.clip = vec4<f32>(position, 0.0, 1.0);
    out.uv = vec2<f32>(position.x * 0.5 + 0.5, 0.5 - position.y * 0.5);
    return out;
}

const WEIGHTS = array<f32, 5>(0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);

@fragment
fn fs_blur(input: VertexOutput) -> @location(0) vec4<f32> {
    let step = blur.direction * blur.texel;
    var result = textureSample(source_texture, source_sampler, input.uv).rgb * WEIGHTS[0];
    for (var i = 1u; i < 5u; i = i + 1u) {
        let offset = step * f32(i);
        result = result
            + textureSample(source_texture, source_sampler, input.uv + offset).rgb * WEIGHTS[i]
            + textureSample(source_texture, source_sampler, input.uv - offset).rgb * WEIGHTS[i];
    }
    return vec4<f32>(result, 1.0);
}
"#;

/// Composite + Reinhard tone mapping + gamma straight to the surface.
pub const COMPOSITE_WGSL: &str = r#"
struct Settings {
    threshold: f32,
    intensity: f32,
    pad0: f32,
    pad1: f32,
};

@group(0) @binding(0) var scene_texture: texture_2d<f32>;
@group(0) @binding(1) var bloom_texture: texture_2d<f32>;
@group(0) @binding(2) var composite_sampler: sampler;
@group(0) @binding(3) var<uniform> settings: Settings;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let position = positions[index];
    var out: VertexOutput;
    out.clip = vec4<f32>(position, 0.0, 1.0);
    out.uv = vec2<f32>(position.x * 0.5 + 0.5, 0.5 - position.y * 0.5);
    return out;
}

@fragment
fn fs_composite(input: VertexOutput) -> @location(0) vec4<f32> {
    let scene = textureSample(scene_texture, composite_sampler, input.uv).rgb;
    let bloom = textureSample(bloom_texture, composite_sampler, input.uv).rgb;
    var color = scene + bloom * settings.intensity;
    color = color / (color + vec3<f32>(1.0));
    return vec4<f32>(pow(color, vec3<f32>(1.0 / 2.2)), 1.0);
}
"#;

pub const BLOOM_SETTINGS_SIZE: u64 = 16;
pub const BLUR_PARAMS_SIZE: u64 = 16;

/// Unit box centered at the origin, one normal + uv per face.
pub fn box_mesh() -> (Vec<Vertex>, Vec<u32>) {
    const UVS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    const FACES: [([f32; 3], [[f32; 3]; 4]); 6] = [
        (
            [1.0, 0.0, 0.0],
            [
                [1.0, -1.0, 1.0],
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
                [1.0, 1.0, 1.0],
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [-1.0, -1.0, -1.0],
                [-1.0, -1.0, 1.0],
                [-1.0, 1.0, 1.0],
                [-1.0, 1.0, -1.0],
            ],
        ),
        (
            [0.0, 1.0, 0.0],
            [
                [-1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, -1.0],
                [-1.0, 1.0, -1.0],
            ],
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, -1.0, 1.0],
                [-1.0, -1.0, 1.0],
            ],
        ),
        (
            [0.0, 0.0, 1.0],
            [
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ],
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [1.0, -1.0, -1.0],
                [-1.0, -1.0, -1.0],
                [-1.0, 1.0, -1.0],
                [1.0, 1.0, -1.0],
            ],
        ),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (normal, corners) in FACES {
        let base = vertices.len() as u32;
        for (corner, uv) in corners.into_iter().zip(UVS) {
            vertices.push(Vertex::new(corner, normal, uv));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (vertices, indices)
}

/// UV sphere of radius 1 with outward normals.
pub fn sphere_mesh(rings: u32, segments: u32) -> (Vec<Vertex>, Vec<u32>) {
    let rings = rings.max(2);
    let segments = segments.max(3);
    let mut vertices = Vec::with_capacity(((rings + 1) * (segments + 1)) as usize);

    for ring in 0..=rings {
        let theta = std::f32::consts::PI * ring as f32 / rings as f32;
        let (sin_theta, cos_theta) = theta.sin_cos();
        let v = ring as f32 / rings as f32;
        for segment in 0..=segments {
            let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
            let (sin_phi, cos_phi) = phi.sin_cos();
            let normal = [sin_theta * cos_phi, cos_theta, sin_theta * sin_phi];
            let u = segment as f32 / segments as f32;
            vertices.push(Vertex::new(normal, normal, [u, v]));
        }
    }

    let mut indices = Vec::with_capacity((rings * segments * 6) as usize);
    let row = segments + 1;
    for ring in 0..rings {
        for segment in 0..segments {
            let a = ring * row + segment;
            let b = (ring + 1) * row + segment;
            let c = ring * row + segment + 1;
            let d = (ring + 1) * row + segment + 1;
            // CCW when viewed from outside (see module tests).
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    (vertices, indices)
}

/// 256² procedural checker + grid albedo (RGBA8, sRGB).
pub fn procedural_albedo() -> Vec<u8> {
    let size = ALBEDO_SIZE as usize;
    let mut data = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let checker = ((x / 32) + (y / 32)) % 2 == 0;
            let grid = x % 64 == 0 || y % 64 == 0;
            let (r, g, b) = if grid {
                (232, 238, 248)
            } else if checker {
                (126, 138, 158)
            } else {
                (86, 96, 112)
            };
            let index = (y * size + x) * 4;
            data[index] = r;
            data[index + 1] = g;
            data[index + 2] = b;
            data[index + 3] = 255;
        }
    }
    data
}

/// Ground plus three spheres with different metallic/roughness.
pub fn scene_objects() -> Vec<ObjectUniform> {
    let ground = ObjectUniform {
        model: Mat4::from_scale_rotation_translation(
            Vec3::new(6.0, 0.1, 6.0),
            Quat::IDENTITY,
            Vec3::new(0.0, -0.1, 0.0),
        )
        .to_cols_array_2d(),
        base_color: [0.72, 0.76, 0.84, 1.0],
        params: [0.0, 0.85, 4.0, 0.0],
    };

    let spheres = [
        ([1.00, 0.76, 0.33], [1.0, 0.22, 1.0, 0.0]),
        ([0.95, 0.45, 0.30], [1.0, 0.38, 1.0, 0.0]),
        ([1.00, 0.12, 0.10], [0.0, 0.38, 1.0, 8.0]),
    ];
    let mut objects = Vec::with_capacity(4);
    objects.push(ground);
    for (index, (color, params)) in spheres.into_iter().enumerate() {
        let x = (index as f32 - 1.0) * 2.3;
        objects.push(ObjectUniform {
            model: Mat4::from_translation(Vec3::new(x, 1.0, 0.0)).to_cols_array_2d(),
            base_color: [color[0], color[1], color[2], 1.0],
            params: [params[0], params[1], params[2], params[3]],
        });
    }
    objects
}

fn light_matrix() -> Mat4 {
    let direction = Vec3::new(0.45, -1.0, 0.55).normalize();
    let eye = -direction * 14.0;
    let view = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    let projection = Mat4::orthographic_rh(-8.0, 8.0, -8.0, 8.0, 1.0, 30.0);
    projection * view
}

/// Orbiting camera + fixed key light for a frame.
pub fn globals(time_ms: f64, aspect: f32, shadows: bool) -> Globals {
    let angle = (time_ms as f32) * 0.00035;
    let eye = Vec3::new(angle.sin() * 6.5, 3.2, angle.cos() * 6.5);
    let target = Vec3::new(0.0, 0.9, 0.0);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    let proj = Mat4::perspective_rh(45f32.to_radians(), aspect.max(0.1), 0.1, 100.0);
    let view_proj = proj * view;

    let light = Vec3::new(0.45, -1.0, 0.55).normalize();
    Globals {
        view_proj: view_proj.to_cols_array_2d(),
        light_view_proj: light_matrix().to_cols_array_2d(),
        camera: [eye.x, eye.y, eye.z, 1.0],
        light_dir: [light.x, light.y, light.z, 0.0],
        light_color: [1.0, 0.95, 0.88, 3.2],
        ambient: [0.08, 0.10, 0.14, 1.0],
        flags: [if shadows { 1.0 } else { 0.0 }, 1.0 / SHADOW_SIZE as f32, 0.0, 0.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_unit_normal(normal: [f32; 3]) {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        assert!((length - 1.0).abs() < 1e-5, "normal {normal:?} length {length}");
    }

    #[test]
    fn vertex_layout_is_interleaved_pos3_normal3_uv2() {
        assert_eq!(Vertex::STRIDE, 32);
        assert_eq!(std::mem::size_of::<Vertex>(), 32);
        assert_eq!(GLOBALS_SIZE, 208);
        assert_eq!(OBJECT_SIZE, 96);
        assert_eq!(OBJECT_STRIDE % 256, 0);
        assert!(OBJECT_STRIDE >= OBJECT_SIZE);
        assert_eq!(SHADOW_SIZE, 1024);
        assert_eq!(ALBEDO_SIZE, 256);
    }

    #[test]
    fn box_has_six_quads_and_unit_normals() {
        let (vertices, indices) = box_mesh();
        assert_eq!(vertices.len(), 24);
        assert_eq!(indices.len(), 36);
        assert!(indices.iter().all(|index| (*index as usize) < vertices.len()));
        for vertex in &vertices {
            assert_unit_normal(vertex.normal);
            for axis in vertex.position {
                assert!((axis.abs() - 1.0).abs() < 1e-6);
            }
            for uv in vertex.uv {
                assert!((0.0..=1.0).contains(&uv));
            }
        }
    }

    #[test]
    fn sphere_indices_stay_in_range_and_normals_point_out() {
        let (vertices, indices) = sphere_mesh(24, 32);
        assert_eq!(vertices.len(), 25 * 33);
        assert_eq!(indices.len(), 24 * 32 * 6);
        assert!(indices.iter().all(|index| (*index as usize) < vertices.len()));
        for vertex in &vertices {
            assert_unit_normal(vertex.normal);
            assert_eq!(vertex.position, vertex.normal);
            for uv in vertex.uv {
                assert!((0.0..=1.0).contains(&uv));
            }
        }
    }

    #[test]
    fn sphere_winding_is_counter_clockwise_from_outside() {
        let (vertices, _) = sphere_mesh(8, 8);
        let ring = 3usize;
        let segment = 7usize;
        let row = 9usize;
        let a = vertices[ring * row + segment].position;
        let b = vertices[(ring + 1) * row + segment].position;
        let c = vertices[ring * row + segment + 1].position;
        let ab = Vec3::new(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let ac = Vec3::new(c[0] - a[0], c[1] - a[1], c[2] - a[2]);
        let outward = ac.cross(ab);
        assert!(outward.dot(Vec3::from_array(a)) > 0.0);
    }

    #[test]
    fn scene_has_ground_and_three_spheres() {
        let objects = scene_objects();
        assert_eq!(objects.len(), 4);
        assert_eq!(objects[0].params[2], 4.0, "ground tiles the checker");
        for index in 1..4 {
            let x = (index as f32 - 2.0) * 2.3;
            assert!((objects[index].model[3][0] - x).abs() < 1e-6);
            assert!((objects[index].model[3][1] - 1.0).abs() < 1e-6);
            assert!((0.0..=1.0).contains(&objects[index].params[0]));
            assert!(objects[index].params[1] > 0.0);
            assert_eq!(objects[index].params[2], 1.0);
        }
        assert_eq!(objects[3].params[3], 8.0, "red sphere is emissive for bloom");
        assert_eq!(objects[1].params[3], 0.0);
    }

    #[test]
    fn camera_orbits_and_shadow_matrix_is_finite() {
        let first = globals(0.0, 16.0 / 9.0, true);
        let later = globals(2000.0, 16.0 / 9.0, true);
        assert_ne!(first.camera, later.camera);
        for value in first.view_proj.iter().flatten() {
            assert!(value.is_finite(), "view_proj contains {value}");
        }
        for value in first.light_view_proj.iter().flatten() {
            assert!(value.is_finite(), "light_view_proj contains {value}");
        }
        assert!(first.camera.iter().all(|value| value.is_finite()));
        assert!(first.light_color[3] > 1.0);
        assert_eq!(first.flags[0], 1.0);
        assert!((first.flags[1] - 1.0 / 1024.0).abs() < 1e-7);
        assert_eq!(globals(0.0, 1.0, false).flags[0], 0.0);
    }

    #[test]
    fn procedural_albedo_is_opaque_and_contains_grid_and_checker() {
        let data = procedural_albedo();
        assert_eq!(data.len(), (ALBEDO_SIZE * ALBEDO_SIZE * 4) as usize);
        assert!(data.chunks_exact(4).all(|pixel| pixel[3] == 255));
        let unique: std::collections::HashSet<[u8; 3]> = data
            .chunks_exact(4)
            .map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect();
        assert!(unique.len() >= 3, "grid + two checker tones expected");
    }

    #[test]
    fn post_shaders_declare_the_fullscreen_entry_points() {
        for (name, source, fragment) in [
            ("bright", BRIGHT_WGSL, "fs_bright"),
            ("blur", BLUR_WGSL, "fs_blur"),
            ("composite", COMPOSITE_WGSL, "fs_composite"),
        ] {
            assert!(source.contains("fn vs_fullscreen"), "{name} missing vertex");
            assert!(source.contains(fragment), "{name} missing {fragment}");
            assert_eq!(
                source.matches('{').count(),
                source.matches('}').count(),
                "{name} braces must balance"
            );
        }
        assert_eq!(BLOOM_SETTINGS_SIZE, 16);
        assert_eq!(BLUR_PARAMS_SIZE, 16);
    }
}