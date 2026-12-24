//! .boxscene 文件加载器

use crate::{LoadError, LoadOptions, LoadedScene, LoadedObject, LoadedLight, LoadedCamera};
use serde_json::Value;

/// .boxscene 文件加载器
pub struct BoxSceneLoader;

impl BoxSceneLoader {
    /// 创建新的加载器
    pub fn new() -> Self {
        Self
    }
    
    /// 加载 .boxscene 文件
    pub fn load(&self, path: &str, options: &LoadOptions) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading .boxscene file: {}", path);
        
        let content = std::fs::read_to_string(path)
            .map_err(|_| LoadError::FileNotFound(path.to_string()))?;
        
        self.load_from_json(&content, options)
    }
    
    /// 从字节加载
    pub fn load_from_bytes(&self, bytes: &[u8], options: &LoadOptions) -> Result<LoadedScene, LoadError> {
        let content = String::from_utf8(bytes.to_vec())
            .map_err(|e| LoadError::ParseError(e.to_string()))?;
        
        self.load_from_json(&content, options)
    }
    
    /// 从 JSON 加载
    pub fn load_from_json(&self, json: &str, _options: &LoadOptions) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading scene from JSON");
        
        let value: Value = serde_json::from_str(json)
            .map_err(|e| LoadError::ParseError(e.to_string()))?;
        
        let name = value.get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Untitled")
            .to_string();
        
        let mut objects = Vec::new();
        let mut lights = Vec::new();
        let mut cameras = Vec::new();
        
        // 解析对象
        if let Some(objs) = value.get("objects").and_then(|v| v.as_array()) {
            for obj in objs {
                if let Some(obj) = self.parse_object(obj) {
                    objects.push(obj);
                }
            }
        }
        
        // 解析灯光
        if let Some(ls) = value.get("lights").and_then(|v| v.as_array()) {
            for light in ls {
                if let Some(light) = self.parse_light(light) {
                    lights.push(light);
                }
            }
        }
        
        // 解析相机
        if let Some(cs) = value.get("cameras").and_then(|v| v.as_array()) {
            for camera in cs {
                if let Some(camera) = self.parse_camera(camera) {
                    cameras.push(camera);
                }
            }
        }
        
        Ok(LoadedScene {
            name,
            objects,
            lights,
            cameras,
            meshes: Vec::new(),
        })
    }
    
    fn parse_object(&self, value: &Value) -> Option<LoadedObject> {
        let name = value.get("name")?.as_str()?.to_string();
        
        let position = self.parse_vec3(value.get("position")?).unwrap_or([0.0, 0.0, 0.0]);
        let rotation = self.parse_vec3(value.get("rotation")?).unwrap_or([0.0, 0.0, 0.0]);
        let scale = self.parse_vec3(value.get("scale")?).unwrap_or([1.0, 1.0, 1.0]);
        
        let mesh = value.get("mesh").and_then(|v| v.as_str()).map(|s| s.to_string());
        let material = value.get("material").and_then(|v| v.as_str()).map(|s| s.to_string());
        
        Some(LoadedObject {
            name,
            parent: None,
            position,
            rotation,
            scale,
            mesh,
            material,
        })
    }
    
    fn parse_light(&self, value: &Value) -> Option<LoadedLight> {
        let name = value.get("name")?.as_str()?.to_string();
        let light_type = value.get("type")?.as_str()?.to_string();
        
        let position = self.parse_vec3(value.get("position")?).unwrap_or([0.0, 0.0, 0.0]);
        let direction = self.parse_vec3(value.get("direction")?).unwrap_or([0.0, -1.0, 0.0]);
        let color = self.parse_vec3(value.get("color")?).unwrap_or([1.0, 1.0, 1.0]);
        let intensity = value.get("intensity")?.as_f64().unwrap_or(1.0) as f32;
        
        Some(LoadedLight {
            name,
            light_type,
            position,
            direction,
            color,
            intensity,
        })
    }
    
    fn parse_camera(&self, value: &Value) -> Option<LoadedCamera> {
        let name = value.get("name")?.as_str()?.to_string();
        
        let position = self.parse_vec3(value.get("position")?).unwrap_or([0.0, 0.0, 5.0]);
        let target = self.parse_vec3(value.get("target")?).unwrap_or([0.0, 0.0, 0.0]);
        let fov = value.get("fov")?.as_f64().unwrap_or(45.0) as f32;
        
        Some(LoadedCamera {
            name,
            position,
            target,
            fov,
        })
    }
    
    fn parse_vec3(&self, value: &Value) -> Option<[f32; 3]> {
        if let Some(arr) = value.as_array() {
            if arr.len() >= 3 {
                let x = arr[0].as_f64()? as f32;
                let y = arr[1].as_f64()? as f32;
                let z = arr[2].as_f64()? as f32;
                return Some([x, y, z]);
            }
        }
        None
    }
}

impl Default for BoxSceneLoader {
    fn default() -> Self {
        Self::new()
    }
}
