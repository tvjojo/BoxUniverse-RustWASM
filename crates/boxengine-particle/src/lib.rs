//! # BoxEngine Particle
//!
//! 粒子系统模块：提供粒子发射和渲染功能。
//!
//! ## 概述
//!
//! `boxengine-particle` 提供了 BoxEngine 的粒子系统功能，包括：
//! - 粒子发射器
//! - 粒子行为
//! - 粒子渲染
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_particle::{ParticleSystem, ParticleEmitter};
//!
//! let mut system = ParticleSystem::new();
//! let emitter = ParticleEmitter::new();
//! system.add_emitter(emitter);
//! system.update(0.016);
//! ```

mod particle_system;
mod particle_emitter;
mod particle;

pub use particle_system::ParticleSystem;
pub use particle_emitter::ParticleEmitter;
pub use particle::Particle;

/// 粒子错误类型
#[derive(Debug, thiserror::Error)]
pub enum ParticleError {
    #[error("Emitter not found: {0}")]
    EmitterNotFound(String),
    
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
}

/// 粒子形状
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleShape {
    /// 点
    Point,
    /// 圆形
    Circle,
    /// 球体
    Sphere,
    /// 锥形
    Cone,
    /// 盒子
    Box,
}

/// 粒子配置
#[derive(Debug, Clone)]
pub struct ParticleConfig {
    /// 发射速率（每秒发射粒子数）
    pub emission_rate: f32,
    /// 粒子生命周期
    pub lifetime: f32,
    /// 初始速度
    pub start_speed: f32,
    /// 结束速度
    pub end_speed: f32,
    /// 初始大小
    pub start_size: f32,
    /// 结束大小
    pub end_size: f32,
    /// 初始颜色
    pub start_color: [f32; 4],
    /// 结束颜色
    pub end_color: [f32; 4],
    /// 发射形状
    pub shape: ParticleShape,
    /// 形状参数
    pub shape_radius: f32,
    /// 重力影响
    pub gravity_modifier: f32,
    /// 最大粒子数
    pub max_particles: u32,
}

impl Default for ParticleConfig {
    fn default() -> Self {
        Self {
            emission_rate: 10.0,
            lifetime: 2.0,
            start_speed: 5.0,
            end_speed: 0.0,
            start_size: 0.1,
            end_size: 0.01,
            start_color: [1.0, 1.0, 1.0, 1.0],
            end_color: [1.0, 1.0, 1.0, 0.0],
            shape: ParticleShape::Cone,
            shape_radius: 1.0,
            gravity_modifier: 1.0,
            max_particles: 1000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_particle_system() {
        let mut system = ParticleSystem::new();
        let emitter = ParticleEmitter::new();
        system.add_emitter(emitter);
        
        // 更新足够的时间以产生粒子
        for _ in 0..10 {
            system.update(0.1);
        }
        assert!(system.particle_count() > 0);
    }
}
