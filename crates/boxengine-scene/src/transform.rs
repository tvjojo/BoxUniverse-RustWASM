//! 变换系统

use glam::{Mat4, Quat, Vec3};

/// 变换组件
#[derive(Debug, Clone)]
pub struct Transform {
    position: Vec3,
    rotation: Vec3, // 欧拉角（度）
    scale: Vec3,
    matrix: Mat4,
    dirty: bool,
}

impl Transform {
    /// 创建新变换
    pub fn new() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            matrix: Mat4::IDENTITY,
            dirty: true,
        }
    }
    
    /// 设置位置
    pub fn set_position(&mut self, x: f32, y: f32, z: f32) {
        self.position = Vec3::new(x, y, z);
        self.dirty = true;
    }
    
    /// 获取位置
    pub fn position(&self) -> Vec3 {
        self.position
    }
    
    /// 设置旋转（欧拉角，度）
    pub fn set_rotation(&mut self, x: f32, y: f32, z: f32) {
        self.rotation = Vec3::new(x, y, z);
        self.dirty = true;
    }
    
    /// 获取旋转
    pub fn rotation(&self) -> Vec3 {
        self.rotation
    }
    
    /// 设置缩放
    pub fn set_scale(&mut self, x: f32, y: f32, z: f32) {
        self.scale = Vec3::new(x, y, z);
        self.dirty = true;
    }
    
    /// 获取缩放
    pub fn scale(&self) -> Vec3 {
        self.scale
    }
    
    /// 平移
    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        self.position += Vec3::new(x, y, z);
        self.dirty = true;
    }
    
    /// 旋转
    pub fn rotate(&mut self, x: f32, y: f32, z: f32) {
        self.rotation += Vec3::new(x, y, z);
        self.dirty = true;
    }
    
    /// 获取变换矩阵
    pub fn matrix(&mut self) -> Mat4 {
        if self.dirty {
            self.update_matrix();
        }
        self.matrix
    }
    
    /// 更新矩阵
    fn update_matrix(&mut self) {
        let translation = Mat4::from_translation(self.position);
        let rotation = Mat4::from_euler(
            glam::EulerRot::XYZ,
            self.rotation.x.to_radians(),
            self.rotation.y.to_radians(),
            self.rotation.z.to_radians(),
        );
        let scale = Mat4::from_scale(self.scale);
        
        self.matrix = translation * rotation * scale;
        self.dirty = false;
    }
    
    /// 获取前方向
    pub fn forward(&self) -> Vec3 {
        let rotation = Quat::from_euler(
            glam::EulerRot::XYZ,
            self.rotation.x.to_radians(),
            self.rotation.y.to_radians(),
            self.rotation.z.to_radians(),
        );
        rotation * Vec3::Z
    }
    
    /// 获取右方向
    pub fn right(&self) -> Vec3 {
        let rotation = Quat::from_euler(
            glam::EulerRot::XYZ,
            self.rotation.x.to_radians(),
            self.rotation.y.to_radians(),
            self.rotation.z.to_radians(),
        );
        rotation * Vec3::X
    }
    
    /// 获取上方向
    pub fn up(&self) -> Vec3 {
        let rotation = Quat::from_euler(
            glam::EulerRot::XYZ,
            self.rotation.x.to_radians(),
            self.rotation.y.to_radians(),
            self.rotation.z.to_radians(),
        );
        rotation * Vec3::Y
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_transform() {
        let mut transform = Transform::new();
        
        transform.set_position(1.0, 2.0, 3.0);
        assert_eq!(transform.position(), Vec3::new(1.0, 2.0, 3.0));
        
        transform.set_rotation(45.0, 90.0, 0.0);
        assert_eq!(transform.rotation(), Vec3::new(45.0, 90.0, 0.0));
        
        transform.set_scale(2.0, 2.0, 2.0);
        assert_eq!(transform.scale(), Vec3::new(2.0, 2.0, 2.0));
    }
}
