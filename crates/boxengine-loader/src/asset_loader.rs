//! 资源加载器

use crate::{BoxGameLoader, BoxSceneLoader, GltfLoader, LoadError, LoadOptions};
use crate::GltfDocument;

/// 资源加载器
pub struct AssetLoader {
    options: LoadOptions,
    boxgame_loader: BoxGameLoader,
    boxscene_loader: BoxSceneLoader,
}

impl AssetLoader {
    /// 创建新的资源加载器
    pub fn new() -> Self {
        Self {
            options: LoadOptions::default(),
            boxgame_loader: BoxGameLoader::new(),
            boxscene_loader: BoxSceneLoader::new(),
        }
    }
    
    /// 创建带选项的资源加载器
    pub fn with_options(options: LoadOptions) -> Self {
        Self {
            options,
            boxgame_loader: BoxGameLoader::new(),
            boxscene_loader: BoxSceneLoader::new(),
        }
    }
    
    /// 获取加载选项
    pub fn options(&self) -> &LoadOptions {
        &self.options
    }
    
    /// 设置加载选项
    pub fn set_options(&mut self, options: LoadOptions) {
        self.options = options;
    }
    
    /// 加载 .boxgame 文件
    pub fn load_boxgame(&self, path: &str) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading .boxgame file: {}", path);
        self.boxgame_loader.load(path, &self.options)
    }
    
    /// 从字节加载 .boxgame
    pub fn load_boxgame_from_bytes(&self, bytes: &[u8]) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading .boxgame from bytes ({} bytes)", bytes.len());
        self.boxgame_loader.load_from_bytes(bytes, &self.options)
    }
    
    /// 加载 .boxscene 文件
    pub fn load_boxscene(&self, path: &str) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading .boxscene file: {}", path);
        self.boxscene_loader.load(path, &self.options)
    }
    
    /// 从字节加载 .boxscene
    pub fn load_boxscene_from_bytes(&self, bytes: &[u8]) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading .boxscene from bytes ({} bytes)", bytes.len());
        self.boxscene_loader.load_from_bytes(bytes, &self.options)
    }
    
    /// 从 JSON 加载场景
    pub fn load_from_json(&self, json: &str) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading scene from JSON");
        self.boxscene_loader.load_from_json(json, &self.options)
    }

    /// 加载 .gltf / .glb 文件（P2-A1）
    pub fn load_gltf(&self, path: &str) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading glTF file: {}", path);
        GltfLoader::new().load(path, &self.options)
    }

    /// 只解析 glTF 结构与几何（P2-A1）
    pub fn load_gltf_document(&self, path: &str) -> Result<GltfDocument, LoadError> {
        tracing::info!("Parsing glTF document: {}", path);
        GltfLoader::new().load_document(path)
    }

    /// 从字节解析 glTF（GLB / 内嵌 JSON）（P2-A1）
    pub fn load_gltf_from_bytes(&self, bytes: &[u8]) -> Result<LoadedScene, LoadError> {
        tracing::info!("Loading glTF from bytes ({} bytes)", bytes.len());
        GltfLoader::new().load_from_bytes(bytes)
    }
}

impl Default for AssetLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// 加载的场景
#[derive(Debug, Clone)]
pub struct LoadedScene {
    /// 场景名称
    pub name: String,
    /// 对象列表
    pub objects: Vec<LoadedObject>,
    /// 灯光列表
    pub lights: Vec<LoadedLight>,
    /// 相机列表
    pub cameras: Vec<LoadedCamera>,
    /// 网格几何（glTF 等会带回顶点数据的加载器填充）
    pub meshes: Vec<LoadedMesh>,
}

/// 加载的网格几何（P2-A1：glTF 访问器解码结果）
#[derive(Debug, Clone)]
pub struct LoadedMesh {
    /// 网格内一个图元的唯一名（`mesh_0_prim_1`）
    pub name: String,
    /// 顶点位置（与法线/UV 一一对应）
    pub positions: Vec<[f32; 3]>,
    /// 顶点法线（可能为空）
    pub normals: Vec<[f32; 3]>,
    /// 第 0 组 UV（可能为空）
    pub uvs: Vec<[f32; 2]>,
    /// 第 1 组 UV（可能为空）
    pub uvs1: Vec<[f32; 2]>,
    /// 顶点颜色（`COLOR_0`，可能为空）
    pub colors: Vec<[f32; 4]>,
    /// 顶点切线（`TANGENT`，可能为空）
    pub tangents: Vec<[f32; 4]>,
    /// 三角形索引（非索引图元为顺序索引）
    pub indices: Vec<u32>,
    /// 引用的材质名
    pub material: Option<String>,
}

/// 加载的对象
#[derive(Debug, Clone)]
pub struct LoadedObject {
    /// 名称
    pub name: String,
    /// 父对象名（`None` = 根节点）
    pub parent: Option<String>,
    /// 位置
    pub position: [f32; 3],
    /// 旋转
    pub rotation: [f32; 3],
    /// 缩放
    pub scale: [f32; 3],
    /// 网格名称
    pub mesh: Option<String>,
    /// 材质名称
    pub material: Option<String>,
}

/// 加载的灯光
#[derive(Debug, Clone)]
pub struct LoadedLight {
    /// 名称
    pub name: String,
    /// 类型
    pub light_type: String,
    /// 位置
    pub position: [f32; 3],
    /// 方向
    pub direction: [f32; 3],
    /// 颜色
    pub color: [f32; 3],
    /// 强度
    pub intensity: f32,
}

/// 加载的相机
#[derive(Debug, Clone)]
pub struct LoadedCamera {
    /// 名称
    pub name: String,
    /// 位置
    pub position: [f32; 3],
    /// 目标点
    pub target: [f32; 3],
    /// 视野角度
    pub fov: f32,
}
