//! 碰撞体

use glam::Vec3;

/// 碰撞体形状
#[derive(Debug, Clone)]
pub enum ColliderShape {
    /// 球体
    Sphere(f32),
    /// 盒子（半尺寸）
    Box(Vec3),
    /// 胶囊体
    Capsule { radius: f32, height: f32 },
    /// 圆柱体
    Cylinder { radius: f32, height: f32 },
    /// 平面
    Plane { normal: Vec3, distance: f32 },
}

/// 碰撞体
#[derive(Debug, Clone)]
pub struct Collider {
    shape: ColliderShape,
    offset: Vec3,
    is_trigger: bool,
}

impl Collider {
    /// 创建球体碰撞体
    pub fn sphere(radius: f32) -> Self {
        Self {
            shape: ColliderShape::Sphere(radius),
            offset: Vec3::ZERO,
            is_trigger: false,
        }
    }
    
    /// 创建盒子碰撞体
    pub fn cuboid(half_x: f32, half_y: f32, half_z: f32) -> Self {
        Self {
            shape: ColliderShape::Box(Vec3::new(half_x, half_y, half_z)),
            offset: Vec3::ZERO,
            is_trigger: false,
        }
    }
    
    /// 创建胶囊体碰撞体
    pub fn capsule(radius: f32, height: f32) -> Self {
        Self {
            shape: ColliderShape::Capsule { radius, height },
            offset: Vec3::ZERO,
            is_trigger: false,
        }
    }
    
    /// 创建圆柱体碰撞体
    pub fn cylinder(radius: f32, height: f32) -> Self {
        Self {
            shape: ColliderShape::Cylinder { radius, height },
            offset: Vec3::ZERO,
            is_trigger: false,
        }
    }
    
    /// 创建平面碰撞体
    pub fn plane(normal: Vec3, distance: f32) -> Self {
        Self {
            shape: ColliderShape::Plane { normal, distance },
            offset: Vec3::ZERO,
            is_trigger: false,
        }
    }
    
    /// 获取形状
    pub fn shape(&self) -> &ColliderShape {
        &self.shape
    }
    
    /// 设置偏移
    pub fn set_offset(&mut self, offset: Vec3) {
        self.offset = offset;
    }
    
    /// 获取偏移
    pub fn offset(&self) -> Vec3 {
        self.offset
    }
    
    /// 设置是否为触发器
    pub fn set_is_trigger(&mut self, is_trigger: bool) {
        self.is_trigger = is_trigger;
    }
    
    /// 检查是否为触发器
    pub fn is_trigger(&self) -> bool {
        self.is_trigger
    }
    
    /// 计算包围盒
    pub fn aabb(&self, position: Vec3) -> (Vec3, Vec3) {
        let center = position + self.offset;
        
        match &self.shape {
            ColliderShape::Sphere(radius) => {
                let r = Vec3::splat(*radius);
                (center - r, center + r)
            }
            ColliderShape::Box(half) => {
                (center - *half, center + *half)
            }
            ColliderShape::Capsule { radius, height } => {
                let r = Vec3::new(*radius, height / 2.0 + radius, *radius);
                (center - r, center + r)
            }
            ColliderShape::Cylinder { radius, height } => {
                let r = Vec3::new(*radius, height / 2.0, *radius);
                (center - r, center + r)
            }
            ColliderShape::Plane { normal: _, distance: _ } => {
                // 平面的 AABB 是无限大的，这里返回一个大值
                let big = Vec3::splat(10000.0);
                (center - big, center + big)
            }
        }
    }
}
