// Fragment side of the shadow pass (P1-D9 + alpha cutout).
//
// No colour attachment is bound (draw buffers are NONE), so the value is
// discarded — only the depth test matters. Declaring an output keeps the
// shader valid on drivers that require one. When `u_alpha_cutoff > 0`, the
// base-colour alpha is tested and sub-threshold fragments are discarded, so
// foliage/fences cast the same holes they show in the colour pass.

@group(0) @binding(0) var u_base_color_texture : texture_2d<f32>;
@group(0) @binding(1) var base_color_sampler : sampler;
@group(0) @binding(2) var<uniform> u_alpha_cutoff : f32;
@group(0) @binding(3) var<uniform> u_material_alpha : f32;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
    // Instanced casters may override the group cutoff per instance (-1 = none).
    @location(1) @interpolate(flat) instance_cutoff : f32,
};

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    var cutoff = u_alpha_cutoff;
    if (input.instance_cutoff >= 0.0) {
        cutoff = input.instance_cutoff;
    }
    if (cutoff > 0.0) {
        let texel = textureSample(u_base_color_texture, base_color_sampler, input.uv).a;
        if (texel * u_material_alpha < cutoff) {
            discard;
        }
    }
    return vec4<f32>(1.0);
}
