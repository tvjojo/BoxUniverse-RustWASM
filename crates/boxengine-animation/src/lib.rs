//! # BoxEngine Animation
//!
//! 动画系统模块：提供关键帧动画和骨骼动画功能。
//!
//! ## 概述
//!
//! `boxengine-animation` 提供了 BoxEngine 的动画系统功能，包括：
//! - 关键帧动画
//! - 骨骼动画
//! - 动画状态机
//! - 动画混合
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_animation::{Animation, AnimationClip, Keyframe};
//! use glam::Vec3;
//!
//! let mut clip = AnimationClip::new("walk");
//! clip.add_keyframe(Keyframe::new(0.0, Vec3::ZERO));
//! clip.add_keyframe(Keyframe::new(1.0, Vec3::ONE));
//!
//! let mut animation = Animation::new(clip);
//! animation.play();
//! animation.update(0.016);
//! ```

mod animation;
mod animation_clip;
mod keyframe;
mod skeleton;
mod animator;

pub use animation::Animation;
pub use animation_clip::AnimationClip;
pub use keyframe::Keyframe;
pub use skeleton::{Skeleton, Bone};
pub use animator::Animator;

/// 动画错误类型
#[derive(Debug, thiserror::Error)]
pub enum AnimationError {
    #[error("Animation not found: {0}")]
    AnimationNotFound(String),
    
    #[error("Invalid keyframe: {0}")]
    InvalidKeyframe(String),
    
    #[error("Skeleton error: {0}")]
    SkeletonError(String),
}

/// 动画状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationState {
    /// 停止
    Stopped,
    /// 播放中
    Playing,
    /// 暂停
    Paused,
}

/// 插值类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationType {
    /// 线性插值
    Linear,
    /// 最近邻
    Step,
    /// 平滑插值
    Smooth,
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    
    #[test]
    fn test_animation() {
        let mut clip = AnimationClip::new("test");
        clip.add_keyframe(Keyframe::new(0.0, Vec3::ZERO));
        clip.add_keyframe(Keyframe::new(1.0, Vec3::ONE));
        
        let mut animation = Animation::new(clip);
        animation.play();
        
        animation.update(0.5);
        let value = animation.current_value();
        assert!((value.x - 0.5).abs() < 0.01);
    }
    
    #[test]
    fn test_animation_state() {
        let clip = AnimationClip::new("test");
        let mut animation = Animation::new(clip);
        
        assert_eq!(animation.state(), AnimationState::Stopped);
        assert!(!animation.is_playing());
        
        animation.play();
        assert_eq!(animation.state(), AnimationState::Playing);
        assert!(animation.is_playing());
        
        animation.pause();
        assert_eq!(animation.state(), AnimationState::Paused);
        
        animation.stop();
        assert_eq!(animation.state(), AnimationState::Stopped);
    }
    
    #[test]
    fn test_animation_clip() {
        let mut clip = AnimationClip::new("walk");
        assert_eq!(clip.name(), "walk");
        assert_eq!(clip.duration(), 0.0);
        
        clip.add_keyframe(Keyframe::new(0.0, Vec3::ZERO));
        clip.add_keyframe(Keyframe::new(1.0, Vec3::ONE));
        clip.add_keyframe(Keyframe::new(2.0, Vec3::new(2.0, 2.0, 2.0)));
        
        assert_eq!(clip.keyframes().len(), 3);
        assert_eq!(clip.duration(), 2.0);
        
        let value = clip.sample(0.5);
        assert!((value.x - 0.5).abs() < 0.01);
    }
    
    #[test]
    fn test_animator() {
        let mut animator = Animator::new();
        
        let mut clip1 = AnimationClip::new("walk");
        clip1.add_keyframe(Keyframe::new(0.0, Vec3::ZERO));
        clip1.add_keyframe(Keyframe::new(1.0, Vec3::ONE));
        
        let mut clip2 = AnimationClip::new("run");
        clip2.add_keyframe(Keyframe::new(0.0, Vec3::ZERO));
        clip2.add_keyframe(Keyframe::new(0.5, Vec3::ONE));
        
        animator.add_animation("walk", clip1);
        animator.add_animation("run", clip2);
        
        assert!(animator.has_animation("walk"));
        assert!(animator.has_animation("run"));
        assert!(!animator.has_animation("jump"));
        
        animator.play("walk").unwrap();
        assert_eq!(animator.current_animation(), Some("walk"));
        
        animator.play("run").unwrap();
        assert_eq!(animator.current_animation(), Some("run"));
    }
}
