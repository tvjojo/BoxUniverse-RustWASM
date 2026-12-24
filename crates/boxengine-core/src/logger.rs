//! # BoxEngine Logger
//!
//! 日志和调试系统。

use std::sync::Mutex;
use std::time::Instant;

/// 日志级别
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    /// 追踪
    Trace,
    /// 调试
    Debug,
    /// 信息
    Info,
    /// 警告
    Warn,
    /// 错误
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

/// 日志条目
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
    pub module: String,
    pub timestamp: std::time::SystemTime,
}

/// 日志记录器
pub struct Logger {
    level: LogLevel,
    entries: Mutex<Vec<LogEntry>>,
    max_entries: usize,
}

impl Logger {
    /// 创建新的日志记录器
    pub fn new(level: LogLevel) -> Self {
        Self {
            level,
            entries: Mutex::new(Vec::new()),
            max_entries: 1000,
        }
    }
    
    /// 设置日志级别
    pub fn set_level(&mut self, level: LogLevel) {
        self.level = level;
    }
    
    /// 获取日志级别
    pub fn level(&self) -> LogLevel {
        self.level
    }
    
    /// 记录日志
    pub fn log(&self, level: LogLevel, module: &str, message: &str) {
        if level < self.level {
            return;
        }
        
        let entry = LogEntry {
            level,
            message: message.to_string(),
            module: module.to_string(),
            timestamp: std::time::SystemTime::now(),
        };
        
        // 输出到控制台
        self.output_console(&entry);
        
        // 存储到缓冲区
        let mut entries = self.entries.lock().unwrap();
        entries.push(entry);
        
        // 限制缓冲区大小
        if entries.len() > self.max_entries {
            entries.remove(0);
        }
    }
    
    /// 输出到控制台
    fn output_console(&self, entry: &LogEntry) {
        let level_str = entry.level.as_str();
        let message = format!("[{}] {}: {}", level_str, entry.module, entry.message);
        
        #[cfg(target_arch = "wasm32")]
        {
            use web_sys::console;
            match entry.level {
                LogLevel::Error => console::error_1(&message.into()),
                LogLevel::Warn => console::warn_1(&message.into()),
                LogLevel::Info => console::log_1(&message.into()),
                LogLevel::Debug => console::log_1(&message.into()),
                LogLevel::Trace => console::log_1(&message.into()),
            }
        }
        
        #[cfg(not(target_arch = "wasm32"))]
        {
            match entry.level {
                LogLevel::Error => eprintln!("{}", message),
                LogLevel::Warn => eprintln!("{}", message),
                _ => println!("{}", message),
            }
        }
    }
    
    /// 获取所有日志条目
    pub fn entries(&self) -> Vec<LogEntry> {
        self.entries.lock().unwrap().clone()
    }
    
    /// 清空日志
    pub fn clear(&self) {
        self.entries.lock().unwrap().clear();
    }
    
    /// 获取日志数量
    pub fn count(&self) -> usize {
        self.entries.lock().unwrap().len()
    }
}

/// 全局日志记录器
static GLOBAL_LOGGER: std::sync::OnceLock<Logger> = std::sync::OnceLock::new();

/// 初始化全局日志记录器
pub fn init_logger(level: LogLevel) {
    GLOBAL_LOGGER.get_or_init(|| Logger::new(level));
}

/// 获取全局日志记录器
pub fn logger() -> &'static Logger {
    GLOBAL_LOGGER.get_or_init(|| Logger::new(LogLevel::Info))
}

/// 记录追踪日志
#[macro_export]
macro_rules! log_trace {
    ($module:expr, $($arg:tt)*) => {
        $crate::logger().log($crate::LogLevel::Trace, $module, &format!($($arg)*))
    };
}

/// 记录调试日志
#[macro_export]
macro_rules! log_debug {
    ($module:expr, $($arg:tt)*) => {
        $crate::logger().log($crate::LogLevel::Debug, $module, &format!($($arg)*))
    };
}

/// 记录信息日志
#[macro_export]
macro_rules! log_info {
    ($module:expr, $($arg:tt)*) => {
        $crate::logger().log($crate::LogLevel::Info, $module, &format!($($arg)*))
    };
}

/// 记录警告日志
#[macro_export]
macro_rules! log_warn {
    ($module:expr, $($arg:tt)*) => {
        $crate::logger().log($crate::LogLevel::Warn, $module, &format!($($arg)*))
    };
}

/// 记录错误日志
#[macro_export]
macro_rules! log_error {
    ($module:expr, $($arg:tt)*) => {
        $crate::logger().log($crate::LogLevel::Error, $module, &format!($($arg)*))
    };
}

/// 性能计时器
pub struct Timer {
    name: String,
    start: Instant,
}

impl Timer {
    /// 创建新的计时器
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            start: Instant::now(),
        }
    }
    
    /// 获取已用时间（毫秒）
    pub fn elapsed_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }
    
    /// 停止计时器并返回已用时间
    pub fn stop(self) -> f64 {
        let elapsed = self.elapsed_ms();
        log_debug!("Timer", "{}: {:.2}ms", self.name, elapsed);
        elapsed
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        log_debug!("Timer", "{}: {:.2}ms", self.name, self.elapsed_ms());
    }
}

/// 创建计时器的宏
#[macro_export]
macro_rules! timer {
    ($name:expr) => {
        $crate::Timer::new($name)
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_logger() {
        let logger = Logger::new(LogLevel::Debug);
        
        logger.log(LogLevel::Info, "test", "test message");
        logger.log(LogLevel::Debug, "test", "debug message");
        logger.log(LogLevel::Error, "test", "error message");
        
        assert_eq!(logger.count(), 3);
        
        let entries = logger.entries();
        assert_eq!(entries[0].level, LogLevel::Info);
        assert_eq!(entries[1].level, LogLevel::Debug);
        assert_eq!(entries[2].level, LogLevel::Error);
    }
    
    #[test]
    fn test_logger_level_filter() {
        let logger = Logger::new(LogLevel::Warn);
        
        logger.log(LogLevel::Info, "test", "info message");
        logger.log(LogLevel::Warn, "test", "warn message");
        logger.log(LogLevel::Error, "test", "error message");
        
        // Info should be filtered out
        assert_eq!(logger.count(), 2);
    }
    
    #[test]
    fn test_timer() {
        let timer = Timer::new("test");
        std::thread::sleep(std::time::Duration::from_millis(10));
        let elapsed = timer.stop();
        assert!(elapsed >= 10.0);
    }
}
