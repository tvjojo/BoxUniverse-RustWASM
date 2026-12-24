//! 渲染器接口定义

/// 渲染器接口
pub trait Renderer {
    /// 获取后端类型
    fn backend(&self) -> BackendType;
    
    /// 清屏
    fn clear(&mut self, r: f32, g: f32, b: f32, a: f32);
    
    /// 呈现一帧
    fn present(&mut self);
    
    /// 调整渲染尺寸
    fn resize(&mut self, width: u32, height: u32);
    
    /// 设置视口
    fn set_viewport(&mut self, x: u32, y: u32, width: u32, height: u32);
    
    /// 获取渲染宽度
    fn width(&self) -> u32;
    
    /// 获取渲染高度
    fn height(&self) -> u32;
    
    /// 获取后端名称
    fn backend_name(&self) -> &str {
        match self.backend() {
            BackendType::WebGPU => "WebGPU",
            BackendType::WebGL2 => "WebGL2",
        }
    }
}

/// 渲染后端类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendType {
    /// WebGPU
    WebGPU,
    /// WebGL2
    WebGL2,
}

/// 渲染配置
#[derive(Debug, Clone)]
pub struct RenderConfig {
    /// Canvas 元素 ID
    pub canvas_id: String,
    /// 渲染宽度
    pub width: u32,
    /// 渲染高度
    pub height: u32,
    /// 是否启用抗锯齿
    pub antialias: bool,
    /// 是否启用透明背景
    pub alpha: bool,
    /// 像素比率
    pub pixel_ratio: f32,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            canvas_id: "canvas".to_string(),
            width: 800,
            height: 600,
            antialias: true,
            alpha: false,
            pixel_ratio: 1.0,
        }
    }
}
