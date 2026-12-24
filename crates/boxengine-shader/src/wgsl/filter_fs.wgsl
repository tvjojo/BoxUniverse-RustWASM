// Display-space final filter pass (adapted from BoxUniverse LUT / color
// grading / chromatic aberration / film grain structures):
//   source -> chromatic aberration -> color grading -> 3D LUT -> film grain.
// Runtime uniforms gate every effect, so the pass is only scheduled when at
// least one filter is active and costs zero otherwise.

@group(0) @binding(0) var u_source : texture_2d<f32>;
@group(0) @binding(1) var u_sampler : sampler;
// (temperature, tint, contrast, saturation)
@group(0) @binding(2) var<uniform> u_grading_a : vec4<f32>;
// (brightness, grading enabled, chromatic aberration, film grain)
@group(0) @binding(3) var<uniform> u_grading_b : vec4<f32>;
// (lut intensity, 0, 0, 0)
@group(0) @binding(4) var<uniform> u_lut_params : vec4<f32>;
@group(0) @binding(5) var u_lut : texture_3d<f32>;
@group(0) @binding(6) var u_lut_sampler : sampler;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

fn hash12(p : vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    let q = p3 + vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((q.x + q.y) * q.z);
}

fn apply_color_grading(color : vec3<f32>) -> vec3<f32> {
    var c = color;
    c = c + vec3<f32>(u_grading_b.x);
    c.r = c.r + u_grading_a.x * 0.1;
    c.b = c.b - u_grading_a.x * 0.1;
    c.g = c.g + u_grading_a.y * 0.1;
    c.r = c.r + u_grading_a.y * 0.05;
    c.b = c.b - u_grading_a.y * 0.05;
    c = (c - vec3<f32>(0.5)) * u_grading_a.z + vec3<f32>(0.5);
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = mix(vec3<f32>(lum), c, u_grading_a.w);
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn apply_chromatic_aberration(uv : vec2<f32>, amount : f32) -> vec3<f32> {
    let dir = uv - vec2<f32>(0.5);
    let r = textureSampleLevel(u_source, u_sampler, uv + dir * amount, 0.0).r;
    let g = textureSampleLevel(u_source, u_sampler, uv, 0.0).g;
    let b = textureSampleLevel(u_source, u_sampler, uv - dir * amount, 0.0).b;
    return vec3<f32>(r, g, b);
}

fn apply_lut(color : vec3<f32>, intensity : f32) -> vec3<f32> {
    let dims = vec3<f32>(textureDimensions(u_lut));
    let uvw = color * (dims - vec3<f32>(1.0)) / dims + vec3<f32>(0.5) / dims;
    let graded = textureSampleLevel(u_lut, u_lut_sampler, uvw, 0.0).rgb;
    return mix(color, graded, clamp(intensity, 0.0, 1.0));
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    var color : vec3<f32>;
    if (u_grading_b.z > 0.0001) {
        color = apply_chromatic_aberration(uv, u_grading_b.z);
    } else {
        color = textureSampleLevel(u_source, u_sampler, uv, 0.0).rgb;
    }
    if (u_grading_b.y > 0.5) {
        color = apply_color_grading(color);
    }
    if (u_lut_params.x > 0.0) {
        color = apply_lut(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), u_lut_params.x);
    }
    if (u_grading_b.w > 0.0) {
        let grain = (hash12(input.clip_position.xy) - 0.5) * u_grading_b.w;
        color = color + vec3<f32>(grain);
    }
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
