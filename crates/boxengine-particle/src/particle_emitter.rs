//! 粒子发射器

use crate::{Particle, ParticleConfig, ParticleShape};
use glam::Vec3;
use std::f32::consts::PI;

/// 粒子发射器
#[allow(dead_code)]
pub struct ParticleEmitter {
    config: ParticleConfig,
    position: Vec3,
    rotation: Vec3,
    active: bool,
    emission_timer: f32,
    accumulated_particles: f32,
}

impl ParticleEmitter {
    /// 创建新发射器
    pub fn new() -> Self {
        Self {
            config: ParticleConfig::default(),
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            active: true,
            emission_timer: 0.0,
            accumulated_particles: 0.0,
        }
    }
    
    /// 创建带配置的发射器
    pub fn with_config(config: ParticleConfig) -> Self {
        Self {
            config,
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            active: true,
            emission_timer: 0.0,
            accumulated_particles: 0.0,
        }
    }
    
    /// 设置位置
    pub fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }
    
    /// 获取位置
    pub fn position(&self) -> Vec3 {
        self.position
    }
    
    /// 设置旋转
    pub fn set_rotation(&mut self, rotation: Vec3) {
        self.rotation = rotation;
    }
    
    /// 获取旋转
    pub fn rotation(&self) -> Vec3 {
        self.rotation
    }
    
    /// 设置配置
    pub fn set_config(&mut self, config: ParticleConfig) {
        self.config = config;
    }
    
    /// 获取配置
    pub fn config(&self) -> &ParticleConfig {
        &self.config
    }
    
    /// 设置是否激活
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    
    /// 检查是否激活
    pub fn is_active(&self) -> bool {
        self.active
    }
    
    /// 发射粒子
    pub fn emit(&mut self, delta_time: f32) -> Vec<Particle> {
        if !self.active {
            return Vec::new();
        }
        
        let mut particles = Vec::new();
        
        // 计算应该发射的粒子数
        self.accumulated_particles += self.config.emission_rate * delta_time;
        
        while self.accumulated_particles >= 1.0 {
            self.accumulated_particles -= 1.0;
            
            let particle = self.create_particle();
            particles.push(particle);
        }
        
        particles
    }
    
    /// 创建单个粒子
    fn create_particle(&self) -> Particle {
        // 根据形状计算初始位置
        let offset = match self.config.shape {
            ParticleShape::Point => Vec3::ZERO,
            ParticleShape::Circle => {
                let angle = rand::random::<f32>() * PI * 2.0;
                let radius = rand::random::<f32>() * self.config.shape_radius;
                Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius)
            }
            ParticleShape::Sphere => {
                let theta = rand::random::<f32>() * PI * 2.0;
                let phi = rand::random::<f32>() * PI;
                let radius = rand::random::<f32>() * self.config.shape_radius;
                Vec3::new(
                    radius * phi.sin() * theta.cos(),
                    radius * phi.cos(),
                    radius * phi.sin() * theta.sin(),
                )
            }
            ParticleShape::Cone => {
                let angle = rand::random::<f32>() * PI * 2.0;
                let radius = rand::random::<f32>() * self.config.shape_radius;
                Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius)
            }
            ParticleShape::Box => {
                Vec3::new(
                    (rand::random::<f32>() - 0.5) * self.config.shape_radius * 2.0,
                    (rand::random::<f32>() - 0.5) * self.config.shape_radius * 2.0,
                    (rand::random::<f32>() - 0.5) * self.config.shape_radius * 2.0,
                )
            }
        };
        
        // 计算初始速度方向
        let velocity = match self.config.shape {
            ParticleShape::Cone => {
                let spread = 0.5;
                Vec3::new(
                    (rand::random::<f32>() - 0.5) * spread,
                    1.0,
                    (rand::random::<f32>() - 0.5) * spread,
                ).normalize() * self.config.start_speed
            }
            _ => Vec3::new(0.0, 1.0, 0.0) * self.config.start_speed,
        };
        
        Particle {
            position: self.position + offset,
            velocity,
            age: 0.0,
            lifetime: self.config.lifetime,
            size: self.config.start_size,
            start_size: self.config.start_size,
            end_size: self.config.end_size,
            color: self.config.start_color,
            start_color: self.config.start_color,
            end_color: self.config.end_color,
            gravity_modifier: self.config.gravity_modifier,
        }
    }
}

impl Default for ParticleEmitter {
    fn default() -> Self {
        Self::new()
    }
}
