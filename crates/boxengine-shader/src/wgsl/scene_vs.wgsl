// Scene pass vertex shader (P1-D9).
//
// Normals go through the inverse transpose of the model matrix's upper-left
// 3x3 (`u_normal_matrix`) so non-uniform scale cannot skew lighting. Attribute
// locations are pinned so one VAO table serves every cached program.
//
// Uniforms are declared individually (not as a block) so the transpiled GLSL
// keeps the exact names the renderer already looks up.

@group(0) @binding(0) var<uniform> u_model : mat4x4<f32>;
@group(0) @binding(1) var<uniform> u_view : mat4x4<f32>;
@group(0) @binding(2) var<uniform> u_proj : mat4x4<f32>;
@group(0) @binding(3) var<uniform> u_normal_matrix : mat3x3<f32>;
// `(repeat.x, repeat.y, offset.x, offset.y)` for the base-colour map, i.e.
// three.js `texture.repeat` / `texture.offset`. Applied here so every pass
// (scene, shadow, depth pre-pass, XR) samples the same transformed UV.
@group(0) @binding(4) var<uniform> u_uv_transform : vec4<f32>;
// `(cos(rotation), sin(rotation), center.x, center.y)` — three.js
// `texture.rotation` applied around `texture.center`. The identity is
// `(1, 0, 0, 0)`, so unrotated materials pay no branch and no extra pass.
@group(0) @binding(5) var<uniform> u_uv_rotation : vec4<f32>;

struct VertexInput {
    @location(0) position : vec3<f32>,
    @location(1) normal : vec3<f32>,
    @location(2) uv : vec2<f32>,
    // Optional vertex attributes (glTF COLOR_0 / TANGENT / TEXCOORD_1).
    // Meshes without them bind the neutral generic attribute values
    // (white / +X tangent / zero UV) so one shader serves both layouts.
    @location(3) color : vec4<f32>,
    @location(10) tangent : vec4<f32>,
    @location(11) uv1 : vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) world_position : vec3<f32>,
    @location(1) normal : vec3<f32>,
    @location(2) uv : vec2<f32>,
    // Always declared so the fragment stage can link against either vertex
    // shader; the non-instanced path writes a neutral (white, visible) tint
    // and the fragment shader gates on `u_instanced` (P3-1).
    @location(3) instance_tint : vec4<f32>,
    // Regular draws have no per-instance cutoff; the sentinel disables the
    // override so `u_alpha_cutoff` alone decides.
    @location(4) @interpolate(flat) instance_cutoff : f32,
    @location(5) vertex_color : vec4<f32>,
    @location(6) uv1 : vec2<f32>,
    @location(7) vertex_tangent : vec4<f32>,
};

@vertex
fn main(input : VertexInput) -> VertexOutput {
    var output : VertexOutput;
    let world = u_model * vec4<f32>(input.position, 1.0);
    output.clip_position = u_proj * u_view * world;
    output.world_position = world.xyz;
    output.normal = u_normal_matrix * input.normal;
    let uv_pivot = input.uv - u_uv_rotation.zw;
    let uv_rotated = vec2<f32>(
        uv_pivot.x * u_uv_rotation.x + uv_pivot.y * u_uv_rotation.y,
        uv_pivot.y * u_uv_rotation.x - uv_pivot.x * u_uv_rotation.y,
    );
    output.uv = uv_rotated * u_uv_transform.xy + u_uv_rotation.zw + u_uv_transform.zw;
    output.instance_tint = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    output.instance_cutoff = -1.0;
    output.vertex_color = input.color;
    output.uv1 = input.uv1;
    output.vertex_tangent = vec4(u_normal_matrix * input.tangent.xyz, input.tangent.w);
    return output;
}
