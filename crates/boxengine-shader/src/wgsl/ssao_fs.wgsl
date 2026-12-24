// Screen-space ambient occlusion (P3-14).
//
// The depth prepass stores a single-sample window depth; this pass
// reconstructs view-space positions, derives normals from position
// derivatives and samples a 16-point hemisphere kernel. The result is a
// scalar AO factor the post pass multiplies into the lit colour.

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

const SAMPLE_COUNT : i32 = 16;

// Fixed hemisphere kernel: z is along the reconstructed normal.
const KERNEL : array<vec3<f32>, 16> = array<vec3<f32>, 16>(
    vec3<f32>( 0.013, -0.010, 0.058),
    vec3<f32>(-0.011,  0.021, 0.039),
    vec3<f32>( 0.024, -0.015, 0.073),
    vec3<f32>(-0.031, -0.024, 0.087),
    vec3<f32>( 0.041,  0.018, 0.112),
    vec3<f32>(-0.023,  0.043, 0.127),
    vec3<f32>( 0.058, -0.041, 0.154),
    vec3<f32>(-0.072,  0.024, 0.183),
    vec3<f32>( 0.014,  0.074, 0.205),
    vec3<f32>(-0.052, -0.068, 0.238),
    vec3<f32>( 0.094,  0.036, 0.267),
    vec3<f32>(-0.101,  0.063, 0.301),
    vec3<f32>( 0.046, -0.112, 0.342),
    vec3<f32>(-0.071, -0.097, 0.385),
    vec3<f32>( 0.131,  0.088, 0.432),
    vec3<f32>(-0.154,  0.121, 0.487),
);

// Cheap hash used to rotate the kernel per pixel, breaking up banding.
fn hash12(p : vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    let q = p3 + vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((q.x + q.y) * q.z);
}

fn view_position(uv : vec2<f32>) -> vec3<f32> {
    let depth = textureSample(u_depth, depth_sampler, uv).r;
    let ndc = vec3<f32>(uv * 2.0 - 1.0, depth * 2.0 - 1.0);
    let view = u_inv_proj * vec4<f32>(ndc, 1.0);
    return view.xyz / view.w;
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let uv = input.clip_position.xy / u_resolution.xy;
    let depth = textureSample(u_depth, depth_sampler, uv).r;
    // The sky/far plane has no geometry to occlude.
    if (depth >= 0.9999) {
        return vec4<f32>(1.0);
    }

    let position = view_position(uv);
    // A degenerate derivative (silhouette / flat depth) must not produce NaN.
    let cross_n = cross(dpdx(position), dpdy(position));
    let cross_len = length(cross_n);
    var normal = select(
        vec3<f32>(0.0, 0.0, 1.0),
        cross_n / max(cross_len, 1.0e-6),
        cross_len > 1.0e-8,
    );
    if (dot(normal, -position) < 0.0) {
        normal = -normal;
    }

    let angle = hash12(input.clip_position.xy) * 6.2831853;
    let random_vec = vec3<f32>(cos(angle), sin(angle), 0.0);
    let tangent = normalize(random_vec - normal * dot(random_vec, normal));
    let bitangent = cross(normal, tangent);
    let tbn = mat3x3<f32>(tangent, bitangent, normal);

    var occlusion = 0.0;
    for (var i = 0; i < SAMPLE_COUNT; i = i + 1) {
        let sample_pos = position + tbn * KERNEL[i] * u_radius;
        let clip = u_proj * vec4<f32>(sample_pos, 1.0);
        if (clip.w <= 0.0) {
            continue;
        }
        let sample_uv = clip.xy / clip.w * 0.5 + 0.5;
        if (sample_uv.x < 0.0 || sample_uv.x > 1.0 || sample_uv.y < 0.0 || sample_uv.y > 1.0) {
            continue;
        }
        let sample_depth = textureSample(u_depth, depth_sampler, sample_uv).r;
        let sample_view = view_position(sample_uv);
        // Ignore samples far behind the occluder; they are not contact AO.
        let range = clamp(
            u_radius / max(abs(position.z - sample_view.z), 1.0e-4),
            0.0,
            1.0,
        );
        let occluded = select(0.0, 1.0, sample_view.z >= sample_pos.z + u_bias);
        occlusion = occlusion + occluded * range;
    }

    var ao = 1.0 - occlusion / f32(SAMPLE_COUNT);
    ao = pow(clamp(ao, 0.0, 1.0), u_power);
    return vec4<f32>(ao, ao, ao, 1.0);
}