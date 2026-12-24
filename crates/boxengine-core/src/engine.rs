//! 引擎核心实现

use crate::{EngineConfig, EngineError, EngineState, EventDispatcher, Time};

/// 引擎核心结构
pub struct Engine {
    config: EngineConfig,
    state: EngineState,
    time: Time,
    event_dispatcher: EventDispatcher,
}

impl Engine {
    /// 创建新的引擎实例
    pub fn new(config: EngineConfig) -> Result<Self, EngineError> {
        tracing::info!("Creating BoxEngine with config: {:?}", config);
        
        Ok(Self {
            config,
            state: EngineState::Uninitialized,
            time: Time::new(),
            event_dispatcher: EventDispatcher::new(),
        })
    }
    
    /// 获取引擎配置
    pub fn config(&self) -> &EngineConfig {
        &self.config
    }
    
    /// 获取引擎状态
    pub fn state(&self) -> EngineState {
        self.state
    }
    
    /// 获取时间管理器
    pub fn time(&self) -> &Time {
        &self.time
    }
    
    /// 获取事件调度器
    pub fn events(&self) -> &EventDispatcher {
        &self.event_dispatcher
    }
    
    /// 获取可变事件调度器
    pub fn events_mut(&mut self) -> &mut EventDispatcher {
        &mut self.event_dispatcher
    }
    
    /// 初始化引擎
    pub fn initialize(&mut self) -> Result<(), EngineError> {
        tracing::info!("Initializing BoxEngine");
        self.state = EngineState::Running;
        self.event_dispatcher.dispatch(crate::Event::EngineInit);
        Ok(())
    }
    
    /// 更新引擎状态
    pub fn update(&mut self, delta_time: f32) {
        if self.state != EngineState::Running {
            return;
        }
        
        self.time.update(delta_time);
        self.event_dispatcher.dispatch(crate::Event::Update(delta_time));
    }
    
    /// 暂停引擎
    pub fn pause(&mut self) {
        if self.state == EngineState::Running {
            self.state = EngineState::Paused;
            self.event_dispatcher.dispatch(crate::Event::Pause);
        }
    }
    
    /// 恢复引擎
    pub fn resume(&mut self) {
        if self.state == EngineState::Paused {
            self.state = EngineState::Running;
            self.event_dispatcher.dispatch(crate::Event::Resume);
        }
    }
    
    /// 销毁引擎
    pub fn destroy(&mut self) {
        tracing::info!("Destroying BoxEngine");
        self.state = EngineState::Destroyed;
        self.event_dispatcher.dispatch(crate::Event::Destroy);
    }
    
    /// 调整渲染尺寸
    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        self.event_dispatcher.dispatch(crate::Event::Resize(width, height));
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if self.state != EngineState::Destroyed {
            self.destroy();
        }
    }
}
