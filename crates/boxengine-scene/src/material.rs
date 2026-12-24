//! 材质实现

/// 材质
pub struct Material {
    name: String,
    base_color: [f32; 4],
    roughness: f32,
    metallic: f32,
    emissive: [f32; 3],
    emissive_intensity: f32,
    opacity: f32,
    transparent: bool,
    wireframe: bool,
}

impl Material {
    /// 创建新材质
    pub fn new(name: String) -> Self {
        Self {
            name,
            base_color: [1.0, 1.0, 1.0, 1.0],
            roughness: 0.5,
            metallic: 0.0,
            emissive: [0.0, 0.0, 0.0],
            emissive_intensity: 1.0,
            opacity: 1.0,
            transparent: false,
            wireframe: false,
        }
    }
    
    /// 创建标准材质
    pub fn standard(name: String) -> Self {
        Self::new(name)
    }
    
    /// 创建基础材质
    pub fn basic(name: String, color: [f32; 4]) -> Self {
        Self {
            name,
            base_color: color,
            roughness: 1.0,
            metallic: 0.0,
            ..Self::new("basic".to_string())
        }
    }
    
    /// 获取材质名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 设置基础颜色
    pub fn set_base_color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.base_color = [r, g, b, a];
    }
    
    /// 获取基础颜色
    pub fn base_color(&self) -> [f32; 4] {
        self.base_color
    }
    
    /// 设置粗糙度
    pub fn set_roughness(&mut self, roughness: f32) {
        self.roughness = roughness.clamp(0.0, 1.0);
    }
    
    /// 获取粗糙度
    pub fn roughness(&self) -> f32 {
        self.roughness
    }
    
    /// 设置金属度
    pub fn set_metallic(&mut self, metallic: f32) {
        self.metallic = metallic.clamp(0.0, 1.0);
    }
    
    /// 获取金属度
    pub fn metallic(&self) -> f32 {
        self.metallic
    }
    
    /// 设置自发光颜色
    pub fn set_emissive(&mut self, r: f32, g: f32, b: f32) {
        self.emissive = [r, g, b];
    }
    
    /// 获取自发光颜色
    pub fn emissive(&self) -> [f32; 3] {
        self.emissive
    }
    
    /// 设置自发光强度
    pub fn set_emissive_intensity(&mut self, intensity: f32) {
        self.emissive_intensity = intensity;
    }
    
    /// 获取自发光强度
    pub fn emissive_intensity(&self) -> f32 {
        self.emissive_intensity
    }
    
    /// 设置透明度
    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = opacity.clamp(0.0, 1.0);
    }
    
    /// 获取透明度
    pub fn opacity(&self) -> f32 {
        self.opacity
    }
    
    /// 设置是否透明
    pub fn set_transparent(&mut self, transparent: bool) {
        self.transparent = transparent;
    }
    
    /// 检查是否透明
    pub fn is_transparent(&self) -> bool {
        self.transparent
    }
    
    /// 设置线框模式
    pub fn set_wireframe(&mut self, wireframe: bool) {
        self.wireframe = wireframe;
    }
    
    /// 检查是否线框模式
    pub fn is_wireframe(&self) -> bool {
        self.wireframe
    }
}
