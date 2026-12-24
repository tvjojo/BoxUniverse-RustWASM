//! 动画控制器

use crate::{Animation, AnimationClip};
use std::collections::HashMap;

/// 动画控制器
pub struct Animator {
    animations: HashMap<String, Animation>,
    current_animation: Option<String>,
    default_blend_time: f32,
}

impl Animator {
    /// 创建新动画控制器
    pub fn new() -> Self {
        Self {
            animations: HashMap::new(),
            current_animation: None,
            default_blend_time: 0.2,
        }
    }
    
    /// 添加动画
    pub fn add_animation(&mut self, name: &str, clip: AnimationClip) {
        let animation = Animation::new(clip);
        self.animations.insert(name.to_string(), animation);
    }
    
    /// 获取动画
    pub fn get_animation(&self, name: &str) -> Option<&Animation> {
        self.animations.get(name)
    }
    
    /// 获取可变动画
    pub fn get_animation_mut(&mut self, name: &str) -> Option<&mut Animation> {
        self.animations.get_mut(name)
    }
    
    /// 播放动画
    pub fn play(&mut self, name: &str) -> Result<(), crate::AnimationError> {
        if !self.animations.contains_key(name) {
            return Err(crate::AnimationError::AnimationNotFound(name.to_string()));
        }
        
        // 停止当前动画
        if let Some(current) = &self.current_animation {
            if let Some(animation) = self.animations.get(current) {
                if animation.is_playing() {
                    // TODO: 混合过渡
                }
            }
        }
        
        // 播放新动画
        if let Some(animation) = self.animations.get_mut(name) {
            animation.play();
            self.current_animation = Some(name.to_string());
        }
        
        Ok(())
    }
    
    /// 暂停当前动画
    pub fn pause(&mut self) {
        if let Some(name) = &self.current_animation {
            if let Some(animation) = self.animations.get_mut(name) {
                animation.pause();
            }
        }
    }
    
    /// 停止当前动画
    pub fn stop(&mut self) {
        if let Some(name) = &self.current_animation {
            if let Some(animation) = self.animations.get_mut(name) {
                animation.stop();
            }
        }
    }
    
    /// 获取当前动画名称
    pub fn current_animation(&self) -> Option<&str> {
        self.current_animation.as_deref()
    }
    
    /// 更新动画
    pub fn update(&mut self, delta_time: f32) {
        for animation in self.animations.values_mut() {
            animation.update(delta_time);
        }
    }
    
    /// 设置默认混合时间
    pub fn set_default_blend_time(&mut self, time: f32) {
        self.default_blend_time = time;
    }
    
    /// 获取默认混合时间
    pub fn default_blend_time(&self) -> f32 {
        self.default_blend_time
    }
    
    /// 获取所有动画名称
    pub fn animation_names(&self) -> Vec<&str> {
        self.animations.keys().map(|s| s.as_str()).collect()
    }
    
    /// 检查动画是否存在
    pub fn has_animation(&self, name: &str) -> bool {
        self.animations.contains_key(name)
    }
}

impl Default for Animator {
    fn default() -> Self {
        Self::new()
    }
}
