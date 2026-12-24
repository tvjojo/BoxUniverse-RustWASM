// Separable 5-tap Gaussian blur for bloom (P3-15).
//
// `u_blur` packs the direction in .xy and the half-resolution texel size in
// .zw, so one program handles both the horizontal and vertical pass.

@group(0) @binding(0) var u_source : texture_2d<f32>;
@group(0) @binding(1) var source_sampler : sampler;
@group(0) @binding(2) var<uniform> u_blur : vec4<f32>;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let step = u_blur.xy * u_blur.zw;
    var color = textureSample(u_source, source_sampler, input.uv).rgb * 0.227027;
    color = color
        + textureSample(u_source, source_sampler, input.uv + step * 1.384615).rgb * 0.316216;
    color = color
        + textureSample(u_source, source_sampler, input.uv - step * 1.384615).rgb * 0.316216;
    color = color
        + textureSample(u_source, source_sampler, input.uv + step * 3.230769).rgb * 0.070270;
    color = color
        + textureSample(u_source, source_sampler, input.uv - step * 3.230769).rgb * 0.070270;
    return vec4<f32>(color, 1.0);
}