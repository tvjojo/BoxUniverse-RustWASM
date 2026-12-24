//! 动画

use crate::{AnimationClip, AnimationState};
use glam::Vec3;

/// 动画
pub struct Animation {
    clip: AnimationClip,
    state: AnimationState,
    current_time: f32,
    speed: f32,
    looped: bool,
    current_value: Vec3,
}

impl Animation {
    /// 创建新动画
    pub fn new(clip: AnimationClip) -> Self {
        Self {
            clip,
            state: AnimationState::Stopped,
            current_time: 0.0,
            speed: 1.0,
            looped: true,
            current_value: Vec3::ZERO,
        }
    }
    
    /// 播放动画
    pub fn play(&mut self) {
        self.state = AnimationState::Playing;
    }
    
    /// 暂停动画
    pub fn pause(&mut self) {
        if self.state == AnimationState::Playing {
            self.state = AnimationState::Paused;
        }
    }
    
    /// 停止动画
    pub fn stop(&mut self) {
        self.state = AnimationState::Stopped;
        self.current_time = 0.0;
    }
    
    /// 获取动画状态
    pub fn state(&self) -> AnimationState {
        self.state
    }
    
    /// 检查是否在播放
    pub fn is_playing(&self) -> bool {
        self.state == AnimationState::Playing
    }
    
    /// 设置播放速度
    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed;
    }
    
    /// 获取播放速度
    pub fn speed(&self) -> f32 {
        self.speed
    }
    
    /// 设置是否循环
    pub fn set_looped(&mut self, looped: bool) {
        self.looped = looped;
    }
    
    /// 检查是否循环
    pub fn is_looped(&self) -> bool {
        self.looped
    }
    
    /// 获取当前时间
    pub fn current_time(&self) -> f32 {
        self.current_time
    }
    
    /// 获取动画时长
    pub fn duration(&self) -> f32 {
        self.clip.duration()
    }
    
    /// 获取当前值
    pub fn current_value(&self) -> Vec3 {
        self.current_value
    }
    
    /// 更新动画
    pub fn update(&mut self, delta_time: f32) {
        if self.state != AnimationState::Playing {
            return;
        }
        
        self.current_time += delta_time * self.speed;
        
        // 处理循环
        if self.looped {
            let duration = self.clip.duration();
            if duration > 0.0 {
                self.current_time %= duration;
            }
        } else if self.current_time >= self.clip.duration() {
            self.current_time = self.clip.duration();
            self.state = AnimationState::Stopped;
        }
        
        // 采样当前值
        self.current_value = self.clip.sample(self.current_time);
    }
    
    /// 设置当前时间
    pub fn set_time(&mut self, time: f32) {
        self.current_time = time.clamp(0.0, self.clip.duration());
        self.current_value = self.clip.sample(self.current_time);
    }
    
    /// 获取动画剪辑
    pub fn clip(&self) -> &AnimationClip {
        &self.clip
    }
}
