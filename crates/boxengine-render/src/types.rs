//! 渲染类型定义

use glam::{Mat4, Vec3};

/// 顶点数据
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct Vertex {
    /// 位置
    pub position: [f32; 3],
    /// 法线
    pub normal: [f32; 3],
    /// 颜色
    pub color: [f32; 3],
    /// UV 坐标
    pub uv: [f32; 2],
}

impl Vertex {
    /// 创建新顶点
    pub fn new(position: [f32; 3], normal: [f32; 3], color: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position,
            normal,
            color,
            uv,
        }
    }
}

/// 绘制项
#[derive(Debug, Clone)]
pub struct DrawItem {
    /// 顶点数据
    pub vertices: Vec<Vertex>,
    /// 索引数据
    pub indices: Vec<u32>,
    /// 模型矩阵
    pub model_matrix: Mat4,
    /// 纹理 ID
    pub texture_id: Option<u32>,
}

impl DrawItem {
    /// 创建新绘制项
    pub fn new(vertices: Vec<Vertex>, indices: Vec<u32>, model_matrix: Mat4) -> Self {
        Self {
            vertices,
            indices,
            model_matrix,
            texture_id: None,
        }
    }
    
    /// 设置纹理
    pub fn with_texture(mut self, texture_id: u32) -> Self {
        self.texture_id = Some(texture_id);
        self
    }
}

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

/// 灯光数据
#[derive(Debug, Clone, Copy)]
pub struct Light {
    /// 灯光类型
    pub light_type: LightType,
    /// 位置（点光源/聚光灯）
    pub position: Vec3,
    /// 方向（方向光/聚光灯）
    pub direction: Vec3,
    /// 颜色
    pub color: [f32; 3],
    /// 强度
    pub intensity: f32,
    /// 范围（点光源/聚光灯）
    pub range: f32,
    /// 聚光灯角度（弧度）
    pub spot_angle: f32,
}

impl Light {
    /// 创建方向光
    pub fn directional(direction: Vec3, color: [f32; 3], intensity: f32) -> Self {
        Self {
            light_type: LightType::Directional,
            position: Vec3::ZERO,
            direction,
            color,
            intensity,
            range: f32::MAX,
            spot_angle: 0.0,
        }
    }
    
    /// 创建点光源
    pub fn point(position: Vec3, color: [f32; 3], intensity: f32, range: f32) -> Self {
        Self {
            light_type: LightType::Point,
            position,
            direction: Vec3::ZERO,
            color,
            intensity,
            range,
            spot_angle: 0.0,
        }
    }
    
    /// 创建聚光灯
    pub fn spot(
        position: Vec3,
        direction: Vec3,
        color: [f32; 3],
        intensity: f32,
        range: f32,
        spot_angle: f32,
    ) -> Self {
        Self {
            light_type: LightType::Spot,
            position,
            direction,
            color,
            intensity,
            range,
            spot_angle,
        }
    }
}

/// 材质数据
#[derive(Debug, Clone)]
pub struct Material {
    /// 名称
    pub name: String,
    /// 基础颜色
    pub base_color: [f32; 4],
    /// 粗糙度
    pub roughness: f32,
    /// 金属度
    pub metallic: f32,
    /// 自发光颜色
    pub emissive: [f32; 3],
    /// 自发光强度
    pub emissive_intensity: f32,
    /// 基础颜色纹理
    pub base_color_texture: Option<u32>,
    /// 法线纹理
    pub normal_texture: Option<u32>,
    /// 金属度粗糙度纹理
    pub metallic_roughness_texture: Option<u32>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            roughness: 0.5,
            metallic: 0.0,
            emissive: [0.0, 0.0, 0.0],
            emissive_intensity: 1.0,
            base_color_texture: None,
            normal_texture: None,
            metallic_roughness_texture: None,
        }
    }
}

impl Material {
    /// 创建标准材质
    pub fn standard() -> Self {
        Self::default()
    }
    
    /// 创建基础材质（无光照）
    pub fn basic(color: [f32; 4]) -> Self {
        Self {
            base_color: color,
            roughness: 1.0,
            metallic: 0.0,
            ..Default::default()
        }
    }
}
