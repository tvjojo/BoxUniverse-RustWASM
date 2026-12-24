// Split-sum BRDF integration LUT (P3-10).
//
// x = N·V, y = roughness. The red channel stores the scale on `F0` and the
// green channel the bias; the fragment shader combines them as
// `F0 * A + B`, which is what lets a single prefiltered cubemap serve every
// metallic/roughness pair. 64 Hammersley samples keep the 128×128 LUT cheap.

const PI : f32 = 3.14159265359;
const TAU : f32 = 6.28318530718;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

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

fn importance_sample_ggx(xi : vec2<f32>, roughness : f32) -> vec3<f32> {
    let a = roughness * roughness;
    let phi = TAU * xi.x;
    let cos_theta = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
    let sin_theta = sqrt(max(0.0, 1.0 - cos_theta * cos_theta));
    return vec3<f32>(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);
}

fn geometry_schlick_ggx(n_dot_v : f32, roughness : f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 1e-6);
}

fn geometry_smith(n_dot_v : f32, n_dot_l : f32, roughness : f32) -> f32 {
    return geometry_schlick_ggx(n_dot_v, roughness)
        * geometry_schlick_ggx(n_dot_l, roughness);
}

fn integrate(n_dot_v : f32, roughness : f32) -> vec2<f32> {
    let v = vec3<f32>(sqrt(max(1.0 - n_dot_v * n_dot_v, 0.0)), 0.0, n_dot_v);
    let n = vec3<f32>(0.0, 0.0, 1.0);
    var a = 0.0;
    var b = 0.0;

    for (var i = 0; i < 64; i = i + 1) {
        let h = importance_sample_ggx(hammersley(u32(i), 64u), roughness);
        let l = normalize(2.0 * dot(v, h) * h - v);
        let n_dot_l = max(l.z, 0.0);
        if (n_dot_l <= 0.0) {
            continue;
        }
        let n_dot_h = max(h.z, 0.0);
        let v_dot_h = max(dot(v, h), 0.0);
        let g = geometry_smith(n_dot_v, n_dot_l, roughness);
        let visibility = (g * v_dot_h) / max(n_dot_h * n_dot_v, 1e-6);
        let fresnel = pow(1.0 - v_dot_h, 5.0);
        a = a + (1.0 - fresnel) * visibility;
        b = b + fresnel * visibility;
    }

    return vec2<f32>(a, b) / 64.0;
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let n_dot_v = clamp(input.uv.x, 0.001, 1.0);
    let roughness = clamp(input.uv.y, 0.001, 1.0);
    let integrated = integrate(n_dot_v, roughness);
    return vec4<f32>(integrated.x, integrated.y, 0.0, 1.0);
}
