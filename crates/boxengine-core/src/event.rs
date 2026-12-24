//! 事件系统

use std::collections::HashMap;

/// 引擎事件
#[derive(Debug, Clone)]
pub enum Event {
    /// 引擎初始化完成
    EngineInit,
    /// 引擎暂停
    Pause,
    /// 引擎恢复
    Resume,
    /// 引擎销毁
    Destroy,
    /// 窗口大小改变
    Resize(u32, u32),
    /// 每帧更新
    Update(f32),
    /// 场景加载完成
    SceneLoaded(String),
    /// 自定义事件
    Custom(String, serde_json::Value),
}

/// 事件回调类型
type EventCallback = Box<dyn Fn(&Event) + 'static>;

/// 事件调度器
pub struct EventDispatcher {
    listeners: HashMap<String, Vec<EventCallback>>,
}

impl EventDispatcher {
    /// 创建新的事件调度器
    pub fn new() -> Self {
        Self {
            listeners: HashMap::new(),
        }
    }
    
    /// 注册事件监听器
    pub fn on(&mut self, event_name: &str, callback: impl Fn(&Event) + 'static) {
        self.listeners
            .entry(event_name.to_string())
            .or_default()
            .push(Box::new(callback));
    }
    
    /// 分发事件
    pub fn dispatch(&self, event: Event) {
        let event_name = match &event {
            Event::EngineInit => "engine_init",
            Event::Pause => "pause",
            Event::Resume => "resume",
            Event::Destroy => "destroy",
            Event::Resize(_, _) => "resize",
            Event::Update(_) => "update",
            Event::SceneLoaded(_) => "scene_loaded",
            Event::Custom(name, _) => name,
        };
        
        if let Some(callbacks) = self.listeners.get(event_name) {
            for callback in callbacks {
                callback(&event);
            }
        }
    }
    
    /// 移除事件监听器
    pub fn off(&mut self, event_name: &str) {
        self.listeners.remove(event_name);
    }
    
    /// 清除所有监听器
    pub fn clear(&mut self) {
        self.listeners.clear();
    }
}

impl Default for EventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}
