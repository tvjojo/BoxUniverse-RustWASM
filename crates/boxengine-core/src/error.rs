//! # BoxEngine Error
//!
//! 统一的错误处理模块。

use std::fmt;

/// BoxEngine 错误类型
#[derive(Debug, Clone)]
pub enum BoxError {
    /// 初始化错误
    Init(String),
    /// 渲染错误
    Render(String),
    /// 场景错误
    Scene(String),
    /// 物理错误
    Physics(String),
    /// 动画错误
    Animation(String),
    /// 粒子错误
    Particle(String),
    /// 资源加载错误
    Asset(String),
    /// IO 错误
    Io(String),
    /// 序列化错误
    Serialize(String),
    /// 类型转换错误
    TypeCast(String),
    /// 超出范围错误
    OutOfBounds(String),
    /// 无效参数错误
    InvalidArgument(String),
    /// 不支持的操作错误
    Unsupported(String),
    /// 自定义错误
    Custom(String),
}

impl fmt::Display for BoxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BoxError::Init(msg) => write!(f, "Initialization error: {}", msg),
            BoxError::Render(msg) => write!(f, "Render error: {}", msg),
            BoxError::Scene(msg) => write!(f, "Scene error: {}", msg),
            BoxError::Physics(msg) => write!(f, "Physics error: {}", msg),
            BoxError::Animation(msg) => write!(f, "Animation error: {}", msg),
            BoxError::Particle(msg) => write!(f, "Particle error: {}", msg),
            BoxError::Asset(msg) => write!(f, "Asset error: {}", msg),
            BoxError::Io(msg) => write!(f, "IO error: {}", msg),
            BoxError::Serialize(msg) => write!(f, "Serialization error: {}", msg),
            BoxError::TypeCast(msg) => write!(f, "Type cast error: {}", msg),
            BoxError::OutOfBounds(msg) => write!(f, "Out of bounds: {}", msg),
            BoxError::InvalidArgument(msg) => write!(f, "Invalid argument: {}", msg),
            BoxError::Unsupported(msg) => write!(f, "Unsupported operation: {}", msg),
            BoxError::Custom(msg) => write!(f, "Error: {}", msg),
        }
    }
}

impl std::error::Error for BoxError {}

impl From<std::io::Error> for BoxError {
    fn from(err: std::io::Error) -> Self {
        BoxError::Io(err.to_string())
    }
}

impl From<serde_json::Error> for BoxError {
    fn from(err: serde_json::Error) -> Self {
        BoxError::Serialize(err.to_string())
    }
}

impl From<BoxError> for String {
    fn from(err: BoxError) -> String {
        err.to_string()
    }
}

/// 结果类型别名
pub type BoxResult<T> = Result<T, BoxError>;

/// 错误上下文
#[derive(Debug, Clone)]
pub struct ErrorContext {
    pub file: String,
    pub line: u32,
    pub function: String,
    pub message: String,
}

impl ErrorContext {
    pub fn new(file: &str, line: u32, function: &str, message: &str) -> Self {
        Self {
            file: file.to_string(),
            line,
            function: function.to_string(),
            message: message.to_string(),
        }
    }
}

impl fmt::Display for ErrorContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{} in {}: {}", self.file, self.line, self.function, self.message)
    }
}

/// 错误上下文 trait
pub trait WithContext<T> {
    fn with_context(self, context: ErrorContext) -> BoxResult<T>;
}

impl<T, E: std::fmt::Display> WithContext<T> for Result<T, E> {
    fn with_context(self, context: ErrorContext) -> BoxResult<T> {
        self.map_err(|e| BoxError::Custom(format!("{}: {}", context, e)))
    }
}

/// 创建错误的宏
#[macro_export]
macro_rules! box_error {
    ($kind:ident, $msg:expr) => {
        BoxError::$kind($msg.to_string())
    };
    ($kind:ident, $fmt:expr, $($arg:tt)*) => {
        BoxError::$kind(format!($fmt, $($arg)*))
    };
}

/// 创建结果的宏
#[macro_export]
macro_rules! box_result {
    ($kind:ident, $msg:expr) => {
        Err(BoxError::$kind($msg.to_string()))
    };
    ($kind:ident, $fmt:expr, $($arg:tt)*) => {
        Err(BoxError::$kind(format!($fmt, $($arg)*)))
    };
}

/// 创建错误上下文的宏
#[macro_export]
macro_rules! context {
    ($msg:expr) => {
        ErrorContext::new(file!(), line!(), module_path!(), $msg)
    };
    ($fmt:expr, $($arg:tt)*) => {
        ErrorContext::new(file!(), line!(), module_path!(), &format!($fmt, $($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_error_display() {
        let err = BoxError::Init("test error".to_string());
        assert_eq!(err.to_string(), "Initialization error: test error");
    }
    
    #[test]
    fn test_error_from_io() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err: BoxError = io_err.into();
        assert!(err.to_string().contains("IO error"));
    }
    
    #[test]
    fn test_error_context() {
        let ctx = ErrorContext::new("test.rs", 42, "test_fn", "test message");
        assert!(ctx.to_string().contains("test.rs:42"));
        assert!(ctx.to_string().contains("test_fn"));
    }
    
    #[test]
    fn test_box_error_macro() {
        let err = box_error!(Init, "test error");
        assert!(matches!(err, BoxError::Init(_)));
        
        let err = box_error!(Render, "error {}: {}", "code", 42);
        assert!(matches!(err, BoxError::Render(_)));
    }
}
