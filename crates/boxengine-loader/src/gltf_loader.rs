//! glTF 2.0 loader (P2-A1).
//!
//! Parsing lives in [`crate::gltf`]; this file exposes the loader façade and
//! converts a parsed document into the engine's [`LoadedScene`] shape:
//! hierarchy-preserving objects (with `parent` links), baked mesh geometry,
//! materials by name, plus world-space lights and cameras.

use std::collections::HashSet;
use std::path::Path;

use glam::{Mat4, Vec3};

use crate::gltf::{parse_gltf, parse_gltf_file, GltfDocument, GltfPrimitive};
use crate::{LoadError, LoadOptions, LoadedCamera, LoadedLight, LoadedMesh, LoadedObject, LoadedScene};

/// glTF 加载器
pub struct GltfLoader;

impl GltfLoader {
    /// 创建新的加载器
    pub fn new() -> Self {
        Self
    }

    /// 加载 glTF 文件（`.gltf` 或 `.glb`），相对路径缓冲区自动解析。
    pub fn load(&self, path: &str, _options: &LoadOptions) -> Result<LoadedScene, LoadError> {
        let document = self.load_document(path)?;
        Ok(document_to_scene(&document))
    }

    /// 只解析结构与几何，不做 `LoadedScene` 转换。
    pub fn load_document(&self, path: &str) -> Result<GltfDocument, LoadError> {
        parse_gltf_file(Path::new(path))
    }

    /// 从字节解析（GLB / JSON + data URI 缓冲区；外部文件缓冲区需要目录）。
    pub fn load_document_from_bytes(
        &self,
        bytes: &[u8],
        base_dir: Option<&Path>,
    ) -> Result<GltfDocument, LoadError> {
        parse_gltf(bytes, base_dir)
    }

    /// 从字节转换成场景（仅支持内嵌缓冲区）。
    pub fn load_from_bytes(&self, bytes: &[u8]) -> Result<LoadedScene, LoadError> {
        let document = self.load_document_from_bytes(bytes, None)?;
        Ok(document_to_scene(&document))
    }
}

impl Default for GltfLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert a parsed document into the engine scene shape.
pub fn document_to_scene(document: &GltfDocument) -> LoadedScene {
    let mut objects = Vec::new();
    let mut used_names: HashSet<String> = HashSet::new();
    let mut lights = Vec::new();
    let mut cameras = Vec::new();

    let material_name = |index: Option<usize>| -> Option<String> {
        index.and_then(|index| document.materials.get(index))
            .map(|material| material.name.clone())
    };

    for &root in document.default_scene_roots() {
        emit_node(
            document,
            root,
            None,
            Mat4::IDENTITY,
            &mut objects,
            &mut used_names,
            &mut lights,
            &mut cameras,
            &material_name,
        );
    }

    // Geometry: one entry per primitive, named `mesh_i_prim_j`.
    let mut meshes = Vec::new();
    for mesh in &document.meshes {
        for (prim_index, primitive) in mesh.primitives.iter().enumerate() {
            meshes.push(LoadedMesh {
                name: format!("{}_prim_{prim_index}", mesh.name),
                positions: primitive.positions.clone(),
                normals: primitive.normals.clone(),
                uvs: primitive.uvs.clone(),
                uvs1: primitive.uvs1.clone(),
                colors: primitive.colors.clone(),
                tangents: primitive.tangents.clone(),
                indices: triangle_indices(primitive),
                material: material_name(primitive.material),
            });
        }
    }

    let name = document
        .scenes
        .get(document.default_scene)
        .map(|scene| scene.name.clone())
        .unwrap_or_else(|| "gltf_scene".to_string());

    LoadedScene {
        name,
        objects,
        lights,
        cameras,
        meshes,
    }
}

/// Triangle-list indices for a primitive (strips/fans converted, line/point
/// primitives yield an empty list).
fn triangle_indices(primitive: &GltfPrimitive) -> Vec<u32> {
    primitive.triangle_indices().unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn emit_node(
    document: &GltfDocument,
    index: usize,
    parent: Option<&str>,
    parent_world: Mat4,
    objects: &mut Vec<LoadedObject>,
    used_names: &mut HashSet<String>,
    lights: &mut Vec<LoadedLight>,
    cameras: &mut Vec<LoadedCamera>,
    material_name: &dyn Fn(Option<usize>) -> Option<String>,
) {
    let Some(node) = document.nodes.get(index) else {
        return;
    };
    let world = parent_world * node.local_matrix();
    // glam decomposes as (scale, rotation, translation) — relabel explicitly.
    let (scale, rotation, translation) = world.to_scale_rotation_translation();
    let (euler_x, euler_y, euler_z) = rotation.to_euler(glam::EulerRot::XYZ);

    // Names must be unique because they are the engine's addressing scheme.
    let base = node.name.clone();
    let mut name = base.clone();
    let mut suffix = 1usize;
    while used_names.contains(&name) {
        name = format!("{base}#{suffix}");
        suffix += 1;
    }
    used_names.insert(name.clone());

    // One object per primitive: glTF meshes may hold several, and the engine
    // draws exactly one mesh per object. The first primitive keeps the node's
    // own name so `parent` links stay simple.
    let mut entries: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    if let Some(mesh_index) = node.mesh {
        if let Some(mesh) = document.meshes.get(mesh_index) {
            for (primitive_index, primitive) in mesh.primitives.iter().enumerate() {
                let object_name = if primitive_index == 0 {
                    name.clone()
                } else {
                    let candidate = format!("{name}_prim_{primitive_index}");
                    let mut unique = candidate.clone();
                    let mut suffix = 1usize;
                    while used_names.contains(&unique) {
                        unique = format!("{candidate}#{suffix}");
                        suffix += 1;
                    }
                    used_names.insert(unique.clone());
                    unique
                };
                entries.push((
                    object_name,
                    Some(format!("{}_prim_{primitive_index}", mesh.name)),
                    material_name(primitive.material),
                ));
            }
        }
    }
    if entries.is_empty() {
        // Transform-only node (three.js `Group` equivalent).
        entries.push((name.clone(), None, None));
    }

    for (object_name, mesh, material) in entries {
        objects.push(LoadedObject {
            name: object_name,
            parent: parent.map(str::to_string),
            position: translation.to_array(),
            rotation: [euler_x, euler_y, euler_z],
            scale: scale.to_array(),
            mesh,
            material,
        });
    }

    if let Some(camera_index) = node.camera {
        if let Some(camera) = document.cameras.get(camera_index) {
            let position = world.transform_point3(Vec3::ZERO);
            let forward = world
                .transform_vector3(Vec3::new(0.0, 0.0, -1.0))
                .normalize_or_zero();
            cameras.push(LoadedCamera {
                name: format!("{name}_camera"),
                position: position.to_array(),
                target: (position + forward).to_array(),
                fov: camera.yfov.to_degrees(),
            });
        }
    }

    if let Some(light_index) = node.light {
        if let Some(light) = document.lights.get(light_index) {
            let position = world.transform_point3(Vec3::ZERO);
            let direction = world
                .transform_vector3(Vec3::new(0.0, 0.0, -1.0))
                .normalize_or_zero();
            lights.push(LoadedLight {
                name: format!("{name}_light"),
                light_type: light.kind.clone(),
                position: position.to_array(),
                direction: direction.to_array(),
                color: light.color,
                intensity: light.intensity,
            });
        }
    }

    for &child in &node.children {
        emit_node(
            document,
            child,
            Some(&name),
            world,
            objects,
            used_names,
            lights,
            cameras,
            material_name,
        );
    }
}
