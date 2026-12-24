// Depth-only vertex shader for GPU-instanced shadow casting.
//
// Attribute locations match `scene_vs_instanced.wgsl`: 0-2 are the base mesh,
// 4-7 the per-instance matrix columns and 8 the tint/visibility. `u_model` is
// the group transform, so parenting a whole group still composes correctly.
//
// Instances with `instance_tint.a <= 0` are collapsed outside the clip volume;
// the CPU-side group is still one draw call.

@group(0) @binding(0) var<uniform> u_model : mat4x4<f32>;
@group(0) @binding(1) var<uniform> u_light_view_proj : mat4x4<f32>;
// Group-level UV transform, shared with the colour pass (`repeat.xy`,
// `offset.zw`) so cutout holes match under instance transforms too.
@group(0) @binding(2) var<uniform> u_uv_transform : vec4<f32>;
// Group-level UV rotation (`cos`, `sin`, `center.xy`), shared with the colour
// pass so rotated cutout holes stay aligned.
@group(0) @binding(3) var<uniform> u_uv_rotation : vec4<f32>;

struct VertexInput {
    @location(0) position : vec3<f32>,
    @location(1) normal : vec3<f32>,
    @location(2) uv : vec2<f32>,
    @location(4) instance_col0 : vec4<f32>,
    @location(5) instance_col1 : vec4<f32>,
    @location(6) instance_col2 : vec4<f32>,
    @location(7) instance_col3 : vec4<f32>,
    @location(8) instance_tint : vec4<f32>,
    @location(9) instance_cutoff : f32,
};

struct VertexOutput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
    @location(1) @interpolate(flat) instance_cutoff : f32,
};

@vertex
fn main(input : VertexInput) -> VertexOutput {
    let instance = mat4x4<f32>(
        input.instance_col0,
        input.instance_col1,
        input.instance_col2,
        input.instance_col3,
    );
    let world = u_model * (instance * vec4<f32>(input.position, 1.0));
    var output : VertexOutput;
    let uv_pivot = input.uv - u_uv_rotation.zw;
    let uv_rotated = vec2<f32>(
        uv_pivot.x * u_uv_rotation.x + uv_pivot.y * u_uv_rotation.y,
        uv_pivot.y * u_uv_rotation.x - uv_pivot.x * u_uv_rotation.y,
    );
    output.uv = uv_rotated * u_uv_transform.xy + u_uv_rotation.zw + u_uv_transform.zw;
    output.instance_cutoff = input.instance_cutoff;
    if (input.instance_tint.a <= 0.0) {
        // Collapse hidden instances; z = -2 is outside the clipped depth range.
        output.clip_position = vec4<f32>(0.0, 0.0, -2.0, 1.0);
    } else {
        output.clip_position = u_light_view_proj * world;
    }
    return output;
}
