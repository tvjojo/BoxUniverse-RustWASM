// Environment sky background (P3-10).
//
// A fullscreen triangle that reconstructs the world-space view ray from the
// inverse view-projection and samples the equirect environment. Drawn before
// the scene with depth disabled/writes off, into the linear HDR scene target,
// so the post pass tone maps it together with the geometry.

const PI : f32 = 3.14159265359;
const TAU : f32 = 6.28318530718;

@group(0) @binding(0) var u_equirect : texture_2d<f32>;
@group(0) @binding(1) var equirect_sampler : sampler;
@group(0) @binding(2) var<uniform> u_inv_view_proj : mat4x4<f32>;
@group(0) @binding(3) var<uniform> u_intensity : f32;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

fn equirect_uv(dir : vec3<f32>) -> vec2<f32> {
    let u = atan2(dir.z, dir.x) / TAU + 0.5;
    let v = asin(clamp(dir.y, -1.0, 1.0)) / PI + 0.5;
    return vec2<f32>(u, v);
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let ndc = vec2<f32>(input.uv.x * 2.0 - 1.0, input.uv.y * 2.0 - 1.0);
    let far = u_inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let near = u_inv_view_proj * vec4<f32>(ndc, -1.0, 1.0);
    let direction = normalize(far.xyz / far.w - near.xyz / near.w);
    let uv = equirect_uv(direction);
    return vec4<f32>(
        textureSampleLevel(u_equirect, equirect_sampler, uv, 0.0).rgb * u_intensity,
        1.0,
    );
}
