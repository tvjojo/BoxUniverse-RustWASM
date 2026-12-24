//! 物理世界 v1：SAP 宽相 + AABB 窄相 + 顺序冲量求解。
//!
//! 求解流程（每个固定子步）：
//! 1. 积分速度（重力/外力/阻尼）
//! 2. 宽相（sweep-and-prune）→ 候选对
//! 3. 窄相 → 接触流形（含恢复系数目标速度）
//! 4. 热启动（复用上一帧冲量）
//! 5. 速度迭代（法向 + 双切向摩擦，交替正反扫描）
//! 6. 积分位置
//! 7. 分离冲量位置求解（伪速度，不污染真实速度）
//! 8. 睡眠判定
//!
//! v1 的受控子集：**盒体不旋转**（轴对齐），胶囊/圆柱无窄相。
//! 这是刻意取舍：先让堆叠、摩擦、睡眠、确定性达标；OBB 旋转在后续版本。
//!
//! 性能：求解阶段按槽位索引访问，不在迭代内做 HashMap 查找。

use crate::broadphase::{self, AabbEntry};
use crate::contact::{self, BodyView, Manifold, MAX_CONTACT_POINTS};
use crate::joint::{Joint, JointId, JointType};
use crate::{BodyType, Collider, PhysicsConfig, RigidBody};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

/// 物理对象 ID
pub type BodyId = u64;

/// 碰撞事件
#[derive(Debug, Clone)]
pub struct CollisionEvent {
    pub body_a: BodyId,
    pub body_b: BodyId,
    pub contact_point: Vec3,
    /// 从 A 指向 B 的法线。
    pub contact_normal: Vec3,
    pub penetration_depth: f32,
    /// 该流形上的法向冲量之和。
    pub normal_impulse: f32,
    /// 本帧是否是这对碰撞体的第一次接触。
    pub started: bool,
    /// 至少一方是触发器时只发事件、不做响应。
    pub is_trigger: bool,
}

/// 触发器事件类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerEventKind {
    Enter,
    Stay,
    Exit,
}

/// 触发器重叠事件（每帧汇总）。
#[derive(Debug, Clone)]
pub struct TriggerEvent {
    pub kind: TriggerEventKind,
    /// 触发器刚体。
    pub trigger_body: BodyId,
    /// 另一个刚体。
    pub other_body: BodyId,
    pub contact_point: Vec3,
    /// 从触发器指向另一个刚体的法线。
    pub contact_normal: Vec3,
}

/// 关节断裂事件。
#[derive(Debug, Clone)]
pub struct JointBreakEvent {
    pub joint_id: JointId,
    pub force: f32,
}

/// 每个子步的统计信息（用于性能门槛与调试）。
#[derive(Debug, Clone, Copy, Default)]
pub struct StepStats {
    pub substeps: u32,
    pub broadphase_pairs: usize,
    pub manifolds: usize,
    pub contact_points: usize,
    pub awake_bodies: usize,
    pub sleeping_bodies: usize,
    pub joints: usize,
}

struct BodySlot {
    id: BodyId,
    body: RigidBody,
    collider: Collider,
    active: bool,
    /// 分离冲量（split impulse）使用的伪速度，只影响位置、不污染真实速度。
    pseudo_velocity: Vec3,
}

/// 一个可用于查询的碰撞体视图（角色控制器、射线等）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct WorldCollider<'a> {
    pub id: BodyId,
    /// 碰撞体中心（刚体位置 + collider 偏移）。
    pub center: Vec3,
    pub collider: &'a Collider,
}

/// 关节槽位：约束本身 + 跨帧缓存。
struct JointSlot {
    id: JointId,
    joint: Joint,
    active: bool,
    /// 平动约束累积冲量（fixed/ball/hinge: XYZ；slider: 两切向 + 轴向限位；distance: 轴向）。
    cached_impulse: [f32; 3],
    reaction_force: f32,
}

/// 流形 + 预解析的槽位索引，避免求解迭代里反复查 HashMap。
struct SolveManifold {
    manifold: Manifold,
    index_a: usize,
    index_b: usize,
}

/// 一个子步的关节求解快照。
struct SolveJoint {
    slot: usize,
    index_a: usize,
    index_b: usize,
    joint_type: JointType,
    anchor_a: Vec3,
    anchor_b: Vec3,
    axis: Vec3,
    limits: Option<(f32, f32)>,
    rest_offset: Vec3,
    rest_length: f32,
}


/// 跨帧保留的冲量，用于热启动。
#[derive(Debug, Clone, Copy, Default)]
struct CachedManifold {
    normal: [f32; MAX_CONTACT_POINTS],
    tangent: [[f32; 2]; MAX_CONTACT_POINTS],
    count: usize,
}

/// 位置修正（split impulse）参数
const POSITION_ITERATIONS: u32 = 4;
const POSITION_PERCENT: f32 = 0.2;
const MAX_POSITION_CORRECTION: f32 = 0.2;
const PENETRATION_SLOP: f32 = 0.005;

/// 低于该接近速度不做反弹，避免静止堆叠抖动。
const RESTITUTION_THRESHOLD: f32 = 1.0;

/// 睡眠
const SLEEP_LINEAR_TOLERANCE: f32 = 0.08;
const SLEEP_TIME: f32 = 0.5;
const WAKE_SPEED: f32 = 0.3;

/// 关节求解
const JOINT_BIAS: f32 = 0.12;
const JOINT_POSITION_PERCENT: f32 = 0.2;
const JOINT_MAX_CORRECTION: f32 = 0.2;

/// 物理世界
pub struct PhysicsWorld {
    config: PhysicsConfig,
    slots: Vec<BodySlot>,
    index: HashMap<BodyId, usize>,
    free_slots: Vec<usize>,
    next_id: BodyId,
    collision_events: Vec<CollisionEvent>,
    trigger_events: Vec<TriggerEvent>,
    joint_break_events: Vec<JointBreakEvent>,
    contact_cache: HashMap<(BodyId, BodyId), CachedManifold>,
    /// 上一帧仍在接触的碰撞对（用于 `started`）。
    contact_pairs: HashSet<(BodyId, BodyId)>,
    /// 本帧出现过的碰撞对。
    frame_contact_pairs: HashSet<(BodyId, BodyId)>,
    /// 上一帧的触发器重叠：(触发器 ID, 接触点, 触发器 -> 另一刚体法线)。
    previous_triggers: HashMap<(BodyId, BodyId), (BodyId, Vec3, Vec3)>,
    /// 本帧正在收集的触发器重叠。
    frame_triggers: HashMap<(BodyId, BodyId), (BodyId, Vec3, Vec3)>,
    joints: Vec<JointSlot>,
    joint_index: HashMap<JointId, usize>,
    free_joint_slots: Vec<usize>,
    next_joint_id: JointId,
    accumulator: f32,
    last_stats: StepStats,
}

impl PhysicsWorld {
    pub fn new() -> Self {
        Self::with_config(PhysicsConfig::default())
    }

    pub fn with_config(config: PhysicsConfig) -> Self {
        Self {
            config,
            slots: Vec::new(),
            index: HashMap::new(),
            free_slots: Vec::new(),
            next_id: 1,
            collision_events: Vec::new(),
            trigger_events: Vec::new(),
            joint_break_events: Vec::new(),
            contact_cache: HashMap::new(),
            contact_pairs: HashSet::new(),
            frame_contact_pairs: HashSet::new(),
            previous_triggers: HashMap::new(),
            frame_triggers: HashMap::new(),
            joints: Vec::new(),
            joint_index: HashMap::new(),
            free_joint_slots: Vec::new(),
            next_joint_id: 1,
            accumulator: 0.0,
            last_stats: StepStats::default(),
        }
    }

    pub(crate) fn collider_shapes(&self) -> impl Iterator<Item = WorldCollider<'_>> {
        self.slots.iter().filter(|slot| slot.active).map(|slot| WorldCollider {
            id: slot.id,
            center: slot.body.position() + slot.collider.offset(),
            collider: &slot.collider,
        })
    }

    pub fn set_gravity(&mut self, x: f32, y: f32, z: f32) {
        self.config.gravity = Vec3::new(x, y, z);
        self.wake_all();
    }

    pub fn gravity(&self) -> Vec3 {
        self.config.gravity
    }

    /// 添加刚体，返回稳定 ID（不会被复用）。
    pub fn add_body(&mut self, body: RigidBody, collider: Collider) -> BodyId {
        let id = self.next_id;
        self.next_id += 1;

        let slot = BodySlot {
            id,
            body,
            collider,
            active: true,
            pseudo_velocity: Vec3::ZERO,
        };
        if let Some(free) = self.free_slots.pop() {
            self.slots[free] = slot;
            self.index.insert(id, free);
        } else {
            self.index.insert(id, self.slots.len());
            self.slots.push(slot);
        }
        id
    }

    pub fn remove_body(&mut self, id: BodyId) -> Option<RigidBody> {
        let slot_index = self.index.remove(&id)?;
        if !self.slots[slot_index].active {
            return None;
        }
        let removed = std::mem::replace(
            &mut self.slots[slot_index].body,
            RigidBody::static_body(),
        );
        self.slots[slot_index].active = false;
        self.free_slots.push(slot_index);
        self.contact_cache.retain(|(a, b), _| *a != id && *b != id);
        // 刚体删除后，其关节一并失效，避免求解器持有悬空索引。
        for (joint_id, &joint_index) in self.joint_index.clone().iter() {
            let joint = &self.joints[joint_index];
            if joint.active && (joint.joint.body_a() == id || joint.joint.body_b() == id) {
                self.joints[joint_index].active = false;
                self.free_joint_slots.push(joint_index);
                self.joint_index.remove(joint_id);
            }
        }
        Some(removed)
    }

    pub fn get_body(&self, id: BodyId) -> Option<&RigidBody> {
        self.index.get(&id).map(|&i| &self.slots[i].body)
    }

    pub fn get_body_mut(&mut self, id: BodyId) -> Option<&mut RigidBody> {
        let slot_index = *self.index.get(&id)?;
        Some(&mut self.slots[slot_index].body)
    }

    pub fn get_collider(&self, id: BodyId) -> Option<&Collider> {
        self.index.get(&id).map(|&i| &self.slots[i].collider)
    }

    /// 替换碰撞体（例如从球切换为盒）。
    pub fn set_collider(&mut self, id: BodyId, collider: Collider) -> bool {
        if let Some(&i) = self.index.get(&id) {
            self.slots[i].collider = collider;
            self.wake_body(id);
            true
        } else {
            false
        }
    }

    /// 活跃刚体数量。
    pub fn body_count(&self) -> usize {
        self.index.len()
    }

    pub fn is_sleeping(&self, id: BodyId) -> Option<bool> {
        self.get_body(id).map(|body| body.is_sleeping())
    }

    /// 唤醒单个刚体。
    /// 切换碰撞体的触发器标记（P2-C7）。触发器只发事件、不产生接触响应。
    pub fn set_trigger(&mut self, id: BodyId, is_trigger: bool) -> bool {
        let Some(&slot) = self.index.get(&id) else {
            return false;
        };
        if !self.slots[slot].active {
            return false;
        }
        self.slots[slot].collider.set_is_trigger(is_trigger);
        self.wake_body(id);
        true
    }

    /// 该碰撞体是否为触发器。
    pub fn is_trigger(&self, id: BodyId) -> bool {
        self.index
            .get(&id)
            .map(|&slot| self.slots[slot].active && self.slots[slot].collider.is_trigger())
            .unwrap_or(false)
    }

    pub fn wake_body(&mut self, id: BodyId) {
        if let Some(&i) = self.index.get(&id) {
            self.slots[i].body.wake_up();
        }
    }

    pub fn wake_all(&mut self) {
        for slot in &mut self.slots {
            if slot.active {
                slot.body.wake_up();
            }
        }
    }

    pub fn collision_events(&self) -> &[CollisionEvent] {
        &self.collision_events
    }

    /// 最近一次 `step` 汇总的触发器事件。
    pub fn trigger_events(&self) -> &[TriggerEvent] {
        &self.trigger_events
    }

    /// 最近一次 `step` 中断裂的关节。
    pub fn joint_break_events(&self) -> &[JointBreakEvent] {
        &self.joint_break_events
    }

    /// 添加关节。两个刚体必须存在且不同。
    pub fn add_joint(&mut self, mut joint: Joint) -> Option<JointId> {
        let index_a = *self.index.get(&joint.body_a())?;
        let index_b = *self.index.get(&joint.body_b())?;
        if !self.slots[index_a].active || !self.slots[index_b].active || index_a == index_b {
            return None;
        }
        let position_a = self.slots[index_a].body.position();
        let position_b = self.slots[index_b].body.position();
        joint.attach(position_a, position_b);

        let id = self.next_joint_id;
        self.next_joint_id += 1;
        let slot = JointSlot {
            id,
            joint,
            active: true,
            cached_impulse: [0.0; 3],
            reaction_force: 0.0,
        };
        if let Some(free) = self.free_joint_slots.pop() {
            self.joints[free] = slot;
            self.joint_index.insert(id, free);
        } else {
            self.joint_index.insert(id, self.joints.len());
            self.joints.push(slot);
        }
        self.wake_body(self.slots[index_a].id);
        self.wake_body(self.slots[index_b].id);
        Some(id)
    }

    /// 移除关节。
    pub fn remove_joint(&mut self, id: JointId) -> bool {
        let Some(index) = self.joint_index.remove(&id) else {
            return false;
        };
        if !self.joints[index].active {
            return false;
        }
        self.joints[index].active = false;
        self.free_joint_slots.push(index);
        true
    }

    /// 活跃关节数量。
    pub fn joint_count(&self) -> usize {
        self.joint_index.len()
    }

    pub fn get_joint(&self, id: JointId) -> Option<&Joint> {
        self.joint_index
            .get(&id)
            .map(|&index| &self.joints[index].joint)
    }

    pub fn get_joint_mut(&mut self, id: JointId) -> Option<&mut Joint> {
        let index = *self.joint_index.get(&id)?;
        Some(&mut self.joints[index].joint)
    }

    /// 最近一次求解的关节反力（N）。
    pub fn joint_reaction_force(&self, id: JointId) -> Option<f32> {
        self.joint_index
            .get(&id)
            .map(|&index| self.joints[index].reaction_force)
    }

    /// 最近一次 `step` 的统计。
    pub fn last_stats(&self) -> StepStats {
        self.last_stats
    }

    /// 模拟一帧。内部按 `config.time_step` 固定步长推进，最多 `max_sub_steps` 个子步。
    pub fn step(&mut self, delta_time: f32) {
        if !(delta_time > 0.0) || !delta_time.is_finite() {
            return;
        }

        self.collision_events.clear();
        self.trigger_events.clear();
        self.joint_break_events.clear();
        self.frame_contact_pairs.clear();
        self.frame_triggers.clear();
        self.last_stats = StepStats::default();

        let fixed = self.config.time_step.max(1.0e-4);
        let max_substeps = self.config.max_sub_steps.max(1);
        // 限制累积，避免卡顿后出现"时间债"爆炸。
        self.accumulator = (self.accumulator + delta_time).min(fixed * max_substeps as f32);

        let mut stats = StepStats::default();
        let mut substeps = 0;
        while self.accumulator >= fixed && substeps < max_substeps {
            let sub = self.substep(fixed);
            stats.broadphase_pairs += sub.broadphase_pairs;
            stats.manifolds += sub.manifolds;
            stats.contact_points += sub.contact_points;
            stats.awake_bodies = sub.awake_bodies;
            stats.sleeping_bodies = sub.sleeping_bodies;
            substeps += 1;
            self.accumulator -= fixed;
        }
        stats.substeps = substeps;
        self.last_stats = stats;

        self.emit_trigger_events();
        self.contact_pairs = std::mem::take(&mut self.frame_contact_pairs);
        self.previous_triggers = std::mem::take(&mut self.frame_triggers);
    }

    fn emit_trigger_events(&mut self) {
        let mut current: Vec<_> = self
            .frame_triggers
            .iter()
            .map(|(&pair, &(trigger, point, normal))| (pair, trigger, point, normal))
            .collect();
        // 确定性顺序：按请求对排序。
        current.sort_unstable_by_key(|entry| entry.0);

        for (pair, trigger, point, normal) in &current {
            let kind = if self.previous_triggers.contains_key(pair) {
                TriggerEventKind::Stay
            } else {
                TriggerEventKind::Enter
            };
            let other = if *trigger == pair.0 { pair.1 } else { pair.0 };
            self.trigger_events.push(TriggerEvent {
                kind,
                trigger_body: *trigger,
                other_body: other,
                contact_point: *point,
                contact_normal: *normal,
            });
        }

        let mut previous: Vec<_> = self
            .previous_triggers
            .iter()
            .filter(|(pair, _)| !self.frame_triggers.contains_key(*pair))
            .map(|(&pair, &(trigger, point, normal))| (pair, trigger, point, normal))
            .collect();
        previous.sort_unstable_by_key(|entry| entry.0);
        for (pair, trigger, point, normal) in previous {
            let other = if trigger == pair.0 { pair.1 } else { pair.0 };
            self.trigger_events.push(TriggerEvent {
                kind: TriggerEventKind::Exit,
                trigger_body: trigger,
                other_body: other,
                contact_point: point,
                contact_normal: normal,
            });
        }
    }

    fn substep(&mut self, dt: f32) -> StepStats {
        let mut stats = StepStats::default();

        // 1. 速度积分 ---------------------------------------------------------
        self.wake_joint_bodies();
        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            let body = &mut slot.body;
            match body.body_type() {
                BodyType::Dynamic => {
                    if body.is_sleeping() {
                        continue;
                    }
                    let external = body.take_force();
                    let mut velocity = body.velocity() + external * body.inv_mass() * dt;
                    if body.has_gravity() {
                        velocity += self.config.gravity * dt;
                    }
                    velocity *= (1.0 - body.linear_damping()).max(0.0);
                    body.set_velocity(velocity);
                }
                BodyType::Kinematic => {
                    // 运动学刚体由外部速度驱动，不受重力/冲量影响。
                }
                BodyType::Static => {}
            }
        }

        // 2. 宽相 -------------------------------------------------------------
        let entries: Vec<AabbEntry> = self
            .slots
            .iter()
            .filter(|slot| slot.active)
            .map(|slot| {
                let (min, max) = slot.collider.aabb(slot.body.position());
                AabbEntry::new(slot.id, min, max)
            })
            .collect();
        let pairs = broadphase::sweep_and_prune(&entries);
        stats.broadphase_pairs = pairs.len();

        // 3. 窄相 -------------------------------------------------------------
        let mut manifolds: Vec<SolveManifold> = Vec::with_capacity(pairs.len());
        let mut wake_requests: Vec<BodyId> = Vec::new();
        let mut trigger_updates: Vec<((BodyId, BodyId), (BodyId, Vec3, Vec3))> = Vec::new();

        for (id_a, id_b) in pairs {
            let (Some(&ia), Some(&ib)) = (self.index.get(&id_a), self.index.get(&id_b)) else {
                continue;
            };
            let slot_a = &self.slots[ia];
            let slot_b = &self.slots[ib];
            if !slot_a.active || !slot_b.active {
                continue;
            }

            let a_sleeping = slot_a.body.is_sleeping();
            let b_sleeping = slot_b.body.is_sleeping();
            let trigger_pair = slot_a.collider.is_trigger() || slot_b.collider.is_trigger();
            if a_sleeping && b_sleeping && !trigger_pair {
                continue;
            }
            if a_sleeping && slot_b.body.velocity().length_squared() > WAKE_SPEED * WAKE_SPEED {
                wake_requests.push(id_a);
            }
            if b_sleeping && slot_a.body.velocity().length_squared() > WAKE_SPEED * WAKE_SPEED {
                wake_requests.push(id_b);
            }

            let view_a = BodyView {
                id: id_a,
                center: slot_a.body.position() + slot_a.collider.offset(),
                collider: &slot_a.collider,
                friction: slot_a.body.friction(),
                restitution: slot_a.body.restitution(),
            };
            let view_b = BodyView {
                id: id_b,
                center: slot_b.body.position() + slot_b.collider.offset(),
                collider: &slot_b.collider,
                friction: slot_b.body.friction(),
                restitution: slot_b.body.restitution(),
            };

            let Some(mut manifold) = contact::collide(view_a, view_b) else {
                continue;
            };

            // 恢复系数目标速度：只有接近速度足够大才反弹。
            let relative = slot_b.body.velocity() - slot_a.body.velocity();
            let vn = relative.dot(manifold.normal);
            let bias = if vn < -RESTITUTION_THRESHOLD {
                -manifold.restitution * vn
            } else {
                0.0
            };
            for point in manifold.points_mut() {
                point.velocity_bias = bias;
            }

            if manifold.is_trigger {
                let trigger_id = if slot_a.collider.is_trigger() { id_a } else { id_b };
                let normal = if trigger_id == id_a {
                    manifold.normal
                } else {
                    -manifold.normal
                };
                let point = manifold.points()[0].position;
                trigger_updates.push(((id_a, id_b), (trigger_id, point, normal)));
            }

            stats.contact_points += manifold.count;
            manifolds.push(SolveManifold {
                manifold,
                index_a: ia,
                index_b: ib,
            });
        }

        for (pair, info) in trigger_updates {
            self.frame_triggers.insert(pair, info);
        }

        for id in wake_requests {
            self.wake_body(id);
        }

        // 堆叠场景按高度自上而下排序：第一轮迭代就能把上层重量向下传递。
        manifolds.sort_unstable_by(|a, b| {
            let height_a = self
                .slots[a.index_a]
                .body
                .position()
                .y
                .max(self.slots[a.index_b].body.position().y);
            let height_b = self
                .slots[b.index_a]
                .body
                .position()
                .y
                .max(self.slots[b.index_b].body.position().y);
            height_b
                .total_cmp(&height_a)
                .then_with(|| a.manifold.body_a.cmp(&b.manifold.body_a))
                .then_with(|| a.manifold.body_b.cmp(&b.manifold.body_b))
        });

        // 4. 热启动 -----------------------------------------------------------
        let old_cache = std::mem::take(&mut self.contact_cache);
        let mut new_cache: HashMap<(BodyId, BodyId), CachedManifold> =
            HashMap::with_capacity(manifolds.len());

        for item in &mut manifolds {
            if item.manifold.is_trigger {
                continue;
            }
            let key = (item.manifold.body_a, item.manifold.body_b);
            if let Some(cached) = old_cache.get(&key) {
                self.warm_start(
                    &mut item.manifold,
                    item.index_a,
                    item.index_b,
                    cached,
                );
            }
        }

        let solve_joints = self.build_joints();
        stats.joints = solve_joints.len();
        let mut joint_impulses: Vec<[f32; 3]> = solve_joints
            .iter()
            .map(|item| self.joints[item.slot].cached_impulse)
            .collect();
        self.warm_start_joints(&solve_joints, &mut joint_impulses);

        // 5. 速度迭代（交替正/反扫描）-----------------------------------------
        let iterations = self.config.solver_iterations.max(1);
        for iteration in 0..iterations {
            if iteration % 2 == 0 {
                for item in manifolds.iter_mut() {
                    if !item.manifold.is_trigger {
                        self.solve_velocity_once(
                            &mut item.manifold,
                            item.index_a,
                            item.index_b,
                        );
                    }
                }
            } else {
                for item in manifolds.iter_mut().rev() {
                    if !item.manifold.is_trigger {
                        self.solve_velocity_once(
                            &mut item.manifold,
                            item.index_a,
                            item.index_b,
                        );
                    }
                }
            }
            for (index, item) in solve_joints.iter().enumerate() {
                self.solve_joint_velocity(item, &mut joint_impulses[index], dt);
            }
        }

        for item in manifolds.iter() {
            if !item.manifold.is_trigger {
                new_cache.insert(
                    (item.manifold.body_a, item.manifold.body_b),
                    cached_impulses(&item.manifold),
                );
            }
        }
        self.contact_cache = new_cache;

        // 关节冲量缓存 + 断裂判定。
        let mut broken: Vec<(JointId, f32)> = Vec::new();
        for (index, item) in solve_joints.iter().enumerate() {
            let impulse = joint_impulses[index];
            let force = joint_impulse_length(item, impulse) / dt;
            let slot = &mut self.joints[item.slot];
            slot.cached_impulse = impulse;
            slot.reaction_force = force;
            slot.joint.set_reaction_force(force);
            if slot.joint.is_enabled() {
                if let Some(limit) = slot.joint.breaking_force() {
                    if limit > 0.0 && force > limit {
                        slot.joint.set_enabled(false);
                        slot.cached_impulse = [0.0; 3];
                        broken.push((slot.id, force));
                    }
                }
            }
        }
        for (joint_id, force) in broken {
            self.joint_break_events.push(JointBreakEvent { joint_id, force });
        }

        // 6. 位置积分 ---------------------------------------------------------
        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            let body = &mut slot.body;
            match body.body_type() {
                BodyType::Dynamic if !body.is_sleeping() => {
                    let position = body.position() + body.velocity() * dt;
                    body.set_position(position);
                }
                BodyType::Kinematic => {
                    let position = body.position() + body.velocity() * dt;
                    body.set_position(position);
                }
                _ => {}
            }
        }

        // 7. 位置修正（split impulse）-----------------------------------------
        // 伪速度与真实速度分离：修正不会给物体留下反弹能量，
        // 且 Gauss-Seidel 迭代能让"地面支撑整条堆叠链"逐轮收敛。
        for slot in &mut self.slots {
            slot.pseudo_velocity = Vec3::ZERO;
        }
        for _ in 0..POSITION_ITERATIONS {
            for item in manifolds.iter_mut() {
                if !item.manifold.is_trigger {
                    self.solve_position(
                        &mut item.manifold,
                        item.index_a,
                        item.index_b,
                        dt,
                    );
                }
            }
        }
        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            if slot.body.is_dynamic() && !slot.body.is_sleeping() {
                let position = slot.body.position() + slot.pseudo_velocity * dt;
                slot.body.set_position(position);
            }
            slot.pseudo_velocity = Vec3::ZERO;
        }

        // 7b. 关节位置修正 ----------------------------------------------------
        // 用当前（积分后）位置重建锚点，直接按逆质量权重投影位置误差。
        let position_joints = self.build_joints();
        for _ in 0..POSITION_ITERATIONS {
            for item in &position_joints {
                self.solve_joint_position(item);
            }
        }

        // 8. 睡眠 -------------------------------------------------------------
        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            let body = &mut slot.body;
            if !body.is_dynamic() || body.is_sleeping() {
                continue;
            }
            if body.velocity().length_squared() < SLEEP_LINEAR_TOLERANCE * SLEEP_LINEAR_TOLERANCE {
                body.add_sleep_time(dt);
                if body.sleep_timer() >= SLEEP_TIME {
                    body.set_sleeping(true);
                    body.set_velocity(Vec3::ZERO);
                }
            } else {
                body.reset_sleep_timer();
            }
        }

        // 9. 事件与统计 -------------------------------------------------------
        for item in &manifolds {
            let manifold = &item.manifold;
            let Some(point) = manifold
                .points()
                .iter()
                .max_by(|a, b| a.penetration.total_cmp(&b.penetration))
            else {
                continue;
            };
            let impulse: f32 = manifold.points().iter().map(|p| p.normal_impulse).sum();
            let key = (manifold.body_a, manifold.body_b);
            let started =
                !self.contact_pairs.contains(&key) && !self.frame_contact_pairs.contains(&key);
            self.frame_contact_pairs.insert(key);
            self.collision_events.push(CollisionEvent {
                body_a: manifold.body_a,
                body_b: manifold.body_b,
                contact_point: point.position,
                contact_normal: manifold.normal,
                penetration_depth: point.penetration,
                normal_impulse: impulse,
                started,
                is_trigger: manifold.is_trigger,
            });
            if !manifold.is_trigger {
                stats.manifolds += 1;
            }
        }

        for slot in &self.slots {
            if !slot.active {
                continue;
            }
            if slot.body.is_sleeping() {
                stats.sleeping_bodies += 1;
            } else if slot.body.is_dynamic() {
                stats.awake_bodies += 1;
            }
        }

        stats
    }

    /// 有效逆质量：静态/运动学/睡眠体在求解中视为无穷大质量。
    fn effective_inv_mass(&self, slot_index: usize) -> f32 {
        let body = &self.slots[slot_index].body;
        if body.is_dynamic() && !body.is_sleeping() {
            body.inv_mass()
        } else {
            0.0
        }
    }

    fn apply_solver_impulse(&mut self, slot_index: usize, impulse: Vec3) {
        let body = &mut self.slots[slot_index].body;
        if body.is_dynamic() && !body.is_sleeping() {
            body.set_velocity(body.velocity() + impulse * body.inv_mass());
        }
    }

    /// 关节连接的刚体：一方被唤醒且仍在运动时，唤醒另一方。
    fn wake_joint_bodies(&mut self) {
        let mut wake: Vec<BodyId> = Vec::new();
        for joint in &self.joints {
            if !joint.active || !joint.joint.is_enabled() {
                continue;
            }
            let (Some(&ia), Some(&ib)) = (
                self.index.get(&joint.joint.body_a()),
                self.index.get(&joint.joint.body_b()),
            ) else {
                continue;
            };
            let a_sleeping = self.slots[ia].body.is_sleeping();
            let b_sleeping = self.slots[ib].body.is_sleeping();
            if a_sleeping == b_sleeping {
                continue;
            }
            let awake = if a_sleeping { ib } else { ia };
            if self.slots[awake].body.velocity().length_squared() > WAKE_SPEED * WAKE_SPEED {
                wake.push(if a_sleeping {
                    self.slots[ia].id
                } else {
                    self.slots[ib].id
                });
            }
        }
        for id in wake {
            self.wake_body(id);
        }
    }

    /// 为当前子步建立关节求解快照（按关节 ID 排序，保证确定性）。
    fn build_joints(&self) -> Vec<SolveJoint> {
        let mut result = Vec::new();
        for (slot, joint_slot) in self.joints.iter().enumerate() {
            if !joint_slot.active || !joint_slot.joint.is_enabled() {
                continue;
            }
            let (Some(&index_a), Some(&index_b)) = (
                self.index.get(&joint_slot.joint.body_a()),
                self.index.get(&joint_slot.joint.body_b()),
            ) else {
                continue;
            };
            if !self.slots[index_a].active || !self.slots[index_b].active {
                continue;
            }
            let position_a = self.slots[index_a].body.position();
            let position_b = self.slots[index_b].body.position();
            result.push(SolveJoint {
                slot,
                index_a,
                index_b,
                joint_type: joint_slot.joint.joint_type(),
                anchor_a: joint_slot.joint.world_anchor_a(position_a),
                anchor_b: joint_slot.joint.world_anchor_b(position_b),
                axis: joint_slot.joint.axis(),
                limits: joint_slot.joint.limits(),
                rest_offset: joint_slot.joint.rest_offset(),
                rest_length: joint_slot.joint.rest_length(),
            });
        }
        result.sort_unstable_by_key(|item| self.joints[item.slot].id);
        result
    }

    fn warm_start_joints(&mut self, joints: &[SolveJoint], impulses: &mut [[f32; 3]]) {
        for (index, item) in joints.iter().enumerate() {
            if item.joint_type == JointType::Slider {
                // 行程限位每帧重新累积，避免上一帧的限位冲量在回到行程内时仍然推。
                impulses[index][2] = 0.0;
            }
            let impulse = joint_impulse_vector(item, impulses[index]);
            self.apply_solver_impulse(item.index_a, -impulse);
            self.apply_solver_impulse(item.index_b, impulse);
        }
    }

    /// 顺序冲量：平动关节约束。
    fn solve_joint_velocity(
        &mut self,
        item: &SolveJoint,
        impulse: &mut [f32; 3],
        dt: f32,
    ) {
        let inv_a = self.effective_inv_mass(item.index_a);
        let inv_b = self.effective_inv_mass(item.index_b);
        let inv_sum = inv_a + inv_b;
        if inv_sum <= 0.0 {
            return;
        }

        let mut velocity_a = self.slots[item.index_a].body.velocity();
        let mut velocity_b = self.slots[item.index_b].body.velocity();

        match item.joint_type {
            JointType::Fixed | JointType::Hinge | JointType::BallSocket => {
                let error = item.anchor_b - item.anchor_a - item.rest_offset;
                for (component, axis) in [
                    Vec3::X,
                    Vec3::Y,
                    Vec3::Z,
                ]
                .into_iter()
                .enumerate()
                {
                    let relative = velocity_b - velocity_a;
                    let vn = relative.dot(axis);
                    let bias = JOINT_BIAS * error.dot(axis) / dt;
                    let lambda = -(vn + bias) / inv_sum;
                    impulse[component] += lambda;
                    velocity_a -= axis * (lambda * inv_a);
                    velocity_b += axis * (lambda * inv_b);
                }
            }
            JointType::Distance => {
                let delta = item.anchor_b - item.anchor_a;
                let distance = delta.length();
                let normal = if distance > 1.0e-6 {
                    delta / distance
                } else {
                    Vec3::Y
                };
                let error = distance - item.rest_length;
                let vn = (velocity_b - velocity_a).dot(normal);
                let lambda = -(vn + JOINT_BIAS * error / dt) / inv_sum;
                impulse[0] += lambda;
                velocity_a -= normal * (lambda * inv_a);
                velocity_b += normal * (lambda * inv_b);
            }
            JointType::Slider => {
                let axis = item.axis;
                let (tangent, bitangent) = tangent_basis(axis);
                let delta = item.anchor_b - item.anchor_a;
                let perpendicular = delta - axis * delta.dot(axis);

                for (component, direction) in [tangent, bitangent].into_iter().enumerate() {
                    let error = perpendicular.dot(direction);
                    let vn = (velocity_b - velocity_a).dot(direction);
                    let lambda = -(vn + JOINT_BIAS * error / dt) / inv_sum;
                    impulse[component] += lambda;
                    velocity_a -= direction * (lambda * inv_a);
                    velocity_b += direction * (lambda * inv_b);
                }

                if let Some((min, max)) = item.limits {
                    let coordinate = delta.dot(axis);
                    let vn = (velocity_b - velocity_a).dot(axis);
                    if coordinate < min {
                        let error = min - coordinate;
                        let lambda = (JOINT_BIAS * error / dt - vn) / inv_sum;
                        if lambda > 0.0 {
                            let accumulated = (impulse[2] + lambda).max(0.0);
                            let applied = accumulated - impulse[2];
                            impulse[2] = accumulated;
                            velocity_a -= axis * (applied * inv_a);
                            velocity_b += axis * (applied * inv_b);
                        }
                    } else if coordinate > max {
                        let error = coordinate - max;
                        let lambda = (-JOINT_BIAS * error / dt - vn) / inv_sum;
                        if lambda < 0.0 {
                            let accumulated = (impulse[2] + lambda).min(0.0);
                            let applied = accumulated - impulse[2];
                            impulse[2] = accumulated;
                            velocity_a -= axis * (applied * inv_a);
                            velocity_b += axis * (applied * inv_b);
                        }
                    } else {
                        impulse[2] = 0.0;
                    }
                }
            }
        }

        self.slots[item.index_a].body.set_velocity(velocity_a);
        self.slots[item.index_b].body.set_velocity(velocity_b);
    }

    /// 直接位置投影（在 split impulse 之后调用）。
    fn solve_joint_position(&mut self, item: &SolveJoint) {
        let inv_a = self.effective_inv_mass(item.index_a);
        let inv_b = self.effective_inv_mass(item.index_b);
        let inv_sum = inv_a + inv_b;
        if inv_sum <= 0.0 {
            return;
        }
        let position_a = self.slots[item.index_a].body.position();
        let position_b = self.slots[item.index_b].body.position();
        let weight_a = inv_a / inv_sum;
        let weight_b = inv_b / inv_sum;
        let mut delta_a = Vec3::ZERO;
        let mut delta_b = Vec3::ZERO;

        match item.joint_type {
            JointType::Fixed | JointType::Hinge | JointType::BallSocket => {
                let error = item.anchor_b - item.anchor_a - item.rest_offset;
                let correction = clamp_correction(error * JOINT_POSITION_PERCENT);
                delta_a -= correction * weight_a;
                delta_b += correction * weight_b;
            }
            JointType::Distance => {
                let delta = item.anchor_b - item.anchor_a;
                let distance = delta.length();
                let normal = if distance > 1.0e-6 {
                    delta / distance
                } else {
                    Vec3::Y
                };
                let error = item.rest_length - distance;
                let correction = clamp_correction(normal * (error * JOINT_POSITION_PERCENT));
                delta_a -= correction * weight_a;
                delta_b += correction * weight_b;
            }
            JointType::Slider => {
                let axis = item.axis;
                let delta = item.anchor_b - item.anchor_a;
                let perpendicular = delta - axis * delta.dot(axis);
                let correction = clamp_correction(-perpendicular * JOINT_POSITION_PERCENT);
                delta_a -= correction * weight_a;
                delta_b += correction * weight_b;

                if let Some((min, max)) = item.limits {
                    let coordinate = delta.dot(axis);
                    let target = coordinate.clamp(min, max);
                    let error = target - coordinate;
                    let limit_correction =
                        clamp_correction(axis * (error * JOINT_POSITION_PERCENT));
                    delta_a -= limit_correction * weight_a;
                    delta_b += limit_correction * weight_b;
                }
            }
        }

        if inv_a > 0.0 {
            self.slots[item.index_a]
                .body
                .set_position(position_a + delta_a);
        }
        if inv_b > 0.0 {
            self.slots[item.index_b]
                .body
                .set_position(position_b + delta_b);
        }
    }

    /// 把上一帧的冲量加回速度，并初始化本帧累积量。
    fn warm_start(
        &mut self,
        manifold: &mut Manifold,
        index_a: usize,
        index_b: usize,
        cached: &CachedManifold,
    ) {
        let inv_a = self.effective_inv_mass(index_a);
        let inv_b = self.effective_inv_mass(index_b);
        if inv_a + inv_b == 0.0 {
            return;
        }
        let (tangent, bitangent) = tangent_basis(manifold.normal);
        let count = manifold.count.min(cached.count);
        for i in 0..count {
            let normal_impulse = cached.normal[i].max(0.0);
            let tangent_impulse = cached.tangent[i];
            manifold.points[i].normal_impulse = normal_impulse;
            manifold.points[i].tangent_impulse = tangent_impulse;

            let impulse = manifold.normal * normal_impulse
                + tangent * tangent_impulse[0]
                + bitangent * tangent_impulse[1];
            self.apply_solver_impulse(index_a, -impulse);
            self.apply_solver_impulse(index_b, impulse);
        }
    }

    /// 顺序冲量单轮：法向（含恢复系数）+ 双切向摩擦。
    fn solve_velocity_once(&mut self, manifold: &mut Manifold, index_a: usize, index_b: usize) {
        let inv_a = self.effective_inv_mass(index_a);
        let inv_b = self.effective_inv_mass(index_b);
        let inv_sum = inv_a + inv_b;
        if inv_sum <= 0.0 {
            return;
        }

        let mut velocity_a = self.slots[index_a].body.velocity();
        let mut velocity_b = self.slots[index_b].body.velocity();
        let normal = manifold.normal;
        let friction = manifold.friction;
        let (tangent, bitangent) = tangent_basis(normal);

        for point in manifold.points_mut() {
            // ---- 法向 ----
            let relative = velocity_b - velocity_a;
            let vn = relative.dot(normal);
            // 穿透修正完全交给 split impulse（伪速度），
            // 这里只处理真实速度，避免把位置修正能量变成弹跳。
            let lambda = -(vn - point.velocity_bias) / inv_sum;
            let new_impulse = (point.normal_impulse + lambda).max(0.0);
            let delta = new_impulse - point.normal_impulse;
            point.normal_impulse = new_impulse;

            velocity_a -= normal * (delta * inv_a);
            velocity_b += normal * (delta * inv_b);

            // ---- 摩擦（库仑锥，逐轴） ----
            let max_friction = friction * point.normal_impulse;
            if max_friction <= 0.0 {
                continue;
            }
            for (axis, direction) in [tangent, bitangent].into_iter().enumerate() {
                let vt = (velocity_b - velocity_a).dot(direction);
                let lambda_t = -vt / inv_sum;
                let new_t =
                    (point.tangent_impulse[axis] + lambda_t).clamp(-max_friction, max_friction);
                let delta_t = new_t - point.tangent_impulse[axis];
                point.tangent_impulse[axis] = new_t;

                velocity_a -= direction * (delta_t * inv_a);
                velocity_b += direction * (delta_t * inv_b);
            }
        }

        self.slots[index_a].body.set_velocity(velocity_a);
        self.slots[index_b].body.set_velocity(velocity_b);
    }

    /// 分离冲量位置求解：对伪速度做一遍法向约束，
    /// 目标相对速度 = β · 剩余穿透 / dt。
    fn solve_position(
        &mut self,
        manifold: &mut Manifold,
        index_a: usize,
        index_b: usize,
        dt: f32,
    ) {
        let inv_a = self.effective_inv_mass(index_a);
        let inv_b = self.effective_inv_mass(index_b);
        let inv_sum = inv_a + inv_b;
        if inv_sum <= 0.0 {
            return;
        }

        let depth = manifold
            .points()
            .iter()
            .map(|point| point.penetration)
            .fold(0.0f32, f32::max);
        let correction = ((depth - PENETRATION_SLOP).max(0.0) * POSITION_PERCENT)
            .min(MAX_POSITION_CORRECTION);
        if correction <= 0.0 {
            return;
        }
        let target_velocity = correction / dt;

        let relative =
            self.slots[index_b].pseudo_velocity - self.slots[index_a].pseudo_velocity;
        let vn = relative.dot(manifold.normal);
        let lambda = (target_velocity - vn) / inv_sum;
        // 每个流形每帧只维护一个位置冲量（多点共享同一深度）。
        let point = &mut manifold.points[0];
        let new_impulse = (point.position_impulse + lambda).max(0.0);
        let delta = new_impulse - point.position_impulse;
        point.position_impulse = new_impulse;

        let impulse = manifold.normal * delta;
        if inv_a > 0.0 {
            self.slots[index_a].pseudo_velocity -= impulse * inv_a;
        }
        if inv_b > 0.0 {
            self.slots[index_b].pseudo_velocity += impulse * inv_b;
        }
    }

    // ========== 查询 ==========

    /// 射线检测。`direction` 必须已归一化。
    pub fn raycast(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<RaycastHit> {
        let mut closest: Option<RaycastHit> = None;
        let mut closest_distance = max_distance;

        for slot in &self.slots {
            if !slot.active {
                continue;
            }
            let center = slot.body.position() + slot.collider.offset();
            let hit = match slot.collider.shape() {
                crate::ColliderShape::Sphere(radius) => {
                    ray_sphere(origin, direction, center, *radius)
                }
                crate::ColliderShape::Box(half) => {
                    ray_box(origin, direction, center - *half, center + *half)
                }
                crate::ColliderShape::Plane { normal, distance } => {
                    ray_plane(origin, direction, *normal, *distance)
                }
                crate::ColliderShape::Capsule { radius, height } => {
                    ray_capsule(origin, direction, center, *radius, height * 0.5)
                }
                _ => None,
            };
            if let Some((distance, normal)) = hit {
                if distance < closest_distance {
                    closest_distance = distance;
                    closest = Some(RaycastHit {
                        distance,
                        point: origin + direction * distance,
                        normal,
                        body: slot.id,
                    });
                }
            }
        }
        closest
    }
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

/// 射线检测结果
#[derive(Debug, Clone)]
pub struct RaycastHit {
    pub distance: f32,
    pub point: Vec3,
    pub normal: Vec3,
    /// 命中的刚体 ID。
    pub body: BodyId,
}

fn cached_impulses(manifold: &Manifold) -> CachedManifold {
    let mut cached = CachedManifold {
        count: manifold.count,
        ..Default::default()
    };
    for (i, point) in manifold.points().iter().enumerate() {
        cached.normal[i] = point.normal_impulse;
        cached.tangent[i] = point.tangent_impulse;
    }
    cached
}

fn joint_impulse_vector(item: &SolveJoint, impulse: [f32; 3]) -> Vec3 {
    match item.joint_type {
        JointType::Fixed | JointType::Hinge | JointType::BallSocket => {
            Vec3::new(impulse[0], impulse[1], impulse[2])
        }
        JointType::Distance => {
            let delta = item.anchor_b - item.anchor_a;
            let length = delta.length();
            let normal = if length > 1.0e-6 { delta / length } else { Vec3::Y };
            normal * impulse[0]
        }
        JointType::Slider => {
            let (tangent, bitangent) = tangent_basis(item.axis);
            tangent * impulse[0] + bitangent * impulse[1] + item.axis * impulse[2]
        }
    }
}

fn joint_impulse_length(item: &SolveJoint, impulse: [f32; 3]) -> f32 {
    joint_impulse_vector(item, impulse).length()
}

fn clamp_correction(correction: Vec3) -> Vec3 {
    let length = correction.length();
    if length > JOINT_MAX_CORRECTION {
        correction * (JOINT_MAX_CORRECTION / length)
    } else {
        correction
    }
}

/// 由法线构造确定性切空间。
fn tangent_basis(normal: Vec3) -> (Vec3, Vec3) {
    let reference = if normal.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    let tangent = normal.cross(reference).normalize_or_zero();
    let bitangent = normal.cross(tangent);
    (tangent, bitangent)
}

fn ray_sphere(origin: Vec3, direction: Vec3, center: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    let oc = origin - center;
    let b = oc.dot(direction);
    let c = oc.length_squared() - radius * radius;
    let discriminant = b * b - c;
    if discriminant < 0.0 {
        return None;
    }
    let sqrt = discriminant.sqrt();
    let mut t = -b - sqrt;
    if t < 0.0 {
        t = -b + sqrt;
    }
    if t < 0.0 {
        return None;
    }
    let point = origin + direction * t;
    Some((t, (point - center) / radius))
}

fn ray_box(origin: Vec3, direction: Vec3, min: Vec3, max: Vec3) -> Option<(f32, Vec3)> {
    let mut t_min = 0.0f32;
    let mut t_max = f32::INFINITY;
    let mut hit_axis = 0usize;
    let mut hit_sign = -1.0f32;

    for axis in 0..3 {
        let o = origin[axis];
        let d = direction[axis];
        if d.abs() < 1.0e-8 {
            if o < min[axis] || o > max[axis] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / d;
        let mut t1 = (min[axis] - o) * inv;
        let mut t2 = (max[axis] - o) * inv;
        let mut sign = -1.0;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
            sign = 1.0;
        }
        if t1 > t_min {
            t_min = t1;
            hit_axis = axis;
            hit_sign = sign;
        }
        t_max = t_max.min(t2);
        if t_min > t_max {
            return None;
        }
    }

    let mut normal = Vec3::ZERO;
    normal[hit_axis] = hit_sign;
    Some((t_min, normal))
}

fn ray_capsule(
    origin: Vec3,
    direction: Vec3,
    center: Vec3,
    radius: f32,
    half_height: f32,
) -> Option<(f32, Vec3)> {
    let mut best: Option<(f32, Vec3)> = None;

    // 圆柱段：只解 x/z 平面上的圆，再检查 y 是否落在段内。
    let ox = origin.x - center.x;
    let oz = origin.z - center.z;
    let a = direction.x * direction.x + direction.z * direction.z;
    if a > 1.0e-9 {
        let b = 2.0 * (ox * direction.x + oz * direction.z);
        let c = ox * ox + oz * oz - radius * radius;
        let discriminant = b * b - 4.0 * a * c;
        if discriminant >= 0.0 {
            let sqrt = discriminant.sqrt();
            for t in [(-b - sqrt) / (2.0 * a), (-b + sqrt) / (2.0 * a)] {
                if t < 0.0 {
                    continue;
                }
                let y = origin.y + direction.y * t;
                if y >= center.y - half_height && y <= center.y + half_height {
                    let point = origin + direction * t;
                    let normal = Vec3::new(point.x - center.x, 0.0, point.z - center.z) / radius;
                    best = Some((t, normal));
                    break;
                }
            }
        }
    }

    // 两个端球（只接受对应半球）。
    for (cap_center, top) in [
        (center + Vec3::Y * half_height, true),
        (center - Vec3::Y * half_height, false),
    ] {
        if let Some((t, normal)) = ray_sphere(origin, direction, cap_center, radius) {
            let point = origin + direction * t;
            let in_hemisphere = if top {
                point.y >= cap_center.y
            } else {
                point.y <= cap_center.y
            };
            if in_hemisphere && best.map_or(true, |(current, _)| t < current) {
                best = Some((t, normal));
            }
        }
    }

    best
}

fn ray_plane(origin: Vec3, direction: Vec3, normal: Vec3, distance: f32) -> Option<(f32, Vec3)> {
    let length = normal.length();
    if length < 1.0e-6 {
        return None;
    }
    let normal = normal / length;
    let denominator = normal.dot(direction);
    if denominator.abs() < 1.0e-8 {
        return None;
    }
    let t = (distance / length - normal.dot(origin)) / denominator;
    if t < 0.0 {
        return None;
    }
    Some((t, normal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tangent_basis_is_orthonormal() {
        for normal in [Vec3::Y, Vec3::X, Vec3::new(1.0, 2.0, 3.0).normalize()] {
            let (t, b) = tangent_basis(normal);
            assert!((t.length() - 1.0).abs() < 1.0e-5);
            assert!((b.length() - 1.0).abs() < 1.0e-5);
            assert!(t.dot(normal).abs() < 1.0e-5);
            assert!(b.dot(normal).abs() < 1.0e-5);
            assert!(t.dot(b).abs() < 1.0e-5);
        }
    }

    #[test]
    fn ray_box_hits_near_face() {
        let hit = ray_box(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::NEG_Y,
            Vec3::splat(-0.5),
            Vec3::splat(0.5),
        )
        .expect("ray should hit box");
        assert!((hit.0 - 4.5).abs() < 1.0e-5);
        assert!((hit.1 - Vec3::Y).length() < 1.0e-5);
    }
}
