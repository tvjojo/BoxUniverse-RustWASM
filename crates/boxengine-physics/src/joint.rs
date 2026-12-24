//! 关节约束（P2-C8）。
//!
//! v1 的刚体只有线速度（盒体不旋转，见 `physics_world`），因此关节求解的是
//! **平动自由度**：
//!
//! | 类型 | 约束 |
//! |---|---|
//! | `Fixed` | 保持创建时的相对位置；也可用 `fixed_at` 把两个锚点钉在一起 |
//! | `Hinge` | 两个锚点重合；轴仅保存给后续角动力学使用 |
//! | `Slider` | 只允许沿轴移动，另两轴锁定，可设置轴上的行程限制 |
//! | `BallSocket` | 两个锚点重合（v1 不模拟转动自由度，因此表现为平移锁定） |
//! | `Distance` | 保持两个锚点/中心之间的距离（用于摆锤） |
//!
//! 这是刻意取舍：先让角色、堆叠、关节在**无角动力学**的受控子集上稳定，
//! 角自由度和 OBB 旋转在后续版本补充。文档和 demo 都会明确这一边界。

use glam::Vec3;

/// 关节 ID。
pub type JointId = u64;

/// 关节类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JointType {
    /// 固定关节
    Fixed,
    /// 铰链关节（v1：锚点约束；轴保留）
    Hinge,
    /// 滑动关节
    Slider,
    /// 球窝关节（v1：锚点约束）
    BallSocket,
    /// 距离关节（摆锤/链条）
    Distance,
}

/// 关节。
#[derive(Debug, Clone)]
pub struct Joint {
    joint_type: JointType,
    body_a: u64,
    body_b: u64,
    /// 创建时传入的世界坐标锚点；`add_joint` 后转换为相对刚体的局部偏移。
    anchor_a: Vec3,
    anchor_b: Vec3,
    /// 滑动/铰链轴（世界坐标，已归一化）。
    axis: Vec3,
    limits: Option<(f32, f32)>,
    breaking_force: Option<f32>,
    /// 构造时是否提供了显式世界锚点。
    anchored: bool,
    /// Fixed 的初始相对位移（B - A）。
    rest_offset: Vec3,
    /// Distance 的静止长度。
    rest_length: f32,
    enabled: bool,
    /// 最近一次求解的约束反力（N），供调试/断裂判断。
    reaction_force: f32,
}

impl Joint {
    fn base(joint_type: JointType, body_a: u64, body_b: u64) -> Self {
        Self {
            joint_type,
            body_a,
            body_b,
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            axis: Vec3::Y,
            limits: None,
            breaking_force: None,
            anchored: false,
            rest_offset: Vec3::ZERO,
            rest_length: 0.0,
            enabled: true,
            reaction_force: 0.0,
        }
    }

    /// 保持创建时相对位置的固定关节。
    pub fn fixed(body_a: u64, body_b: u64) -> Self {
        Self::base(JointType::Fixed, body_a, body_b)
    }

    /// 把两个刚体的锚点钉在一起（世界坐标 `anchor`）。
    pub fn fixed_at(body_a: u64, body_b: u64, anchor: Vec3) -> Self {
        let mut joint = Self::base(JointType::Fixed, body_a, body_b);
        joint.anchor_a = anchor;
        joint.anchor_b = anchor;
        joint.anchored = true;
        joint
    }

    /// 铰链关节。
    pub fn hinge(body_a: u64, body_b: u64, anchor: Vec3, axis: Vec3) -> Self {
        let mut joint = Self::base(JointType::Hinge, body_a, body_b);
        joint.anchor_a = anchor;
        joint.anchor_b = anchor;
        joint.axis = normalized_axis(axis);
        joint.anchored = true;
        joint
    }

    /// 滑动关节。
    pub fn slider(body_a: u64, body_b: u64, anchor: Vec3, axis: Vec3) -> Self {
        let mut joint = Self::base(JointType::Slider, body_a, body_b);
        joint.anchor_a = anchor;
        joint.anchor_b = anchor;
        joint.axis = normalized_axis(axis);
        joint.anchored = true;
        joint
    }

    /// 球窝关节。
    pub fn ball_socket(body_a: u64, body_b: u64, anchor: Vec3) -> Self {
        let mut joint = Self::base(JointType::BallSocket, body_a, body_b);
        joint.anchor_a = anchor;
        joint.anchor_b = anchor;
        joint.anchored = true;
        joint
    }

    /// 距离关节：保持创建时两个刚体中心之间的距离。
    pub fn distance(body_a: u64, body_b: u64) -> Self {
        Self::base(JointType::Distance, body_a, body_b)
    }

    pub fn joint_type(&self) -> JointType {
        self.joint_type
    }

    pub fn body_a(&self) -> u64 {
        self.body_a
    }

    pub fn body_b(&self) -> u64 {
        self.body_b
    }

    pub fn axis(&self) -> Vec3 {
        self.axis
    }

    pub fn set_limits(&mut self, min: f32, max: f32) {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        self.limits = Some((min, max));
    }

    pub fn clear_limits(&mut self) {
        self.limits = None;
    }

    pub fn limits(&self) -> Option<(f32, f32)> {
        self.limits
    }

    pub fn set_breaking_force(&mut self, force: f32) {
        self.breaking_force = Some(force.max(0.0));
    }

    pub fn breaking_force(&self) -> Option<f32> {
        self.breaking_force
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn reaction_force(&self) -> f32 {
        self.reaction_force
    }

    /// 局部锚点 A（`add_joint` 后有效）。
    pub fn local_anchor_a(&self) -> Vec3 {
        self.anchor_a
    }

    /// 局部锚点 B（`add_joint` 后有效）。
    pub fn local_anchor_b(&self) -> Vec3 {
        self.anchor_b
    }

    /// 世界锚点 A。
    pub fn world_anchor_a(&self, body_position: Vec3) -> Vec3 {
        body_position + self.anchor_a
    }

    /// 世界锚点 B。
    pub fn world_anchor_b(&self, body_position: Vec3) -> Vec3 {
        body_position + self.anchor_b
    }

    pub(crate) fn attach(&mut self, position_a: Vec3, position_b: Vec3) {
        self.axis = normalized_axis(self.axis);
        match self.joint_type {
            JointType::Distance => {
                self.anchor_a = Vec3::ZERO;
                self.anchor_b = Vec3::ZERO;
                self.rest_length = (position_b - position_a).length();
            }
            JointType::Fixed if !self.anchored => {
                self.anchor_a = Vec3::ZERO;
                self.anchor_b = Vec3::ZERO;
                self.rest_offset = position_b - position_a;
            }
            _ => {
                let anchor_a = self.anchor_a;
                let anchor_b = self.anchor_b;
                self.anchor_a = anchor_a - position_a;
                self.anchor_b = anchor_b - position_b;
                self.rest_offset = Vec3::ZERO;
            }
        }
        self.reaction_force = 0.0;
    }

    pub(crate) fn rest_offset(&self) -> Vec3 {
        self.rest_offset
    }

    pub(crate) fn rest_length(&self) -> f32 {
        self.rest_length
    }

    pub(crate) fn set_reaction_force(&mut self, force: f32) {
        self.reaction_force = force;
    }
}

fn normalized_axis(axis: Vec3) -> Vec3 {
    let length = axis.length();
    if length < 1.0e-6 {
        Vec3::Y
    } else {
        axis / length
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_is_normalized_and_fixed_keeps_rest_offset() {
        let mut joint = Joint::slider(1, 2, Vec3::ZERO, Vec3::new(0.0, 0.0, 5.0));
        assert!((joint.axis() - Vec3::Z).length() < 1.0e-6);
        joint.set_limits(3.0, -1.0);
        assert_eq!(joint.limits(), Some((-1.0, 3.0)));

        let mut fixed = Joint::fixed(1, 2);
        fixed.attach(Vec3::new(1.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0));
        assert!((fixed.rest_offset() - Vec3::new(2.0, 0.0, 0.0)).length() < 1.0e-6);
    }

    #[test]
    fn anchored_joint_converts_to_local_offsets() {
        let mut joint = Joint::hinge(1, 2, Vec3::new(0.0, 2.0, 0.0), Vec3::Y);
        joint.attach(Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        assert!((joint.world_anchor_a(Vec3::new(-1.0, 0.0, 0.0)) - Vec3::new(0.0, 2.0, 0.0)).length() < 1.0e-6);
        assert!((joint.world_anchor_b(Vec3::new(1.0, 0.0, 0.0)) - Vec3::new(0.0, 2.0, 0.0)).length() < 1.0e-6);
    }
}
