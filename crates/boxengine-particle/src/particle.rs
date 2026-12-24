//! 粒子

use glam::Vec3;

/// 粒子
#[derive(Debug, Clone)]
pub struct Particle {
    /// 位置
    pub position: Vec3,
    /// 速度
    pub velocity: Vec3,
    /// 年龄
    pub age: f32,
    /// 生命周期
    pub lifetime: f32,
    /// 当前大小
    pub size: f32,
    /// 初始大小
    pub start_size: f32,
    /// 结束大小
    pub end_size: f32,
    /// 当前颜色
    pub color: [f32; 4],
    /// 初始颜色
    pub start_color: [f32; 4],
    /// 结束颜色
    pub end_color: [f32; 4],
    /// 重力影响系数
    pub gravity_modifier: f32,
}

impl Particle {
    /// 创建新粒子
    pub fn new(position: Vec3, velocity: Vec3, lifetime: f32) -> Self {
        Self {
            position,
            velocity,
            age: 0.0,
            lifetime,
            size: 1.0,
            start_size: 1.0,
            end_size: 0.0,
            color: [1.0, 1.0, 1.0, 1.0],
            start_color: [1.0, 1.0, 1.0, 1.0],
            end_color: [1.0, 1.0, 1.0, 0.0],
            gravity_modifier: 1.0,
        }
    }
    
    /// 获取生命周期比例（0.0 - 1.0）
    pub fn life_ratio(&self) -> f32 {
        if self.lifetime <= 0.0 {
            return 1.0;
        }
        (self.age / self.lifetime).clamp(0.0, 1.0)
    }
    
    /// 检查是否存活
    pub fn is_alive(&self) -> bool {
        self.age < self.lifetime
    }
}
