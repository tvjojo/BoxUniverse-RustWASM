// Scene pass vertex shader for GPU-instanced draws (P3-1).
//
// WGSL has no mat4 vertex attribute, so the per-instance transform arrives as
// four `vec4` columns (locations 4-7) and the tint/visibility as a fifth
// `vec4` (location 8). Locations 0-2 stay identical to `scene_vs.wgsl` so the
// same mesh VAO layout serves both paths.
//
// `u_model` remains the *group* transform: parenting a whole instanced group
// (or moving it as a unit) still composes exactly like a normal object.

@group(0) @binding(0) var<uniform> u_model : mat4x4<f32>;
@group(0) @binding(1) var<uniform> u_view : mat4x4<f32>;
@group(0) @binding(2) var<uniform> u_proj : mat4x4<f32>;
@group(0) @binding(3) var<uniform> u_normal_matrix : mat3x3<f32>;
// Group-level UV transform (`repeat.xy`, `offset.zw`), matching the
// non-instanced path so both share one material/UV convention.
@group(0) @binding(4) var<uniform> u_uv_transform : vec4<f32>;
// Group-level UV rotation (`cos`, `sin`, `center.xy`), matching `scene_vs.wgsl`.
@group(0) @binding(5) var<uniform> u_uv_rotation : vec4<f32>;

struct VertexInput {
    @location(0) position : vec3<f32>,
    @location(1) normal : vec3<f32>,
    @location(2) uv : vec2<f32>,
    @location(3) color : vec4<f32>,
    @location(4) instance_col0 : vec4<f32>,
    @location(5) instance_col1 : vec4<f32>,
    @location(6) instance_col2 : vec4<f32>,
    @location(7) instance_col3 : vec4<f32>,
    // rgb = per-instance tint, a = visibility (0 discards the fragment).
    @location(8) instance_tint : vec4<f32>,
    // Per-instance alpha cutoff; negative keeps the group-level value.
    @location(9) instance_cutoff : f32,
    @location(10) tangent : vec4<f32>,
    @location(11) uv1 : vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) world_position : vec3<f32>,
    @location(1) normal : vec3<f32>,
    @location(2) uv : vec2<f32>,
    // Carried into the fragment stage, which declares it only in the
    // instanced variants (INSTANCE_INPUT placeholder).
    @location(3) instance_tint : vec4<f32>,
    @location(4) @interpolate(flat) instance_cutoff : f32,
    @location(5) vertex_color : vec4<f32>,
    @location(6) uv1 : vec2<f32>,
    @location(7) vertex_tangent : vec4<f32>,
};

@vertex
fn main(input : VertexInput) -> VertexOutput {
    var output : VertexOutput;
    let instance = mat4x4<f32>(
        input.instance_col0,
        input.instance_col1,
        input.instance_col2,
        input.instance_col3,
    );
    let world = u_model * (instance * vec4<f32>(input.position, 1.0));
    output.clip_position = u_proj * u_view * world;
    output.world_position = world.xyz;
    // Normals stay exact for a uniform-scaled group transform; instance
    // rotation/scale is applied as a linear map and renormalised, which is the
    // usual instancing trade-off (documented in docs/PLAN-P3.md).
    let instance3 = mat3x3<f32>(
        input.instance_col0.xyz,
        input.instance_col1.xyz,
        input.instance_col2.xyz,
    );
    output.normal = normalize(u_normal_matrix * (instance3 * input.normal));
    let uv_pivot = input.uv - u_uv_rotation.zw;
    let uv_rotated = vec2<f32>(
        uv_pivot.x * u_uv_rotation.x + uv_pivot.y * u_uv_rotation.y,
        uv_pivot.y * u_uv_rotation.x - uv_pivot.x * u_uv_rotation.y,
    );
    output.uv = uv_rotated * u_uv_transform.xy + u_uv_rotation.zw + u_uv_transform.zw;
    output.instance_tint = input.instance_tint;
    output.instance_cutoff = input.instance_cutoff;
    output.vertex_color = input.color;
    output.uv1 = input.uv1;
    output.vertex_tangent = vec4(
        u_normal_matrix * (instance3 * input.tangent.xyz),
        input.tangent.w,
    );
    return output;
}