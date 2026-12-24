//! GPU particle state for P4-6 (100k particles, compute + instanced quads).
//!
//! Backend-neutral: struct layouts, initial state, camera and WGSL live here so
//! the WebGPU preview and host tests share one definition.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

pub const PARTICLE_COUNT: u32 = 100_000;
pub const WORKGROUP_SIZE: u32 = 64;
pub const PARTICLE_STRIDE: u64 = 32;

/// One particle: position.xyz + life, velocity.xyz + seed.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Particle {
    pub position: [f32; 4],
    pub velocity: [f32; 4],
}

/// Per-frame compute uniforms (32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct SimParams {
    pub dt: f32,
    pub time: f32,
    pub count: u32,
    pub pad: u32,
    pub gravity: f32,
    pub drag: f32,
    pub pad2: [f32; 2],
}

/// Particle camera uniforms (96 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct ParticleCamera {
    pub view_proj: [[f32; 4]; 4],
    pub eye: [f32; 4],
    /// `[time, point_size, aspect, unused]`.
    pub params: [f32; 4],
}

pub const SIM_SIZE: u64 = std::mem::size_of::<SimParams>() as u64;
pub const CAMERA_SIZE: u64 = std::mem::size_of::<ParticleCamera>() as u64;
pub const PARTICLE_BYTES: u64 = PARTICLE_COUNT as u64 * PARTICLE_STRIDE;

/// Compute dispatch groups for [`PARTICLE_COUNT`].
pub const WORKGROUPS: u32 = PARTICLE_COUNT.div_ceil(WORKGROUP_SIZE);

pub const COMPUTE_WGSL: &str = r#"
struct Particle {
    position: vec4<f32>,
    velocity: vec4<f32>,
};

struct Sim {
    dt: f32,
    time: f32,
    count: u32,
    pad: u32,
    gravity: f32,
    drag: f32,
    pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> sim: Sim;
@group(0) @binding(1) var<storage, read> source: array<Particle>;
@group(0) @binding(2) var<storage, read_write> destination: array<Particle>;

fn hash(n: u32) -> u32 {
    var x = n;
    x = ((x >> 16u) ^ x) * 0x45d9f3bu;
    x = ((x >> 16u) ^ x) * 0x45d9f3bu;
    x = (x >> 16u) ^ x;
    return x;
}

fn rand(n: u32) -> f32 {
    return f32(hash(n) >> 8u) / 16777215.0;
}

@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) gid: vec3<u32>) {
    let index = gid.x;
    if (index >= sim.count) {
        return;
    }

    var p = source[index];
    var pos = p.position.xyz;
    var life = p.position.w;
    var vel = p.velocity.xyz;
    let seed = u32(p.velocity.w) + index;

    life = life - sim.dt;
    if (life <= 0.0) {
        let s = index * 747796405u + u32(sim.time * 1000.0) + seed;
        let r0 = rand(s);
        let r1 = rand(s ^ 0x9e3779b9u);
        let r2 = rand(s ^ 0x7f4a7c15u);
        let r3 = rand(s ^ 0x94d049bbu);
        pos = vec3<f32>((r0 - 0.5) * 4.0, 0.2 + r1 * 3.0, (r2 - 0.5) * 4.0);
        vel = vec3<f32>((r3 - 0.5) * 1.4, 1.6 + r0 * 2.6, (r1 - 0.5) * 1.4);
        life = 1.0 + r2 * 3.5;
    } else {
        vel.y = vel.y - sim.gravity * sim.dt;
        vel = vel * (1.0 - sim.drag * sim.dt);
        pos = pos + vel * sim.dt;
        if (pos.y < 0.05) {
            pos.y = 0.05;
            vel.y = abs(vel.y) * 0.45;
            vel.x = vel.x * 0.9;
            vel.z = vel.z * 0.9;
        }
        if (abs(pos.x) > 4.0) {
            pos.x = clamp(pos.x, -4.0, 4.0);
            vel.x = -vel.x * 0.6;
        }
        if (abs(pos.z) > 4.0) {
            pos.z = clamp(pos.z, -4.0, 4.0);
            vel.z = -vel.z * 0.6;
        }
    }

    destination[index] = Particle(vec4<f32>(pos, life), vec4<f32>(vel, p.velocity.w));
}
"#;

pub const PARTICLE_RENDER_WGSL: &str = r#"
struct Particle {
    position: vec4<f32>,
    velocity: vec4<f32>,
};

struct Camera {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<storage, read> particles: array<Particle>;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOutput {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
    );
    let p = particles[instance_index];
    var clip = camera.view_proj * vec4<f32>(p.position.xyz, 1.0);
    let corner = corners[vertex_index] * camera.params.y * clip.w;
    clip = vec4<f32>(
        clip.xy + vec2<f32>(corner.x / max(camera.params.z, 0.1), corner.y),
        clip.z,
        clip.w,
    );

    let life = clamp(p.position.w / 3.0, 0.0, 1.0);
    let speed = clamp(length(p.velocity.xyz) / 5.0, 0.0, 1.0);
    var color = mix(vec3<f32>(0.18, 0.45, 1.0), vec3<f32>(1.0, 0.72, 0.25), speed);
    color = color * (0.35 + 0.65 * life);

    var out: VertexOutput;
    out.clip = clip;
    out.color = vec4<f32>(color, 0.10 + 0.22 * life);
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}
"#;

fn hash(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x45d9f3b);
    x = (x ^ (x >> 16)).wrapping_mul(0x45d9f3b);
    x ^ (x >> 16)
}

fn rand(seed: u32) -> f32 {
    (hash(seed) >> 8) as f32 / 16_777_215.0
}

/// Deterministic initial particle cloud (same input → same bytes).
pub fn initial_particles(count: u32) -> Vec<Particle> {
    let mut particles = Vec::with_capacity(count as usize);
    for index in 0..count {
        let base = index.wrapping_mul(747_796_405).wrapping_add(1);
        let r0 = rand(base);
        let r1 = rand(base ^ 0x9e37_79b9);
        let r2 = rand(base ^ 0x7f4a_7c15);
        let r3 = rand(base ^ 0x94d0_49bb);
        particles.push(Particle {
            position: [
                (r0 - 0.5) * 4.0,
                0.2 + r1 * 3.0,
                (r2 - 0.5) * 4.0,
                0.5 + r3 * 4.0,
            ],
            velocity: [
                (r3 - 0.5) * 1.4,
                1.6 + r0 * 2.6,
                (r1 - 0.5) * 1.4,
                (hash(base) & 0xffff) as f32,
            ],
        });
    }
    particles
}

pub fn sim_params(dt: f32, time: f32, count: u32) -> SimParams {
    SimParams {
        dt: dt.clamp(0.001, 0.05),
        time,
        count,
        pad: 0,
        gravity: 5.0,
        drag: 0.35,
        pad2: [0.0, 0.0],
    }
}

/// Orbiting particle camera.
pub fn particle_camera(time_ms: f64, aspect: f32) -> ParticleCamera {
    let angle = (time_ms as f32) * 0.00025;
    let eye = Vec3::new(angle.sin() * 9.0, 4.6, angle.cos() * 9.0);
    let target = Vec3::new(0.0, 1.4, 0.0);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    let proj = Mat4::perspective_rh(50f32.to_radians(), aspect.max(0.1), 0.1, 100.0);
    ParticleCamera {
        view_proj: (proj * view).to_cols_array_2d(),
        eye: [eye.x, eye.y, eye.z, 1.0],
        params: [time_ms as f32 * 0.001, 0.0010, aspect, 0.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_the_shaders() {
        assert_eq!(std::mem::size_of::<Particle>(), 32);
        assert_eq!(PARTICLE_STRIDE, 32);
        assert_eq!(SIM_SIZE, 32);
        assert_eq!(CAMERA_SIZE, 96);
        assert_eq!(PARTICLE_COUNT, 100_000);
        assert_eq!(WORKGROUP_SIZE, 64);
        assert_eq!(WORKGROUPS, 1563);
        assert_eq!(PARTICLE_BYTES, 3_200_000);
    }

    #[test]
    fn initial_cloud_is_deterministic_and_in_bounds() {
        let first = initial_particles(1024);
        let second = initial_particles(1024);
        assert_eq!(first, second);
        assert_eq!(first.len(), 1024);
        for particle in &first {
            assert!((-2.0..=2.0).contains(&particle.position[0]));
            assert!((0.2..=3.2).contains(&particle.position[1]));
            assert!((-2.0..=2.0).contains(&particle.position[2]));
            assert!(particle.position[3] > 0.0);
            assert!(particle.velocity[1] > 0.0);
        }
    }

    #[test]
    fn sim_params_clamp_delta_time() {
        let slow = sim_params(0.0, 0.0, 10);
        assert_eq!(slow.dt, 0.001);
        let fast = sim_params(1.0, 0.0, 10);
        assert_eq!(fast.dt, 0.05);
        assert_eq!(fast.gravity, 5.0);
        assert_eq!(fast.count, 10);
    }

    #[test]
    fn camera_orbits_and_matrix_is_finite() {
        let first = particle_camera(0.0, 16.0 / 9.0);
        let later = particle_camera(4000.0, 16.0 / 9.0);
        assert_ne!(first.eye, later.eye);
        for value in first.view_proj.iter().flatten() {
            assert!(value.is_finite());
        }
        assert!(first.params[1] > 0.0);
        assert!((first.params[2] - 16.0 / 9.0).abs() < 1e-5);
    }

    #[test]
    fn wgsl_declares_the_expected_entry_points() {
        for (name, source, entries) in [
            ("compute", COMPUTE_WGSL, &["fn simulate", "@compute"][..]),
            (
                "render",
                PARTICLE_RENDER_WGSL,
                &["fn vs_main", "fn fs_main"][..],
            ),
        ] {
            for entry in entries {
                assert!(source.contains(entry), "{name} missing {entry}");
            }
            assert_eq!(
                source.matches('{').count(),
                source.matches('}').count(),
                "{name} braces must balance"
            );
        }
        // `target` is a WGSL reserved keyword; keep the storage buffer named
        // `destination` so the module validates.
        assert!(!COMPUTE_WGSL.contains("target:"));
    }
}