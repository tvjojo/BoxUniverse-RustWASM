//! 物理材质

/// 物理材质
pub struct PhysicsMaterial {
    /// 摩擦系数
    pub friction: f32,
    /// 弹性系数
    pub restitution: f32,
    /// 密度
    pub density: f32,
}

impl PhysicsMaterial {
    /// 创建新物理材质
    pub fn new(friction: f32, restitution: f32, density: f32) -> Self {
        Self {
            friction,
            restitution,
            density,
        }
    }
    
    /// 创建默认材质
    pub fn default_material() -> Self {
        Self {
            friction: 0.5,
            restitution: 0.5,
            density: 1.0,
        }
    }
    
    /// 创建冰材质
    pub fn ice() -> Self {
        Self {
            friction: 0.1,
            restitution: 0.1,
            density: 0.9,
        }
    }
    
    /// 创建橡胶材质
    pub fn rubber() -> Self {
        Self {
            friction: 0.9,
            restitution: 0.8,
            density: 1.5,
        }
    }
    
    /// 创建金属材质
    pub fn metal() -> Self {
        Self {
            friction: 0.6,
            restitution: 0.3,
            density: 7.8,
        }
    }
    
    /// 创建木头材质
    pub fn wood() -> Self {
        Self {
            friction: 0.5,
            restitution: 0.4,
            density: 0.6,
        }
    }
}

impl Default for PhysicsMaterial {
    fn default() -> Self {
        Self::default_material()
    }
}
