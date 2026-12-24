//! 粒子系统

use crate::{ParticleEmitter, Particle};
use glam::Vec3;

/// 粒子系统
pub struct ParticleSystem {
    emitters: Vec<ParticleEmitter>,
    particles: Vec<Particle>,
    gravity: Vec3,
    max_particles: usize,
}

impl ParticleSystem {
    /// 创建新粒子系统
    pub fn new() -> Self {
        Self {
            emitters: Vec::new(),
            particles: Vec::new(),
            gravity: Vec3::new(0.0, -9.81, 0.0),
            max_particles: 10000,
        }
    }
    
    /// 设置重力
    pub fn set_gravity(&mut self, gravity: Vec3) {
        self.gravity = gravity;
    }
    
    /// 获取重力
    pub fn gravity(&self) -> Vec3 {
        self.gravity
    }
    
    /// 设置最大粒子数
    pub fn set_max_particles(&mut self, max: usize) {
        self.max_particles = max;
    }
    
    /// 获取最大粒子数
    pub fn max_particles(&self) -> usize {
        self.max_particles
    }
    
    /// 添加发射器
    pub fn add_emitter(&mut self, emitter: ParticleEmitter) -> usize {
        let index = self.emitters.len();
        self.emitters.push(emitter);
        index
    }
    
    /// 获取发射器
    pub fn get_emitter(&self, index: usize) -> Option<&ParticleEmitter> {
        self.emitters.get(index)
    }
    
    /// 获取可变发射器
    pub fn get_emitter_mut(&mut self, index: usize) -> Option<&mut ParticleEmitter> {
        self.emitters.get_mut(index)
    }
    
    /// 移除发射器
    pub fn remove_emitter(&mut self, index: usize) -> Option<ParticleEmitter> {
        if index < self.emitters.len() {
            Some(self.emitters.remove(index))
        } else {
            None
        }
    }
    
    /// 获取发射器数量
    pub fn emitter_count(&self) -> usize {
        self.emitters.len()
    }
    
    /// 获取粒子数量
    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }
    
    /// 获取所有粒子
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }
    
    /// 更新粒子系统
    pub fn update(&mut self, delta_time: f32) {
        // 从发射器生成新粒子
        for emitter in &mut self.emitters {
            if !emitter.is_active() {
                continue;
            }
            
            let new_particles = emitter.emit(delta_time);
            for particle in new_particles {
                if self.particles.len() < self.max_particles {
                    self.particles.push(particle);
                }
            }
        }
        
        // 更新现有粒子
        let mut i = 0;
        while i < self.particles.len() {
            let particle = &mut self.particles[i];
            
            // 应用重力
            particle.velocity += self.gravity * particle.gravity_modifier * delta_time;
            
            // 更新位置
            particle.position += particle.velocity * delta_time;
            
            // 更新生命周期
            particle.age += delta_time;
            
            // 计算生命周期比例
            let life_ratio = particle.age / particle.lifetime;
            
            // 插值大小
            particle.size = particle.start_size + (particle.end_size - particle.start_size) * life_ratio;
            
            // 插值颜色
            for j in 0..4 {
                particle.color[j] = particle.start_color[j] + (particle.end_color[j] - particle.start_color[j]) * life_ratio;
            }
            
            // 移除死亡粒子
            if particle.age >= particle.lifetime {
                self.particles.remove(i);
            } else {
                i += 1;
            }
        }
    }
    
    /// 清空所有粒子
    pub fn clear(&mut self) {
        self.particles.clear();
    }
    
    /// 清空指定发射器的粒子
    pub fn clear_emitter_particles(&mut self, _emitter_index: usize) {
        // TODO: 按发射器过滤粒子
        self.particles.clear();
    }
}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self::new()
    }
}
