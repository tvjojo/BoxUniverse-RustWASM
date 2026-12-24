//! 物理 v1 验收（方案 A：自研受控子集）。
//!
//! 覆盖目标（G2-P 的 W10 前置）：
//! - 100 盒堆叠 60 秒不穿地、不飞散、能睡眠；
//! - 摩擦能让滑动盒停下；
//! - 恢复系数能让球反弹；
//! - 12 球堆叠稳定（P0 时该场景会穿地）；
//! - 1k 盒每步耗时在 30fps 预算内；
//! - 同输入同输出（确定性）。
//!
//! 已知边界（不在本套件内，避免假装通过）：
//! - 盒体不旋转（AABB 受控子集），因此没有翻滚/倾倒；
//! - 胶囊/圆柱无窄相；
//! - 角色控制器未实现。

use boxengine_physics::{Collider, PhysicsWorld, RigidBody};
use glam::Vec3;
use std::time::Instant;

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

fn max_speed(world: &PhysicsWorld, ids: &[u64]) -> f32 {
    ids.iter()
        .map(|&id| world.get_body(id).unwrap().velocity().length())
        .fold(0.0f32, f32::max)
}

// ---------------------------------------------------------------------------
// 基础正确性
// ---------------------------------------------------------------------------

#[test]
fn single_sphere_rests_on_ground() {
    let mut world = world_with_ground();

    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 2.0, 0.0));
    body.set_restitution(0.05);
    body.set_friction(0.6);
    let id = world.add_body(body, Collider::sphere(0.5));

    for _ in 0..600 {
        world.step(DT);
    }

    let p = world.get_body(id).unwrap().position();
    assert!(p.is_finite(), "non-finite position: {p:?}");
    assert!(
        (p.y - 0.5).abs() < 0.05,
        "sphere should rest at y≈0.5, got {}",
        p.y
    );
    assert!(
        world.is_sleeping(id).unwrap(),
        "resting sphere should be asleep"
    );
}

#[test]
fn sphere_rests_on_plane_collider() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, -9.81, 0.0);
    world.add_body(RigidBody::static_body(), Collider::plane(Vec3::Y, 0.0));

    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 2.0, 0.0));
    body.set_restitution(0.0);
    let id = world.add_body(body, Collider::sphere(0.5));

    for _ in 0..600 {
        world.step(DT);
    }

    let y = world.get_body(id).unwrap().position().y;
    assert!((y - 0.5).abs() < 0.05, "plane ground rest height: {y}");
}

#[test]
fn box_rests_on_ground() {
    let mut world = world_with_ground();

    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 3.0, 0.0));
    body.set_restitution(0.0);
    let id = world.add_body(body, Collider::cuboid(0.5, 0.5, 0.5));

    for _ in 0..600 {
        world.step(DT);
    }

    let y = world.get_body(id).unwrap().position().y;
    assert!((y - 0.5).abs() < 0.05, "box rest height: {y}");
}

#[test]
fn sphere_sphere_contact_separates_overlapping_pair() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(0.0, 0.0, 0.0);

    let mut a = RigidBody::dynamic();
    a.set_position(Vec3::new(-0.5, 0.0, 0.0));
    let mut b = RigidBody::dynamic();
    b.set_position(Vec3::new(0.5, 0.0, 0.0));

    let id_a = world.add_body(a, Collider::sphere(0.6));
    let id_b = world.add_body(b, Collider::sphere(0.6));

    let before = world
        .get_body(id_a)
        .unwrap()
        .position()
        .distance(world.get_body(id_b).unwrap().position());
    for _ in 0..120 {
        world.step(DT);
    }
    let after = world
        .get_body(id_a)
        .unwrap()
        .position()
        .distance(world.get_body(id_b).unwrap().position());

    assert!(
        after > before + 0.1,
        "overlapping spheres must separate: {before} -> {after}"
    );
}

#[test]
fn friction_stops_a_sliding_box() {
    let mut world = world_with_ground();

    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 0.5, 0.0));
    body.set_velocity(Vec3::new(5.0, 0.0, 0.0));
    body.set_friction(0.7);
    body.set_restitution(0.0);
    let id = world.add_body(body, Collider::cuboid(0.5, 0.5, 0.5));

    for _ in 0..120 {
        world.step(DT);
    }

    let speed = world.get_body(id).unwrap().velocity().length();
    assert!(speed < 0.2, "friction should stop the box, speed = {speed}");
}

#[test]
fn restitution_makes_sphere_bounce() {
    let mut world = world_with_ground();

    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 3.0, 0.0));
    body.set_restitution(0.8);
    body.set_friction(0.2);
    let id = world.add_body(body, Collider::sphere(0.5));

    let mut touched = false;
    let mut peak_after_bounce = 0.0f32;
    for _ in 0..240 {
        world.step(DT);
        let y = world.get_body(id).unwrap().position().y;
        if y < 0.7 {
            touched = true;
        }
        if touched {
            peak_after_bounce = peak_after_bounce.max(y);
        }
    }

    assert!(
        peak_after_bounce > 1.2,
        "restitution 0.8 should rebound above y=1.2, peak = {peak_after_bounce}"
    );
}

#[test]
fn raycast_hits_ground_and_reports_normal() {
    let world = world_with_ground();
    let hit = world
        .raycast(Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Y, 100.0)
        .expect("ray should hit ground");
    assert!((hit.distance - 5.0).abs() < 1.0e-3, "distance = {}", hit.distance);
    assert!((hit.normal - Vec3::Y).length() < 1.0e-5);
    assert!((hit.point.y).abs() < 1.0e-5);
}

#[test]
fn removing_a_body_invalidates_its_handles() {
    let mut world = world_with_ground();
    let mut body = RigidBody::dynamic();
    body.set_position(Vec3::new(0.0, 2.0, 0.0));
    let id = world.add_body(body, Collider::sphere(0.5));
    assert_eq!(world.body_count(), 2);

    assert!(world.remove_body(id).is_some());
    assert!(world.get_body(id).is_none());
    assert!(world.remove_body(id).is_none());
    assert_eq!(world.body_count(), 1);
}

#[test]
fn solver_is_deterministic_for_identical_input() {
    let run = || {
        let mut world = world_with_ground();
        let mut body = RigidBody::dynamic();
        body.set_position(Vec3::new(0.3, 3.0, -0.2));
        let id = world.add_body(body, Collider::sphere(0.5));
        for _ in 0..300 {
            world.step(DT);
        }
        world.get_body(id).unwrap().position()
    };

    assert_eq!(run(), run(), "same input must produce the same result");
}

// ---------------------------------------------------------------------------
// 堆叠稳定性（P0 物理 Spike 的失败场景）
// ---------------------------------------------------------------------------

#[test]
fn sphere_pile_stability() {
    let mut world = world_with_ground();

    let mut ids = Vec::new();
    for i in 0..12 {
        let col = (i % 4) as f32 - 1.5;
        let row = (i / 4) as f32;
        let mut body = RigidBody::dynamic();
        body.set_position(Vec3::new(col * 1.4, 2.0 + row * 1.4, 0.0));
        body.set_restitution(0.05);
        body.set_friction(0.6);
        ids.push(world.add_body(body, Collider::sphere(0.5)));
    }

    for _ in 0..600 {
        world.step(DT);
    }

    for (index, &id) in ids.iter().enumerate() {
        let p = world.get_body(id).unwrap().position();
        assert!(p.y > 0.0, "sphere {index} fell through: y = {}", p.y);
        assert!(p.is_finite(), "sphere {index} non-finite: {p:?}");
    }
    assert!(
        max_speed(&world, &ids) < 0.2,
        "pile still moving after 10s: {}",
        max_speed(&world, &ids)
    );
}

#[test]
fn box_stack_100_settles_and_sleeps() {
    let mut world = world_with_ground();

    // 5 列 × 20 层 = 100 个 1m 立方体，初始留 2cm 间隙。
    let mut ids = Vec::new();
    for layer in 0..20 {
        for column in 0..5 {
            let mut body = RigidBody::dynamic();
            body.set_position(Vec3::new(
                column as f32 * 1.05 - 2.1,
                0.5 + layer as f32 * 1.02,
                0.0,
            ));
            body.set_restitution(0.0);
            body.set_friction(0.7);
            ids.push(world.add_body(body, Collider::cuboid(0.5, 0.5, 0.5)));
        }
    }
    assert_eq!(ids.len(), 100);

    for _ in 0..3600 {
        world.step(DT);
    }

    let mut sleeping = 0;
    for (i, &id) in ids.iter().enumerate() {
        let body = world.get_body(id).unwrap();
        let p = body.position();
        assert!(p.is_finite(), "box {i} has non-finite position");
        assert!(p.y > 0.0, "box {i} sank into the floor: y = {}", p.y);
        assert!(p.y < 25.0, "box {i} was ejected: y = {}", p.y);
        if body.is_sleeping() {
            sleeping += 1;
        }
    }

    println!(
        "stack: sleeping={sleeping}/100 max_speed={:.4} stats={:?}",
        max_speed(&world, &ids),
        world.last_stats()
    );

    assert!(
        sleeping >= 90,
        "stack should sleep, only {sleeping}/100 bodies asleep"
    );
    assert!(
        max_speed(&world, &ids) < 0.2,
        "stack still moving: {}",
        max_speed(&world, &ids)
    );
}

/// 1k 盒的求解预算。G2-P 要求 1k 盒 30fps（整帧 33.3ms），
/// 物理只占其中一部分，因此这里按 16ms/步设门槛（release）。
/// debug 构建放宽到 33ms，避免 CI 的 unoptimized 构建误报。
#[test]
fn thousand_boxes_step_budget() {
    let mut world = world_with_ground();

    let mut ids = Vec::new();
    for y in 0..10 {
        for z in 0..10 {
            for x in 0..10 {
                let mut body = RigidBody::dynamic();
                // 0.99 间距：轴向轻微交叠，形成密集接触（最坏情况）。
                body.set_position(Vec3::new(
                    x as f32 * 0.99 - 4.455,
                    y as f32 * 0.99 + 1.0,
                    z as f32 * 0.99 - 4.455,
                ));
                body.set_restitution(0.0);
                body.set_friction(0.6);
                ids.push(world.add_body(body, Collider::cuboid(0.5, 0.5, 0.5)));
            }
        }
    }
    assert_eq!(ids.len(), 1000);

    // 预热 2 秒，让方块互相压紧。
    for _ in 0..120 {
        world.step(DT);
    }

    // 强制保持清醒，测量"全部 1k 体都参与求解"的最坏情况。
    let steps = 30;
    let start = Instant::now();
    for _ in 0..steps {
        world.wake_all();
        world.step(DT);
    }
    let average_ms = start.elapsed().as_secs_f64() * 1000.0 / steps as f64;
    let stats = world.last_stats();
    println!(
        "1k boxes: {average_ms:.3} ms/step, pairs={}, manifolds={}, contacts={}",
        stats.broadphase_pairs, stats.manifolds, stats.contact_points
    );

    let budget_ms = if cfg!(debug_assertions) { 33.0 } else { 16.0 };
    assert!(
        average_ms < budget_ms,
        "1k boxes physics step {average_ms:.3} ms exceeds {budget_ms} ms budget"
    );
}
