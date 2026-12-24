//! # BoxEngine Scene
//!
//! 场景图管理模块：管理 3D 对象、灯光和相机。
//!
//! ## 概述
//!
//! `boxengine-scene` 提供了 BoxEngine 的场景管理功能，包括：
//! - 场景图管理
//! - 对象变换系统
//! - 灯光管理
//! - 相机管理
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_scene::{Scene, SceneManager};
//!
//! let mut manager = SceneManager::new();
//! let scene = manager.create_scene("main");
//! ```

mod scene;
mod scene_object;
mod transform;
mod camera;
mod light;
mod material;

pub use scene::Scene;
pub use scene_object::SceneObject;
pub use transform::Transform;
pub use camera::Camera;
pub use light::{Light, LightType};
pub use material::Material;

use std::collections::HashMap;

/// 场景管理器
pub struct SceneManager {
    scenes: HashMap<String, Scene>,
    active_scene: Option<String>,
}

impl SceneManager {
    /// 创建新的场景管理器
    pub fn new() -> Self {
        Self {
            scenes: HashMap::new(),
            active_scene: None,
        }
    }
    
    /// 创建新场景
    pub fn create_scene(&mut self, name: &str) -> &mut Scene {
        let scene = Scene::new(name.to_string());
        self.scenes.insert(name.to_string(), scene);
        
        if self.active_scene.is_none() {
            self.active_scene = Some(name.to_string());
        }
        
        self.scenes.get_mut(name).unwrap()
    }
    
    /// 获取场景
    pub fn get_scene(&self, name: &str) -> Option<&Scene> {
        self.scenes.get(name)
    }
    
    /// 获取可变场景
    pub fn get_scene_mut(&mut self, name: &str) -> Option<&mut Scene> {
        self.scenes.get_mut(name)
    }
    
    /// 设置活跃场景
    pub fn set_active_scene(&mut self, name: &str) -> Result<(), SceneError> {
        if self.scenes.contains_key(name) {
            self.active_scene = Some(name.to_string());
            Ok(())
        } else {
            Err(SceneError::SceneNotFound(name.to_string()))
        }
    }
    
    /// 获取活跃场景
    pub fn get_active_scene(&self) -> Option<&Scene> {
        self.active_scene.as_ref().and_then(|name| self.scenes.get(name))
    }
    
    /// 获取可变活跃场景
    pub fn get_active_scene_mut(&mut self) -> Option<&mut Scene> {
        self.active_scene.as_ref().and_then(|name| {
            let name = name.clone();
            self.scenes.get_mut(&name)
        })
    }
    
    /// 移除场景
    pub fn remove_scene(&mut self, name: &str) -> Option<Scene> {
        if self.active_scene.as_deref() == Some(name) {
            self.active_scene = None;
        }
        self.scenes.remove(name)
    }
    
    /// 获取所有场景名称
    pub fn scene_names(&self) -> Vec<&str> {
        self.scenes.keys().map(|s| s.as_str()).collect()
    }
    
    /// 场景数量
    pub fn scene_count(&self) -> usize {
        self.scenes.len()
    }
    
    /// 更新所有场景
    pub fn update(&mut self, delta_time: f32) {
        for scene in self.scenes.values_mut() {
            scene.update(delta_time);
        }
    }
}

impl Default for SceneManager {
    fn default() -> Self {
        Self::new()
    }
}

/// 场景错误类型
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    #[error("Scene not found: {0}")]
    SceneNotFound(String),
    
    #[error("Object not found: {0}")]
    ObjectNotFound(String),
    
    #[error("Invalid transform: {0}")]
    InvalidTransform(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_scene_manager() {
        let mut manager = SceneManager::new();
        
        manager.create_scene("scene1");
        manager.create_scene("scene2");
        
        assert_eq!(manager.scene_count(), 2);
        assert!(manager.get_scene("scene1").is_some());
        assert!(manager.get_scene("scene2").is_some());
        
        manager.set_active_scene("scene2").unwrap();
        assert_eq!(manager.get_active_scene().unwrap().name(), "scene2");
    }
    
    #[test]
    fn test_scene_operations() {
        let mut manager = SceneManager::new();
        let scene = manager.create_scene("test");
        
        let obj = scene.add_object("cube");
        obj.set_position(1.0, 2.0, 3.0);
        
        assert!(scene.get_object("cube").is_some());
    }
    
    #[test]
    fn test_scene_remove() {
        let mut manager = SceneManager::new();
        manager.create_scene("scene1");
        manager.create_scene("scene2");
        
        assert_eq!(manager.scene_count(), 2);
        
        manager.remove_scene("scene1");
        assert_eq!(manager.scene_count(), 1);
        assert!(manager.get_scene("scene1").is_none());
    }
    
    #[test]
    fn test_scene_object_transform() {
        let mut manager = SceneManager::new();
        let scene = manager.create_scene("test");
        
        let obj = scene.add_object("test_obj");
        obj.set_position(1.0, 2.0, 3.0);
        obj.set_rotation(45.0, 90.0, 0.0);
        obj.set_scale(2.0, 2.0, 2.0);
        
        let pos = obj.position();
        assert!((pos.x - 1.0).abs() < 0.001);
        assert!((pos.y - 2.0).abs() < 0.001);
        assert!((pos.z - 3.0).abs() < 0.001);
    }
    
    #[test]
    fn test_scene_visibility() {
        let mut manager = SceneManager::new();
        let scene = manager.create_scene("test");
        
        let obj = scene.add_object("test_obj");
        assert!(obj.is_visible());
        
        obj.set_visible(false);
        assert!(!obj.is_visible());
    }
}
