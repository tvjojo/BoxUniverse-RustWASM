//! 关键帧

use glam::Vec3;

/// 关键帧
#[derive(Debug, Clone)]
pub struct Keyframe {
    /// 时间
    pub time: f32,
    /// 值
    pub value: Vec3,
    /// 切线（用于平滑插值）
    pub tangent_in: Vec3,
    /// 切线（用于平滑插值）
    pub tangent_out: Vec3,
}

impl Keyframe {
    /// 创建新关键帧
    pub fn new(time: f32, value: Vec3) -> Self {
        Self {
            time,
            value,
            tangent_in: Vec3::ZERO,
            tangent_out: Vec3::ZERO,
        }
    }
    
    /// 创建带切线的关键帧
    pub fn with_tangents(time: f32, value: Vec3, tangent_in: Vec3, tangent_out: Vec3) -> Self {
        Self {
            time,
            value,
            tangent_in,
            tangent_out,
        }
    }
    
    /// 获取时间
    pub fn time(&self) -> f32 {
        self.time
    }
    
    /// 获取值
    pub fn value(&self) -> Vec3 {
        self.value
    }
}
