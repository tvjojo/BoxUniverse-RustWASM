//! # BoxEngine Core
//!
//! BoxEngine 核心模块：引擎初始化、生命周期管理。
//!
//! ## 概述
//!
//! `boxengine-core` 提供了 BoxEngine 的核心功能，包括：
//! - 引擎初始化和配置
//! - 生命周期管理（启动、暂停、恢复、销毁）
//! - 事件系统
//! - 时间管理
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_core::{Engine, EngineConfig};
//!
//! let config = EngineConfig {
//!     canvas_id: "canvas3d".to_string(),
//!     width: 800,
//!     height: 600,
//!     ..Default::default()
//! };
//!
//! let engine = Engine::new(config).expect("Failed to create engine");
//! ```

mod engine;
mod config;
mod event;
mod time;
mod handle;
pub mod animation;
pub mod math;
pub mod scene_graph;
pub mod error;
pub mod logger;
pub mod profiler;

pub use engine::Engine;
pub use config::{EngineConfig, BackendType};
pub use event::{Event, EventDispatcher};
pub use time::Time;
pub use animation::{
    Action, ActionId, AnimationMixer, Clip, Interpolation, KeyframeTrack, LoopMode, Sample,
    TrackBinding, TrackPath, MAX_COMPONENTS,
};
pub use handle::{Arena, Handle};
pub use math::{Degrees, Radians};
pub use scene_graph::{
    CameraComponent, EventMask, LightComponent, LightKind, MeshComponent, MeshType, NodeEvent,
    NodeId, NodeMeta, SceneGraph, SceneGraphError, SceneNode,
};
pub use error::{BoxError, BoxResult, ErrorContext, WithContext};
pub use logger::{Logger, LogLevel, Timer, init_logger, logger};
pub use profiler::{Profiler, PerformanceMetrics, MemoryStats, format_bytes, format_duration, format_fps};

/// 引擎错误类型
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Initialization failed: {0}")]
    InitFailed(String),
    
    #[error("Renderer error: {0}")]
    RendererError(String),
    
    #[error("Scene error: {0}")]
    SceneError(String),
    
    #[error("Asset error: {0}")]
    AssetError(String),
    
    #[error("Runtime error: {0}")]
    RuntimeError(String),
}

/// 引擎状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    /// 未初始化
    Uninitialized,
    /// 运行中
    Running,
    /// 暂停
    Paused,
    /// 已销毁
    Destroyed,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_engine_creation() {
        let config = EngineConfig::default();
        let engine = Engine::new(config);
        assert!(engine.is_ok());
    }
    
    #[test]
    fn test_engine_state() {
        let config = EngineConfig::default();
        let mut engine = Engine::new(config).unwrap();
        
        assert_eq!(engine.state(), EngineState::Uninitialized);
        
        engine.initialize().unwrap();
        assert_eq!(engine.state(), EngineState::Running);
        
        engine.pause();
        assert_eq!(engine.state(), EngineState::Paused);
        
        engine.resume();
        assert_eq!(engine.state(), EngineState::Running);
        
        engine.destroy();
        assert_eq!(engine.state(), EngineState::Destroyed);
    }
    
    #[test]
    fn test_engine_config() {
        let config = EngineConfig {
            canvas_id: "test_canvas".to_string(),
            width: 1920,
            height: 1080,
            ..Default::default()
        };
        
        assert_eq!(config.canvas_id, "test_canvas");
        assert_eq!(config.width, 1920);
        assert_eq!(config.height, 1080);
    }
    
    #[test]
    fn test_engine_resize() {
        let config = EngineConfig::default();
        let mut engine = Engine::new(config).unwrap();
        
        engine.resize(1920, 1080);
        assert_eq!(engine.config().width, 1920);
        assert_eq!(engine.config().height, 1080);
    }
    
    #[test]
    fn test_engine_update() {
        let config = EngineConfig::default();
        let mut engine = Engine::new(config).unwrap();
        
        engine.initialize().unwrap();
        engine.update(0.016);
        
        assert!(engine.time().total_time() > 0.0);
    }
}
