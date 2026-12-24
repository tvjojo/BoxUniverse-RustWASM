// HDAO (Horizon-based Depth Ambient Occlusion) — adapted from the BoxUniverse
// V1014 structure to the WebGL2 depth pipeline. Shares the SsaoProgram
// uniform layout and AO buffers with SSAO; selected via `set_ao_mode("hdao")`.
//
// Unlike SSAO it does not reconstruct an explicit normal or sample a world
// hemisphere: it marches 8 screen directions over linear view depth, compares
// neighbours against a locally predicted depth plane and accumulates the
// horizon depth difference. Background (window depth ~1) returns 1.0.

@group(0) @binding(0) var u_depth : texture_2d<f32>;
@group(0) @binding(1) var depth_sampler : sampler;
@group(0) @binding(2) var<uniform> u_inv_proj : mat4x4<f32>;
@group(0) @binding(3) var<uniform> u_proj : mat4x4<f32>;
@group(0) @binding(4) var<uniform> u_resolution : vec4<f32>;
@group(0) @binding(5) var<uniform> u_radius : f32;
@group(0) @binding(6) var<uniform> u_bias : f32;
@group(0) @binding(7) var<uniform> u_power : f32;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

const DIRS : i32 = 8;
const STEPS : i32 = 4;

fn hash12(p : vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    let q = p3 + vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((q.x + q.y) * q.z);
}

fn view_position(uv : vec2<f32>) -> vec3<f32> {
    let depth = textureSample(u_depth, depth_sampler, uv).r;
    let ndc = vec3<f32>(uv * 2.0 - 1.0, depth * 2.0 - 1.0);
    let view = u_inv_proj * vec4<f32>(ndc, 1.0);
    return view.xyz / max(view.w, 1.0e-5);
}

fn linear_depth(uv : vec2<f32>) -> f32 {
    // View space looks down -Z; distance from the camera is positive.
    return -view_position(uv).z;
}

fn is_sky(uv : vec2<f32>) -> bool {
    return textureSample(u_depth, depth_sampler, uv).r >= 0.9999;
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let uv = input.clip_position.xy / u_resolution.xy;
    if (is_sky(uv)) {
        return vec4<f32>(1.0);
    }

    let depth = linear_depth(uv);
    let texel = u_resolution.zw;
    let center = view_position(uv);
    let radius = max(u_radius, 1.0e-3);

    // Local plane prediction from the first-order linear-depth gradient.
    let dl = select(depth, linear_depth(uv - vec2<f32>(texel.x, 0.0)), !is_sky(uv - vec2<f32>(texel.x, 0.0)));
    let dr = select(depth, linear_depth(uv + vec2<f32>(texel.x, 0.0)), !is_sky(uv + vec2<f32>(texel.x, 0.0)));
    let du = select(depth, linear_depth(uv - vec2<f32>(0.0, texel.y)), !is_sky(uv - vec2<f32>(0.0, texel.y)));
    let dd = select(depth, linear_depth(uv + vec2<f32>(0.0, texel.y)), !is_sky(uv + vec2<f32>(0.0, texel.y)));
    let gx = (dr - dl) * 0.5;
    let gy = (dd - du) * 0.5;

    // World radius (metres) -> screen pixel radius at the centre depth.
    let clip = u_proj * vec4<f32>(center + vec3<f32>(radius, 0.0, 0.0), 1.0);
    let suv = clip.xy / max(clip.w, 1.0e-5) * 0.5 + 0.5;
    let px_radius = clamp(
        abs(suv.x - uv.x) * u_resolution.x,
        2.0,
        min(u_resolution.x, u_resolution.y) * 0.25,
    );

    let rot = hash12(input.clip_position.xy) * 6.2831853;
    let bias = radius * 0.02 + u_bias * 0.01;
    var occlusion = 0.0;
    for (var d = 0; d < DIRS; d = d + 1) {
        let angle = rot + f32(d) * 0.785398163;
        let dir = vec2<f32>(cos(angle), sin(angle));
        for (var s = 0; s < STEPS; s = s + 1) {
            let t = f32(s + 1) / f32(STEPS);
            let offset = dir * px_radius * t;
            let sample_uv = clamp(uv + offset * texel, vec2<f32>(0.0), vec2<f32>(1.0));
            if (is_sky(sample_uv)) {
                continue;
            }
            let ds = linear_depth(sample_uv);
            let predicted = depth + gx * offset.x + gy * offset.y;
            let dz = predicted - ds;
            if (dz > bias) {
                let horizon = clamp(dz / radius, 0.0, 1.0);
                let falloff = 1.0 - 0.75 * t * t;
                occlusion = occlusion + horizon * falloff;
            }
        }
    }

    let normalised = clamp(occlusion / f32(DIRS * STEPS), 0.0, 1.0);
    let ao = pow(1.0 - normalised, u_power);
    return vec4<f32>(ao, ao, ao, 1.0);
}
