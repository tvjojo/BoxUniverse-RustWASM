//! 2D 物理 → JS：刚体 / 盒与圆碰撞体 / 关节 / 触发器。
//!
//! 刚体用调用方给出的 `u32` id 标识（内部即 `boxengine_ecs::Entity`，generation 恒为 0）。
//! 位置由本层持有：`add_body` / `set_position` 写入，`step` 之后用 `position` / `positions` 读回。

use boxengine_ecs::Entity;
use boxengine_physics2d::{
    Collider2D, ColliderShape2D, Joint2D, JointKind2D, PhysicsWorld2D, RigidBody2D,
    RigidBodyType2D, TriggerPhase2D,
};
use glam::Vec2;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

/// 刚体类型码 → 枚举：0 = Dynamic，1 = Kinematic，2 = Static。
fn body_type(code: u8) -> Option<RigidBodyType2D> {
    Some(match code {
        0 => RigidBodyType2D::Dynamic,
        1 => RigidBodyType2D::Kinematic,
        2 => RigidBodyType2D::Static,
        _ => return None,
    })
}

/// 关节类型码 → 枚举：0 = Distance，1 = Pivot。
fn joint_kind(code: u8) -> Result<JointKind2D, String> {
    match code {
        0 => Ok(JointKind2D::Distance),
        1 => Ok(JointKind2D::Pivot),
        other => Err(format!("未知关节类型码 {other}（可用 0=Distance 1=Pivot）")),
    }
}

fn phase_code(phase: TriggerPhase2D) -> f32 {
    match phase {
        TriggerPhase2D::Enter => 0.0,
        TriggerPhase2D::Stay => 1.0,
        TriggerPhase2D::Exit => 2.0,
    }
}

/// 2D 物理世界。
#[wasm_bindgen]
pub struct Physics2d {
    world: PhysicsWorld2D,
    positions: HashMap<Entity, Vec2>,
}

#[wasm_bindgen]
impl Physics2d {
    /// 创建空世界（缺省重力 (0, -9.81)，8 次速度迭代 / 3 次位置迭代）。
    #[wasm_bindgen(constructor)]
    pub fn new() -> Physics2d {
        Physics2d { world: PhysicsWorld2D::new(), positions: HashMap::new() }
    }

    /// 设置重力加速度。
    pub fn set_gravity(&mut self, x: f32, y: f32) {
        self.world.set_gravity(Vec2::new(x, y));
    }

    /// 添加刚体。`body_kind`：0 = Dynamic / 1 = Kinematic / 2 = Static；
    /// 类型码未知或 id 已存在时返回 `false`。
    pub fn add_body(&mut self, id: u32, body_kind: u8, x: f32, y: f32) -> bool {
        let Some(kind) = body_type(body_kind) else { return false };
        let entity = Entity::new(id, 0);
        if self.positions.contains_key(&entity) {
            return false;
        }
        self.world.add_body(RigidBody2D::new(entity, kind));
        self.positions.insert(entity, Vec2::new(x, y));
        true
    }

    /// 移除刚体及其碰撞体；原本存在返回 `true`。
    pub fn remove_body(&mut self, id: u32) -> bool {
        let entity = Entity::new(id, 0);
        if self.positions.remove(&entity).is_none() {
            return false;
        }
        self.world.remove_body(entity);
        true
    }

    /// 添加轴对齐盒碰撞体（半宽 / 半高各为 width / height 的一半）；刚体不存在返回 `false`。
    pub fn add_box(&mut self, id: u32, width: f32, height: f32) -> bool {
        self.add_collider(id, ColliderShape2D::Box { size: Vec2::new(width, height) })
    }

    /// 添加圆碰撞体；刚体不存在返回 `false`。
    pub fn add_circle(&mut self, id: u32, radius: f32) -> bool {
        self.add_collider(id, ColliderShape2D::Circle { radius })
    }

    /// 设置摩擦与恢复系数；碰撞体不存在返回 `false`。
    pub fn set_material(&mut self, id: u32, friction: f32, restitution: f32) -> bool {
        self.update_collider(id, |c| {
            c.friction = friction;
            c.restitution = restitution;
        })
    }

    /// 把碰撞体标记为触发器（只报事件、不产生碰撞响应）；碰撞体不存在返回 `false`。
    pub fn set_trigger(&mut self, id: u32, is_trigger: bool) -> bool {
        self.update_collider(id, |c| c.is_trigger = is_trigger)
    }

    /// 设置质量与重力缩放（0 = 不受重力）；刚体不存在返回 `false`。
    pub fn set_mass(&mut self, id: u32, mass: f32, gravity_scale: f32) -> bool {
        match self.world.get_body_mut(Entity::new(id, 0)) {
            Some(b) => {
                b.mass = mass;
                b.gravity_scale = gravity_scale;
                true
            }
            None => false,
        }
    }

    /// 设置线速度；刚体不存在返回 `false`。
    pub fn set_velocity(&mut self, id: u32, vx: f32, vy: f32) -> bool {
        match self.world.get_body_mut(Entity::new(id, 0)) {
            Some(b) => {
                b.velocity = Vec2::new(vx, vy);
                true
            }
            None => false,
        }
    }

    /// 读取线速度 `[vx, vy]`；刚体不存在返回 `None`。
    pub fn velocity(&self, id: u32) -> Option<Vec<f32>> {
        self.world.get_body(Entity::new(id, 0)).map(|b| vec![b.velocity.x, b.velocity.y])
    }

    /// 直接改写位置（传送）；刚体不存在返回 `false`。
    pub fn set_position(&mut self, id: u32, x: f32, y: f32) -> bool {
        match self.positions.get_mut(&Entity::new(id, 0)) {
            Some(p) => {
                *p = Vec2::new(x, y);
                true
            }
            None => false,
        }
    }

    /// 读取位置 `[x, y]`；刚体不存在返回 `None`。
    pub fn position(&self, id: u32) -> Option<Vec<f32>> {
        self.positions.get(&Entity::new(id, 0)).map(|p| vec![p.x, p.y])
    }

    /// 添加关节：`kind` 0 = Distance / 1 = Pivot，连接 `a` 与 `b`。
    /// 类型码未知时抛错；任一刚体不存在返回 `Ok(false)`。
    pub fn add_joint(
        &mut self,
        kind: u8,
        a: u32,
        b: u32,
        rest_length: f32,
        stiffness: f32,
    ) -> Result<bool, JsValue> {
        let kind = joint_kind(kind).map_err(|e| JsValue::from_str(&e))?;
        let (ea, eb) = (Entity::new(a, 0), Entity::new(b, 0));
        if !self.positions.contains_key(&ea) || !self.positions.contains_key(&eb) {
            return Ok(false);
        }
        self.world.add_joint(Joint2D { a: ea, b: eb, kind, rest_length, stiffness });
        Ok(true)
    }

    /// 移除连接到某刚体的全部关节。
    pub fn remove_joints_of(&mut self, id: u32) {
        self.world.remove_joints_of(Entity::new(id, 0));
    }

    /// 步进 `dt` 秒；返回参与步进的刚体数（上游每步回传**全部**位置，不只是发生位移的）。
    /// 之后用 `position` / `positions` 读回。
    pub fn step(&mut self, dt: f32) -> usize {
        self.world.step(dt, &mut self.positions).len()
    }

    /// 全部刚体位置：`[id, x, y, …]`，按 id 升序（id 以 f32 表示，2^24 内精确）。
    pub fn positions(&self) -> Vec<f32> {
        let mut rows: Vec<(u32, Vec2)> =
            self.positions.iter().map(|(e, p)| (e.id, *p)).collect();
        rows.sort_unstable_by_key(|(id, _)| *id);
        rows.into_iter().flat_map(|(id, p)| [id as f32, p.x, p.y]).collect()
    }

    /// 最近一步的接触，每个接触 8 个数：
    /// `[a, b, cx, cy, nx, ny, penetration, is_trigger(0|1)]`。
    pub fn contacts(&self) -> Vec<f32> {
        self.world
            .get_contacts()
            .iter()
            .flat_map(|c| {
                [
                    c.body_a.id as f32,
                    c.body_b.id as f32,
                    c.contact_point.x,
                    c.contact_point.y,
                    c.contact_normal.x,
                    c.contact_normal.y,
                    c.penetration,
                    if c.is_trigger { 1.0 } else { 0.0 },
                ]
            })
            .collect()
    }

    /// 最近一步的触发器事件，每个事件 3 个数：`[a, b, phase]`，phase 0 = Enter / 1 = Stay / 2 = Exit。
    pub fn trigger_events(&self) -> Vec<f32> {
        self.world
            .trigger_events()
            .iter()
            .flat_map(|e| [e.a.id as f32, e.b.id as f32, phase_code(e.phase)])
            .collect()
    }

    /// 刚体数。
    pub fn body_count(&self) -> usize {
        self.world.body_count()
    }

    /// 碰撞体数。
    pub fn collider_count(&self) -> usize {
        self.world.collider_count()
    }
}

impl Physics2d {
    /// 就地修改碰撞体。上游没有 `get_collider_mut`，只能取出 → 改 → 放回。
    fn update_collider(&mut self, id: u32, edit: impl FnOnce(&mut Collider2D)) -> bool {
        match self.world.remove_collider(Entity::new(id, 0)) {
            Some(mut collider) => {
                edit(&mut collider);
                self.world.add_collider(collider);
                true
            }
            None => false,
        }
    }

    fn add_collider(&mut self, id: u32, shape: ColliderShape2D) -> bool {
        let entity = Entity::new(id, 0);
        if !self.positions.contains_key(&entity) {
            return false;
        }
        self.world.add_collider(Collider2D::new(entity, shape));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 地面（静态盒）+ 一个下落的动态盒：应落到地面上方并停住。
    fn falling_scene(restitution: f32) -> (Physics2d, u32) {
        let mut world = Physics2d::new();
        assert!(world.add_body(1, 2, 0.0, -0.5));
        assert!(world.add_box(1, 20.0, 1.0));
        let ball = 2;
        assert!(world.add_body(ball, 0, 0.0, 5.0));
        assert!(world.add_circle(ball, 0.5));
        world.set_material(ball, 0.4, restitution);
        (world, ball)
    }

    #[test]
    fn dynamic_body_falls_and_rests_on_static_ground() {
        let (mut world, ball) = falling_scene(0.0);
        for _ in 0..600 {
            world.step(1.0 / 60.0);
        }
        let y = world.position(ball).unwrap()[1];
        // 理想静止高度 = 地面顶 0 + 半径 0.5；位置修正有约 0.5 mm 的过冲，容差取 1 cm。
        assert!((y - 0.5).abs() < 0.01, "应停在地面之上，实际 y={y}");
        assert_eq!(world.contacts().len(), 8, "静止时保持 1 个持续接触");
        let vy = world.velocity(ball).unwrap()[1];
        assert!(vy.abs() < 0.05, "应已停住，实际 vy={vy}");
        assert_eq!(world.body_count(), 2);
        assert_eq!(world.collider_count(), 2);
    }

    #[test]
    fn step_reports_moved_bodies_and_positions_are_sorted_by_id() {
        let (mut world, _) = falling_scene(0.0);
        assert_eq!(world.step(1.0 / 60.0), 2, "回传全部刚体位置");
        let positions = world.positions();
        assert_eq!(positions.len(), 6);
        assert_eq!(positions[0], 1.0, "按 id 升序");
        assert_eq!(positions[3], 2.0);
        assert_eq!(positions[4], 0.0);
    }

    #[test]
    fn zero_gravity_scale_suspends_a_body() {
        let (mut world, ball) = falling_scene(0.0);
        assert!(world.set_mass(ball, 1.0, 0.0));
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        assert_eq!(world.position(ball).unwrap()[1], 5.0);
    }

    #[test]
    fn invalid_ids_and_codes_are_rejected_without_panicking() {
        let mut world = Physics2d::new();
        assert!(!world.add_body(7, 9, 0.0, 0.0), "未知类型码");
        assert!(world.add_body(7, 0, 0.0, 0.0));
        assert!(!world.add_body(7, 2, 1.0, 1.0), "重复 id");
        assert!(!world.add_box(8, 1.0, 1.0), "刚体不存在");
        assert!(!world.add_circle(8, 1.0));
        assert!(!world.set_material(8, 0.0, 0.0));
        assert!(!world.set_trigger(8, true));
        assert!(!world.set_mass(8, 1.0, 1.0));
        assert!(!world.set_velocity(8, 1.0, 0.0));
        assert_eq!(world.velocity(8), None);
        assert_eq!(world.position(8), None);
        assert!(!world.set_position(8, 0.0, 0.0));
        assert!(joint_kind(5).is_err());
        assert_eq!(joint_kind(0).unwrap(), JointKind2D::Distance);
        assert_eq!(joint_kind(1).unwrap(), JointKind2D::Pivot);
        assert!(world.add_joint(0, 7, 8, 1.0, 1.0).unwrap() == false, "刚体不存在 ⇒ Ok(false)");
        assert!(world.remove_body(7));
        assert!(!world.remove_body(7));
        assert_eq!(world.body_count(), 0);
        world.remove_joints_of(7);
    }

    #[test]
    fn trigger_reports_enter_stay_exit() {
        let mut world = Physics2d::new();
        world.set_gravity(0.0, 0.0);
        assert!(world.add_body(1, 2, 0.0, 0.0));
        assert!(world.add_box(1, 2.0, 2.0));
        assert!(world.set_trigger(1, true));
        assert!(world.add_body(2, 2, 5.0, 0.0));
        assert!(world.add_box(2, 2.0, 2.0));

        world.step(1.0 / 60.0);
        assert!(world.trigger_events().is_empty(), "相距 5 m 不重叠");
        world.set_position(2, 1.0, 0.0);
        world.step(1.0 / 60.0);
        assert_eq!(world.trigger_events(), vec![1.0, 2.0, 0.0], "首次重叠 ⇒ Enter");
        world.step(1.0 / 60.0);
        assert_eq!(world.trigger_events(), vec![1.0, 2.0, 1.0], "持续重叠 ⇒ Stay");
        world.set_position(2, 9.0, 0.0);
        world.step(1.0 / 60.0);
        assert_eq!(world.trigger_events(), vec![1.0, 2.0, 2.0], "离开 ⇒ Exit");
    }
}
