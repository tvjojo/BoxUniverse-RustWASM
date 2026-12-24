// Instanced camera-facing particle quads (P3-17).
//
// Four vertices per particle form a triangle strip; the per-particle state is
// fetched from the simulation textures with `instance_index`. The quad is
// expanded along the camera right/up axes, so no point-size builtin is needed.

@group(0) @binding(0) var u_position : texture_2d<f32>;
@group(0) @binding(1) var u_velocity : texture_2d<f32>;
@group(0) @binding(2) var<uniform> u_view_proj : mat4x4<f32>;
@group(0) @binding(3) var<uniform> u_camera_right : vec4<f32>;
@group(0) @binding(4) var<uniform> u_camera_up : vec4<f32>;
// (grid width, active count, world size, maximum life)
@group(0) @binding(5) var<uniform> u_render : vec4<f32>;

struct VertexInput {
    @builtin(vertex_index) vertex_index : u32,
    @builtin(instance_index) instance_index : u32,
};

struct VertexOutput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
    @location(1) color : vec3<f32>,
    @location(2) alpha : f32,
};

@vertex
fn main(input : VertexInput) -> VertexOutput {
    var output : VertexOutput;
    let index = i32(input.instance_index);
    if (index >= i32(u_render.y)) {
        output.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        output.uv = vec2<f32>(0.0);
        output.color = vec3<f32>(0.0);
        output.alpha = 0.0;
        return output;
    }

    let grid_width = max(i32(u_render.x), 1);
    let texel = vec2<i32>(index % grid_width, index / grid_width);
    let state = textureLoad(u_position, texel, 0);
    let velocity = textureLoad(u_velocity, texel, 0);
    let life_ratio = clamp(state.w / max(u_render.w, 0.001), 0.0, 1.0);
    let seed = velocity.w;

    // Four vertices -> (0,0), (1,0), (0,1), (1,1) for a triangle strip.
    let quad = vec2<f32>(
        f32(input.vertex_index & 1u),
        f32((input.vertex_index >> 1u) & 1u),
    );
    let size = u_render.z * (0.55 + 0.45 * life_ratio);
    let offset = (quad * 2.0 - 1.0) * size;
    let world = state.xyz
        + u_camera_right.xyz * offset.x
        + u_camera_up.xyz * offset.y;

    output.clip_position = u_view_proj * vec4<f32>(world, 1.0);
    output.uv = quad;
    let cool = vec3<f32>(0.95, 0.22, 0.05);
    let hot = vec3<f32>(1.0, 0.82, 0.32);
    output.color = mix(cool, hot, life_ratio) * (0.6 + 0.4 * seed);
    output.alpha = smoothstep(0.0, 0.12, life_ratio);
    return output;
}