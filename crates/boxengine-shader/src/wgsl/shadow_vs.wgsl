// Depth-only vertex shader for the shadow pass (P1-D9 + alpha cutout).

@group(0) @binding(0) var<uniform> u_model : mat4x4<f32>;
@group(0) @binding(1) var<uniform> u_light_view_proj : mat4x4<f32>;
// Same UV transform as the colour pass so cutout shadows line up with the
// visible texels (three.js `texture.repeat` / `texture.offset`).
@group(0) @binding(2) var<uniform> u_uv_transform : vec4<f32>;
// Same UV rotation as the colour pass (`cos`, `sin`, `center.xy`).
@group(0) @binding(3) var<uniform> u_uv_rotation : vec4<f32>;

struct VertexInput {
    @location(0) position : vec3<f32>,
    @location(1) normal : vec3<f32>,
    @location(2) uv : vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
    // Regular casters have no per-instance override.
    @location(1) @interpolate(flat) instance_cutoff : f32,
};

@vertex
fn main(input : VertexInput) -> VertexOutput {
    var output : VertexOutput;
    output.clip_position = u_light_view_proj * u_model * vec4<f32>(input.position, 1.0);
    let uv_pivot = input.uv - u_uv_rotation.zw;
    let uv_rotated = vec2<f32>(
        uv_pivot.x * u_uv_rotation.x + uv_pivot.y * u_uv_rotation.y,
        uv_pivot.y * u_uv_rotation.x - uv_pivot.x * u_uv_rotation.y,
    );
    output.uv = uv_rotated * u_uv_transform.xy + u_uv_rotation.zw + u_uv_transform.zw;
    output.instance_cutoff = -1.0;
    return output;
}
