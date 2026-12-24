// Ported from BoxUniverse (Apache-2.0, same authors), 2026-12-13; copied verbatim, crate paths rewritten.
use boxengine_ecs::Entity;
use glam::Vec2;
use boxengine_physics2d::{BoundingBox2D, Collider2D, ColliderShape2D, PhysicsWorld2D, RigidBody2D, RigidBodyType2D};
use std::collections::HashMap;

#[test]
fn test_2d_collision_detection_via_step() {
    let mut world = PhysicsWorld2D::new();
    let e1 = Entity::new(1, 0);
    let e2 = Entity::new(2, 0);
    world.add_body(RigidBody2D::new(e1, RigidBodyType2D::Dynamic));
    world.add_body(RigidBody2D::new(e2, RigidBodyType2D::Dynamic));
    world.add_collider(Collider2D::new(e1, ColliderShape2D::Circle { radius: 1.0 }));
    world.add_collider(Collider2D::new(e2, ColliderShape2D::Circle { radius: 1.0 }));
    let mut transforms = HashMap::new();
    transforms.insert(e1, Vec2::new(0.0, 0.0));
    transforms.insert(e2, Vec2::new(1.5, 0.0));
    world.step(0.016, &mut transforms);
    let contacts = world.get_contacts();
    assert!(!contacts.is_empty(), "overlapping circles should produce contacts");
    assert!((contacts[0].penetration - 0.5).abs() < 0.01);
}

#[test]
fn test_2d_no_collision_far_apart() {
    let mut world = PhysicsWorld2D::new();
    let e1 = Entity::new(1, 0);
    let e2 = Entity::new(2, 0);
    world.add_body(RigidBody2D::new(e1, RigidBodyType2D::Dynamic));
    world.add_body(RigidBody2D::new(e2, RigidBodyType2D::Dynamic));
    world.add_collider(Collider2D::new(e1, ColliderShape2D::Circle { radius: 1.0 }));
    world.add_collider(Collider2D::new(e2, ColliderShape2D::Circle { radius: 1.0 }));
    let mut transforms = HashMap::new();
    transforms.insert(e1, Vec2::new(0.0, 0.0));
    transforms.insert(e2, Vec2::new(5.0, 0.0));
    world.step(0.016, &mut transforms);
    let contacts = world.get_contacts();
    assert!(contacts.is_empty(), "far apart circles should not collide");
}

#[test]
fn test_2d_rigid_body_simulation_gravity() {
    let mut world = PhysicsWorld2D::new();
    world.set_gravity(Vec2::new(0.0, -20.0));
    let body = RigidBody2D::new(Entity::new(1, 0), RigidBodyType2D::Dynamic);
    world.add_body(body);
    let mut transforms = HashMap::new();
    transforms.insert(Entity::new(1, 0), Vec2::new(0.0, 0.0));
    world.step(0.016, &mut transforms);
    let body = world.get_body(Entity::new(1, 0)).unwrap();
    assert!(body.velocity.y < 0.0);
}

#[test]
fn test_2d_rigid_body_static_no_gravity() {
    let mut world = PhysicsWorld2D::new();
    let body = RigidBody2D::new(Entity::new(1, 0), RigidBodyType2D::Static);
    world.add_body(body);
    let mut transforms = HashMap::new();
    transforms.insert(Entity::new(1, 0), Vec2::new(0.0, 0.0));
    world.step(0.016, &mut transforms);
    let body = world.get_body(Entity::new(1, 0)).unwrap();
    assert_eq!(body.velocity, Vec2::ZERO);
}

#[test]
fn test_2d_bounding_box_intersection() {
    let a = BoundingBox2D {
        min: Vec2::new(0.0, 0.0),
        max: Vec2::new(1.0, 1.0),
    };
    let b = BoundingBox2D {
        min: Vec2::new(0.5, 0.5),
        max: Vec2::new(1.5, 1.5),
    };
    assert!(a.intersects(&b));
}

#[test]
fn test_2d_bounding_box_no_intersection() {
    let a = BoundingBox2D {
        min: Vec2::new(0.0, 0.0),
        max: Vec2::new(1.0, 1.0),
    };
    let b = BoundingBox2D {
        min: Vec2::new(2.0, 2.0),
        max: Vec2::new(3.0, 3.0),
    };
    assert!(!a.intersects(&b));
}

#[test]
fn test_2d_collider_shape_mass() {
    let circle = ColliderShape2D::Circle { radius: 1.0 };
    let mass = circle.compute_mass(1.0);
    assert!((mass - std::f32::consts::PI).abs() < 0.01);

    let box_shape = ColliderShape2D::Box {
        size: Vec2::new(2.0, 2.0),
    };
    let mass = box_shape.compute_mass(1.0);
    assert_eq!(mass, 4.0);
}

#[test]
fn test_2d_world_body_management() {
    let mut world = PhysicsWorld2D::new();
    let body = RigidBody2D::new(Entity::new(1, 0), RigidBodyType2D::Dynamic);
    world.add_body(body);
    assert_eq!(world.body_count(), 1);
    world.remove_body(Entity::new(1, 0));
    assert_eq!(world.body_count(), 0);
}
