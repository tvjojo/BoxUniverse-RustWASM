// Additive circular particle sprite (P3-17).

struct FragmentInput {
    @location(0) uv : vec2<f32>,
    @location(1) color : vec3<f32>,
    @location(2) alpha : f32,
};

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    let distance = length(input.uv * 2.0 - 1.0);
    let circle = smoothstep(1.0, 0.15, distance);
    // 100k additive sprites would saturate to white; keep each spark faint.
    let alpha = circle * input.alpha * 0.18;
    return vec4<f32>(input.color * alpha, alpha);
}