// FXAA 3.11 (console/quality) as a final display-space pass (P3-16).
//
// FXAA runs after tone mapping and colour-space encoding, so it sees the LDR
// image the user will actually look at. It is a single pass: find the local
// edge direction from the 5-tap luma cross, then blend along it.

@group(0) @binding(0) var u_source : texture_2d<f32>;
@group(0) @binding(1) var source_sampler : sampler;
@group(0) @binding(2) var<uniform> u_inv_resolution : vec4<f32>;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

fn luma(color : vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let texel = u_inv_resolution.xy;

    let rgb_m = textureSample(u_source, source_sampler, uv).rgb;
    let rgb_nw = textureSample(u_source, source_sampler, uv + vec2<f32>(-1.0, -1.0) * texel).rgb;
    let rgb_ne = textureSample(u_source, source_sampler, uv + vec2<f32>( 1.0, -1.0) * texel).rgb;
    let rgb_sw = textureSample(u_source, source_sampler, uv + vec2<f32>(-1.0,  1.0) * texel).rgb;
    let rgb_se = textureSample(u_source, source_sampler, uv + vec2<f32>( 1.0,  1.0) * texel).rgb;

    let luma_m = luma(rgb_m);
    let luma_nw = luma(rgb_nw);
    let luma_ne = luma(rgb_ne);
    let luma_sw = luma(rgb_sw);
    let luma_se = luma(rgb_se);

    let luma_min = min(luma_m, min(min(luma_nw, luma_ne), min(luma_sw, luma_se)));
    let luma_max = max(luma_m, max(max(luma_nw, luma_ne), max(luma_sw, luma_se)));

    // Smooth areas need no work.
    if (luma_max - luma_min < max(0.0312, luma_max * 0.125)) {
        return vec4<f32>(rgb_m, 1.0);
    }

    // Edge direction from the luma cross.
    var direction = vec2<f32>(
        -((luma_nw + luma_ne) - (luma_sw + luma_se)),
        ((luma_nw + luma_sw) - (luma_ne + luma_se)),
    );
    let reduce = max((luma_nw + luma_ne + luma_sw + luma_se) * 0.0625, 1.0 / 128.0);
    let rcp_min = 1.0 / (min(abs(direction.x), abs(direction.y)) + reduce);
    direction = clamp(direction * rcp_min, vec2<f32>(-8.0), vec2<f32>(8.0)) * texel;

    let rgb_a = 0.5 * (
        textureSample(u_source, source_sampler, uv + direction * (1.0 / 3.0 - 0.5)).rgb
        + textureSample(u_source, source_sampler, uv + direction * (2.0 / 3.0 - 0.5)).rgb
    );
    let rgb_b = rgb_a * 0.5 + 0.25 * (
        textureSample(u_source, source_sampler, uv - direction * 0.5).rgb
        + textureSample(u_source, source_sampler, uv + direction * 0.5).rgb
    );

    let luma_b = luma(rgb_b);
    if (luma_b < luma_min || luma_b > luma_max) {
        return vec4<f32>(rgb_a, 1.0);
    }
    return vec4<f32>(rgb_b, 1.0);
}