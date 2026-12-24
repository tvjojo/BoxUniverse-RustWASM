//! 胶囊角色控制器（P2-C6）。
//!
//! 受控子集：角色是一个 **Y 轴胶囊**，通过"扫掠 + 碰撞滑动 + 台阶抬升 + 贴地"
//! 在静态/动态碰撞体上移动。角色不参与刚体求解，不会推动动态物体；它把世界
//! 里的非触发器碰撞体都当成障碍物。这是常见角色控制器的取舍（角色是运动学体）。
//!
//! 支持：
//! - 水平扫掠、沿墙滑动；
//! - 可走斜坡（默认最大 50°）；
//! - 台阶抬升（默认 0.35m）；
//! - 重力、跳跃、地面吸附；
//! - 胶囊 vs 盒/球/平面/胶囊（圆柱暂不支持）。
//!
//! 台阶抬升只对盒体和球/胶囊的 AABB 顶面生效。

use crate::capsule::{self, CapsuleShape};
use crate::physics_world::WorldCollider;
use crate::{ColliderShape, PhysicsWorld};
use glam::Vec3;

/// 一次角色移动的结果（用于调试和 WASM 状态上报）。
#[derive(Debug, Clone, Copy, Default)]
pub struct CharacterMoveResult {
    /// 本帧实际位移。
    pub translation: Vec3,
    pub grounded: bool,
    pub ground_normal: Vec3,
    /// 参与滑动的扫掠命中次数。
    pub hits: u32,
    /// 本帧抬升的台阶数量。
    pub stepped_up: u32,
    pub hit_ceiling: bool,
}

impl CharacterMoveResult {
    pub fn landed(&self) -> bool {
        self.grounded
    }
}

/// 胶囊角色控制器。
#[derive(Debug, Clone)]
pub struct CharacterController {
    radius: f32,
    /// 中间圆柱段长度。
    height: f32,
    /// 胶囊中心（世界坐标）。
    position: Vec3,
    velocity: Vec3,
    grounded: bool,
    ground_normal: Vec3,
    gravity: f32,
    max_slope_cos: f32,
    step_height: f32,
    snap_distance: f32,
    skin: f32,
    /// 站在地面时向下的"吸附速度"，避免平地行走时反复离地。
    stick_speed: f32,
}

#[derive(Debug, Clone, Copy)]
struct SweepHit {
    toi: f32,
    normal: Vec3,
    /// 非平面碰撞体的 AABB 顶面，可用于台阶判断。
    top_y: Option<f32>,
    body_id: u64,
}

impl CharacterController {
    /// `radius` 为胶囊半径，`height` 为中间圆柱段长度。
    pub fn new(radius: f32, height: f32) -> Self {
        let radius = radius.max(0.05);
        let height = height.max(0.0);
        Self {
            radius,
            height,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            grounded: false,
            ground_normal: Vec3::Y,
            gravity: 9.81,
            max_slope_cos: 50.0f32.to_radians().cos(),
            step_height: 0.35,
            snap_distance: 0.25,
            skin: 0.01,
            stick_speed: 2.0,
        }
    }

    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// 中间圆柱段长度（总高度 = height + 2 * radius）。
    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }

    /// 设置胶囊中心的位置。
    pub fn set_position(&mut self, position: Vec3) {
        self.position = position;
        self.velocity = Vec3::ZERO;
        self.grounded = false;
    }

    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }

    pub fn set_velocity(&mut self, velocity: Vec3) {
        self.velocity = velocity;
    }

    pub fn is_grounded(&self) -> bool {
        self.grounded
    }

    pub fn ground_normal(&self) -> Vec3 {
        self.ground_normal
    }

    pub fn set_gravity(&mut self, gravity: f32) {
        self.gravity = gravity.max(0.0);
    }

    /// 最大可走斜坡角度（度）。超过该角度的面会被当成墙。
    pub fn set_max_slope_angle(&mut self, degrees: f32) {
        self.max_slope_cos = degrees.clamp(0.0, 89.0).to_radians().cos();
    }

    pub fn step_height(&self) -> f32 {
        self.step_height
    }

    pub fn set_step_height(&mut self, height: f32) {
        self.step_height = height.max(0.0);
    }

    pub fn set_snap_distance(&mut self, distance: f32) {
        self.snap_distance = distance.max(0.0);
    }

    /// 地面贴合/台阶检测使用的安全边距。
    pub fn set_skin(&mut self, skin: f32) {
        self.skin = skin.clamp(1.0e-4, 0.1);
    }

    /// 起跳。只有在地面上才生效。
    pub fn jump(&mut self, speed: f32) -> bool {
        if self.grounded && speed > 0.0 {
            self.velocity.y = speed;
            self.grounded = false;
            true
        } else {
            false
        }
    }

    /// 以 `wish_velocity`（m/s，水平分量 + 可选跳跃速度）移动一帧。
    ///
    /// `wish_velocity.y > 0` 且当前在地面时视为起跳；空中忽略 y 方向输入，
    /// 由控制器内部重力接管。
    pub fn move_character(
        &mut self,
        world: &PhysicsWorld,
        wish_velocity: Vec3,
        dt: f32,
    ) -> CharacterMoveResult {
        let mut result = CharacterMoveResult::default();
        if !(dt > 0.0) || !dt.is_finite() {
            result.grounded = self.grounded;
            result.ground_normal = self.ground_normal;
            return result;
        }
        let dt = dt.min(0.1);
        let start = self.position;

        // 垂直速度：地面吸附 / 起跳 / 空中重力。
        if self.grounded {
            if wish_velocity.y > 0.0 {
                self.velocity.y = wish_velocity.y;
                self.grounded = false;
            } else {
                self.velocity.y = -self.stick_speed;
            }
        } else {
            self.velocity.y -= self.gravity * dt;
        }

        self.grounded = false;
        self.ground_normal = Vec3::Y;

        // ---- 水平：扫掠 + 滑动 + 台阶 ----
        let mut horizontal = Vec3::new(wish_velocity.x, 0.0, wish_velocity.z) * dt;
        for _ in 0..6 {
            if horizontal.length_squared() <= 1.0e-12 {
                break;
            }
            let Some(hit) = self.sweep(world, horizontal) else {
                self.position += horizontal;
                break;
            };
            result.hits += 1;

            let travel = horizontal.length();
            let stop = (hit.toi - self.skin / travel.max(1.0e-6)).max(0.0);
            self.position += horizontal * stop;
            let mut remaining = horizontal * (1.0 - hit.toi);

            // 撞到近似竖直的面：尝试抬腿上台阶。
            let wall = hit.normal.y < self.max_slope_cos;
            if wall && assert_horizontal(hit.normal) {
                if let Some(lifted) = self.try_step_up(world, &hit) {
                    self.position = lifted;
                    result.stepped_up += 1;
                    // 抬升后保留剩余水平位移继续扫掠。
                    horizontal = remaining;
                    continue;
                }
            }

            // 沿表面滑动。
            let into = remaining.dot(hit.normal);
            if into < 0.0 {
                remaining -= hit.normal * into;
            }
            horizontal = remaining;
        }

        // ---- 垂直 ----
        let vertical = Vec3::new(0.0, self.velocity.y * dt, 0.0);
        if vertical.length_squared() > 1.0e-12 {
            if let Some(hit) = self.sweep(world, vertical) {
                let travel = vertical.length();
                let stop = (hit.toi - self.skin / travel.max(1.0e-6)).max(0.0);
                self.position += vertical * stop;
                result.hits += 1;
                if hit.normal.y > 0.5 && self.velocity.y < 0.0 {
                    self.grounded = true;
                    self.ground_normal = hit.normal;
                    self.velocity.y = 0.0;
                } else if hit.normal.y < -0.5 && self.velocity.y > 0.0 {
                    self.velocity.y = 0.0;
                    result.hit_ceiling = true;
                } else {
                    self.velocity.y = 0.0;
                }
            } else {
                self.position += vertical;
            }
        }

        // ---- 地面吸附 ----
        if !self.grounded && self.velocity.y <= 0.0 && self.snap_distance > 0.0 {
            let down = Vec3::new(0.0, -self.snap_distance, 0.0);
            if let Some(hit) = self.sweep(world, down) {
                if hit.normal.y >= self.max_slope_cos {
                    let travel = down.length();
                    let stop = (hit.toi - self.skin / travel.max(1.0e-6)).max(0.0);
                    self.position += down * stop;
                    self.grounded = true;
                    self.ground_normal = hit.normal;
                    self.velocity.y = 0.0;
                }
            }
        }

        if self.grounded && self.velocity.y < 0.0 {
            self.velocity.y = 0.0;
        }
        self.velocity.x = wish_velocity.x;
        self.velocity.z = wish_velocity.z;

        result.translation = self.position - start;
        result.grounded = self.grounded;
        result.ground_normal = self.ground_normal;
        result
    }

    /// 胶囊当前占据的世界空间 AABB（用于调试和可视化）。
    pub fn aabb(&self) -> (Vec3, Vec3) {
        let half = Vec3::new(
            self.radius,
            self.height * 0.5 + self.radius,
            self.radius,
        );
        (self.position - half, self.position + half)
    }

    fn capsule_at(&self, center: Vec3) -> CapsuleShape {
        CapsuleShape::new(center, self.height, self.radius)
    }

    fn try_step_up(&self, world: &PhysicsWorld, hit: &SweepHit) -> Option<Vec3> {
        let top = hit.top_y?;
        let feet = self.position.y - self.height * 0.5 - self.radius;
        let rise = top - feet;
        if rise <= 1.0e-3 || rise > self.step_height + 1.0e-4 {
            return None;
        }
        let lifted = self.position + Vec3::Y * (rise + self.skin);
        // 抬升点不能与任何东西重叠（包括天花板）。
        if self.overlaps(world, lifted, hit.body_id) {
            return None;
        }
        Some(lifted)
    }

    fn overlaps(&self, world: &PhysicsWorld, center: Vec3, ignore: u64) -> bool {
        let capsule = self.capsule_at(center);
        for entry in world.collider_shapes() {
            if entry.id == ignore || entry.collider.is_trigger() {
                continue;
            }
            if overlap_depth(&capsule, &entry) > 1.0e-5 {
                return true;
            }
        }
        false
    }

    /// 沿 `displacement` 扫掠胶囊，返回最早命中（含静止接触）。
    fn sweep(&self, world: &PhysicsWorld, displacement: Vec3) -> Option<SweepHit> {
        let length = displacement.length();
        if length < 1.0e-8 {
            return None;
        }
        let capsule = self.capsule_at(self.position);
        let mut best: Option<SweepHit> = None;

        for entry in world.collider_shapes() {
            if entry.collider.is_trigger() {
                continue;
            }
            let (toi, normal, top_y) = match entry.collider.shape() {
                ColliderShape::Box(half) => {
                    let expanded = Vec3::new(
                        half.x + self.radius,
                        half.y + self.height * 0.5 + self.radius,
                        half.z + self.radius,
                    );
                    match ray_aabb_toi(
                        self.position,
                        displacement,
                        entry.center - expanded,
                        entry.center + expanded,
                    ) {
                        Some((t, normal)) => (t, normal, Some(entry.center.y + half.y)),
                        None => continue,
                    }
                }
                ColliderShape::Plane { normal, distance } => {
                    let length = normal.length();
                    if length < 1.0e-6 {
                        continue;
                    }
                    let normal = *normal / length;
                    let distance = *distance / length;
                    let (a, b) = capsule.segment();
                    let min_distance = (normal.dot(a) - distance).min(normal.dot(b) - distance);
                    let gap = min_distance - self.radius;
                    let approach = normal.dot(displacement);
                    if gap <= 0.0 {
                        (0.0, normal, None)
                    } else if approach >= -1.0e-8 {
                        continue;
                    } else {
                        let t = -gap / approach;
                        if !(0.0..=1.0).contains(&t) {
                            continue;
                        }
                        (t, normal, None)
                    }
                }
                ColliderShape::Sphere(radius) => {
                    match sweep_capsule_sphere(
                        capsule,
                        displacement,
                        entry.center,
                        *radius,
                    ) {
                        Some((t, normal)) => (t, normal, Some(entry.center.y + radius)),
                        None => continue,
                    }
                }
                ColliderShape::Capsule { radius, height } => {
                    let obstacle = CapsuleShape::new(entry.center, *height, *radius);
                    match sweep_capsule_capsule(capsule, displacement, obstacle) {
                        Some((t, normal)) => {
                            let top = entry.center.y + height * 0.5 + radius;
                            (t, normal, Some(top))
                        }
                        None => continue,
                    }
                }
                ColliderShape::Cylinder { .. } => continue,
            };

            // 只接受"正在靠近"的接触，否则沿地面水平扫掠会被已在脚下的面卡住。
            if displacement.dot(normal) >= -1.0e-8 {
                continue;
            }
            let hit = SweepHit {
                toi,
                normal,
                top_y,
                body_id: entry.id,
            };
            if best
                .as_ref()
                .map_or(true, |current| hit.toi < current.toi)
            {
                best = Some(hit);
            }
        }

        best
    }
}

fn assert_horizontal(normal: Vec3) -> bool {
    normal.y.abs() < 0.5
}

fn overlap_depth(capsule: &CapsuleShape, entry: &WorldCollider<'_>) -> f32 {
    match entry.collider.shape() {
        ColliderShape::Sphere(radius) => {
            capsule::capsule_vs_sphere(*capsule, entry.center, *radius)
                .map(|(_, _, depth)| depth)
                .unwrap_or(0.0)
        }
        ColliderShape::Box(half) => capsule::capsule_vs_box(*capsule, entry.center, *half)
            .map(|(_, _, depth)| depth)
            .unwrap_or(0.0),
        ColliderShape::Plane { normal, distance } => {
            let length = normal.length();
            if length < 1.0e-6 {
                return 0.0;
            }
            capsule::capsule_vs_plane(*capsule, *normal / length, *distance / length)
                .map(|(_, _, depth)| depth)
                .unwrap_or(0.0)
        }
        ColliderShape::Capsule { radius, height } => {
            let other = CapsuleShape::new(entry.center, *height, *radius);
            capsule::capsule_vs_capsule(*capsule, other)
                .map(|(_, _, depth)| depth)
                .unwrap_or(0.0)
        }
        ColliderShape::Cylinder { .. } => 0.0,
    }
}

/// 射线（从胶囊中心）与 AABB 的 TOI，返回进入面的法线。
fn ray_aabb_toi(origin: Vec3, displacement: Vec3, min: Vec3, max: Vec3) -> Option<(f32, Vec3)> {
    // 起点已在扩展盒内：用最近的面作为推出法线。
    if origin.x >= min.x
        && origin.x <= max.x
        && origin.y >= min.y
        && origin.y <= max.y
        && origin.z >= min.z
        && origin.z <= max.z
    {
        let center = (min + max) * 0.5;
        let half = (max - min) * 0.5;
        let local = origin - center;
        let face = half - local.abs();
        let axis = if face.x <= face.y && face.x <= face.z {
            0
        } else if face.y <= face.z {
            1
        } else {
            2
        };
        let mut normal = Vec3::ZERO;
        normal[axis] = if local[axis] >= 0.0 { 1.0 } else { -1.0 };
        return Some((0.0, normal));
    }

    let mut t_min = 0.0f32;
    let mut t_max = f32::INFINITY;
    let mut hit_axis = 0usize;
    let mut hit_sign = -1.0f32;

    for axis in 0..3 {
        let o = origin[axis];
        let d = displacement[axis];
        if d.abs() < 1.0e-9 {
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

    if t_max < 0.0 || t_min > 1.0 {
        return None;
    }
    let mut normal = Vec3::ZERO;
    normal[hit_axis] = hit_sign;
    Some((t_min.max(0.0), normal))
}

/// 保守推进：胶囊 vs 球。
fn sweep_capsule_sphere(
    capsule: CapsuleShape,
    displacement: Vec3,
    sphere_center: Vec3,
    sphere_radius: f32,
) -> Option<(f32, Vec3)> {
    let speed = displacement.length();
    if speed < 1.0e-9 {
        return None;
    }
    let radius = capsule.radius + sphere_radius;
    let mut t = 0.0f32;
    for _ in 0..24 {
        let center = capsule.center + displacement * t;
        let cap = CapsuleShape::new(center, capsule.half_height * 2.0, capsule.radius);
        let (a, b) = cap.segment();
        let closest = capsule::closest_point_on_segment(sphere_center, a, b);
        let offset = closest - sphere_center;
        let distance = offset.length();
        let gap = distance - radius;
        if gap <= 1.0e-5 {
            let normal = if distance > 1.0e-6 {
                offset / distance
            } else {
                Vec3::Y
            };
            return Some((t, normal));
        }
        t += gap / speed;
        if t > 1.0 {
            return None;
        }
    }
    None
}

/// 保守推进：胶囊 vs 胶囊。
fn sweep_capsule_capsule(
    capsule: CapsuleShape,
    displacement: Vec3,
    obstacle: CapsuleShape,
) -> Option<(f32, Vec3)> {
    let speed = displacement.length();
    if speed < 1.0e-9 {
        return None;
    }
    let radius = capsule.radius + obstacle.radius;
    let (o0, o1) = obstacle.segment();
    let mut t = 0.0f32;
    for _ in 0..24 {
        let cap = CapsuleShape::new(
            capsule.center + displacement * t,
            capsule.half_height * 2.0,
            capsule.radius,
        );
        let (a0, a1) = cap.segment();
        let (pa, pb) = capsule::closest_points_between_segments(a0, a1, o0, o1);
        let delta = pb - pa;
        let distance = delta.length();
        let gap = distance - radius;
        if gap <= 1.0e-5 {
            let normal = if distance > 1.0e-6 {
                delta / distance
            } else {
                Vec3::Y
            };
            return Some((t, normal));
        }
        t += gap / speed;
        if t > 1.0 {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RigidBody;
    use crate::Collider;

    fn world_with_ground() -> PhysicsWorld {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -9.81, 0.0);
        let mut ground = RigidBody::static_body();
        ground.set_position(Vec3::new(0.0, -0.5, 0.0));
        world.add_body(ground, Collider::cuboid(30.0, 0.5, 30.0));
        world
    }

    fn step_controller(
        controller: &mut CharacterController,
        world: &PhysicsWorld,
        wish: Vec3,
        frames: usize,
    ) -> CharacterMoveResult {
        let mut result = CharacterMoveResult::default();
        for _ in 0..frames {
            result = controller.move_character(world, wish, 1.0 / 60.0);
        }
        result
    }

    #[test]
    fn falls_and_lands_on_ground() {
        let world = world_with_ground();
        let mut controller = CharacterController::new(0.3, 0.8);
        controller.set_position(Vec3::new(0.0, 2.0, 0.0));
        let result = step_controller(&mut controller, &world, Vec3::ZERO, 90);
        assert!(result.grounded);
        // 胶囊最低点应在 y≈0。
        let feet = controller.position().y - controller.height() * 0.5 - controller.radius();
        assert!(feet.abs() < 0.03, "feet {feet}");
    }

    #[test]
    fn walks_up_a_staircase() {
        let mut world = world_with_ground();
        for i in 0..6 {
            let height = 0.25 * (i + 1) as f32;
            let mut step = RigidBody::static_body();
            step.set_position(Vec3::new(-2.0 + i as f32 * 0.7, height * 0.5, 0.0));
            world.add_body(step, Collider::cuboid(0.35, height * 0.5, 1.0));
        }

        let mut controller = CharacterController::new(0.28, 0.7);
        controller.set_position(Vec3::new(-3.0, 0.28 + 0.35 + 0.05, 0.0));
        step_controller(&mut controller, &world, Vec3::ZERO, 30);
        let result = step_controller(&mut controller, &world, Vec3::new(1.6, 0.0, 0.0), 180);

        assert!(controller.position().x > 1.2, "x {}", controller.position().x);
        assert!(controller.position().y > 1.2, "y {}", controller.position().y);
        assert!(result.grounded);
    }

    #[test]
    fn walks_up_a_slope() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -9.81, 0.0);
        // 20° 斜面，过 (0, 0, 0)，法线朝上偏 -x。
        let angle = 20.0f32.to_radians();
        let normal = Vec3::new(-angle.sin(), angle.cos(), 0.0);
        let mut ground = RigidBody::static_body();
        ground.set_position(Vec3::ZERO);
        world.add_body(ground, Collider::plane(normal, 0.0));

        let mut controller = CharacterController::new(0.3, 0.8);
        controller.set_position(Vec3::new(0.0, 1.2, 0.0));
        step_controller(&mut controller, &world, Vec3::ZERO, 40);
        let before = controller.position();
        let result = step_controller(&mut controller, &world, Vec3::new(1.2, 0.0, 0.0), 120);
        let after = controller.position();
        assert!(after.x > before.x + 0.5, "x before {} after {}", before.x, after.x);
        assert!(after.y > before.y + 0.1, "y before {} after {}", before.y, after.y);
        assert!(result.grounded);
    }

    #[test]
    fn wall_blocks_horizontal_motion() {
        let mut world = world_with_ground();
        let mut wall = RigidBody::static_body();
        wall.set_position(Vec3::new(2.0, 1.0, 0.0));
        world.add_body(wall, Collider::cuboid(0.2, 1.0, 3.0));

        let mut controller = CharacterController::new(0.3, 0.8);
        controller.set_position(Vec3::new(0.0, 0.65, 0.0));
        step_controller(&mut controller, &world, Vec3::ZERO, 20);
        step_controller(&mut controller, &world, Vec3::new(3.0, 0.0, 0.0), 120);
        assert!(controller.position().x < 1.9, "x {}", controller.position().x);
    }

    #[test]
    fn jump_leaves_and_returns_to_ground() {
        let world = world_with_ground();
        let mut controller = CharacterController::new(0.3, 0.8);
        controller.set_position(Vec3::new(0.0, 0.65, 0.0));
        step_controller(&mut controller, &world, Vec3::ZERO, 30);
        assert!(controller.is_grounded());
        assert!(controller.jump(4.5));
        let mut peak = 0.0f32;
        for _ in 0..180 {
            controller.move_character(&world, Vec3::ZERO, 1.0 / 60.0);
            peak = peak.max(controller.position().y);
        }
        assert!(peak > 1.0, "peak {peak}");
        assert!(controller.is_grounded());
    }
}
