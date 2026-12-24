//! 场景实现

use std::collections::HashMap;
use crate::SceneObject;

/// 场景
pub struct Scene {
    name: String,
    objects: HashMap<String, SceneObject>,
    enabled: bool,
}

impl Scene {
    /// 创建新场景
    pub fn new(name: String) -> Self {
        Self {
            name,
            objects: HashMap::new(),
            enabled: true,
        }
    }
    
    /// 获取场景名称
    pub fn name(&self) -> &str {
        &self.name
    }
    
    /// 设置场景启用状态
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    
    /// 检查场景是否启用
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    
    /// 添加对象
    pub fn add_object(&mut self, name: &str) -> &mut SceneObject {
        let obj = SceneObject::new(name.to_string());
        self.objects.insert(name.to_string(), obj);
        self.objects.get_mut(name).unwrap()
    }
    
    /// 获取对象
    pub fn get_object(&self, name: &str) -> Option<&SceneObject> {
        self.objects.get(name)
    }
    
    /// 获取可变对象
    pub fn get_object_mut(&mut self, name: &str) -> Option<&mut SceneObject> {
        self.objects.get_mut(name)
    }
    
    /// 移除对象
    pub fn remove_object(&mut self, name: &str) -> Option<SceneObject> {
        self.objects.remove(name)
    }
    
    /// 检查对象是否存在
    pub fn has_object(&self, name: &str) -> bool {
        self.objects.contains_key(name)
    }
    
    /// 获取所有对象名称
    pub fn object_names(&self) -> Vec<&str> {
        self.objects.keys().map(|s| s.as_str()).collect()
    }
    
    /// 对象数量
    pub fn object_count(&self) -> usize {
        self.objects.len()
    }
    
    /// 遍历所有对象
    pub fn for_each_object<F>(&self, mut f: F)
    where
        F: FnMut(&SceneObject),
    {
        for obj in self.objects.values() {
            f(obj);
        }
    }
    
    /// 遍历所有可变对象
    pub fn for_each_object_mut<F>(&mut self, mut f: F)
    where
        F: FnMut(&mut SceneObject),
    {
        for obj in self.objects.values_mut() {
            f(obj);
        }
    }
    
    /// 更新场景
    pub fn update(&mut self, delta_time: f32) {
        if !self.enabled {
            return;
        }
        
        for obj in self.objects.values_mut() {
            obj.update(delta_time);
        }
    }
    
    /// 清空场景
    pub fn clear(&mut self) {
        self.objects.clear();
    }
    
    /// 序列化为 JSON
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let data = SceneData {
            name: self.name.clone(),
            enabled: self.enabled,
            objects: self.objects.keys().cloned().collect(),
        };
        serde_json::to_string_pretty(&data)
    }
}

/// 场景序列化数据
#[derive(serde::Serialize, serde::Deserialize)]
struct SceneData {
    name: String,
    enabled: bool,
    objects: Vec<String>,
}
