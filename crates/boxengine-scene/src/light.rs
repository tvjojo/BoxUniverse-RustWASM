//! 灯光实现

use glam::Vec3;

/// 灯光类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightType {
    /// 方向光
    Directional,
    /// 点光源
    Point,
    /// 聚光灯
    Spot,
}

/// 灯光
pub struct Light {
    name: String,
    light_type: LightType,
    position: Vec3,
    direction: Vec3,
    color: [f32; 3],
    intensity: f32,
    range: f32,
    spot_angle: f32,
    enabled: bool,
}

impl Light {
    /// 创建新灯光
    pub fn new(name: String, light_type: LightType) -> Self {
        Self {
            name,
            light_type,
            position: Vec3::ZERO,
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
            range: 100.0,
            spot_angle: 45.0,
            enabled: true,
        }
    }
    
    /// 创建方向光
    pub fn directional(name: String) -> Self {
        Self::new(name, LightType::Directional)
    }
    
    /// 创建点光源
    pub fn point(name: String) -> Self {
        Self::new(name, LightType::Point)
    }
    
    /// 创建聚光灯
    pub fn spot(name: String) -> Self {
        Self::new(name, LightType::Spot)
    }
    
    /// 获取灯光名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 获取灯光类型
    pub fn light_type(&self) -> LightType {
        self.light_type
    }
    
    /// 设置位置
    pub fn set_position(&mut self, x: f32, y: f32, z: f32) {
        self.position = Vec3::new(x, y, z);
    }
    
    /// 获取位置
    pub fn position(&self) -> Vec3 {
        self.position
    }
    
    /// 设置方向
    pub fn set_direction(&mut self, x: f32, y: f32, z: f32) {
        self.direction = Vec3::new(x, y, z).normalize();
    }
    
    /// 获取方向
    pub fn direction(&self) -> Vec3 {
        self.direction
    }
    
    /// 设置颜色
    pub fn set_color(&mut self, r: f32, g: f32, b: f32) {
        self.color = [r, g, b];
    }
    
    /// 获取颜色
    pub fn color(&self) -> [f32; 3] {
        self.color
    }
    
    /// 设置强度
    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity;
    }
    
    /// 获取强度
    pub fn intensity(&self) -> f32 {
        self.intensity
    }
    
    /// 设置范围
    pub fn set_range(&mut self, range: f32) {
        self.range = range;
    }
    
    /// 获取范围
    pub fn range(&self) -> f32 {
        self.range
    }
    
    /// 设置聚光灯角度
    pub fn set_spot_angle(&mut self, angle: f32) {
        self.spot_angle = angle;
    }
    
    /// 获取聚光灯角度
    pub fn spot_angle(&self) -> f32 {
        self.spot_angle
    }
    
    /// 设置启用状态
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    
    /// 检查是否启用
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}
