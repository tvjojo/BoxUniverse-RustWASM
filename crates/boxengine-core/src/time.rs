//! 时间管理

/// 时间管理器
pub struct Time {
    /// 当前时间（秒）
    current_time: f32,
    /// 上一帧时间
    last_time: f32,
    /// 帧间隔时间
    delta_time: f32,
    /// 帧率
    fps: f32,
    /// 帧率采样计数器
    fps_counter: u32,
    /// 帧率采样时间
    fps_sample_time: f32,
    /// 总运行时间
    total_time: f32,
    /// 帧数
    frame_count: u64,
}

impl Time {
    /// 创建新的时间管理器
    pub fn new() -> Self {
        Self {
            current_time: 0.0,
            last_time: 0.0,
            delta_time: 0.0,
            fps: 0.0,
            fps_counter: 0,
            fps_sample_time: 0.0,
            total_time: 0.0,
            frame_count: 0,
        }
    }
    
    /// 更新时间状态
    pub fn update(&mut self, delta_time: f32) {
        self.delta_time = delta_time;
        self.current_time += delta_time;
        self.total_time += delta_time;
        self.frame_count += 1;
        
        // 更新帧率
        self.fps_counter += 1;
        self.fps_sample_time += delta_time;
        
        if self.fps_sample_time >= 1.0 {
            self.fps = self.fps_counter as f32 / self.fps_sample_time;
            self.fps_counter = 0;
            self.fps_sample_time = 0.0;
        }
    }
    
    /// 获取当前时间（秒）
    pub fn current_time(&self) -> f32 {
        self.current_time
    }
    
    /// 获取帧间隔时间（秒）
    pub fn delta_time(&self) -> f32 {
        self.delta_time
    }
    
    /// 获取帧率
    pub fn fps(&self) -> f32 {
        self.fps
    }
    
    /// 获取总运行时间
    pub fn total_time(&self) -> f32 {
        self.total_time
    }
    
    /// 获取总帧数
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }
    
    /// 重置时间状态
    pub fn reset(&mut self) {
        self.current_time = 0.0;
        self.last_time = 0.0;
        self.delta_time = 0.0;
        self.fps = 0.0;
        self.fps_counter = 0;
        self.fps_sample_time = 0.0;
        self.total_time = 0.0;
        self.frame_count = 0;
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}
