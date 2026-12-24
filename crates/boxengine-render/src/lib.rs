//! # BoxEngine Render
//!
//! 渲染器抽象层：为 WebGPU/WebGL 提供统一的渲染接口。
//!
//! ## 概述
//!
//! `boxengine-render` 提供了 BoxEngine 的渲染抽象层，包括：
//! - 统一的渲染器接口
//! - WebGPU 和 WebGL2 双后端支持
//! - 基础渲染功能（清屏、绘制、呈现）
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_render::{Renderer, WebRenderer, RenderConfig};
//!
//! let config = RenderConfig::default();
//! let mut renderer = WebRenderer::new(config).expect("Failed to create renderer");
//! renderer.clear(0.0, 0.0, 0.0, 1.0);
//! renderer.present();
//! ```

mod graph;
mod renderer;
mod web_renderer;
mod types;

pub use graph::{
    ColorAttachment, DepthAttachment, ExecutionPlan, GraphError, LoadOp, PassId, PassNode,
    RenderGraph, ResourceDesc, ResourceId, StoreOp, TextureDesc, TextureFormat, TextureUsage,
    Viewport,
};
pub use renderer::{Renderer, BackendType, RenderConfig};
pub use web_renderer::WebRenderer;
pub use types::*;

/// 渲染器错误类型
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("Initialization failed: {0}")]
    InitFailed(String),
    
    #[error("GPU error: {0}")]
    GpuError(String),
    
    #[error("Shader error: {0}")]
    ShaderError(String),
    
    #[error("Texture error: {0}")]
    TextureError(String),
    
    #[error("Buffer error: {0}")]
    BufferError(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    
    #[test]
    fn test_render_config_default() {
        let config = RenderConfig::default();
        assert_eq!(config.width, 800);
        assert_eq!(config.height, 600);
        assert!(config.antialias);
        assert!(!config.alpha);
    }
    
    #[test]
    fn test_backend_type() {
        let webgpu = BackendType::WebGPU;
        let webgl = BackendType::WebGL2;
        
        assert_ne!(webgpu, webgl);
    }
    
    #[test]
    fn test_vertex_creation() {
        let vertex = Vertex::new([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.5, 0.5]);
        assert_eq!(vertex.position, [1.0, 2.0, 3.0]);
        assert_eq!(vertex.normal, [0.0, 1.0, 0.0]);
        assert_eq!(vertex.color, [1.0, 0.0, 0.0]);
        assert_eq!(vertex.uv, [0.5, 0.5]);
    }
    
    #[test]
    fn test_light_creation() {
        let directional = Light::directional(Vec3::new(0.5, 1.0, 0.3), [1.0, 1.0, 1.0], 1.5);
        assert_eq!(directional.light_type, LightType::Directional);
        assert_eq!(directional.intensity, 1.5);
        
        let point = Light::point(Vec3::new(0.0, 5.0, 0.0), [1.0, 0.0, 0.0], 2.0, 100.0);
        assert_eq!(point.light_type, LightType::Point);
    }
    
    #[test]
    fn test_material_default() {
        let material = Material::default();
        assert_eq!(material.base_color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(material.roughness, 0.5);
        assert_eq!(material.metallic, 0.0);
    }
}
