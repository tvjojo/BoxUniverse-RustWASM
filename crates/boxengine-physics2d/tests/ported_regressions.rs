//! Regression tests for documented port deviations (see the crate header).
//!
//! Upstream `boxuniverse-physics2d` only scanned +x/+y neighbouring broad-phase cells,
//! so a body on the negative side of a cell border got no contact pair at all. With the
//! default 100 m cells and a floor centred on the origin, every body at x < 0 fell
//! straight through. These tests pin the fix.

use boxengine_ecs::Entity;
use boxengine_physics2d::{Collider2D, ColliderShape2D, PhysicsWorld2D, RigidBody2D, RigidBodyType2D};
use glam::Vec2;
use std::collections::HashMap;

fn floor_world() -> (PhysicsWorld2D, HashMap<Entity, Vec2>) {
    let mut world = PhysicsWorld2D::new();
    let mut transforms = HashMap::new();
    // Floor: 20 m × 1 m centred on the origin, top face at y = 0.
    let floor = Entity::new(1, 0);
    world.add_body(RigidBody2D::new(floor, RigidBodyType2D::Static));
    world.add_collider(Collider2D::new(
        floor,
        ColliderShape2D::Box { size: Vec2::new(20.0, 1.0) },
    ));
    transforms.insert(floor, Vec2::new(0.0, -0.5));
    (world, transforms)
}

fn drop_ball(world: &mut PhysicsWorld2D, transforms: &mut HashMap<Entity, Vec2>, id: u32, x: f32) {
    let ball = Entity::new(id, 0);
    world.add_body(RigidBody2D::new(ball, RigidBodyType2D::Dynamic));
    world.add_collider(Collider2D::new(ball, ColliderShape2D::Circle { radius: 0.25 }));
    transforms.insert(ball, Vec2::new(x, 5.0));
}

#[test]
fn bodies_on_both_sides_of_the_origin_rest_on_the_same_floor() {
    let (mut world, mut transforms) = floor_world();
    drop_ball(&mut world, &mut transforms, 10, -1.0);
    drop_ball(&mut world, &mut transforms, 11, 1.0);
    for _ in 0..600 {
        world.step(1.0 / 60.0, &mut transforms);
    }
    let left = transforms[&Entity::new(10, 0)];
    let right = transforms[&Entity::new(11, 0)];
    assert!((left.y - 0.25).abs() < 0.02, "left body must rest on the floor, y={}", left.y);
    assert!((right.y - 0.25).abs() < 0.02, "right body must rest on the floor, y={}", right.y);
    let left_velocity = world.get_body(Entity::new(10, 0)).unwrap().velocity;
    assert!(left_velocity.length() < 0.05, "left body must be at rest, v={left_velocity:?}");
}

#[test]
fn a_body_below_a_static_box_also_gets_contacts() {
    // Same border but on the y axis: the static body sits at y ≈ 0, the dynamic one below it.
    let (mut world, mut transforms) = floor_world();
    let ball = Entity::new(20, 0);
    world.add_body(RigidBody2D::new(ball, RigidBodyType2D::Dynamic));
    world.add_collider(Collider2D::new(ball, ColliderShape2D::Circle { radius: 0.25 }));
    // Push up from below the floor: gravity would pull it away, so drive it into the floor.
    transforms.insert(ball, Vec2::new(3.0, -2.0));
    world.get_body_mut(ball).unwrap().velocity = Vec2::new(0.0, 6.0);
    let mut touched = false;
    for _ in 0..120 {
        world.step(1.0 / 60.0, &mut transforms);
        if !world.get_contacts().is_empty() {
            touched = true;
            break;
        }
    }
    assert!(touched, "a body approaching from below must still produce a contact pair");
}
