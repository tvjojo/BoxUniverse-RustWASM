// Fullscreen triangle for the post pass (P1-D9): no vertex buffer, just
// three vertices covering the viewport (the `vertex_index` trick).
//
// `uv` must be produced here because the fragment stage samples the scene
// target with it — a missing varying fails at link time.

struct VertexOutput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

@vertex
fn main(@builtin(vertex_index) vertex_index : u32) -> VertexOutput {
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);
    var output : VertexOutput;
    output.clip_position = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    // Corner coordinates doubled cover [0, 2]; the visible quad is [0, 1].
    output.uv = vec2<f32>(x, y);
    return output;
}
