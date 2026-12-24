//! 动画剪辑

use crate::Keyframe;
use glam::Vec3;

/// 动画剪辑
pub struct AnimationClip {
    name: String,
    keyframes: Vec<Keyframe>,
    duration: f32,
}

impl AnimationClip {
    /// 创建新动画剪辑
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            keyframes: Vec::new(),
            duration: 0.0,
        }
    }
    
    /// 获取名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 添加关键帧
    pub fn add_keyframe(&mut self, keyframe: Keyframe) {
        self.keyframes.push(keyframe);
        self.keyframes.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
        
        // 更新时长
        if let Some(last) = self.keyframes.last() {
            self.duration = last.time;
        }
    }
    
    /// 获取关键帧
    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }
    
    /// 获取时长
    pub fn duration(&self) -> f32 {
        self.duration
    }
    
    /// 采样动画值
    pub fn sample(&self, time: f32) -> Vec3 {
        if self.keyframes.is_empty() {
            return Vec3::ZERO;
        }
        
        if self.keyframes.len() == 1 {
            return self.keyframes[0].value;
        }
        
        // 查找前后关键帧
        let mut prev = &self.keyframes[0];
        let mut next = &self.keyframes[0];
        
        for i in 0..self.keyframes.len() {
            if self.keyframes[i].time <= time {
                prev = &self.keyframes[i];
                next = if i + 1 < self.keyframes.len() {
                    &self.keyframes[i + 1]
                } else {
                    &self.keyframes[i]
                };
            } else {
                break;
            }
        }
        
        // 计算插值因子
        let duration = next.time - prev.time;
        if duration <= 0.0 {
            return prev.value;
        }
        
        let t = (time - prev.time) / duration;
        let t = t.clamp(0.0, 1.0);
        
        // 线性插值
        prev.value.lerp(next.value, t)
    }
    
    /// 清空关键帧
    pub fn clear(&mut self) {
        self.keyframes.clear();
        self.duration = 0.0;
    }
}
