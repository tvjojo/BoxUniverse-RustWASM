//! 场景对象实现

use crate::Transform;
use glam::Mat4;

/// 场景对象
pub struct SceneObject {
    name: String,
    transform: Transform,
    visible: bool,
    enabled: bool,
    parent: Option<String>,
    children: Vec<String>,
}

impl SceneObject {
    /// 创建新对象
    pub fn new(name: String) -> Self {
        Self {
            name,
            transform: Transform::new(),
            visible: true,
            enabled: true,
            parent: None,
            children: Vec::new(),
        }
    }
    
    /// 获取对象名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 设置位置
    pub fn set_position(&mut self, x: f32, y: f32, z: f32) {
        self.transform.set_position(x, y, z);
    }
    
    /// 获取位置
    pub fn position(&self) -> glam::Vec3 {
        self.transform.position()
    }
    
    /// 设置旋转（欧拉角，度）
    pub fn set_rotation(&mut self, x: f32, y: f32, z: f32) {
        self.transform.set_rotation(x, y, z);
    }
    
    /// 获取旋转
    pub fn rotation(&self) -> glam::Vec3 {
        self.transform.rotation()
    }
    
    /// 设置缩放
    pub fn set_scale(&mut self, x: f32, y: f32, z: f32) {
        self.transform.set_scale(x, y, z);
    }
    
    /// 获取缩放
    pub fn scale(&self) -> glam::Vec3 {
        self.transform.scale()
    }
    
    /// 获取变换
    pub fn transform(&self) -> &Transform {
        &self.transform
    }
    
    /// 获取可变变换
    pub fn transform_mut(&mut self) -> &mut Transform {
        &mut self.transform
    }
    
    /// 获取模型矩阵
    pub fn model_matrix(&mut self) -> Mat4 {
        self.transform.matrix()
    }
    
    /// 设置可见性
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
    
    /// 检查是否可见
    pub fn is_visible(&self) -> bool {
        self.visible
    }
    
    /// 设置启用状态
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    
    /// 检查是否启用
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    
    /// 设置父对象
    pub fn set_parent(&mut self, parent: Option<String>) {
        self.parent = parent;
    }
    
    /// 获取父对象
    pub fn parent(&self) -> Option<&str> {
        self.parent.as_deref()
    }
    
    /// 添加子对象
    pub fn add_child(&mut self, child: String) {
        if !self.children.contains(&child) {
            self.children.push(child);
        }
    }
    
    /// 移除子对象
    pub fn remove_child(&mut self, child: &str) {
        self.children.retain(|c| c != child);
    }
    
    /// 获取子对象列表
    pub fn children(&self) -> &[String] {
        &self.children
    }
    
    /// 更新对象
    pub fn update(&mut self, _delta_time: f32) {
        // TODO: 更新动画、物理等
    }
}
