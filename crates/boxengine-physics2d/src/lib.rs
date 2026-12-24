//! > **Ported from BoxUniverse** (`boxuniverse-physics2d`, Apache-2.0, same authors), 2026-12-13.
//! > Source logic is copied verbatim. Changes: crate paths rewritten (`boxuniverse_physics2d` → `boxengine_physics2d`), `boxuniverse_ecs::Entity` → `boxengine_ecs::Entity` (same shape), `boxuniverse_math::Vec2` → `glam::Vec2`. One documented fix: the broad phase now scans all eight neighbouring cells (upstream scanned only +x/+y, which dropped every contact on the negative side of a cell border — a body at x < 0 never rested on a floor centred on the origin). Regression test: `tests/ported_regressions.rs`.
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.

//! # BoxUniverse 2D Physics Engine
//!
//! 2D physics engine providing collision detection and rigid body dynamics.

use boxengine_ecs::Entity;
use glam::Vec2;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RigidBodyType2D {
    Dynamic,
    Kinematic,
    #[default]
    Static,
}

#[derive(Debug, Clone)]
pub struct RigidBody2D {
    pub entity: Entity,
    pub body_type: RigidBodyType2D,
    pub mass: f32,
    pub linear_drag: f32,
    pub angular_drag: f32,
    pub gravity_scale: f32,
    pub velocity: Vec2,
    pub angular_velocity: f32,
}

impl Default for RigidBody2D {
    fn default() -> Self {
        Self {
            entity: Entity::new(0, 0),
            body_type: RigidBodyType2D::Static,
            mass: 1.0,
            linear_drag: 0.0,
            angular_drag: 0.005,
            gravity_scale: 1.0,
            velocity: Vec2::ZERO,
            angular_velocity: 0.0,
        }
    }
}

impl RigidBody2D {
    pub fn new(entity: Entity, body_type: RigidBodyType2D) -> Self {
        Self {
            entity,
            body_type,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Collider2DType {
    Circle,
    #[default]
    Box,
    Polygon,
    Edge,
}

#[derive(Debug, Clone)]
pub struct Collider2D {
    pub entity: Entity,
    pub collider_type: Collider2DType,
    pub is_trigger: bool,
    pub friction: f32,
    pub restitution: f32,
    pub shape: ColliderShape2D,
    pub offset: Vec2,
}

impl Default for Collider2D {
    fn default() -> Self {
        Self {
            entity: Entity::new(0, 0),
            collider_type: Collider2DType::Box,
            is_trigger: false,
            friction: 0.4,
            restitution: 0.0,
            shape: ColliderShape2D::Box {
                size: Vec2::new(1.0, 1.0),
            },
            offset: Vec2::ZERO,
        }
    }
}

impl Collider2D {
    pub fn new(entity: Entity, shape: ColliderShape2D) -> Self {
        let collider_type = match &shape {
            ColliderShape2D::Circle { .. } => Collider2DType::Circle,
            ColliderShape2D::Box { .. } => Collider2DType::Box,
            ColliderShape2D::Polygon { .. } => Collider2DType::Polygon,
            ColliderShape2D::Edge { .. } => Collider2DType::Edge,
        };
        Self {
            entity,
            shape,
            collider_type,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone)]
pub enum ColliderShape2D {
    Circle { radius: f32 },
    Box { size: Vec2 },
    Polygon { vertices: Vec<Vec2> },
    Edge { start: Vec2, end: Vec2 },
}

impl ColliderShape2D {
    pub fn compute_mass(&self, density: f32) -> f32 {
        match self {
            ColliderShape2D::Circle { radius } => std::f32::consts::PI * radius * radius * density,
            ColliderShape2D::Box { size } => size.x * size.y * density,
            ColliderShape2D::Polygon { vertices } => {
                let area = Self::compute_polygon_area(vertices);
                area * density
            }
            ColliderShape2D::Edge { .. } => 0.0,
        }
    }

    fn compute_polygon_area(vertices: &[Vec2]) -> f32 {
        if vertices.len() < 3 {
            return 0.0;
        }
        let mut area = 0.0;
        for i in 0..vertices.len() {
            let j = (i + 1) % vertices.len();
            area += vertices[i].x * vertices[j].y;
            area -= vertices[j].x * vertices[i].y;
        }
        area.abs() / 2.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BoundingBox2D {
    pub min: Vec2,
    pub max: Vec2,
}

impl BoundingBox2D {
    pub fn intersects(&self, other: &BoundingBox2D) -> bool {
        self.min.x <= other.max.x && self.max.x >= other.min.x && self.min.y <= other.max.y && self.max.y >= other.min.y
    }

    pub fn contains_point(&self, point: &Vec2) -> bool {
        point.x >= self.min.x && point.x <= self.max.x && point.y >= self.min.y && point.y <= self.max.y
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) / 2.0
    }
}

#[derive(Debug, Clone)]
pub struct Collision2D {
    pub body_a: Entity,
    pub body_b: Entity,
    pub contact_point: Vec2,
    pub contact_normal: Vec2,
    pub penetration: f32,
    pub is_trigger: bool,
}

/// D2 2D 关节种类。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JointKind2D {
    /// 距离关节（弹簧：保持 rest_length，stiffness 0..1 软硬）。
    Distance,
    /// 枢轴关节（硬约束：两点重合 + 速度对齐）。
    Pivot,
}

/// D2 2D 关节。
#[derive(Debug, Clone)]
pub struct Joint2D {
    pub a: Entity,
    pub b: Entity,
    pub kind: JointKind2D,
    pub rest_length: f32,
    pub stiffness: f32,
}

/// D2 触发器事件相位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerPhase2D {
    Enter,
    Stay,
    Exit,
}

/// D2 触发器事件。
#[derive(Debug, Clone, Copy)]
pub struct TriggerEvent2D {
    pub a: Entity,
    pub b: Entity,
    pub phase: TriggerPhase2D,
}

pub struct PhysicsWorld2D {
    bodies: HashMap<Entity, RigidBody2D>,
    colliders: HashMap<Entity, Collider2D>,
    gravity: Vec2,
    velocity_iterations: usize,
    position_iterations: usize,
    contacts: Vec<Collision2D>,
    /// D2 关节列表。
    joints: Vec<Joint2D>,
    /// D2 触发器事件（step 后消费）。
    trigger_events: Vec<TriggerEvent2D>,
    /// 上一帧触发器重叠（相位判定）。
    prev_trigger_overlaps: std::collections::HashSet<(Entity, Entity)>,
}

impl Default for PhysicsWorld2D {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicsWorld2D {
    pub fn new() -> Self {
        Self {
            gravity: Vec2::new(0.0, -9.81),
            velocity_iterations: 8,
            position_iterations: 3,
            bodies: HashMap::new(),
            colliders: HashMap::new(),
            contacts: Vec::new(),
            joints: Vec::new(),
            trigger_events: Vec::new(),
            prev_trigger_overlaps: Default::default(),
        }
    }

    pub fn set_gravity(&mut self, gravity: Vec2) {
        self.gravity = gravity;
    }

    pub fn add_body(&mut self, body: RigidBody2D) {
        self.bodies.insert(body.entity, body);
    }

    pub fn remove_body(&mut self, entity: Entity) -> Option<RigidBody2D> {
        self.colliders.remove(&entity);
        self.bodies.remove(&entity)
    }

    pub fn get_body(&self, entity: Entity) -> Option<&RigidBody2D> {
        self.bodies.get(&entity)
    }

    pub fn get_body_mut(&mut self, entity: Entity) -> Option<&mut RigidBody2D> {
        self.bodies.get_mut(&entity)
    }

    pub fn add_collider(&mut self, collider: Collider2D) {
        self.colliders.insert(collider.entity, collider);
    }

    pub fn remove_collider(&mut self, entity: Entity) -> Option<Collider2D> {
        self.colliders.remove(&entity)
    }

    pub fn get_collider(&self, entity: Entity) -> Option<&Collider2D> {
        self.colliders.get(&entity)
    }

    /// D2 完整步进：重力 → 速度积分 → 碰撞检测 → **冲量求解（含恢复系数/
    /// 摩擦）→ 位置修正（防穿透）→ 距离/枢轴关节求解**，返回写回后的
    /// 位置表（调用方同步实体 transform）。
    pub fn step(&mut self, dt: f32, transforms: &mut HashMap<Entity, Vec2>) -> Vec<(Entity, Vec2)> {
        self.contacts.clear();
        self.trigger_events.clear();
        self.apply_gravity(dt);
        self.integrate_velocities(dt);
        // 半隐式欧拉：速度推进位置（此前缺失——球永远悬空）。
        let vels: Vec<(Entity, Vec2)> = self
            .bodies
            .iter()
            .filter(|(_, b)| b.body_type == RigidBodyType2D::Dynamic)
            .map(|(e, b)| (*e, b.velocity))
            .collect();
        for (e, v) in vels {
            if let Some(p) = transforms.get_mut(&e) {
                *p += v * dt;
            }
        }
        self.detect_collisions(transforms);
        self.solve_velocity(dt);
        self.solve_positions(transforms);
        self.solve_joints(dt, transforms);
        self.detect_trigger_phases(transforms);
        transforms
            .iter()
            .map(|(e, p)| (*e, *p))
            .collect()
    }

    // ── D2 冲量求解（顺序冲量：法向恢复 + 库仑摩擦切向钳制） ──
    fn solve_velocity(&mut self, _dt: f32) {
        let contacts = self.contacts.clone();
        for _ in 0..self.velocity_iterations {
            for c in &contacts {
                if c.is_trigger {
                    continue;
                }
                let (Some(a), Some(b)) = (self.bodies.get(&c.body_a), self.bodies.get(&c.body_b))
                else {
                    continue;
                };
                if a.body_type != RigidBodyType2D::Dynamic && b.body_type != RigidBodyType2D::Dynamic {
                    continue;
                }
                let rel_v = b.velocity - a.velocity;
                let vn = rel_v.dot(c.contact_normal);
                if vn > 0.0 {
                    continue; // 分离中。
                }
                let (e_a, e_b) = (
                    self.colliders.get(&c.body_a).map(|x| x.restitution).unwrap_or(0.0),
                    self.colliders.get(&c.body_b).map(|x| x.restitution).unwrap_or(0.0),
                );
                let e = e_a.max(e_b);
                let inv_a = if a.body_type == RigidBodyType2D::Dynamic { 1.0 / a.mass.max(0.0001) } else { 0.0 };
                let inv_b = if b.body_type == RigidBodyType2D::Dynamic { 1.0 / b.mass.max(0.0001) } else { 0.0 };
                let inv_sum = inv_a + inv_b;
                if inv_sum <= 0.0 {
                    continue;
                }
                // 法向冲量（恢复目标）。
                let jn = -(1.0 + e) * vn / inv_sum;
                let impulse = c.contact_normal * jn;
                if let Some(body) = self.bodies.get_mut(&c.body_a) {
                    if body.body_type == RigidBodyType2D::Dynamic {
                        body.velocity -= impulse * inv_a;
                    }
                }
                if let Some(body) = self.bodies.get_mut(&c.body_b) {
                    if body.body_type == RigidBodyType2D::Dynamic {
                        body.velocity += impulse * inv_b;
                    }
                }
                // 摩擦：切向速度钳制（库仑 μ·|jn|）。
                let rel_v2 = {
                    let (Some(a), Some(b)) = (self.bodies.get(&c.body_a), self.bodies.get(&c.body_b))
                    else {
                        continue;
                    };
                    b.velocity - a.velocity
                };
                let tangent = rel_v2 - c.contact_normal * rel_v2.dot(c.contact_normal);
                let tl = tangent.length();
                if tl > 1e-5 {
                    let t = tangent / tl;
                    let (mu_a, mu_b) = (
                        self.colliders.get(&c.body_a).map(|x| x.friction).unwrap_or(0.3),
                        self.colliders.get(&c.body_b).map(|x| x.friction).unwrap_or(0.3),
                    );
                    let mu = (mu_a + mu_b) * 0.5;
                    let jt = (-tl / inv_sum).clamp(-jn * mu, jn * mu);
                    let fi = t * jt;
                    if let Some(body) = self.bodies.get_mut(&c.body_a) {
                        if body.body_type == RigidBodyType2D::Dynamic {
                            body.velocity -= fi * inv_a;
                        }
                    }
                    if let Some(body) = self.bodies.get_mut(&c.body_b) {
                        if body.body_type == RigidBodyType2D::Dynamic {
                            body.velocity += fi * inv_b;
                        }
                    }
                }
            }
        }
    }

    /// 位置修正（Baumgarte 0.4 松弛：防穿透/堆叠下沉）。
    fn solve_positions(&mut self, transforms: &mut HashMap<Entity, Vec2>) {
        let contacts = self.contacts.clone();
        for _ in 0..self.position_iterations {
            for c in &contacts {
                if c.is_trigger {
                    continue;
                }
                let inv_mass = |e: &Entity| -> f32 {
                    self.bodies
                        .get(e)
                        .filter(|b| b.body_type == RigidBodyType2D::Dynamic)
                        .map(|b| 1.0 / b.mass.max(0.0001))
                        .unwrap_or(0.0)
                };
                let (ia, ib) = (inv_mass(&c.body_a), inv_mass(&c.body_b));
                let sum = ia + ib;
                if sum <= 0.0 {
                    continue;
                }
                let corr = c.contact_normal * (c.penetration * 0.4 / sum);
                if let Some(p) = transforms.get_mut(&c.body_a) {
                    *p -= corr * ia;
                }
                if let Some(p) = transforms.get_mut(&c.body_b) {
                    *p += corr * ib;
                }
            }
        }
    }

    // ── D2 关节（距离弹簧/枢轴）──
    fn solve_joints(&mut self, _dt: f32, transforms: &mut HashMap<Entity, Vec2>) {
        for j in &self.joints {
            let (Some(pa), Some(pb)) = (transforms.get(&j.a).copied(), transforms.get(&j.b).copied())
            else {
                continue;
            };
            let delta = pb - pa;
            let dist = delta.length();
            if dist < 1e-6 {
                continue;
            }
            let n = delta / dist;
            let error = dist - j.rest_length;
            let inv_mass = |e: &Entity| -> f32 {
                self.bodies
                    .get(e)
                    .filter(|b| b.body_type == RigidBodyType2D::Dynamic)
                    .map(|b| 1.0 / b.mass.max(0.0001))
                    .unwrap_or(0.0)
            };
            let (ia, ib) = (inv_mass(&j.a), inv_mass(&j.b));
            let sum = ia + ib;
            if sum <= 0.0 {
                continue;
            }
            match j.kind {
                JointKind2D::Distance => {
                    // 位置式：按质量比拉回（弹簧软约束）。
                    let corr = n * (error * j.stiffness.clamp(0.0, 1.0) / sum);
                    if let Some(p) = transforms.get_mut(&j.a) {
                        *p += corr * ia;
                    }
                    if let Some(p) = transforms.get_mut(&j.b) {
                        *p -= corr * ib;
                    }
                }
                JointKind2D::Pivot => {
                    // 枢轴：硬约束全量归位 + 速度对齐。
                    let corr = n * (error / sum);
                    if let Some(p) = transforms.get_mut(&j.a) {
                        *p += corr * ia;
                    }
                    if let Some(p) = transforms.get_mut(&j.b) {
                        *p -= corr * ib;
                    }
                    let half_v = |e: &Entity| -> Option<Vec2> {
                        self.bodies.get(e).map(|b| b.velocity)
                    };
                    let (va, vb) = (half_v(&j.a), half_v(&j.b));
                    let target = ((va.unwrap_or_default() * ia + vb.unwrap_or_default() * ib) / sum);
                    if let Some(b) = self.bodies.get_mut(&j.a) {
                        if b.body_type == RigidBodyType2D::Dynamic {
                            b.velocity = target;
                        }
                    }
                    if let Some(b) = self.bodies.get_mut(&j.b) {
                        if b.body_type == RigidBodyType2D::Dynamic {
                            b.velocity = target;
                        }
                    }
                }
            }
        }
    }

    /// 触发器 enter/stay/exit 相位（与 3D 引擎同语义）。
    fn detect_trigger_phases(&mut self, transforms: &HashMap<Entity, Vec2>) {
        let mut current: std::collections::HashSet<(Entity, Entity)> = Default::default();
        for c in &self.contacts {
            if !c.is_trigger {
                continue;
            }
            let key = if c.body_a.id < c.body_b.id { (c.body_a, c.body_b) } else { (c.body_b, c.body_a) };
            current.insert(key);
            let phase = if self.prev_trigger_overlaps.contains(&key) {
                TriggerPhase2D::Stay
            } else {
                TriggerPhase2D::Enter
            };
            self.trigger_events.push(TriggerEvent2D {
                a: key.0,
                b: key.1,
                phase,
            });
        }
        for key in &self.prev_trigger_overlaps {
            if !current.contains(key) {
                self.trigger_events.push(TriggerEvent2D {
                    a: key.0,
                    b: key.1,
                    phase: TriggerPhase2D::Exit,
                });
            }
        }
        self.prev_trigger_overlaps = current;
        let _ = transforms;
    }

    fn apply_gravity(&mut self, dt: f32) {
        for body in self.bodies.values_mut() {
            if body.body_type == RigidBodyType2D::Dynamic {
                body.velocity += self.gravity * body.gravity_scale * dt;
            }
        }
    }

    fn integrate_velocities(&mut self, dt: f32) {
        for body in self.bodies.values_mut() {
            if body.body_type == RigidBodyType2D::Dynamic {
                body.velocity *= 1.0 / (1.0 + dt * body.linear_drag);
                body.angular_velocity *= 1.0 / (1.0 + dt * body.angular_drag);
            }
        }
    }

    fn detect_collisions(&mut self, transforms: &HashMap<Entity, Vec2>) {
        let pairs = self.get_all_pairs(transforms);

        for (entity_a, entity_b) in pairs {
            if let (Some(collider_a), Some(collider_b)) = (self.colliders.get(&entity_a), self.colliders.get(&entity_b))
            {
                if let (Some(pos_a), Some(pos_b)) = (transforms.get(&entity_a), transforms.get(&entity_b)) {
                    if let Some(collision) = self.check_collision(collider_a, *pos_a, collider_b, *pos_b) {
                        self.contacts.push(collision);
                    }
                }
            }
        }
    }

    fn get_all_pairs(&self, transforms: &HashMap<Entity, Vec2>) -> Vec<(Entity, Entity)> {
        let cell_size = 100.0;
        let mut grid: HashMap<(i64, i64), Vec<Entity>> = HashMap::new();
        let entities: Vec<Entity> = self.colliders.keys().cloned().collect();

        for &entity in &entities {
            if let Some(pos) = transforms.get(&entity) {
                let cell = ((pos.x / cell_size).floor() as i64, (pos.y / cell_size).floor() as i64);
                grid.entry(cell).or_default().push(entity);
            }
        }

        let mut pairs = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for (&(_cx, _cy), entities_in_cell) in &grid {
            for i in 0..entities_in_cell.len() {
                for j in (i + 1)..entities_in_cell.len() {
                    let a = entities_in_cell[i];
                    let b = entities_in_cell[j];
                    let pair = if a.id < b.id { (a, b) } else { (b, a) };
                    if seen.insert(pair) {
                        pairs.push(pair);
                    }
                }
            }

            // PORT FIX (documented deviation): sanity check every neighbouring cell.
            // Upstream only scanned +x/+y, so a body left of (or below) a static body that
            // straddles a cell border never got a contact pair at all.
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let neighbor = (_cx + dx, _cy + dy);
                    if let Some(neighbor_entities) = grid.get(&neighbor) {
                        for &entity_a in entities_in_cell {
                            for &entity_b in neighbor_entities {
                                let pair = if entity_a.id < entity_b.id {
                                    (entity_a, entity_b)
                                } else {
                                    (entity_b, entity_a)
                                };
                                if seen.insert(pair) {
                                    pairs.push(pair);
                                }
                            }
                        }
                    }
                }
            }
        }

        pairs
    }

    fn check_collision(&self, a: &Collider2D, pos_a: Vec2, b: &Collider2D, pos_b: Vec2) -> Option<Collision2D> {
        match (&a.shape, &b.shape) {
            (ColliderShape2D::Circle { radius: r_a }, ColliderShape2D::Circle { radius: r_b }) => self
                .circle_vs_circle(
                    pos_a,
                    *r_a,
                    pos_b,
                    *r_b,
                    a.entity,
                    b.entity,
                    a.is_trigger || b.is_trigger,
                ),
            // D2：Box × Box（AABB 中心式）与 Circle × Box 混合。
            (ColliderShape2D::Box { size: sa }, ColliderShape2D::Box { size: sb }) => {
                box_vs_box(pos_a, *sa, pos_b, *sb, a.entity, b.entity, a.is_trigger || b.is_trigger)
            }
            (ColliderShape2D::Circle { radius: r }, ColliderShape2D::Box { size: sb }) => {
                circle_vs_box(pos_a, *r, pos_b, *sb, a.entity, b.entity, a.is_trigger || b.is_trigger)
            }
            (ColliderShape2D::Box { size: sa }, ColliderShape2D::Circle { radius: r }) => circle_vs_box(
                pos_b,
                *r,
                pos_a,
                *sa,
                b.entity,
                a.entity,
                a.is_trigger || b.is_trigger,
            )
            .map(|mut c| {
                c.contact_normal = -c.contact_normal; // 归一 a→b
                c
            }),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn circle_vs_circle(
        &self,
        pos_a: Vec2,
        radius_a: f32,
        pos_b: Vec2,
        radius_b: f32,
        entity_a: Entity,
        entity_b: Entity,
        is_trigger: bool,
    ) -> Option<Collision2D> {
        let delta = pos_b - pos_a;
        let dist_sq = delta.length_squared();
        let radius_sum = radius_a + radius_b;

        if dist_sq < radius_sum * radius_sum {
            let dist = dist_sq.sqrt();
            let normal = if dist > 0.0001 {
                delta / dist
            } else {
                Vec2::new(1.0, 0.0)
            };
            let penetration = radius_sum - dist;
            let contact = pos_a + normal * (radius_a - penetration / 2.0);

            Some(Collision2D {
                body_a: entity_a,
                body_b: entity_b,
                contact_point: contact,
                contact_normal: normal,
                penetration,
                is_trigger,
            })
        } else {
            None
        }
    }

    pub fn get_contacts(&self) -> &[Collision2D] {
        &self.contacts
    }

    /// D2：添加关节。
    pub fn add_joint(&mut self, joint: Joint2D) {
        self.joints.push(joint);
    }

    /// D2：移除实体参与的全部关节。
    pub fn remove_joints_of(&mut self, entity: Entity) {
        self.joints.retain(|j| j.a != entity && j.b != entity);
    }

    /// D2：本帧触发器事件（step 后消费；Enter/Stay/Exit）。
    pub fn trigger_events(&self) -> &[TriggerEvent2D] {
        &self.trigger_events
    }

    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    pub fn collider_count(&self) -> usize {
        self.colliders.len()
    }

    pub fn velocity_iterations(&self) -> usize {
        self.velocity_iterations
    }

    pub fn position_iterations(&self) -> usize {
        self.position_iterations
    }

    pub fn set_velocity_iterations(&mut self, iterations: usize) {
        self.velocity_iterations = iterations;
    }

    pub fn set_position_iterations(&mut self, iterations: usize) {
        self.position_iterations = iterations;
    }
}

// ── D2 求解器/关节/触发器测试 ──
#[cfg(test)]
mod d2_solver_tests {
    use super::*;

    fn setup_world() -> (PhysicsWorld2D, HashMap<Entity, Vec2>) {
        let mut w = PhysicsWorld2D::new();
        let mut tr = HashMap::new();
        // 地面（静态 Box）。
        let ground = Entity::new(1, 0);
        w.add_body(RigidBody2D::new(ground, RigidBodyType2D::Static));
        w.add_collider(Collider2D::new(
            ground,
            ColliderShape2D::Box { size: Vec2::new(100.0, 1.0) },
        ));
        tr.insert(ground, Vec2::new(0.0, -0.5));
        (w, tr)
    }

    #[test]
    fn dynamic_ball_rests_on_ground() {
        // 冲量求解 + 位置修正：球落到地面应停在表面不下沉。
        let (mut w, mut tr) = setup_world();
        let ball = Entity::new(2, 0);
        let mut body = RigidBody2D::new(ball, RigidBodyType2D::Dynamic);
        body.mass = 1.0;
        w.add_body(body);
        w.add_collider(Collider2D::new(
            ball,
            ColliderShape2D::Circle { radius: 0.5 },
        ));
        tr.insert(ball, Vec2::new(0.0, 5.0));
        for _ in 0..300 {
            w.step(1.0 / 60.0, &mut tr);
        }
        let y = tr[&ball].y;
        assert!(y > 0.4 && y < 0.8, "球应停在地面表面（y≈0.5），y={y}");
    }

    #[test]
    fn restitution_bounces() {
        // 恢复系数 1：球反弹接近回落高度（简化断言——vy 曾为正）。
        let (mut w, mut tr) = setup_world();
        let ball = Entity::new(2, 0);
        let mut body = RigidBody2D::new(ball, RigidBodyType2D::Dynamic);
        body.mass = 1.0;
        w.add_body(body);
        let mut col = Collider2D::new(ball, ColliderShape2D::Circle { radius: 0.5 });
        col.restitution = 1.0;
        w.add_collider(col);
        tr.insert(ball, Vec2::new(0.0, 3.0));
        let mut bounced = false;
        for _ in 0..120 {
            w.step(1.0 / 60.0, &mut tr);
            if w.get_body(ball).unwrap().velocity.y > 1.0 {
                bounced = true;
            }
        }
        assert!(bounced, "e=1 应产生向上反弹速度");
    }

    #[test]
    fn distance_joint_keeps_rest_length() {
        // 两动态球 + 距离关节 rest=2：自由下落后间距收敛到 2 附近。
        let (mut w, mut tr) = setup_world();
        let (a, b) = (Entity::new(10, 0), Entity::new(11, 0));
        for e in [a, b] {
            let mut body = RigidBody2D::new(e, RigidBodyType2D::Dynamic);
            body.mass = 1.0;
            w.add_body(body);
            w.add_collider(Collider2D::new(e, ColliderShape2D::Circle { radius: 0.3 }));
        }
        tr.insert(a, Vec2::new(-1.0, 5.0));
        tr.insert(b, Vec2::new(1.0, 5.0));
        w.add_joint(Joint2D {
            a,
            b,
            kind: JointKind2D::Distance,
            rest_length: 2.0,
            stiffness: 1.0,
        });
        for _ in 0..120 {
            w.step(1.0 / 60.0, &mut tr);
        }
        let d = (tr[&a] - tr[&b]).length();
        assert!((d - 2.0).abs() < 0.3, "距离关节保持 rest=2，d={d}");
    }

    #[test]
    fn trigger_enter_stay_exit() {
        // 触发器相位：进入 → 停留 → 离开。
        let (mut w, mut tr) = setup_world();
        let (a, b) = (Entity::new(20, 0), Entity::new(21, 0));
        w.add_body(RigidBody2D::new(a, RigidBodyType2D::Kinematic));
        w.add_body(RigidBody2D::new(b, RigidBodyType2D::Kinematic));
        let mut ca = Collider2D::new(a, ColliderShape2D::Circle { radius: 0.5 });
        ca.is_trigger = true;
        w.add_collider(ca);
        w.add_collider(Collider2D::new(b, ColliderShape2D::Circle { radius: 0.5 }));
        tr.insert(a, Vec2::new(0.0, 5.0));
        tr.insert(b, Vec2::new(0.0, 5.0));
        // 第一帧：Enter。
        w.step(1.0 / 60.0, &mut tr);
        assert_eq!(w.trigger_events().len(), 1);
        assert_eq!(w.trigger_events()[0].phase, TriggerPhase2D::Enter);
        // 第二帧重叠：Stay。
        w.step(1.0 / 60.0, &mut tr);
        assert!(w.trigger_events().iter().any(|e| e.phase == TriggerPhase2D::Stay));
        // 分开：Exit。
        tr.insert(b, Vec2::new(10.0, 5.0));
        w.step(1.0 / 60.0, &mut tr);
        assert!(w.trigger_events().iter().any(|e| e.phase == TriggerPhase2D::Exit));
    }

    #[test]
    fn box_box_and_circle_box_collide() {
        // 形状覆盖：Box×Box 最小穿透轴 + Circle×Box 最近点。
        let mut w = PhysicsWorld2D::new();
        let mut tr = HashMap::new();
        let (a, b) = (Entity::new(30, 0), Entity::new(31, 0));
        w.add_body(RigidBody2D::new(a, RigidBodyType2D::Static));
        w.add_body(RigidBody2D::new(b, RigidBodyType2D::Static));
        w.add_collider(Collider2D::new(a, ColliderShape2D::Box { size: Vec2::new(2.0, 2.0) }));
        w.add_collider(Collider2D::new(b, ColliderShape2D::Box { size: Vec2::new(2.0, 2.0) }));
        tr.insert(a, Vec2::new(0.0, 0.0));
        tr.insert(b, Vec2::new(1.5, 0.0));
        w.step(1.0 / 60.0, &mut tr);
        assert_eq!(w.get_contacts().len(), 1, "Box×Box 相交");
        // Circle × Box。
        let mut tr2 = HashMap::new();
        let (c, d) = (Entity::new(32, 0), Entity::new(33, 0));
        w = PhysicsWorld2D::new();
        w.add_body(RigidBody2D::new(c, RigidBodyType2D::Static));
        w.add_body(RigidBody2D::new(d, RigidBodyType2D::Static));
        w.add_collider(Collider2D::new(c, ColliderShape2D::Circle { radius: 0.5 }));
        w.add_collider(Collider2D::new(d, ColliderShape2D::Box { size: Vec2::new(2.0, 2.0) }));
        tr2.insert(c, Vec2::new(2.0, 0.0));
        tr2.insert(d, Vec2::new(0.0, 0.0));
        w.step(1.0 / 60.0, &mut tr2);
        assert!(w.get_contacts().is_empty(), "圆距盒 1.0 > 边 1.0 + 半径 0.5 不相交");
        tr2.insert(c, Vec2::new(1.2, 0.0));
        w.step(1.0 / 60.0, &mut tr2);
        assert_eq!(w.get_contacts().len(), 1, "圆贴近盒边相交");
    }
}

/// Box × Box（轴对齐，中心 + 全尺寸）：最小穿透轴。
#[allow(clippy::too_many_arguments)]
fn box_vs_box(
    pos_a: Vec2,
    size_a: Vec2,
    pos_b: Vec2,
    size_b: Vec2,
    entity_a: Entity,
    entity_b: Entity,
    is_trigger: bool,
) -> Option<Collision2D> {
    let d = pos_b - pos_a;
    let overlap = (size_a + size_b) * 0.5 - d.abs();
    if overlap.x <= 0.0 || overlap.y <= 0.0 {
        return None;
    }
    // 最小穿透轴。
    let (normal, penetration) = if overlap.x < overlap.y {
        (
            Vec2::new(if d.x >= 0.0 { 1.0 } else { -1.0 }, 0.0),
            overlap.x,
        )
    } else {
        (
            Vec2::new(0.0, if d.y >= 0.0 { 1.0 } else { -1.0 }),
            overlap.y,
        )
    };
    Some(Collision2D {
        body_a: entity_a,
        body_b: entity_b,
        contact_point: (pos_a + pos_b) * 0.5,
        contact_normal: normal,
        penetration,
        is_trigger,
    })
}

/// Circle × Box（轴对齐）：最近点钳制。
#[allow(clippy::too_many_arguments)]
fn circle_vs_box(
    circle_pos: Vec2,
    radius: f32,
    box_pos: Vec2,
    box_size: Vec2,
    entity_a: Entity,
    entity_b: Entity,
    is_trigger: bool,
) -> Option<Collision2D> {
    let half = box_size * 0.5;
    let closest = Vec2::new(
        circle_pos.x.clamp(box_pos.x - half.x, box_pos.x + half.x),
        circle_pos.y.clamp(box_pos.y - half.y, box_pos.y + half.y),
    );
    let delta = circle_pos - closest;
    let dist_sq = delta.length_squared();
    if dist_sq >= radius * radius {
        return None;
    }
    let dist = dist_sq.sqrt();
    let normal = if dist > 1e-5 {
        delta / dist
    } else {
        // 圆心在盒内：沿最小穿透轴推出。
        let to_center = box_pos - circle_pos;
        if half.x - to_center.x.abs() < half.y - to_center.y.abs() {
            Vec2::new(if to_center.x >= 0.0 { -1.0 } else { 1.0 }, 0.0)
        } else {
            Vec2::new(0.0, if to_center.y >= 0.0 { -1.0 } else { 1.0 })
        }
    };
    Some(Collision2D {
        body_a: entity_a,
        body_b: entity_b,
        contact_point: closest,
        contact_normal: normal, // 圆 → 盒
        penetration: radius - dist,
        is_trigger,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rigid_body_creation() {
        let body = RigidBody2D::new(Entity::new(1, 0), RigidBodyType2D::Dynamic);

        assert_eq!(body.entity, Entity::new(1, 0));
        assert_eq!(body.body_type, RigidBodyType2D::Dynamic);
        assert_eq!(body.mass, 1.0);
        assert_eq!(body.gravity_scale, 1.0);
    }

    #[test]
    fn test_collider_circle() {
        let collider = Collider2D::new(Entity::new(1, 0), ColliderShape2D::Circle { radius: 1.0 });

        assert_eq!(collider.collider_type, Collider2DType::Circle);
    }

    #[test]
    fn test_collider_mass() {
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
    fn test_bounding_box_intersection() {
        let box_a = BoundingBox2D {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(1.0, 1.0),
        };

        let box_b = BoundingBox2D {
            min: Vec2::new(0.5, 0.5),
            max: Vec2::new(1.5, 1.5),
        };

        assert!(box_a.intersects(&box_b));
    }

    #[test]
    fn test_bounding_box_no_intersection() {
        let box_a = BoundingBox2D {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(1.0, 1.0),
        };

        let box_b = BoundingBox2D {
            min: Vec2::new(2.0, 2.0),
            max: Vec2::new(3.0, 3.0),
        };

        assert!(!box_a.intersects(&box_b));
    }

    #[test]
    fn test_bounding_box_contains_point() {
        let bbox = BoundingBox2D {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(1.0, 1.0),
        };

        assert!(bbox.contains_point(&Vec2::new(0.5, 0.5)));
        assert!(!bbox.contains_point(&Vec2::new(1.5, 0.5)));
    }

    #[test]
    fn test_bounding_box_center() {
        let bbox = BoundingBox2D {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(2.0, 4.0),
        };

        let center = bbox.center();
        assert_eq!(center, Vec2::new(1.0, 2.0));
    }

    #[test]
    fn test_physics_world_add_body() {
        let mut world = PhysicsWorld2D::new();
        let body = RigidBody2D::new(Entity::new(1, 0), RigidBodyType2D::Dynamic);

        world.add_body(body);

        assert_eq!(world.body_count(), 1);
        assert!(world.get_body(Entity::new(1, 0)).is_some());
    }

    #[test]
    fn test_physics_world_remove_body() {
        let mut world = PhysicsWorld2D::new();
        let body = RigidBody2D::new(Entity::new(1, 0), RigidBodyType2D::Dynamic);

        world.add_body(body);
        world.remove_body(Entity::new(1, 0));

        assert_eq!(world.body_count(), 0);
    }

    #[test]
    fn test_physics_world_add_collider() {
        let mut world = PhysicsWorld2D::new();
        let collider = Collider2D::new(Entity::new(1, 0), ColliderShape2D::Circle { radius: 1.0 });

        world.add_collider(collider);

        assert_eq!(world.collider_count(), 1);
    }

    #[test]
    fn test_circle_collision() {
        let world = PhysicsWorld2D::new();
        let collision = world.circle_vs_circle(
            Vec2::new(0.0, 0.0),
            1.0,
            Vec2::new(1.5, 0.0),
            1.0,
            Entity::new(1, 0),
            Entity::new(2, 0),
            false,
        );

        assert!(collision.is_some());
        let c = collision.unwrap();
        assert_eq!(c.penetration, 0.5);
        assert!((c.contact_normal.x - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_circle_no_collision() {
        let world = PhysicsWorld2D::new();
        let collision = world.circle_vs_circle(
            Vec2::new(0.0, 0.0),
            1.0,
            Vec2::new(5.0, 0.0),
            1.0,
            Entity::new(1, 0),
            Entity::new(2, 0),
            false,
        );

        assert!(collision.is_none());
    }

    #[test]
    fn test_physics_world_gravity() {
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
}
