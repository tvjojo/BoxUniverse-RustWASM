//! # BoxEngine Profiler
//!
//! 性能分析和内存管理模块。

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 性能指标
#[derive(Debug, Clone)]
pub struct PerformanceMetrics {
    /// 帧时间（毫秒）
    pub frame_time: f64,
    /// FPS
    pub fps: f64,
    /// 渲染时间（毫秒）
    pub render_time: f64,
    /// 物理时间（毫秒）
    pub physics_time: f64,
    /// 动画时间（毫秒）
    pub animation_time: f64,
    /// 粒子时间（毫秒）
    pub particle_time: f64,
    /// 绘制调用次数
    pub draw_calls: u32,
    /// 顶点数
    pub vertices: u32,
    /// 三角形数
    pub triangles: u32,
}

impl Default for PerformanceMetrics {
    fn default() -> Self {
        Self {
            frame_time: 0.0,
            fps: 0.0,
            render_time: 0.0,
            physics_time: 0.0,
            animation_time: 0.0,
            particle_time: 0.0,
            draw_calls: 0,
            vertices: 0,
            triangles: 0,
        }
    }
}

/// 内存统计
#[derive(Debug, Clone)]
pub struct MemoryStats {
    /// 总分配字节数
    pub total_allocated: usize,
    /// 当前使用字节数
    pub current_usage: usize,
    /// 峰值使用字节数
    pub peak_usage: usize,
    /// 分配次数
    pub allocation_count: u32,
    /// 释放次数
    pub deallocation_count: u32,
}

impl Default for MemoryStats {
    fn default() -> Self {
        Self {
            total_allocated: 0,
            current_usage: 0,
            peak_usage: 0,
            allocation_count: 0,
            deallocation_count: 0,
        }
    }
}

/// 性能分析器
pub struct Profiler {
    metrics: PerformanceMetrics,
    memory: MemoryStats,
    frame_times: Vec<f64>,
    max_frame_times: usize,
    last_frame_time: Instant,
    custom_timers: HashMap<String, Duration>,
}

impl Profiler {
    /// 创建新的性能分析器
    pub fn new() -> Self {
        Self {
            metrics: PerformanceMetrics::default(),
            memory: MemoryStats::default(),
            frame_times: Vec::new(),
            max_frame_times: 100,
            last_frame_time: Instant::now(),
            custom_timers: HashMap::new(),
        }
    }
    
    /// 开始帧
    pub fn begin_frame(&mut self) {
        self.last_frame_time = Instant::now();
        self.metrics.draw_calls = 0;
        self.metrics.vertices = 0;
        self.metrics.triangles = 0;
    }
    
    /// 结束帧
    pub fn end_frame(&mut self) {
        let frame_time = self.last_frame_time.elapsed().as_secs_f64() * 1000.0;
        self.metrics.frame_time = frame_time;
        
        self.frame_times.push(frame_time);
        if self.frame_times.len() > self.max_frame_times {
            self.frame_times.remove(0);
        }
        
        // 计算平均 FPS
        if !self.frame_times.is_empty() {
            let avg_frame_time = self.frame_times.iter().sum::<f64>() / self.frame_times.len() as f64;
            self.metrics.fps = 1000.0 / avg_frame_time;
        }
    }
    
    /// 记录绘制调用
    pub fn record_draw_call(&mut self, vertices: u32, triangles: u32) {
        self.metrics.draw_calls += 1;
        self.metrics.vertices += vertices;
        self.metrics.triangles += triangles;
    }
    
    /// 设置渲染时间
    pub fn set_render_time(&mut self, time: f64) {
        self.metrics.render_time = time;
    }
    
    /// 设置物理时间
    pub fn set_physics_time(&mut self, time: f64) {
        self.metrics.physics_time = time;
    }
    
    /// 设置动画时间
    pub fn set_animation_time(&mut self, time: f64) {
        self.metrics.animation_time = time;
    }
    
    /// 设置粒子时间
    pub fn set_particle_time(&mut self, time: f64) {
        self.metrics.particle_time = time;
    }
    
    /// 获取性能指标
    pub fn metrics(&self) -> &PerformanceMetrics {
        &self.metrics
    }
    
    /// 开始自定义计时
    pub fn begin_timer(&mut self, name: &str) {
        self.custom_timers.insert(name.to_string(), Duration::ZERO);
    }
    
    /// 结束自定义计时
    pub fn end_timer(&mut self, name: &str) {
        if let Some(timer) = self.custom_timers.get_mut(name) {
            *timer = Duration::from_secs_f64(timer.as_secs_f64());
        }
    }
    
    /// 获取自定义计时结果
    pub fn get_timer(&self, name: &str) -> Option<Duration> {
        self.custom_timers.get(name).copied()
    }
    
    /// 记录内存分配
    pub fn allocate(&mut self, size: usize) {
        self.memory.total_allocated += size;
        self.memory.current_usage += size;
        self.memory.allocation_count += 1;
        
        if self.memory.current_usage > self.memory.peak_usage {
            self.memory.peak_usage = self.memory.current_usage;
        }
    }
    
    /// 记录内存释放
    pub fn deallocate(&mut self, size: usize) {
        self.memory.current_usage = self.memory.current_usage.saturating_sub(size);
        self.memory.deallocation_count += 1;
    }
    
    /// 获取内存统计
    pub fn memory_stats(&self) -> &MemoryStats {
        &self.memory
    }
    
    /// 重置统计
    pub fn reset(&mut self) {
        self.metrics = PerformanceMetrics::default();
        self.memory = MemoryStats::default();
        self.frame_times.clear();
        self.custom_timers.clear();
    }
}

impl Default for Profiler {
    fn default() -> Self {
        Self::new()
    }
}

/// 格式化字节大小
pub fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.2} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

/// 格式化时间
pub fn format_duration(ms: f64) -> String {
    if ms < 1.0 {
        format!("{:.2} µs", ms * 1000.0)
    } else if ms < 1000.0 {
        format!("{:.2} ms", ms)
    } else {
        format!("{:.2} s", ms / 1000.0)
    }
}

/// 格式化 FPS
pub fn format_fps(fps: f64) -> String {
    if fps >= 1000.0 {
        format!("{:.1}K FPS", fps / 1000.0)
    } else {
        format!("{:.1} FPS", fps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_profiler() {
        let mut profiler = Profiler::new();
        
        profiler.begin_frame();
        std::thread::sleep(Duration::from_millis(16));
        profiler.record_draw_call(1000, 500);
        profiler.end_frame();
        
        let metrics = profiler.metrics();
        assert!(metrics.frame_time >= 16.0);
        assert!(metrics.fps > 0.0);
        assert_eq!(metrics.draw_calls, 1);
        assert_eq!(metrics.vertices, 1000);
        assert_eq!(metrics.triangles, 500);
    }
    
    #[test]
    fn test_memory_tracking() {
        let mut profiler = Profiler::new();
        
        profiler.allocate(1024);
        profiler.allocate(2048);
        
        assert_eq!(profiler.memory_stats().current_usage, 3072);
        assert_eq!(profiler.memory_stats().peak_usage, 3072);
        assert_eq!(profiler.memory_stats().allocation_count, 2);
        
        profiler.deallocate(1024);
        
        assert_eq!(profiler.memory_stats().current_usage, 2048);
        assert_eq!(profiler.memory_stats().deallocation_count, 1);
    }
    
    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GB");
    }
    
    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(0.5), "500.00 µs");
        assert_eq!(format_duration(16.67), "16.67 ms");
        assert_eq!(format_duration(1000.0), "1.00 s");
    }
    
    #[test]
    fn test_format_fps() {
        assert_eq!(format_fps(60.0), "60.0 FPS");
        assert_eq!(format_fps(144.0), "144.0 FPS");
        assert_eq!(format_fps(1200.0), "1.2K FPS");
    }
}
