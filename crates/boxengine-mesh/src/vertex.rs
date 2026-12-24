//! 顶点数据

/// 顶点
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct Vertex {
    /// 位置
    pub position: [f32; 3],
    /// 法线
    pub normal: [f32; 3],
    /// UV 坐标
    pub uv: [f32; 2],
}

impl Vertex {
    /// 创建新顶点
    pub fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position,
            normal,
            uv,
        }
    }
    
    /// 获取位置
    pub fn position(&self) -> [f32; 3] {
        self.position
    }
    
    /// 获取法线
    pub fn normal(&self) -> [f32; 3] {
        self.normal
    }
    
    /// 获取 UV
    pub fn uv(&self) -> [f32; 2] {
        self.uv
    }
}
