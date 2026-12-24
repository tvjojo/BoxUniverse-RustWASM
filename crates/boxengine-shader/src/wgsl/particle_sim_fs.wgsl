// GPU particle simulation (P3-17).
//
// State lives in two RGBA32F textures: position.xyz + life, and velocity.xyz +
// per-particle seed. Each frame this fullscreen pass reads the current state,
// integrates position/velocity and writes the next state into the other
// ping-pong target. No CPU readback is involved.

@group(0) @binding(0) var u_position : texture_2d<f32>;
@group(0) @binding(1) var u_velocity : texture_2d<f32>;
@group(0) @binding(2) var<uniform> u_dt : f32;
// (emitter x, emitter y, emitter z, spawn radius)
@group(0) @binding(3) var<uniform> u_emitter : vec4<f32>;
// (gravity y, initial speed, horizontal spread, maximum life)
@group(0) @binding(4) var<uniform> u_physics : vec4<f32>;
@group(0) @binding(5) var<uniform> u_time : f32;

struct SimOutput {
    @location(0) position_life : vec4<f32>,
    @location(1) velocity_seed : vec4<f32>,
};

fn hash3(p : vec2<f32>, t : f32) -> vec3<f32> {
    let q = fract(
        vec3<f32>(p.x, p.y, p.x + p.y) * 0.1031
        + vec3<f32>(t * 0.017, 0.0, t * 0.031),
    );
    let r = q + vec3<f32>(dot(q, q.yzx + vec3<f32>(33.33)));
    return fract((r.xxy + r.yzz) * r.zyx);
}

@fragment
fn main(@builtin(position) frag : vec4<f32>) -> SimOutput {
    let texel = vec2<i32>(i32(frag.x), i32(frag.y));
    let state = textureLoad(u_position, texel, 0);
    let velocity = textureLoad(u_velocity, texel, 0);

    var position = state.xyz;
    var life = state.w;
    var speed = velocity.xyz;
    let seed = velocity.w;
    let dt = u_dt;

    life = life - dt;
    if (life <= 0.0) {
        // Respawn on the emitter disk with a fresh upward velocity.
        let rnd = hash3(vec2<f32>(f32(texel.x), f32(texel.y)), u_time + seed * 17.0);
        let angle = rnd.x * 6.2831853;
        let radius = sqrt(rnd.y) * max(u_emitter.w, 0.0);
        position = u_emitter.xyz
            + vec3<f32>(cos(angle) * radius, 0.0, sin(angle) * radius);
        let horizontal = vec3<f32>(cos(angle) * u_physics.z, 0.0, sin(angle) * u_physics.z);
        speed = normalize(horizontal + vec3<f32>(0.0, 1.0, 0.0))
            * max(u_physics.y, 0.0)
            * (0.65 + 0.7 * rnd.z);
        life = max(u_physics.w, 0.01) * (0.55 + 0.45 * rnd.x);
    } else {
        position = position + speed * dt;
        speed = speed + vec3<f32>(0.0, u_physics.x, 0.0) * dt;
    }

    return SimOutput(
        vec4<f32>(position, life),
        vec4<f32>(speed, seed),
    );
}