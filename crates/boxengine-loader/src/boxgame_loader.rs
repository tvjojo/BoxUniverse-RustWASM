//! .boxgame 文件加载器

use crate::{LoadError, LoadOptions, LoadedScene, LoadedObject, LoadedLight, LoadedCamera};

/// .boxgame 文件加载器
pub struct BoxGameLoader;

impl BoxGameLoader {
    /// 创建新的加载器
    pub fn new() -> Self {
        Self
    }
    
    /// 加载 .boxgame 文件
    pub fn load(&self, path: &str, options: &LoadOptions) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading .boxgame file: {}", path);
        
        let bytes = std::fs::read(path)
            .map_err(|_| LoadError::FileNotFound(path.to_string()))?;
        
        self.load_from_bytes(&bytes, options)
    }
    
    /// 从字节加载
    pub fn load_from_bytes(&self, bytes: &[u8], _options: &LoadOptions) -> Result<LoadedScene, LoadError> {
        if bytes.len() < 16 {
            return Err(LoadError::InvalidFormat("File too small".to_string()));
        }
        
        // 检查魔数
        if &bytes[0..4] != b"BOXU" {
            return Err(LoadError::InvalidFormat("Invalid magic number".to_string()));
        }
        
        // 解析头部
        let version = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let payload_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        
        tracing::info!("BoxGame version: {}, payload length: {}", version, payload_len);
        
        // TODO: 实际解析 payload
        // 目前返回一个示例场景
        Ok(LoadedScene {
            name: "Loaded Scene".to_string(),
            objects: vec![
                LoadedObject {
                    name: "ground".to_string(),
                    parent: None,
                    position: [0.0, -0.5, 0.0],
                    rotation: [0.0, 0.0, 0.0],
                    scale: [10.0, 1.0, 10.0],
                    mesh: Some("plane".to_string()),
                    material: Some("default".to_string()),
                },
            ],
            lights: vec![
                LoadedLight {
                    name: "sun".to_string(),
                    light_type: "directional".to_string(),
                    position: [0.0, 0.0, 0.0],
                    direction: [0.5, 1.0, 0.3],
                    color: [1.0, 0.95, 0.8],
                    intensity: 1.5,
                },
            ],
            cameras: vec![
                LoadedCamera {
                    name: "main".to_string(),
                    position: [5.0, 5.0, 5.0],
                    target: [0.0, 0.0, 0.0],
                    fov: 45.0,
                },
            ],
            meshes: Vec::new(),
        })
    }
}

impl Default for BoxGameLoader {
    fn default() -> Self {
        Self::new()
    }
}
