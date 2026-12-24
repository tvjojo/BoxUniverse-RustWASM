//! # BoxEngine Loader
//!
//! 资源加载模块：支持加载 BoxUniverse 格式的场景和资源。
//!
//! ## 概述
//!
//! `boxengine-loader` 提供了 BoxEngine 的资源加载功能，包括：
//! - .boxgame 文件加载
//! - .boxscene 文件加载
//! - glTF 模型加载
//! - 纹理加载
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_loader::{AssetLoader, LoadOptions};
//!
//! let loader = AssetLoader::new();
//! // let scene = loader.load_boxgame("scene.boxgame").unwrap();
//! ```

mod asset_loader;
mod boxgame_loader;
mod boxscene_loader;
mod draco;
mod exr;
mod gltf;
mod gltf_loader;
mod hdr;
mod ktx2;
mod meshopt;

pub use asset_loader::{AssetLoader, LoadedScene, LoadedObject, LoadedLight, LoadedCamera, LoadedMesh};
pub use boxgame_loader::BoxGameLoader;
pub use boxscene_loader::BoxSceneLoader;
pub use exr::decode_exr;
pub use hdr::{
    decode_environment_image, decode_radiance, HdrImage, MAX_HEIGHT as MAX_HDR_HEIGHT,
    MAX_WIDTH as MAX_HDR_WIDTH,
};
pub use gltf::{
    decode_image_bytes, parse_gltf, parse_gltf_file, DecodedImage, GltfAnimation,
    GltfAnimationChannel, GltfAnimationSampler, GltfCamera, GltfDocument, GltfImage, GltfLight,
    GltfMaterial, GltfMesh, GltfMorphTarget, GltfNode, GltfPrimitive, GltfSampler, GltfScene,
    GltfTexture, GltfTextureInfo,
};
pub use gltf_loader::{document_to_scene, GltfLoader};

/// 加载错误类型
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("File not found: {0}")]
    FileNotFound(String),
    
    #[error("Invalid format: {0}")]
    InvalidFormat(String),
    
    #[error("Parse error: {0}")]
    ParseError(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// 加载选项
#[derive(Debug, Clone)]
pub struct LoadOptions {
    /// 是否加载纹理
    pub load_textures: bool,
    /// 是否加载动画
    pub load_animations: bool,
    /// 是否加载音频
    pub load_audio: bool,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self {
            load_textures: true,
            load_animations: true,
            load_audio: true,
        }
    }
}
