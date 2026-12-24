// PMREM specular prefilter (P3-10).
//
// Renders one cube face of one roughness mip level. The environment source is
// an equirectangular RGBA16F (or RGBA8 fallback) texture; every output texel
// is the GGX-importance-weighted average of the source, which is the standard
// split-sum prefilter. `u_source_max_lod` is 0 when the source has no mip
// chain (small devices without float render targets), so the sampling never
// asks for a missing level.
//
// Face orientation follows the WebGL cube-map convention: +X looks down +X
// with (u → -z, v → -y), and so on. Getting this wrong mirrors reflections,
// which is why it is spelled out per face instead of derived from a matrix.

const PI : f32 = 3.14159265359;
const TAU : f32 = 6.28318530718;

@group(0) @binding(0) var u_equirect : texture_2d<f32>;
@group(0) @binding(1) var equirect_sampler : sampler;
@group(0) @binding(2) var<uniform> u_face : i32;
@group(0) @binding(3) var<uniform> u_roughness : f32;
@group(0) @binding(4) var<uniform> u_sample_count : i32;
@group(0) @binding(5) var<uniform> u_source_size : vec2<f32>;
@group(0) @binding(6) var<uniform> u_source_max_lod : f32;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

fn face_direction(face : i32, uv : vec2<f32>) -> vec3<f32> {
    let t = uv * 2.0 - vec2<f32>(1.0);
    var dir : vec3<f32>;
    if (face == 0) {
        dir = vec3<f32>(1.0, -t.y, -t.x);
    } else if (face == 1) {
        dir = vec3<f32>(-1.0, -t.y, t.x);
    } else if (face == 2) {
        dir = vec3<f32>(t.x, 1.0, t.y);
    } else if (face == 3) {
        dir = vec3<f32>(t.x, -1.0, -t.y);
    } else if (face == 4) {
        dir = vec3<f32>(t.x, -t.y, 1.0);
    } else {
        dir = vec3<f32>(-t.x, -t.y, -1.0);
    }
    return normalize(dir);
}

fn equirect_uv(dir : vec3<f32>) -> vec2<f32> {
    let u = atan2(dir.z, dir.x) / TAU + 0.5;
    let v = asin(clamp(dir.y, -1.0, 1.0)) / PI + 0.5;
    return vec2<f32>(u, v);
}

fn radical_inverse_vdc(bits_in : u32) -> f32 {
    var bits = bits_in;
    bits = (bits << 16u) | (bits >> 16u);
    bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xAAAAAAAAu) >> 1u);
    bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xCCCCCCCCu) >> 2u);
    bits = ((bits & 0x0F0F0F0Fu) << 4u) | ((bits & 0xF0F0F0F0u) >> 4u);
    bits = ((bits & 0x00FF00FFu) << 8u) | ((bits & 0xFF00FF00u) >> 8u);
    return f32(bits) * 2.3283064365386963e-10;
}

fn hammersley(i : u32, n : u32) -> vec2<f32> {
    return vec2<f32>(f32(i) / f32(max(n, 1u)), radical_inverse_vdc(i));
}

fn tangent_frame(n : vec3<f32>) -> mat3x3<f32> {
    let up = select(
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(1.0, 0.0, 0.0),
        abs(n.y) > 0.999,
    );
    let tangent = normalize(cross(up, n));
    let bitangent = cross(n, tangent);
    return mat3x3<f32>(tangent, bitangent, n);
}

fn distribution_ggx(n_dot_h : f32, roughness : f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * d * d, 1e-6);
}

fn importance_sample_ggx(xi : vec2<f32>, n : vec3<f32>, roughness : f32) -> vec3<f32> {
    let a = roughness * roughness;
    let phi = TAU * xi.x;
    let cos_theta = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
    let sin_theta = sqrt(max(0.0, 1.0 - cos_theta * cos_theta));
    let h = vec3<f32>(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);
    return normalize(tangent_frame(n) * h);
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let n = face_direction(u_face, input.uv);

    // Level 0 is the untouched environment: no convolution, no noise.
    if (u_roughness <= 0.001) {
        let uv = equirect_uv(n);
        return vec4<f32>(
            textureSampleLevel(u_equirect, equirect_sampler, uv, 0.0).rgb,
            1.0,
        );
    }

    let count = clamp(u_sample_count, 1, 128);
    let view = n;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;

    for (var i = 0; i < 128; i = i + 1) {
        if (i >= count) {
            break;
        }
        let h = importance_sample_ggx(hammersley(u32(i), u32(count)), n, u_roughness);
        let l = normalize(2.0 * dot(view, h) * h - view);
        let n_dot_l = dot(n, l);
        if (n_dot_l <= 0.0) {
            continue;
        }

        let n_dot_h = max(dot(n, h), 0.0);
        let v_dot_h = max(dot(view, h), 0.0);
        let pdf = distribution_ggx(n_dot_h, u_roughness) * n_dot_h
            / max(4.0 * v_dot_h, 1e-4);
        if (pdf <= 0.0) {
            continue;
        }

        // Equirect texel solid angle shrinks towards the poles.
        let sin_elevation = sqrt(max(1.0 - l.y * l.y, 0.0));
        let sa_texel = (TAU / u_source_size.x) * (PI / u_source_size.y)
            * max(sin_elevation, 0.01);
        let sa_sample = 1.0 / (f32(count) * pdf + 1e-6);
        let mip = clamp(
            0.5 * log2(sa_sample / max(sa_texel, 1e-8)),
            0.0,
            u_source_max_lod,
        );

        let sample = textureSampleLevel(
            u_equirect,
            equirect_sampler,
            equirect_uv(l),
            mip,
        ).rgb;
        sum = sum + sample * n_dot_l;
        weight = weight + n_dot_l;
    }

    if (weight <= 0.0) {
        sum = textureSampleLevel(
            u_equirect,
            equirect_sampler,
            equirect_uv(n),
            0.0,
        ).rgb;
        weight = 1.0;
    }
    return vec4<f32>(sum / weight, 1.0);
}
