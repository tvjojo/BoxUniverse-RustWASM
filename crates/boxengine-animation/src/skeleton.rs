//! 骨骼系统

use glam::{Mat4, Vec3};

/// 骨骼
pub struct Skeleton {
    name: String,
    bones: Vec<Bone>,
}

impl Skeleton {
    /// 创建新骨骼
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            bones: Vec::new(),
        }
    }
    
    /// 获取名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 添加骨骼
    pub fn add_bone(&mut self, bone: Bone) -> usize {
        let index = self.bones.len();
        self.bones.push(bone);
        index
    }
    
    /// 获取骨骼
    pub fn get_bone(&self, index: usize) -> Option<&Bone> {
        self.bones.get(index)
    }
    
    /// 获取可变骨骼
    pub fn get_bone_mut(&mut self, index: usize) -> Option<&mut Bone> {
        self.bones.get_mut(index)
    }
    
    /// 获取骨骼数量
    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }
    
    /// 获取所有骨骼
    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }
    
    /// 计算骨骼矩阵
    pub fn compute_matrices(&self) -> Vec<Mat4> {
        let mut matrices = Vec::with_capacity(self.bones.len());
        
        for bone in &self.bones {
            matrices.push(bone.local_transform());
        }
        
        matrices
    }
}

/// 骨骼节点
pub struct Bone {
    name: String,
    parent_index: Option<usize>,
    position: Vec3,
    rotation: Vec3,
    scale: Vec3,
}

impl Bone {
    /// 创建新骨骼
    pub fn new(name: &str, parent_index: Option<usize>) -> Self {
        Self {
            name: name.to_string(),
            parent_index,
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
    
    /// 获取名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 获取父骨骼索引
    pub fn parent_index(&self) -> Option<usize> {
        self.parent_index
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
    
    /// 设置缩放
    pub fn set_scale(&mut self, scale: Vec3) {
        self.scale = scale;
    }
    
    /// 获取缩放
    pub fn scale(&self) -> Vec3 {
        self.scale
    }
    
    /// 计算局部变换矩阵
    pub fn local_transform(&self) -> Mat4 {
        let translation = Mat4::from_translation(self.position);
        let rotation = Mat4::from_euler(
            glam::EulerRot::XYZ,
            self.rotation.x.to_radians(),
            self.rotation.y.to_radians(),
            self.rotation.z.to_radians(),
        );
        let scale = Mat4::from_scale(self.scale);
        
        translation * rotation * scale
    }
}
