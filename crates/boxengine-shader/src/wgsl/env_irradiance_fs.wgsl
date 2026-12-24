// Diffuse irradiance cubemap (P3-10).
//
// Cosine-weighted hemisphere sampling of the equirect source. The estimator
// is `π · mean(L)` because the sampling pdf is `cos(θ) / π`;
// `textureSampleLevel` on a blurred source mip keeps the 32×32 cube smooth
// without needing hundreds of samples.

const PI : f32 = 3.14159265359;
const TAU : f32 = 6.28318530718;

@group(0) @binding(0) var u_equirect : texture_2d<f32>;
@group(0) @binding(1) var equirect_sampler : sampler;
@group(0) @binding(2) var<uniform> u_face : i32;
@group(0) @binding(3) var<uniform> u_sample_count : i32;
@group(0) @binding(4) var<uniform> u_source_max_lod : f32;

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

fn cosine_sample_hemisphere(xi : vec2<f32>) -> vec3<f32> {
    let phi = TAU * xi.x;
    let cos_theta = sqrt(1.0 - xi.y);
    let sin_theta = sqrt(xi.y);
    return vec3<f32>(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let n = face_direction(u_face, input.uv);
    let count = clamp(u_sample_count, 1, 128);
    let frame = tangent_frame(n);
    var irradiance = vec3<f32>(0.0);

    for (var i = 0; i < 128; i = i + 1) {
        if (i >= count) {
            break;
        }
        let local = cosine_sample_hemisphere(hammersley(u32(i), u32(count)));
        let dir = normalize(frame * local);
        irradiance = irradiance + textureSampleLevel(
            u_equirect,
            equirect_sampler,
            equirect_uv(dir),
            u_source_max_lod,
        ).rgb;
    }

    return vec4<f32>(irradiance * PI / f32(count), 1.0);
}
