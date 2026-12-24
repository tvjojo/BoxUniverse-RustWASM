// Post pass (P1-D9/P3-15): exposure -> tone map -> output colour space, with
// optional depth-of-field, depth outline, SSAO, bloom and vignette.
//
// TONE_MAP_BODY and OUTPUT_SRGB_BODY are substituted per variant, so each
// generated module is straight-line GLSL for the colour transform. All
// optional effects are runtime-gated by uniforms, so they add no variants.

@group(0) @binding(0) var u_source : texture_2d<f32>;
@group(0) @binding(1) var u_sampler : sampler;
@group(0) @binding(2) var<uniform> u_exposure : f32;
// P3-14: blurred SSAO (unit 7).
@group(0) @binding(3) var u_ao : texture_2d<f32>;
@group(0) @binding(4) var ao_sampler : sampler;
@group(0) @binding(5) var<uniform> u_ao_strength : f32;
// P3-15: bloom (unit 10), depth (unit 11), DOF/outline/vignette parameters.
@group(0) @binding(6) var u_bloom : texture_2d<f32>;
@group(0) @binding(7) var bloom_sampler : sampler;
@group(0) @binding(8) var<uniform> u_bloom_intensity : f32;
@group(0) @binding(9) var u_depth : texture_2d<f32>;
@group(0) @binding(10) var depth_sampler : sampler;
// (focus distance, focus range, max blur radius in pixels, enabled)
@group(0) @binding(11) var<uniform> u_dof : vec4<f32>;
// (camera near, camera far, 0, 0)
@group(0) @binding(12) var<uniform> u_dof_depth : vec4<f32>;
// (strength, depth threshold, thickness in pixels, enabled)
@group(0) @binding(13) var<uniform> u_outline : vec4<f32>;
// (strength, inner radius, outer radius, enabled)
@group(0) @binding(14) var<uniform> u_vignette : vec4<f32>;
// (width, height, 1/width, 1/height)
@group(0) @binding(15) var<uniform> u_resolution : vec4<f32>;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

fn apply_tone_map(x : vec3<f32>) -> vec3<f32> {
{{TONE_MAP_BODY}}
}

fn to_output_space(x : vec3<f32>) -> vec3<f32> {
{{OUTPUT_SRGB_BODY}}
}

/// Cheap depth-based DOF: five scene taps on a cross whose radius follows the
/// circle of confusion. A dedicated full-resolution blur pass is unnecessary
/// for this step-size range and would cost another two textures.
fn apply_dof(uv : vec2<f32>, color : vec3<f32>) -> vec3<f32> {
    if (u_dof.w <= 0.0) {
        return color;
    }
    let depth = textureSample(u_depth, depth_sampler, uv).r;
    let ndc_z = depth * 2.0 - 1.0;
    let near = max(u_dof_depth.x, 1.0e-4);
    let far = max(u_dof_depth.y, near + 1.0e-3);
    let view_z = 2.0 * near * far / max(far + near - ndc_z * (far - near), 1.0e-4);
    let coc = clamp(abs(view_z - u_dof.x) / max(u_dof.y, 1.0e-4), 0.0, 1.0);
    let radius = coc * u_dof.z * u_resolution.zw;
    var sum = color;
    sum = sum + textureSample(u_source, u_sampler, uv + vec2<f32>(radius.x, 0.0)).rgb;
    sum = sum + textureSample(u_source, u_sampler, uv - vec2<f32>(radius.x, 0.0)).rgb;
    sum = sum + textureSample(u_source, u_sampler, uv + vec2<f32>(0.0, radius.y)).rgb;
    sum = sum + textureSample(u_source, u_sampler, uv - vec2<f32>(0.0, radius.y)).rgb;
    return sum / 5.0;
}

/// Depth-discontinuity outline: compares the two horizontal and two vertical
/// neighbours. Flat surfaces and smooth slopes stay untouched.
fn apply_outline(uv : vec2<f32>, color : vec3<f32>) -> vec3<f32> {
    if (u_outline.w <= 0.0) {
        return color;
    }
    let step = u_outline.z * u_resolution.zw;
    let left = textureSample(u_depth, depth_sampler, uv - vec2<f32>(step.x, 0.0)).r;
    let right = textureSample(u_depth, depth_sampler, uv + vec2<f32>(step.x, 0.0)).r;
    let down = textureSample(u_depth, depth_sampler, uv - vec2<f32>(0.0, step.y)).r;
    let up = textureSample(u_depth, depth_sampler, uv + vec2<f32>(0.0, step.y)).r;
    let edge = max(abs(left - right), abs(down - up));
    let threshold = max(u_outline.y, 1.0e-5);
    let mask = smoothstep(threshold, threshold * 2.0, edge);
    return color * (1.0 - mask * u_outline.x);
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    var color = textureSample(u_source, u_sampler, uv).rgb;

    color = apply_dof(uv, color);
    color = apply_outline(uv, color);

    if (u_ao_strength > 0.0) {
        let ao = textureSample(u_ao, ao_sampler, uv).r;
        color = color * mix(1.0, ao, u_ao_strength);
    }

    if (u_bloom_intensity > 0.0) {
        color = color + textureSample(u_bloom, bloom_sampler, uv).rgb * u_bloom_intensity;
    }

    if (u_vignette.w > 0.0) {
        let distance = length(uv - vec2<f32>(0.5)) * 1.41421356;
        let inner = max(u_vignette.y, 0.0);
        let outer = max(u_vignette.z, inner + 1.0e-4);
        let falloff = smoothstep(inner, outer, distance);
        color = color * (1.0 - falloff * u_vignette.x);
    }

    let hdr = color * u_exposure;
    let mapped = apply_tone_map(hdr);
    return vec4<f32>(to_output_space(mapped), 1.0);
}