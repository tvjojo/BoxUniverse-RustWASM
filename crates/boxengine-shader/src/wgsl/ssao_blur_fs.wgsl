// 5×5 depth-aware bilateral blur for the AO buffer (adapted from BoxUniverse
// V966). Spatial Gaussian × linear-view-depth similarity suppresses noise on
// flat surfaces while preserving contact shadows and object silhouettes.

@group(0) @binding(0) var u_ao : texture_2d<f32>;
@group(0) @binding(1) var ao_sampler : sampler;
// (1/width, 1/height, 0, 0) of the AO buffer.
@group(0) @binding(2) var<uniform> u_texel : vec4<f32>;
@group(0) @binding(3) var u_depth : texture_2d<f32>;
@group(0) @binding(4) var depth_sampler : sampler;
// (camera near, camera far, 0, 0)
@group(0) @binding(5) var<uniform> u_depth_range : vec4<f32>;

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

fn linear_depth(d : f32) -> f32 {
    let ndc = d * 2.0 - 1.0;
    let near = max(u_depth_range.x, 1.0e-4);
    let far = max(u_depth_range.y, near + 1.0e-3);
    return 2.0 * near * far / max(far + near - ndc * (far - near), 1.0e-4);
}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let center_depth = linear_depth(textureSample(u_depth, depth_sampler, input.uv).r);
    var sum = 0.0;
    var weight_sum = 0.0;
    for (var y = -2; y <= 2; y = y + 1) {
        for (var x = -2; x <= 2; x = x + 1) {
            let suv = input.uv + vec2<f32>(f32(x), f32(y)) * u_texel.xy;
            let spatial = 1.0 / (1.0 + (f32(x * x) + f32(y * y)) * 0.5);
            let sample_depth = linear_depth(textureSample(u_depth, depth_sampler, suv).r);
            let range = 1.0 / (1.0 + abs(sample_depth - center_depth) * 8.0);
            let weight = spatial * range;
            let sample = textureSample(u_ao, ao_sampler, suv).r;
            sum = sum + sample * weight;
            weight_sum = weight_sum + weight;
        }
    }
    let ao = sum / max(weight_sum, 1.0e-5);
    return vec4<f32>(ao, ao, ao, 1.0);
}
