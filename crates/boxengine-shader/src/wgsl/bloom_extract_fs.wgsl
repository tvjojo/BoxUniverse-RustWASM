// Bloom bright-pass and half-resolution downsample (P3-15).
//
// Four source texels are averaged into one half-resolution target, then only
// the energy above `u_threshold` is kept. The scene target is RGBA16F when
// float colour buffers exist (linear HDR), RGBA8 otherwise; the bloom buffers
// themselves remain RGBA8, so the extracted energy is clamped there.

@group(0) @binding(0) var u_source : texture_2d<f32>;
@group(0) @binding(1) var source_sampler : sampler;
@group(0) @binding(2) var<uniform> u_threshold : f32;
@group(0) @binding(3) var<uniform> u_source_texel : vec4<f32>;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let texel = u_source_texel.xy;
    let offset = texel * 0.5;
    var color = textureSample(u_source, source_sampler, input.uv + vec2<f32>(-offset.x, -offset.y)).rgb;
    color = color + textureSample(u_source, source_sampler, input.uv + vec2<f32>(offset.x, -offset.y)).rgb;
    color = color + textureSample(u_source, source_sampler, input.uv + vec2<f32>(-offset.x, offset.y)).rgb;
    color = color + textureSample(u_source, source_sampler, input.uv + vec2<f32>(offset.x, offset.y)).rgb;
    color = color * 0.25;

    let luminance = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let contribution = max(luminance - u_threshold, 0.0) / max(luminance, 1.0e-4);
    return vec4<f32>(color * contribution, 1.0);
}