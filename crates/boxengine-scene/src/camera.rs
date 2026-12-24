//! 相机实现

use glam::{Mat4, Vec3};

/// 相机类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraType {
    /// 透视相机
    Perspective,
    /// 正交相机
    Orthographic,
}

/// 相机
pub struct Camera {
    name: String,
    camera_type: CameraType,
    position: Vec3,
    target: Vec3,
    up: Vec3,
    
    // 透视参数
    fov: f32,
    near: f32,
    far: f32,
    
    // 正交参数
    ortho_left: f32,
    ortho_right: f32,
    ortho_top: f32,
    ortho_bottom: f32,
    
    // 矩阵
    view_matrix: Mat4,
    projection_matrix: Mat4,
    dirty: bool,
}

impl Camera {
    /// 创建新相机
    pub fn new(name: String) -> Self {
        Self {
            name,
            camera_type: CameraType::Perspective,
            position: Vec3::new(0.0, 0.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov: 45.0,
            near: 0.1,
            far: 1000.0,
            ortho_left: -1.0,
            ortho_right: 1.0,
            ortho_top: 1.0,
            ortho_bottom: -1.0,
            view_matrix: Mat4::IDENTITY,
            projection_matrix: Mat4::IDENTITY,
            dirty: true,
        }
    }
    
    /// 获取相机名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 设置相机类型
    pub fn set_type(&mut self, camera_type: CameraType) {
        self.camera_type = camera_type;
        self.dirty = true;
    }
    
    /// 获取相机类型
    pub fn camera_type(&self) -> CameraType {
        self.camera_type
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
    
    /// 设置目标点
    pub fn set_target(&mut self, x: f32, y: f32, z: f32) {
        self.target = Vec3::new(x, y, z);
        self.dirty = true;
    }
    
    /// 获取目标点
    pub fn target(&self) -> Vec3 {
        self.target
    }
    
    /// 设置上方向
    pub fn set_up(&mut self, x: f32, y: f32, z: f32) {
        self.up = Vec3::new(x, y, z);
        self.dirty = true;
    }
    
    /// 设置透视参数
    pub fn set_perspective(&mut self, fov: f32, near: f32, far: f32) {
        self.fov = fov;
        self.near = near;
        self.far = far;
        self.camera_type = CameraType::Perspective;
        self.dirty = true;
    }
    
    /// 设置正交参数
    pub fn set_orthographic(&mut self, left: f32, right: f32, top: f32, bottom: f32, near: f32, far: f32) {
        self.ortho_left = left;
        self.ortho_right = right;
        self.ortho_top = top;
        self.ortho_bottom = bottom;
        self.near = near;
        self.far = far;
        self.camera_type = CameraType::Orthographic;
        self.dirty = true;
    }
    
    /// 获取视图矩阵
    pub fn view_matrix(&mut self) -> Mat4 {
        if self.dirty {
            self.update_matrices();
        }
        self.view_matrix
    }
    
    /// 获取投影矩阵
    pub fn projection_matrix(&mut self) -> Mat4 {
        if self.dirty {
            self.update_matrices();
        }
        self.projection_matrix
    }
    
    /// 获取视图投影矩阵
    pub fn view_projection_matrix(&mut self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }
    
    /// 更新矩阵
    fn update_matrices(&mut self) {
        // 更新视图矩阵
        self.view_matrix = Mat4::look_at_rh(self.position, self.target, self.up);
        
        // 更新投影矩阵
        self.projection_matrix = match self.camera_type {
            CameraType::Perspective => {
                Mat4::perspective_rh_gl(self.fov.to_radians(), 1.0, self.near, self.far)
            }
            CameraType::Orthographic => {
                Mat4::orthographic_rh_gl(
                    self.ortho_left,
                    self.ortho_right,
                    self.ortho_bottom,
                    self.ortho_top,
                    self.near,
                    self.far,
                )
            }
        };
        
        self.dirty = false;
    }
    
    /// 获取前方向
    pub fn forward(&self) -> Vec3 {
        (self.target - self.position).normalize()
    }
    
    /// 获取右方向
    pub fn right(&self) -> Vec3 {
        self.forward().cross(self.up).normalize()
    }
    
    /// 获取上方向
    pub fn camera_up(&self) -> Vec3 {
        self.right().cross(self.forward()).normalize()
    }
    
    /// 更新宽高比
    pub fn set_aspect_ratio(&mut self, aspect: f32) {
        if self.camera_type == CameraType::Perspective {
            self.projection_matrix = Mat4::perspective_rh_gl(
                self.fov.to_radians(),
                aspect,
                self.near,
                self.far,
            );
        }
    }
}
