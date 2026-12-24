//! P2-C 物理扩展验收：胶囊窄相、角色控制器、触发器、关节。
//!
//! 角色控制器细节见 `crates/boxengine-physics/src/character.rs` 单测；
//! 这里覆盖跨模块行为，避免“单测全绿但系统不工作”。

use boxengine_physics::{
    Collider, Joint, PhysicsWorld, RigidBody, TriggerEventKind,
};
use glam::Vec3;

const DT: f32 = 1.0 / 60.0;

fn world_with_ground() -> PhysicsWorld {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, -9.81, 0.0);
    let mut ground = RigidBody::static_body();
    ground.set_position(Vec3::new(0.0, -0.5, 0.0));
    ground.set_friction(0.8);
    world.add_body(ground, Collider::cuboid(50.0, 0.5, 50.0));
    world
}

fn step(world: &mut PhysicsWorld, fps: usize) {
    for _ in 0..fps {
        world.step(DT);
    }
}

#[test]
fn dynamic_capsule_rests_on_ground() {
    let mut world = world_with_ground();
    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 2.0, 0.0));
    body.set_restitution(0.0);
    let id = world.add_body(body, Collider::capsule(0.3, 0.8));

    step(&mut world, 180);
    let y = world.get_body(id).unwrap().position().y;
    // 胶囊总半高 = 0.4 + 0.3 = 0.7，允许 slop。
    assert!((y - 0.7).abs() < 0.05, "capsule y {y}");
    assert!(world.get_body(id).unwrap().is_sleeping());
}

#[test]
fn raycast_hits_capsule_and_reports_body() {
    let mut world = PhysicsWorld::new();
    let mut body = RigidBody::static_body();
    body.set_position(Vec3::ZERO);
    let id = world.add_body(body, Collider::capsule(0.5, 2.0));

    let hit = world
        .raycast(Vec3::new(3.0, 0.0, 0.0), Vec3::NEG_X, 10.0)
        .expect("ray should hit capsule side");
    assert_eq!(hit.body, id);
    assert!((hit.distance - 2.5).abs() < 1.0e-4, "distance {}", hit.distance);
    assert!((hit.normal - Vec3::X).length() < 1.0e-4);
}

#[test]
fn fixed_joint_preserves_relative_offset() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, -9.81, 0.0);

    let mut anchor = RigidBody::static_body();
    anchor.set_position(Vec3::ZERO);
    let anchor_id = world.add_body(anchor, Collider::sphere(0.01));

    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(1.0, 0.0, 0.0));
    let body_id = world.add_body(body, Collider::sphere(0.2));

    let joint = world
        .add_joint(Joint::fixed(anchor_id, body_id))
        .expect("fixed joint");
    step(&mut world, 120);

    let position = world.get_body(body_id).unwrap().position();
    assert!((position.x - 1.0).abs() < 0.02, "x {}", position.x);
    assert!(position.y.abs() < 0.02, "y {}", position.y);
    assert!(world.get_joint(joint).is_some());
}

#[test]
fn ball_socket_and_hinge_pin_translation() {
    for kind in ["ball", "hinge"] {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -9.81, 0.0);
        let mut anchor = RigidBody::static_body();
        anchor.set_position(Vec3::new(0.0, 1.0, 0.0));
        let anchor_id = world.add_body(anchor, Collider::sphere(0.01));
        let mut body = RigidBody::dynamic();
        body.set_position(Vec3::new(1.0, 1.0, 0.0));
        let body_id = world.add_body(body, Collider::sphere(0.2));

        let joint = if kind == "hinge" {
            Joint::hinge(anchor_id, body_id, Vec3::new(0.0, 1.0, 0.0), Vec3::Y)
        } else {
            Joint::ball_socket(anchor_id, body_id, Vec3::new(0.0, 1.0, 0.0))
        };
        world
            .add_joint(joint)
            .expect("anchored joint should be created");
        step(&mut world, 60);
        let position = world.get_body(body_id).unwrap().position();
        assert!(
            (position - Vec3::new(1.0, 1.0, 0.0)).length() < 0.05,
            "{kind} joint moved body to {position:?}"
        );
    }
}

#[test]
fn slider_moves_along_axis_and_respects_limits() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, 0.0, 0.0);
    let mut frame = RigidBody::static_body();
    frame.set_position(Vec3::ZERO);
    let frame_id = world.add_body(frame, Collider::cuboid(0.1, 1.0, 1.0));
    let mut door = RigidBody::dynamic();
    door.set_position(Vec3::new(0.0, 0.0, 0.0));
    door.set_use_gravity(false);
    door.set_linear_damping(0.0);
    let door_id = world.add_body(door, Collider::cuboid(0.4, 0.8, 0.05));

    let mut joint = Joint::slider(frame_id, door_id, Vec3::new(0.0, 0.0, 0.0), Vec3::X);
    joint.set_limits(-0.5, 0.5);
    let joint_id = world.add_joint(joint).expect("slider joint");

    world
        .get_body_mut(door_id)
        .unwrap()
        .apply_impulse(Vec3::new(5.0, 0.0, 2.0));
    step(&mut world, 120);

    let position = world.get_body(door_id).unwrap().position();
    assert!(position.x > 0.2, "slider should move along +X, x={}", position.x);
    assert!(position.x <= 0.51, "limit should hold, x={}", position.x);
    assert!(position.z.abs() < 0.02, "perpendicular z={}", position.z);
    let reaction = world.joint_reaction_force(joint_id).unwrap();
    assert!(reaction.is_finite());
}

#[test]
fn distance_joint_pendulum_stays_on_radius() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, -9.81, 0.0);
    let mut pivot = RigidBody::static_body();
    pivot.set_position(Vec3::ZERO);
    let pivot_id = world.add_body(pivot, Collider::sphere(0.02));
    let mut bob = RigidBody::dynamic();
    bob.set_position(Vec3::new(1.5, 0.0, 0.0));
    bob.set_linear_damping(0.0);
    bob.set_use_gravity(true);
    let bob_id = world.add_body(bob, Collider::sphere(0.15));

    world
        .add_joint(Joint::distance(pivot_id, bob_id))
        .expect("distance joint");

    let mut lowest = 0.0f32;
    let mut max_speed = 0.0f32;
    for _ in 0..240 {
        world.step(DT);
        let body = world.get_body(bob_id).unwrap();
        lowest = lowest.min(body.position().y);
        max_speed = max_speed.max(body.velocity().length());
        let radius = body.position().length();
        assert!(
            (radius - 1.5).abs() < 0.08,
            "distance constraint broken: {radius}"
        );
    }
    assert!(lowest < -1.0, "pendulum should swing below pivot, lowest {lowest}");
    assert!(max_speed > 1.0, "pendulum should move, speed {max_speed}");
}

#[test]
fn joint_breaking_force_disables_constraint() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, -9.81, 0.0);
    let mut pivot = RigidBody::static_body();
    pivot.set_position(Vec3::new(0.0, 2.0, 0.0));
    let pivot_id = world.add_body(pivot, Collider::sphere(0.01));
    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::ZERO);
    let body_id = world.add_body(body, Collider::sphere(0.2));

    // 锚点与刚体当前位置相距 2m，固定约束会立即产生很大的反力。
    let mut joint = Joint::fixed_at(pivot_id, body_id, Vec3::new(0.0, 2.0, 0.0));
    joint.set_breaking_force(1.0);
    let joint_id = world.add_joint(joint).expect("fixed joint");

    world.step(DT);
    assert!(
        !world.get_joint(joint_id).unwrap().is_enabled(),
        "joint should break"
    );
    assert_eq!(world.joint_break_events().len(), 1);
    assert!(world.joint_break_events()[0].force > 1.0);
}

#[test]
fn trigger_events_enter_stay_exit() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, 0.0, 0.0);
    let mut trigger = RigidBody::static_body();
    trigger.set_position(Vec3::new(0.0, 1.0, 0.0));
    let mut collider = Collider::cuboid(1.0, 1.0, 1.0);
    collider.set_is_trigger(true);
    let trigger_id = world.add_body(trigger, collider);

    let mut sphere = RigidBody::dynamic();
    sphere.set_position(Vec3::ZERO);
    sphere.set_use_gravity(false);
    let sphere_id = world.add_body(sphere, Collider::sphere(0.5));

    world.step(DT);
    let enter = world.trigger_events();
    assert_eq!(enter.len(), 1, "one trigger pair");
    assert_eq!(enter[0].kind, TriggerEventKind::Enter);
    assert_eq!(enter[0].trigger_body, trigger_id);
    assert_eq!(enter[0].other_body, sphere_id);

    world.step(DT);
    let stay = world.trigger_events();
    assert_eq!(stay.len(), 1);
    assert_eq!(stay[0].kind, TriggerEventKind::Stay);

    world
        .get_body_mut(sphere_id)
        .unwrap()
        .set_position(Vec3::new(5.0, 0.0, 0.0));
    world.wake_body(sphere_id);
    world.step(DT);
    let exit = world.trigger_events();
    assert_eq!(exit.len(), 1);
    assert_eq!(exit[0].kind, TriggerEventKind::Exit);
    assert_eq!(exit[0].other_body, sphere_id);
}

#[test]
fn collision_events_report_started_once() {
    let mut world = world_with_ground();
    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 1.0, 0.0));
    body.set_restitution(0.0);
    world.add_body(body, Collider::sphere(0.5));

    let mut saw_started = false;
    for _ in 0..180 {
        world.step(DT);
        if world.collision_events().iter().any(|event| event.started) {
            saw_started = true;
        }
    }
    assert!(saw_started, "landing should emit a started event");
    // 稳定后仍接触，但不应再次标记 started。
    world.step(DT);
    assert!(
        world.collision_events().iter().all(|event| !event.started),
        "resting contact must not restart"
    );
}
