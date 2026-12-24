//! 引擎配置

use serde::{Deserialize, Serialize};

/// 渲染后端类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackendType {
    /// 自动选择（优先 WebGPU，回退 WebGL2）
    Auto,
    /// WebGPU
    WebGPU,
    /// WebGL2
    WebGL2,
}

/// 引擎配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    /// Canvas 元素 ID
    pub canvas_id: String,
    /// 渲染宽度
    pub width: u32,
    /// 渲染高度
    pub height: u32,
    /// 渲染后端
    pub backend: BackendType,
    /// 是否启用抗锯齿
    pub antialias: bool,
    /// 是否启用透明背景
    pub alpha: bool,
    /// 像素比率
    pub pixel_ratio: f32,
    /// 是否启用调试模式
    pub debug: bool,
    /// 最大帧率
    pub max_fps: u32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            canvas_id: "canvas".to_string(),
            width: 800,
            height: 600,
            backend: BackendType::Auto,
            antialias: true,
            alpha: false,
            pixel_ratio: 1.0,
            debug: false,
            max_fps: 60,
        }
    }
}

impl EngineConfig {
    /// 从 JSON 字符串解析配置
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
    
    /// 序列化为 JSON 字符串
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}
