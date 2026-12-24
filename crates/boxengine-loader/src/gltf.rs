//! glTF 2.0 core parser (P2-A1).
//!
//! Scope for A1: `.gltf` (JSON) and `.glb` (binary container) with external,
//! data-URI and GLB-BIN buffers, full accessor decoding (all component types,
//! `byteStride`, `normalized`, sparse) and the node/mesh/material/camera/light
//! /animation **structure**. Image pixels, texture sampling and animation
//! playback land in P2-A2/A4 — here images are recorded but not decoded.
//!
//! Everything is deterministic and side-effect free: file IO happens in
//! [`parse_gltf`], which resolves buffers relative to `base_dir`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::LoadError;

// ---------------------------------------------------------------------------
// JSON wire format
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct JsonRoot {
    #[serde(default)]
    asset: Option<JsonAsset>,
    #[serde(default)]
    scene: Option<usize>,
    #[serde(default)]
    scenes: Vec<JsonScene>,
    #[serde(default)]
    nodes: Vec<JsonNode>,
    #[serde(default)]
    meshes: Vec<JsonMesh>,
    #[serde(default)]
    accessors: Vec<JsonAccessor>,
    #[serde(rename = "bufferViews", default)]
    buffer_views: Vec<JsonBufferView>,
    #[serde(default)]
    buffers: Vec<JsonBuffer>,
    #[serde(default)]
    materials: Vec<JsonMaterial>,
    #[serde(default)]
    samplers: Vec<JsonTextureSampler>,
    #[serde(default)]
    textures: Vec<JsonTexture>,
    #[serde(default)]
    images: Vec<JsonImage>,
    #[serde(default)]
    cameras: Vec<JsonCamera>,
    #[serde(default)]
    skins: Vec<JsonSkin>,
    #[serde(default)]
    animations: Vec<JsonAnimation>,
    #[serde(rename = "extensionsUsed", default)]
    extensions_used: Vec<String>,
    #[serde(rename = "extensionsRequired", default)]
    extensions_required: Vec<String>,
    #[serde(rename = "extensions", default)]
    extensions: Option<JsonRootExtensions>,
}

#[derive(Debug, Deserialize)]
struct JsonAsset {
    version: String,
    #[serde(default)]
    generator: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JsonScene {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    nodes: Vec<usize>,
}

#[derive(Debug, Deserialize, Default)]
struct JsonNode {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    children: Vec<usize>,
    #[serde(default)]
    mesh: Option<usize>,
    #[serde(default)]
    camera: Option<usize>,
    #[serde(default)]
    skin: Option<usize>,
    #[serde(default)]
    matrix: Option<Vec<f32>>,
    #[serde(default)]
    translation: Option<Vec<f32>>,
    #[serde(default)]
    rotation: Option<Vec<f32>>,
    #[serde(default)]
    scale: Option<Vec<f32>>,
    /// Per-node morph-target weights; overrides `mesh.weights` (P2-A5).
    #[serde(default)]
    weights: Option<Vec<f32>>,
    #[serde(default)]
    extensions: Option<JsonNodeExtensions>,
}

#[derive(Debug, Deserialize)]
struct JsonNodeExtensions {
    #[serde(rename = "KHR_lights_punctual", default)]
    khr_lights_punctual: Option<JsonLightRef>,
}

#[derive(Debug, Deserialize)]
struct JsonLightRef {
    light: usize,
}

#[derive(Debug, Deserialize, Default)]
struct JsonRootExtensions {
    #[serde(rename = "KHR_lights_punctual", default)]
    khr_lights_punctual: Option<JsonPunctualLights>,
}

#[derive(Debug, Deserialize, Default)]
struct JsonPunctualLights {
    #[serde(default)]
    lights: Vec<JsonPunctualLight>,
}

#[derive(Debug, Deserialize)]
struct JsonPunctualLight {
    #[serde(default)]
    name: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default = "one_three")]
    color: Vec<f32>,
    #[serde(default = "one_f32")]
    intensity: f32,
    #[serde(default)]
    range: Option<f32>,
    #[serde(default)]
    spot: Option<JsonSpot>,
}

#[derive(Debug, Deserialize)]
struct JsonSpot {
    #[serde(rename = "innerConeAngle", default)]
    inner_cone_angle: f32,
    #[serde(rename = "outerConeAngle", default = "quarter_pi")]
    outer_cone_angle: f32,
}

#[derive(Debug, Deserialize)]
struct JsonMesh {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    primitives: Vec<JsonPrimitive>,
    /// Default morph-target weights (P2-A5).
    #[serde(default)]
    weights: Vec<f32>,
}

#[derive(Debug, Deserialize)]
struct JsonPrimitive {
    #[serde(default)]
    attributes: BTreeMap<String, usize>,
    #[serde(default)]
    indices: Option<usize>,
    #[serde(default)]
    material: Option<usize>,
    #[serde(default)]
    mode: Option<u32>,
    /// Morph targets: per-target attribute → accessor (P2-A5).
    #[serde(default)]
    targets: Vec<BTreeMap<String, usize>>,
    #[serde(default)]
    extensions: Option<JsonPrimitiveExtensions>,
}

#[derive(Debug, Deserialize)]
struct JsonPrimitiveExtensions {
    #[serde(rename = "KHR_draco_mesh_compression", default)]
    draco: Option<JsonDraco>,
}

/// `KHR_draco_mesh_compression` payload (P2-A6).
#[derive(Debug, Deserialize)]
struct JsonDraco {
    #[serde(rename = "bufferView")]
    buffer_view: usize,
    #[serde(default)]
    attributes: BTreeMap<String, u32>,
}

#[derive(Debug, Deserialize)]
struct JsonAccessor {
    #[serde(rename = "bufferView", default)]
    buffer_view: Option<usize>,
    #[serde(rename = "byteOffset", default)]
    byte_offset: usize,
    #[serde(rename = "componentType")]
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    normalized: bool,
    #[serde(default)]
    sparse: Option<JsonSparse>,
}

#[derive(Debug, Deserialize)]
struct JsonSparse {
    count: usize,
    indices: JsonSparseIndices,
    values: JsonSparseValues,
}

#[derive(Debug, Deserialize)]
struct JsonSparseIndices {
    #[serde(rename = "bufferView")]
    buffer_view: usize,
    #[serde(rename = "byteOffset", default)]
    byte_offset: usize,
    #[serde(rename = "componentType")]
    component_type: u32,
}

#[derive(Debug, Deserialize)]
struct JsonSparseValues {
    #[serde(rename = "bufferView")]
    buffer_view: usize,
    #[serde(rename = "byteOffset", default)]
    byte_offset: usize,
}

#[derive(Debug, Deserialize)]
struct JsonBufferView {
    /// Optional when `EXT_meshopt_compression` is required (no fallback data).
    #[serde(default)]
    buffer: Option<usize>,
    #[serde(rename = "byteOffset", default)]
    byte_offset: usize,
    #[serde(rename = "byteLength", default)]
    byte_length: usize,
    #[serde(rename = "byteStride", default)]
    byte_stride: Option<usize>,
    #[serde(default)]
    extensions: Option<JsonBufferViewExtensions>,
}

#[derive(Debug, Deserialize)]
struct JsonBufferViewExtensions {
    #[serde(rename = "EXT_meshopt_compression", default)]
    meshopt: Option<JsonMeshopt>,
}

/// `EXT_meshopt_compression` payload on a bufferView (P2-A8).
#[derive(Debug, Deserialize)]
struct JsonMeshopt {
    buffer: usize,
    #[serde(rename = "byteOffset", default)]
    byte_offset: usize,
    #[serde(rename = "byteLength")]
    byte_length: usize,
    #[serde(rename = "byteStride", default)]
    byte_stride: Option<usize>,
    count: usize,
    mode: String,
    #[serde(default)]
    filter: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JsonBuffer {
    #[serde(default)]
    uri: Option<String>,
    #[serde(rename = "byteLength")]
    byte_length: usize,
}

#[derive(Debug, Deserialize)]
struct JsonMaterial {
    #[serde(default)]
    name: Option<String>,
    #[serde(rename = "pbrMetallicRoughness", default)]
    pbr: Option<JsonPbr>,
    #[serde(rename = "normalTexture", default)]
    normal_texture: Option<JsonTextureRef>,
    #[serde(rename = "occlusionTexture", default)]
    occlusion_texture: Option<JsonTextureRef>,
    #[serde(rename = "emissiveTexture", default)]
    emissive_texture: Option<JsonTextureRef>,
    #[serde(rename = "emissiveFactor", default)]
    emissive_factor: Option<Vec<f32>>,
    #[serde(rename = "alphaMode", default)]
    alpha_mode: Option<String>,
    #[serde(rename = "alphaCutoff", default)]
    alpha_cutoff: Option<f32>,
    #[serde(rename = "doubleSided", default)]
    double_sided: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct JsonPbr {
    #[serde(rename = "baseColorFactor", default)]
    base_color_factor: Option<Vec<f32>>,
    #[serde(rename = "metallicFactor", default)]
    metallic_factor: Option<f32>,
    #[serde(rename = "roughnessFactor", default)]
    roughness_factor: Option<f32>,
    #[serde(rename = "baseColorTexture", default)]
    base_color_texture: Option<JsonTextureRef>,
    #[serde(rename = "metallicRoughnessTexture", default)]
    metallic_roughness_texture: Option<JsonTextureRef>,
}

#[derive(Debug, Deserialize)]
struct JsonTextureRef {
    index: usize,
    /// Which `TEXCOORD_n` attribute this texture samples (default 0).
    #[serde(rename = "texCoord", default)]
    tex_coord: Option<u32>,
    /// `normalTexture.scale` (glTF default 1.0).
    #[serde(default)]
    scale: Option<f32>,
    /// `occlusionTexture.strength` (glTF default 1.0).
    #[serde(default)]
    strength: Option<f32>,
    #[serde(default)]
    extensions: Option<JsonTextureRefExtensions>,
}

#[derive(Debug, Deserialize)]
struct JsonTextureRefExtensions {
    #[serde(rename = "KHR_texture_transform", default)]
    khr_texture_transform: Option<JsonTextureTransform>,
}

/// `KHR_texture_transform` on a material texture reference.
#[derive(Debug, Deserialize)]
struct JsonTextureTransform {
    #[serde(default)]
    offset: Option<Vec<f32>>,
    #[serde(default)]
    rotation: Option<f32>,
    #[serde(default)]
    scale: Option<Vec<f32>>,
    #[serde(rename = "texCoord", default)]
    tex_coord: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct JsonTextureSampler {
    #[serde(rename = "magFilter", default)]
    mag_filter: Option<u32>,
    #[serde(rename = "minFilter", default)]
    min_filter: Option<u32>,
    #[serde(rename = "wrapS", default = "clamp_to_edge")]
    wrap_s: u32,
    #[serde(rename = "wrapT", default = "clamp_to_edge")]
    wrap_t: u32,
}

#[derive(Debug, Deserialize)]
struct JsonTexture {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    sampler: Option<usize>,
    #[serde(default)]
    source: Option<usize>,
    #[serde(default)]
    extensions: Option<JsonTextureExtensions>,
}

#[derive(Debug, Deserialize)]
struct JsonTextureExtensions {
    #[serde(rename = "KHR_texture_basisu", default)]
    khr_texture_basisu: Option<JsonTextureBasisu>,
}

#[derive(Debug, Deserialize)]
struct JsonTextureBasisu {
    source: usize,
}

#[derive(Debug, Deserialize)]
struct JsonImage {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    uri: Option<String>,
    #[serde(rename = "mimeType", default)]
    mime_type: Option<String>,
    #[serde(rename = "bufferView", default)]
    buffer_view: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct JsonCamera {
    #[serde(default)]
    name: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    perspective: Option<JsonPerspective>,
    #[serde(default)]
    orthographic: Option<JsonOrthographic>,
}

#[derive(Debug, Deserialize)]
struct JsonPerspective {
    #[serde(rename = "aspectRatio", default)]
    aspect_ratio: Option<f32>,
    yfov: f32,
    znear: f32,
    #[serde(rename = "zfar", default)]
    zfar: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct JsonOrthographic {
    xmag: f32,
    ymag: f32,
    znear: f32,
    zfar: f32,
}

#[derive(Debug, Deserialize)]
struct JsonSkin {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    joints: Vec<usize>,
    #[serde(rename = "inverseBindMatrices", default)]
    inverse_bind_matrices: Option<usize>,
    #[serde(default)]
    skeleton: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct JsonAnimation {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    channels: Vec<JsonChannel>,
    #[serde(default)]
    samplers: Vec<JsonAnimSampler>,
}

#[derive(Debug, Deserialize)]
struct JsonChannel {
    sampler: usize,
    target: JsonChannelTarget,
}

#[derive(Debug, Deserialize)]
struct JsonChannelTarget {
    #[serde(default)]
    node: Option<usize>,
    path: String,
}

#[derive(Debug, Deserialize)]
struct JsonAnimSampler {
    input: usize,
    output: usize,
    #[serde(default)]
    interpolation: Option<String>,
}

// ---------------------------------------------------------------------------
// Document (what consumers see)
// ---------------------------------------------------------------------------

/// Parsed glTF document: structure plus decoded primitive geometry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfDocument {
    pub generator: Option<String>,
    /// Index into `scenes` selected by the file's `scene` property.
    pub default_scene: usize,
    pub scenes: Vec<GltfScene>,
    pub nodes: Vec<GltfNode>,
    pub meshes: Vec<GltfMesh>,
    pub materials: Vec<GltfMaterial>,
    pub images: Vec<GltfImage>,
    pub textures: Vec<GltfTexture>,
    pub samplers: Vec<GltfSampler>,
    pub cameras: Vec<GltfCamera>,
    pub lights: Vec<GltfLight>,
    pub skins: Vec<GltfSkin>,
    pub animations: Vec<GltfAnimation>,
    pub extensions_used: Vec<String>,
    pub extensions_required: Vec<String>,
    /// BufferViews decoded from `EXT_meshopt_compression` (P2-A8).
    pub meshopt_buffer_views: usize,
    /// Images decoded ahead of scene loading (worker preprocess, P2-A10),
    /// parallel to `images`. Empty means "decode on demand as before".
    #[serde(default)]
    pub decoded_images: Vec<Option<DecodedImage>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfScene {
    pub name: String,
    pub nodes: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfNode {
    pub name: String,
    pub children: Vec<usize>,
    pub mesh: Option<usize>,
    pub camera: Option<usize>,
    pub light: Option<usize>,
    /// Skin bound to this node's mesh (P2-A4).
    pub skin: Option<usize>,
    /// Raw column-major `matrix` when the file used one instead of TRS.
    pub matrix: Option<[f32; 16]>,
    pub translation: [f32; 3],
    /// Quaternion `x, y, z, w`.
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    /// Per-node morph-target weights (P2-A5); `None` inherits the mesh.
    pub weights: Option<Vec<f32>>,
}

impl GltfNode {
    /// Local transform: explicit `matrix` wins over TRS (glTF spec).
    pub fn local_matrix(&self) -> Mat4 {
        if let Some(matrix) = &self.matrix {
            return Mat4::from_cols_array(matrix);
        }
        Mat4::from_scale_rotation_translation(
            Vec3::from_array(self.scale),
            Quat::from_array(self.rotation),
            Vec3::from_array(self.translation),
        )
    }

    /// Decompose `local_matrix` as `(translation, rotation, scale)` — the
    /// intuitive order (glam itself returns scale first).
    pub fn local_trs(&self) -> (Vec3, Quat, Vec3) {
        let (scale, rotation, translation) = self.local_matrix().to_scale_rotation_translation();
        (translation, rotation, scale)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfMesh {
    pub name: String,
    pub primitives: Vec<GltfPrimitive>,
    /// Default morph-target weights (P2-A5).
    pub weights: Vec<f32>,
}

/// One morph target's per-vertex deltas (P2-A5).
///
/// `positions` is always parallel to the primitive's base positions (absent
/// deltas are zero-filled); normals/tangents may be empty when the target does
/// not carry them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GltfMorphTarget {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 3]>,
}

/// One drawable primitive with decoded vertex streams.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfPrimitive {
    /// glTF primitive mode (4 = triangles).
    pub mode: u32,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// `TEXCOORD_1` (second UV set, when present).
    pub uvs1: Vec<[f32; 2]>,
    /// `COLOR_0`; VEC3 sources get alpha `1.0`.
    pub colors: Vec<[f32; 4]>,
    pub tangents: Vec<[f32; 4]>,
    /// `JOINTS_0` + `JOINTS_1` merged to the four strongest influences per
    /// vertex (P2-A4). Keeping the strongest four preserves assets with
    /// secondary skin influences without changing the engine's skin layout.
    pub joints: Vec<[u16; 4]>,
    /// `WEIGHTS_0` + `WEIGHTS_1`, matching `joints`.
    pub weights: Vec<[f32; 4]>,
    /// `None` for non-indexed primitives.
    pub indices: Option<Vec<u32>>,
    pub material: Option<usize>,
    /// Morph-target deltas in file order (P2-A5).
    pub morph_targets: Vec<GltfMorphTarget>,
    /// `true` when the streams came from `KHR_draco_mesh_compression` (P2-A6).
    pub draco: bool,
}

impl GltfPrimitive {
    /// `true` when the mode is the triangle list this engine renders.
    pub fn is_triangles(&self) -> bool {
        self.mode == 4
    }

    /// `true` when the primitive uses POINTS or LINES rather than a
    /// triangle-topology mode (triangle lists/strips/fans all convert).
    pub fn is_line_or_point(&self) -> bool {
        matches!(self.mode, 0..=3)
    }

    /// Triangle-list indices for modes 4 (TRIANGLES), 5 (TRIANGLE_STRIP) and
    /// 6 (TRIANGLE_FAN), preserving the source winding. Returns `None` for
    /// point/line modes, which have no triangle representation.
    pub fn triangle_indices(&self) -> Option<Vec<u32>> {
        let source: Vec<u32> = match &self.indices {
            Some(indices) => indices.clone(),
            None => (0..self.positions.len() as u32).collect(),
        };
        match self.mode {
            4 => Some(source),
            5 => {
                // Strip: every window of three vertices forms one triangle,
                // with alternating winding. Degenerate windows are skipped.
                if source.len() < 3 {
                    return Some(Vec::new());
                }
                let mut out = Vec::with_capacity((source.len() - 2) * 3);
                for index in 0..source.len() - 2 {
                    let (a, b, c) = (source[index], source[index + 1], source[index + 2]);
                    if a == b || b == c || a == c {
                        continue;
                    }
                    if index % 2 == 0 {
                        out.extend_from_slice(&[a, b, c]);
                    } else {
                        out.extend_from_slice(&[b, a, c]);
                    }
                }
                Some(out)
            }
            6 => {
                // Fan: all triangles share the first vertex.
                if source.len() < 3 {
                    return Some(Vec::new());
                }
                let mut out = Vec::with_capacity((source.len() - 2) * 3);
                let center = source[0];
                for index in 1..source.len() - 1 {
                    let (b, c) = (source[index], source[index + 1]);
                    if center == b || b == c || center == c {
                        continue;
                    }
                    out.extend_from_slice(&[center, b, c]);
                }
                Some(out)
            }
            _ => None,
        }
    }

    /// Index count, generating a sequential list for non-indexed geometry.
    pub fn index_count(&self) -> usize {
        self.indices
            .as_ref()
            .map(Vec::len)
            .unwrap_or(self.positions.len())
    }

    /// Sequential indices for a non-indexed primitive (`None` when indexed).
    pub fn generated_indices(&self) -> Option<Vec<u32>> {
        if self.indices.is_some() {
            return None;
        }
        Some((0..self.positions.len() as u32).collect())
    }
}

/// Material texture reference with its UV slot and `KHR_texture_transform`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GltfTextureInfo {
    pub index: usize,
    /// `TEXCOORD_n` set this map samples (0 or 1 are wired into the engine).
    pub tex_coord: u32,
    pub offset: [f32; 2],
    pub rotation: f32,
    pub scale: [f32; 2],
}

impl GltfTextureInfo {
    fn from_json(reference: &JsonTextureRef) -> Self {
        let transform = reference
            .extensions
            .as_ref()
            .and_then(|extensions| extensions.khr_texture_transform.as_ref());
        let offset = transform
            .and_then(|transform| transform.offset.as_deref())
            .map(|value| {
                [
                    value.first().copied().unwrap_or(0.0),
                    value.get(1).copied().unwrap_or(0.0),
                ]
            })
            .unwrap_or([0.0, 0.0]);
        let scale = transform
            .and_then(|transform| transform.scale.as_deref())
            .map(|value| {
                [
                    value.first().copied().unwrap_or(1.0),
                    value.get(1).copied().unwrap_or(1.0),
                ]
            })
            .unwrap_or([1.0, 1.0]);
        Self {
            index: reference.index,
            tex_coord: transform
                .and_then(|transform| transform.tex_coord)
                .or(reference.tex_coord)
                .unwrap_or(0),
            offset,
            rotation: transform
                .and_then(|transform| transform.rotation)
                .unwrap_or(0.0),
            scale,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfMaterial {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub alpha_mode: String,
    pub alpha_cutoff: f32,
    pub double_sided: bool,
    pub base_color_texture: Option<usize>,
    pub metallic_roughness_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    pub occlusion_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    /// Full texture references (index + UV slot + KHR_texture_transform).
    pub base_color_texture_info: Option<GltfTextureInfo>,
    pub metallic_roughness_texture_info: Option<GltfTextureInfo>,
    pub normal_texture_info: Option<GltfTextureInfo>,
    pub occlusion_texture_info: Option<GltfTextureInfo>,
    pub emissive_texture_info: Option<GltfTextureInfo>,
    /// `normalTexture.scale` (default 1.0).
    pub normal_scale: f32,
    /// `occlusionTexture.strength` (default 1.0).
    pub occlusion_strength: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfImage {
    pub name: String,
    pub mime_type: Option<String>,
    /// External (or data-URI) image reference; `None` when in a `bufferView`.
    pub uri: Option<String>,
    pub buffer_view: Option<usize>,
    /// Compressed bytes (PNG/JPEG) resolved at parse time so the document is
    /// self-contained; decode on demand with [`GltfDocument::decode_image`].
    pub payload: Option<Vec<u8>>,
}

/// Decoded, tightly packed RGBA8 pixels (P2-A2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    /// Optional precomputed mip chain, base level excluded. Empty means the
    /// renderer should generate mipmaps from `pixels` (KTX2 fills this).
    pub mips: Vec<Vec<u8>>,
}

impl DecodedImage {
    pub fn len(&self) -> usize {
        self.pixels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    /// Number of levels including the base.
    pub fn level_count(&self) -> usize {
        1 + self.mips.len()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfTexture {
    pub name: String,
    pub sampler: Option<usize>,
    pub source: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfSampler {
    pub mag_filter: Option<u32>,
    pub min_filter: Option<u32>,
    pub wrap_s: u32,
    pub wrap_t: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfCamera {
    pub name: String,
    pub kind: String,
    pub aspect_ratio: Option<f32>,
    pub yfov: f32,
    pub znear: f32,
    pub zfar: Option<f32>,
    pub orthographic: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfLight {
    pub name: String,
    /// `directional` | `point` | `spot`
    pub kind: String,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: Option<f32>,
    /// Spot cone angles in **radians**.
    pub inner_cone: f32,
    pub outer_cone: f32,
}

/// A skin: joints plus each joint's inverse bind matrix (P2-A4).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfSkin {
    pub name: String,
    /// Node indices that make up the skeleton.
    pub joints: Vec<usize>,
    /// Column-major inverse bind matrices, one per joint.
    pub inverse_bind_matrices: Vec<[f32; 16]>,
    /// Optional root joint node index.
    pub skeleton: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfAnimation {
    pub name: String,
    pub channels: Vec<GltfAnimationChannel>,
    pub samplers: Vec<GltfAnimationSampler>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfAnimationChannel {
    pub sampler: usize,
    pub target_node: Option<usize>,
    /// `translation` | `rotation` | `scale` | `weights`
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GltfAnimationSampler {
    /// Key times in seconds (decoded from `input`).
    pub times: Vec<f32>,
    /// Flat decoded key values (from `output`): 3 floats for T/S, 4 for R.
    pub values: Vec<f32>,
    pub interpolation: String,
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const GLB_CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const GLB_CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"

/// Parse a `.gltf` / `.glb` byte stream.
///
/// `base_dir` is used to resolve external buffer URIs; pass `None` for
/// in-memory documents (data URIs and the GLB BIN chunk still work).
pub fn parse_gltf(bytes: &[u8], base_dir: Option<&Path>) -> Result<GltfDocument, LoadError> {
    let (json, bin) = if bytes.len() >= 4 && bytes[0..4] == *b"glTF" {
        parse_glb(bytes)?
    } else {
        let text = std::str::from_utf8(bytes)
            .map_err(|error| LoadError::InvalidFormat(format!("glTF is not UTF-8: {error}")))?;
        (text.to_string(), None)
    };

    let root: JsonRoot = serde_json::from_str(&json)
        .map_err(|error| LoadError::ParseError(format!("glTF JSON: {error}")))?;

    let asset = root
        .asset
        .as_ref()
        .ok_or_else(|| LoadError::InvalidFormat("glTF missing `asset`".into()))?;
    if !asset.version.starts_with("2.") {
        return Err(LoadError::InvalidFormat(format!(
            "unsupported glTF version {} (need 2.x)",
            asset.version
        )));
    }

    let buffers = resolve_buffers(&root, base_dir, bin.as_deref())?;
    build_document(root, &buffers, base_dir)
}

/// Convenience: read `path` from disk and parse it relative to its directory.
pub fn parse_gltf_file(path: &Path) -> Result<GltfDocument, LoadError> {
    let bytes = std::fs::read(path)
        .map_err(|error| map_io_error(path, error))?;
    let base = path.parent().map(Path::to_path_buf);
    parse_gltf(&bytes, base.as_deref())
}

fn map_io_error(path: &Path, error: std::io::Error) -> LoadError {
    if error.kind() == std::io::ErrorKind::NotFound {
        LoadError::FileNotFound(path.display().to_string())
    } else {
        LoadError::IoError(error)
    }
}

/// Split a GLB into its JSON payload and optional BIN chunk.
fn parse_glb(bytes: &[u8]) -> Result<(String, Option<Vec<u8>>), LoadError> {
    let read_u32 = |offset: usize| -> Result<u32, LoadError> {
        let slice = bytes
            .get(offset..offset + 4)
            .ok_or_else(|| LoadError::InvalidFormat("truncated GLB header".into()))?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    };

    if read_u32(0)? != GLB_MAGIC {
        return Err(LoadError::InvalidFormat("bad GLB magic".into()));
    }
    let version = read_u32(4)?;
    if version != 2 {
        return Err(LoadError::InvalidFormat(format!(
            "unsupported GLB version {version} (need 2)"
        )));
    }
    let declared_len = read_u32(8)? as usize;
    if declared_len > bytes.len() {
        return Err(LoadError::InvalidFormat(format!(
            "GLB declares {declared_len} bytes but only {} present",
            bytes.len()
        )));
    }

    let mut offset = 12;
    let mut json: Option<String> = None;
    let mut bin: Option<Vec<u8>> = None;
    while offset + 8 <= declared_len {
        let chunk_len = read_u32(offset)? as usize;
        let chunk_type = read_u32(offset + 4)?;
        let start = offset + 8;
        let end = start
            .checked_add(chunk_len)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| LoadError::InvalidFormat("GLB chunk overruns file".into()))?;
        let data = &bytes[start..end];

        match chunk_type {
            GLB_CHUNK_JSON => {
                json = Some(
                    String::from_utf8(data.to_vec()).map_err(|error| {
                        LoadError::InvalidFormat(format!("GLB JSON chunk: {error}"))
                    })?,
                );
            }
            GLB_CHUNK_BIN => bin = Some(data.to_vec()),
            _ => {} // unknown chunks are skipped per spec
        }
        // Chunks are padded to 4 bytes; the length field excludes padding.
        offset = start + chunk_len;
        offset = offset.div_ceil(4) * 4;
    }

    let json = json.ok_or_else(|| LoadError::InvalidFormat("GLB has no JSON chunk".into()))?;
    Ok((json, bin))
}

/// Load every `buffers[i]` entry: data URI, external file, or the GLB chunk.
fn resolve_buffers(
    root: &JsonRoot,
    base_dir: Option<&Path>,
    glb_bin: Option<&[u8]>,
) -> Result<Vec<Vec<u8>>, LoadError> {
    let mut out = Vec::with_capacity(root.buffers.len());
    for (index, buffer) in root.buffers.iter().enumerate() {
        let data = match &buffer.uri {
            None => glb_bin.map(<[u8]>::to_vec).ok_or_else(|| {
                LoadError::InvalidFormat(format!(
                    "buffer {index} has no uri and the file has no BIN chunk"
                ))
            })?,
            Some(uri) if uri.starts_with("data:") => decode_data_uri(uri)?,
            Some(uri) => {
                let dir = base_dir.ok_or_else(|| {
                    LoadError::InvalidFormat(format!(
                        "buffer {index} uses external uri `{uri}` but no base directory was given"
                    ))
                })?;
                let path: PathBuf = dir.join(uri);
                let bytes = std::fs::read(&path).map_err(|error| map_io_error(&path, error))?;
                bytes
            }
        };

        if data.len() < buffer.byte_length {
            return Err(LoadError::InvalidFormat(format!(
                "buffer {index} is {} bytes but byteLength is {}",
                data.len(),
                buffer.byte_length
            )));
        }
        out.push(data);
    }
    Ok(out)
}

/// `data:[<mime>][;base64],<payload>` → bytes.
fn decode_data_uri(uri: &str) -> Result<Vec<u8>, LoadError> {
    let rest = uri
        .strip_prefix("data:")
        .ok_or_else(|| LoadError::InvalidFormat("not a data URI".into()))?;
    let (meta, payload) = rest
        .split_once(',')
        .ok_or_else(|| LoadError::InvalidFormat("data URI missing `,`".into()))?;
    if meta.ends_with(";base64") {
        base64_decode(payload)
    } else {
        Ok(percent_decode(payload.as_bytes()))
    }
}

fn base64_decode(input: &str) -> Result<Vec<u8>, LoadError> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut lookup = [0xFFu8; 256];
    for (index, byte) in ALPHABET.iter().enumerate() {
        lookup[*byte as usize] = index as u8;
    }

    let mut out = Vec::with_capacity(input.len() * 3 / 4 + 3);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        if byte == b'=' || byte == b'\n' || byte == b'\r' || byte == b' ' {
            continue;
        }
        let value = lookup[byte as usize];
        if value == 0xFF {
            return Err(LoadError::InvalidFormat(format!(
                "invalid base64 byte {byte:#x}"
            )));
        }
        buffer = (buffer << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

fn percent_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        if input[index] == b'%' && index + 2 < input.len() {
            let hex = std::str::from_utf8(&input[index + 1..index + 3]).ok();
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(input[index]);
        index += 1;
    }
    out
}

/// Compressed bytes for one `<image>`: a `bufferView` slice, a data URI, or
/// an external file next to the `.gltf` (P2-A2).
fn resolve_image_payload(
    image: &JsonImage,
    root: &JsonRoot,
    base_dir: Option<&Path>,
    buffers: &[Vec<u8>],
) -> Result<Option<Vec<u8>>, String> {
    if let Some(view_index) = image.buffer_view {
        let view = root
            .buffer_views
            .get(view_index)
            .ok_or_else(|| format!("bufferView {view_index} out of range"))?;
        let buffer_index = view
            .buffer
            .ok_or_else(|| format!("image bufferView {view_index} has no fallback buffer"))?;
        let buffer = buffers
            .get(buffer_index)
            .ok_or_else(|| format!("buffer {buffer_index} out of range"))?;
        let end = view
            .byte_offset
            .checked_add(view.byte_length)
            .ok_or_else(|| "bufferView offset overflow".to_string())?;
        let slice = buffer
            .get(view.byte_offset..end)
            .ok_or_else(|| "bufferView exceeds its buffer".to_string())?;
        return Ok(Some(slice.to_vec()));
    }

    let Some(uri) = &image.uri else {
        return Ok(None);
    };
    if uri.starts_with("data:") {
        return decode_data_uri(uri).map(Some).map_err(|error| error.to_string());
    }
    let dir = base_dir
        .ok_or_else(|| format!("external image `{uri}` needs a base directory"))?;
    let path = dir.join(uri);
    std::fs::read(&path)
        .map(Some)
        .map_err(|error| format!("{}: {error}", path.display()))
}

// ---------------------------------------------------------------------------
// Accessor decoding
// ---------------------------------------------------------------------------

fn component_size(component_type: u32) -> Result<usize, LoadError> {
    match component_type {
        5120 | 5121 => Ok(1), // BYTE / UNSIGNED_BYTE
        5122 | 5123 => Ok(2), // SHORT / UNSIGNED_SHORT
        5125 | 5126 => Ok(4), // UNSIGNED_INT / FLOAT
        other => Err(LoadError::InvalidFormat(format!(
            "unknown componentType {other}"
        ))),
    }
}

fn type_components(kind: &str) -> Result<usize, LoadError> {
    match kind {
        "SCALAR" => Ok(1),
        "VEC2" => Ok(2),
        "VEC3" => Ok(3),
        "VEC4" => Ok(4),
        "MAT2" => Ok(4),
        "MAT3" => Ok(9),
        "MAT4" => Ok(16),
        other => Err(LoadError::InvalidFormat(format!(
            "unknown accessor type `{other}`"
        ))),
    }
}

/// Bounds-checked window into one buffer.
fn buffer_slice<'a>(
    buffers: &'a [Vec<u8>],
    buffer_index: usize,
    offset: usize,
    len: usize,
    what: &str,
) -> Result<&'a [u8], LoadError> {
    let buffer = buffers.get(buffer_index).ok_or_else(|| {
        LoadError::InvalidFormat(format!("{what}: buffer {buffer_index} out of range"))
    })?;
    buffer
        .get(offset..offset.saturating_add(len))
        .ok_or_else(|| {
            LoadError::InvalidFormat(format!(
                "{what}: bytes {offset}..{} exceed buffer {buffer_index} ({} bytes)",
                offset.saturating_add(len),
                buffer.len()
            ))
        })
}

/// Bytes backing one bufferView: either a decoded `EXT_meshopt_compression`
/// payload or its uncompressed fallback window.
fn view_slice<'a>(
    root: &'a JsonRootView<'a>,
    buffers: &'a [Vec<u8>],
    view_index: usize,
    what: &str,
) -> Result<&'a [u8], LoadError> {
    if let Some(Some(decoded)) = root.decoded_views.get(view_index) {
        return Ok(decoded);
    }
    let view = root.buffer_view(view_index)?;
    let buffer_index = view.buffer.ok_or_else(|| {
        LoadError::InvalidFormat(format!(
            "{what}: bufferView {view_index} has no fallback buffer"
        ))
    })?;
    buffer_slice(
        buffers,
        buffer_index,
        view.byte_offset,
        view.byte_length,
        what,
    )
}

fn decode_component(bytes: &[u8], component_type: u32, normalized: bool) -> f32 {
    match component_type {
        5120 => {
            let value = bytes[0] as i8 as f32;
            if normalized { (value / 127.0).max(-1.0) } else { value }
        }
        5121 => {
            let value = bytes[0] as f32;
            if normalized { value / 255.0 } else { value }
        }
        5122 => {
            let value = i16::from_le_bytes([bytes[0], bytes[1]]) as f32;
            if normalized { (value / 32767.0).max(-1.0) } else { value }
        }
        5123 => {
            let value = u16::from_le_bytes([bytes[0], bytes[1]]) as f32;
            if normalized { value / 65535.0 } else { value }
        }
        5125 => u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f32,
        _ => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
    }
}

fn decode_int(bytes: &[u8], component_type: u32) -> Result<u32, LoadError> {
    match component_type {
        5121 => Ok(bytes[0] as u32),
        5123 => Ok(u16::from_le_bytes([bytes[0], bytes[1]]) as u32),
        5125 => Ok(u32::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3],
        ])),
        5120 | 5122 => Err(LoadError::InvalidFormat(
            "signed componentType cannot index triangles".into(),
        )),
        other => Err(LoadError::InvalidFormat(format!(
            "unknown index componentType {other}"
        ))),
    }
}

/// Read `count` scalars starting at `offset` with an optional interleave
/// stride (glTF `bufferView.byteStride`, only valid for vertex attributes).
fn read_scalars(
    data: &[u8],
    offset: usize,
    count: usize,
    component_type: u32,
    components: usize,
    stride: Option<usize>,
    normalized: bool,
    what: &str,
) -> Result<Vec<f32>, LoadError> {
    let comp = component_size(component_type)?;
    let packed = comp * components;
    let stride = stride.unwrap_or(packed);
    if stride < packed {
        return Err(LoadError::InvalidFormat(format!(
            "{what}: byteStride {stride} < element size {packed}"
        )));
    }
    let needed = (count - 1)
        .checked_mul(stride)
        .map(|last| last + packed)
        .unwrap_or(0);
    if offset + needed > data.len() {
        return Err(LoadError::InvalidFormat(format!(
            "{what}: needs {needed} bytes from {offset}, buffer has {}",
            data.len()
        )));
    }

    let mut out = Vec::with_capacity(count * components);
    for element in 0..count {
        let base = offset + element * stride;
        for component in 0..components {
            let start = base + component * comp;
            out.push(decode_component(
                &data[start..start + comp],
                component_type,
                normalized,
            ));
        }
    }
    Ok(out)
}

fn read_int_scalars(
    data: &[u8],
    offset: usize,
    count: usize,
    component_type: u32,
    stride: Option<usize>,
    what: &str,
) -> Result<Vec<u32>, LoadError> {
    let comp = component_size(component_type)?;
    let stride = stride.unwrap_or(comp);
    if stride < comp {
        return Err(LoadError::InvalidFormat(format!(
            "{what}: byteStride {stride} < element size {comp}"
        )));
    }
    let needed = (count - 1)
        .checked_mul(stride)
        .map(|last| last + comp)
        .unwrap_or(0);
    if offset + needed > data.len() {
        return Err(LoadError::InvalidFormat(format!(
            "{what}: needs {needed} bytes from {offset}, buffer has {}",
            data.len()
        )));
    }

    let mut out = Vec::with_capacity(count);
    for element in 0..count {
        let start = offset + element * stride;
        out.push(decode_int(&data[start..start + comp], component_type)?);
    }
    Ok(out)
}

/// Fully decode one accessor to floats (attributes, animation, sparse).
fn read_accessor_f32(
    root: &JsonRootView<'_>,
    buffers: &[Vec<u8>],
    accessor_index: usize,
) -> Result<Vec<f32>, LoadError> {
    let accessor = root.accessor(accessor_index)?;
    let components = type_components(&accessor.kind)?;
    let count = accessor.count;

    let mut values = match accessor.buffer_view {
        None => vec![0.0; count * components],
        Some(view_index) => {
            let view = root.buffer_view(view_index)?;
            let data = view_slice(root, buffers, view_index, "accessor")?;
            let stride = view.byte_stride;
            read_scalars(
                data,
                accessor.byte_offset,
                count,
                accessor.component_type,
                components,
                stride,
                accessor.normalized,
                "accessor",
            )?
        }
    };

    if let Some(sparse) = &accessor.sparse {
        let indices = read_sparse_indices(root, buffers, sparse)?;
        let replacement = read_sparse_values(
            root,
            buffers,
            sparse,
            accessor.component_type,
            components,
        )?;
        if replacement.len() < sparse.count * components {
            return Err(LoadError::InvalidFormat(
                "sparse values shorter than sparse count".into(),
            ));
        }
        for (slot, target) in indices.iter().enumerate() {
            let target = *target as usize;
            if target >= count {
                return Err(LoadError::InvalidFormat(format!(
                    "sparse index {target} out of range (count {count})"
                )));
            }
            let from = slot * components;
            let to = target * components;
            values[to..to + components].copy_from_slice(&replacement[from..from + components]);
        }
    }

    Ok(values)
}

fn read_sparse_indices(
    root: &JsonRootView<'_>,
    buffers: &[Vec<u8>],
    sparse: &JsonSparse,
) -> Result<Vec<u32>, LoadError> {
    let data = view_slice(root, buffers, sparse.indices.buffer_view, "sparse indices")?;
    read_int_scalars(
        data,
        sparse.indices.byte_offset,
        sparse.count,
        sparse.indices.component_type,
        None,
        "sparse indices",
    )
}

fn read_sparse_values(
    root: &JsonRootView<'_>,
    buffers: &[Vec<u8>],
    sparse: &JsonSparse,
    component_type: u32,
    components: usize,
) -> Result<Vec<f32>, LoadError> {
    let data = view_slice(root, buffers, sparse.values.buffer_view, "sparse values")?;
    read_scalars(
        data,
        sparse.values.byte_offset,
        sparse.count,
        component_type,
        components,
        None,
        false,
        "sparse values",
    )
}

/// Read an accessor as unsigned integers (indices).
fn read_accessor_u32(
    root: &JsonRootView<'_>,
    buffers: &[Vec<u8>],
    accessor_index: usize,
) -> Result<Vec<u32>, LoadError> {
    let accessor = root.accessor(accessor_index)?;
    if type_components(&accessor.kind)? != 1 {
        return Err(LoadError::InvalidFormat(
            "index accessor must be SCALAR".into(),
        ));
    }

    let mut values = match accessor.buffer_view {
        None => vec![0; accessor.count],
        Some(view_index) => {
            let view = root.buffer_view(view_index)?;
            let data = view_slice(root, buffers, view_index, "index accessor")?;
            read_int_scalars(
                data,
                accessor.byte_offset,
                accessor.count,
                accessor.component_type,
                view.byte_stride,
                "index accessor",
            )?
        }
    };

    if let Some(sparse) = &accessor.sparse {
        let indices = read_sparse_indices(root, buffers, sparse)?;
        let data = view_slice(root, buffers, sparse.values.buffer_view, "sparse index values")?;
        let replacement = read_int_scalars(
            data,
            sparse.values.byte_offset,
            sparse.count,
            accessor.component_type,
            None,
            "sparse index values",
        )?;
        for (slot, target) in indices.iter().enumerate() {
            let target = *target as usize;
            if target >= accessor.count {
                return Err(LoadError::InvalidFormat(format!(
                    "sparse index {target} out of range (count {})",
                    accessor.count
                )));
            }
            values[target] = replacement[slot];
        }
    }

    Ok(values)
}

// ---------------------------------------------------------------------------
// Borrowed view over the raw JSON root (accessor/bufferView lookup)
// ---------------------------------------------------------------------------

/// Read-only accessor to raw JSON tables while decoding.
struct JsonRootView<'a> {
    root: &'a JsonRoot,
    /// Decoded `EXT_meshopt_compression` payloads, indexed like bufferViews.
    decoded_views: &'a [Option<Vec<u8>>],
}

impl<'a> JsonRootView<'a> {
    fn new(root: &'a JsonRoot, decoded_views: &'a [Option<Vec<u8>>]) -> Self {
        Self {
            root,
            decoded_views,
        }
    }

    fn accessor(&self, index: usize) -> Result<&'a JsonAccessor, LoadError> {
        self.root.accessors.get(index).ok_or_else(|| {
            LoadError::InvalidFormat(format!("accessor {index} out of range"))
        })
    }

    fn buffer_view(&self, index: usize) -> Result<&'a JsonBufferView, LoadError> {
        self.root.buffer_views.get(index).ok_or_else(|| {
            LoadError::InvalidFormat(format!("bufferView {index} out of range"))
        })
    }
}

// ---------------------------------------------------------------------------
// Document assembly
// ---------------------------------------------------------------------------

fn one_three() -> Vec<f32> {
    vec![1.0, 1.0, 1.0]
}
fn one_f32() -> f32 {
    1.0
}
fn quarter_pi() -> f32 {
    std::f32::consts::FRAC_PI_4
}
fn clamp_to_edge() -> u32 {
    10497
}

fn vec3_or(value: &[f32], fallback: [f32; 3]) -> [f32; 3] {
    if value.len() >= 3 {
        [value[0], value[1], value[2]]
    } else {
        fallback
    }
}

fn vec4_or(value: &[f32], fallback: [f32; 4]) -> [f32; 4] {
    if value.len() >= 4 {
        [value[0], value[1], value[2], value[3]]
    } else {
        fallback
    }
}

/// Decode every bufferView carrying `EXT_meshopt_compression` (P2-A8).
///
/// The returned vector is parallel to `root.buffer_views`; accessor reads use
/// the decoded bytes instead of the (optional) uncompressed fallback.
fn decode_meshopt_views(
    root: &JsonRoot,
    buffers: &[Vec<u8>],
) -> Result<Vec<Option<Vec<u8>>>, LoadError> {
    let mut decoded = vec![None; root.buffer_views.len()];
    for (index, view) in root.buffer_views.iter().enumerate() {
        let Some(extension) = view
            .extensions
            .as_ref()
            .and_then(|extensions| extensions.meshopt.as_ref())
        else {
            continue;
        };
        let compressed = buffer_slice(
            buffers,
            extension.buffer,
            extension.byte_offset,
            extension.byte_length,
            "EXT_meshopt_compression",
        )?;
        let bytes = crate::meshopt::decode(
            compressed,
            extension.byte_stride.or(view.byte_stride),
            extension.count,
            &extension.mode,
            extension.filter.as_deref(),
        )
        .map_err(|error| LoadError::InvalidFormat(format!("bufferView {index}: {error}")))?;
        decoded[index] = Some(bytes);
    }
    Ok(decoded)
}

fn build_document(
    root: JsonRoot,
    buffers: &[Vec<u8>],
    base_dir: Option<&Path>,
) -> Result<GltfDocument, LoadError> {
    let decoded_views = decode_meshopt_views(&root, buffers)?;
    let view = JsonRootView::new(&root, &decoded_views);
    let mut extensions_used = root.extensions_used.clone();
    if root.buffer_views.iter().any(|view| {
        view.extensions
            .as_ref()
            .and_then(|extensions| extensions.meshopt.as_ref())
            .is_some()
    }) && !extensions_used
        .iter()
        .any(|used| used == "EXT_meshopt_compression")
    {
        extensions_used.push("EXT_meshopt_compression".into());
    }
    let extensions_required = root.extensions_required.clone();

    let lights: Vec<GltfLight> = root
        .extensions
        .as_ref()
        .and_then(|ext| ext.khr_lights_punctual.as_ref())
        .map(|ext| {
            ext.lights
                .iter()
                .enumerate()
                .map(|(index, light)| GltfLight {
                    name: light
                        .name
                        .clone()
                        .unwrap_or_else(|| format!("light_{index}")),
                    kind: light.kind.clone(),
                    color: vec3_or(&light.color, [1.0, 1.0, 1.0]),
                    intensity: light.intensity,
                    range: light.range,
                    inner_cone: light
                        .spot
                        .as_ref()
                        .map(|spot| spot.inner_cone_angle)
                        .unwrap_or(0.0),
                    outer_cone: light
                        .spot
                        .as_ref()
                        .map(|spot| spot.outer_cone_angle)
                        .unwrap_or(quarter_pi()),
                })
                .collect()
        })
        .unwrap_or_default();
    if !lights.is_empty() && !extensions_used.iter().any(|used| used == "KHR_lights_punctual") {
        extensions_used.push("KHR_lights_punctual".into());
    }

    let scenes = if root.scenes.is_empty() && !root.nodes.is_empty() {
        // Spec: a file without `scenes` still has an implicit default scene.
        vec![GltfScene {
            name: "scene_0".into(),
            nodes: (0..root.nodes.len()).collect(),
        }]
    } else {
        root.scenes
            .iter()
            .enumerate()
            .map(|(index, scene)| GltfScene {
                name: scene
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("scene_{index}")),
                nodes: scene.nodes.clone(),
            })
            .collect()
    };

    let nodes: Vec<GltfNode> = root
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let matrix = node.matrix.as_ref().and_then(|values| {
                if values.len() == 16 {
                    let mut out = [0.0f32; 16];
                    out.copy_from_slice(values);
                    Some(out)
                } else {
                    None
                }
            });
            GltfNode {
                name: node
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("node_{index}")),
                children: node.children.clone(),
                mesh: node.mesh,
                camera: node.camera,
                light: node
                    .extensions
                    .as_ref()
                    .and_then(|ext| ext.khr_lights_punctual.as_ref())
                    .map(|light| light.light),
                skin: node.skin,
                matrix,
                translation: vec3_or(
                    node.translation.as_deref().unwrap_or(&[]),
                    [0.0, 0.0, 0.0],
                ),
                rotation: {
                    let values = node.rotation.as_deref().unwrap_or(&[]);
                    if values.len() >= 4 {
                        [values[0], values[1], values[2], values[3]]
                    } else {
                        [0.0, 0.0, 0.0, 1.0]
                    }
                },
                scale: vec3_or(node.scale.as_deref().unwrap_or(&[]), [1.0, 1.0, 1.0]),
                weights: node.weights.clone(),
            }
        })
        .collect();

    let mut meshes = Vec::with_capacity(root.meshes.len());
    for (mesh_index, mesh) in root.meshes.iter().enumerate() {
        let mut primitives = Vec::with_capacity(mesh.primitives.len());
        for primitive in &mesh.primitives {
            primitives.push(decode_primitive(&view, buffers, primitive)?);
        }
        let target_count = primitives
            .first()
            .map(|primitive| primitive.morph_targets.len())
            .unwrap_or(0);
        if primitives
            .iter()
            .any(|primitive| primitive.morph_targets.len() != target_count)
        {
            return Err(LoadError::InvalidFormat(format!(
                "mesh `{mesh_index}` primitives disagree on morph-target count"
            )));
        }
        if target_count > boxengine_core::MAX_COMPONENTS {
            return Err(LoadError::InvalidFormat(format!(
                "mesh `{mesh_index}` has {target_count} morph targets (max {})",
                boxengine_core::MAX_COMPONENTS
            )));
        }
        if !mesh.weights.is_empty() && mesh.weights.len() != target_count {
            return Err(LoadError::InvalidFormat(format!(
                "mesh `{mesh_index}` has {} default weights for {target_count} morph targets",
                mesh.weights.len()
            )));
        }
        meshes.push(GltfMesh {
            name: mesh
                .name
                .clone()
                .unwrap_or_else(|| format!("mesh_{mesh_index}")),
            weights: mesh.weights.clone(),
            primitives,
        });
    }

    // Record Draco usage even when the author omitted `extensionsUsed`.
    let uses_draco = root
        .meshes
        .iter()
        .flat_map(|mesh| &mesh.primitives)
        .any(|primitive| {
            primitive
                .extensions
                .as_ref()
                .and_then(|extensions| extensions.draco.as_ref())
                .is_some()
        });
    if uses_draco
        && !extensions_used
            .iter()
            .any(|used| used == "KHR_draco_mesh_compression")
    {
        extensions_used.push("KHR_draco_mesh_compression".into());
    }

    // Node weights override the mesh defaults and must match its targets.
    for (index, node) in nodes.iter().enumerate() {
        let Some(weights) = node.weights.as_ref() else {
            continue;
        };
        let target_count = node
            .mesh
            .and_then(|mesh| meshes.get(mesh))
            .and_then(|mesh| mesh.primitives.first())
            .map(|primitive| primitive.morph_targets.len())
            .unwrap_or(0);
        if weights.len() != target_count {
            return Err(LoadError::InvalidFormat(format!(
                "node `{index}` has {} weights for {target_count} morph targets",
                weights.len()
            )));
        }
    }

    let materials = root
        .materials
        .iter()
        .enumerate()
        .map(|(index, material)| {
            let pbr = material.pbr.as_ref();
            GltfMaterial {
                name: material
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("material_{index}")),
                base_color: vec4_or(
                    pbr.and_then(|pbr| pbr.base_color_factor.as_deref()).unwrap_or(&[]),
                    [1.0, 1.0, 1.0, 1.0],
                ),
                metallic: pbr
                    .and_then(|pbr| pbr.metallic_factor)
                    .unwrap_or(1.0),
                roughness: pbr
                    .and_then(|pbr| pbr.roughness_factor)
                    .unwrap_or(1.0),
                emissive: vec3_or(material.emissive_factor.as_deref().unwrap_or(&[]), [0.0; 3]),
                alpha_mode: material
                    .alpha_mode
                    .clone()
                    .unwrap_or_else(|| "OPAQUE".into()),
                alpha_cutoff: material.alpha_cutoff.unwrap_or(0.5),
                double_sided: material.double_sided.unwrap_or(false),
                base_color_texture: pbr.and_then(|pbr| pbr.base_color_texture.as_ref().map(|t| t.index)),
                metallic_roughness_texture: pbr
                    .and_then(|pbr| pbr.metallic_roughness_texture.as_ref().map(|t| t.index)),
                normal_texture: material.normal_texture.as_ref().map(|t| t.index),
                occlusion_texture: material.occlusion_texture.as_ref().map(|t| t.index),
                emissive_texture: material.emissive_texture.as_ref().map(|t| t.index),
                base_color_texture_info: pbr
                    .and_then(|pbr| pbr.base_color_texture.as_ref())
                    .map(GltfTextureInfo::from_json),
                metallic_roughness_texture_info: pbr
                    .and_then(|pbr| pbr.metallic_roughness_texture.as_ref())
                    .map(GltfTextureInfo::from_json),
                normal_texture_info: material
                    .normal_texture
                    .as_ref()
                    .map(GltfTextureInfo::from_json),
                occlusion_texture_info: material
                    .occlusion_texture
                    .as_ref()
                    .map(GltfTextureInfo::from_json),
                emissive_texture_info: material
                    .emissive_texture
                    .as_ref()
                    .map(GltfTextureInfo::from_json),
                normal_scale: material
                    .normal_texture
                    .as_ref()
                    .and_then(|texture| texture.scale)
                    .unwrap_or(1.0),
                occlusion_strength: material
                    .occlusion_texture
                    .as_ref()
                    .and_then(|texture| texture.strength)
                    .unwrap_or(1.0),
            }
        })
        .collect();

    let images = root
        .images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            let payload = resolve_image_payload(image, &root, base_dir, buffers)
                .map_err(|error| {
                    LoadError::InvalidFormat(format!("image {index}: {error}"))
                })?;
            Ok(GltfImage {
                name: image
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("image_{index}")),
                mime_type: image.mime_type.clone(),
                uri: image.uri.clone(),
                buffer_view: image.buffer_view,
                payload,
            })
        })
        .collect::<Result<Vec<_>, LoadError>>()?;

    let textures = root
        .textures
        .iter()
        .enumerate()
        .map(|(index, texture)| GltfTexture {
            name: texture
                .name
                .clone()
                .unwrap_or_else(|| format!("texture_{index}")),
            sampler: texture.sampler,
            // KHR_texture_basisu overrides the core `source` (P2-A7).
            source: texture
                .extensions
                .as_ref()
                .and_then(|extensions| extensions.khr_texture_basisu.as_ref())
                .map(|basisu| basisu.source)
                .or(texture.source),
        })
        .collect();

    // Record Basis usage even when the author omitted `extensionsUsed`.
    let uses_basisu = root.textures.iter().any(|texture| {
        texture
            .extensions
            .as_ref()
            .and_then(|extensions| extensions.khr_texture_basisu.as_ref())
            .is_some()
    });
    if uses_basisu
        && !extensions_used
            .iter()
            .any(|used| used == "KHR_texture_basisu")
    {
        extensions_used.push("KHR_texture_basisu".into());
    }

    let samplers = root
        .samplers
        .iter()
        .map(|sampler| GltfSampler {
            mag_filter: sampler.mag_filter,
            min_filter: sampler.min_filter,
            wrap_s: sampler.wrap_s,
            wrap_t: sampler.wrap_t,
        })
        .collect();

    let cameras = root
        .cameras
        .iter()
        .enumerate()
        .map(|(index, camera)| {
            let perspective = camera.perspective.as_ref();
            GltfCamera {
                name: camera
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("camera_{index}")),
                kind: camera.kind.clone(),
                aspect_ratio: perspective.and_then(|p| p.aspect_ratio),
                yfov: perspective.map(|p| p.yfov).unwrap_or(0.0),
                znear: perspective.map(|p| p.znear).unwrap_or(0.01),
                zfar: perspective.and_then(|p| p.zfar),
                orthographic: camera.orthographic.as_ref().map(|o| {
                    [o.xmag, o.ymag, o.znear, o.zfar]
                }),
            }
        })
        .collect();

    let mut skins = Vec::with_capacity(root.skins.len());
    for (index, skin) in root.skins.iter().enumerate() {
        if skin.joints.is_empty() {
            return Err(LoadError::InvalidFormat(format!(
                "skin_{index} has no joints"
            )));
        }
        for &joint in &skin.joints {
            if joint >= nodes.len() {
                return Err(LoadError::InvalidFormat(format!(
                    "skin_{index} references node {joint} outside 0..{}",
                    nodes.len()
                )));
            }
        }

        let inverse_bind_matrices = match skin.inverse_bind_matrices {
            None => vec![[
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]; skin.joints.len()],
            Some(accessor) => {
                let values = read_accessor_f32(&view, buffers, accessor)?;
                if values.len() != skin.joints.len() * 16 {
                    return Err(LoadError::InvalidFormat(format!(
                        "skin_{index} inverseBindMatrices has {} floats, expected {}",
                        values.len(),
                        skin.joints.len() * 16
                    )));
                }
                values
                    .chunks_exact(16)
                    .map(|chunk| {
                        let mut matrix = [0.0; 16];
                        matrix.copy_from_slice(chunk);
                        matrix
                    })
                    .collect()
            }
        };

        skins.push(GltfSkin {
            name: skin
                .name
                .clone()
                .unwrap_or_else(|| format!("skin_{index}")),
            joints: skin.joints.clone(),
            inverse_bind_matrices,
            skeleton: skin.skeleton,
        });
    }

    let mut animations = Vec::with_capacity(root.animations.len());
    for (index, animation) in root.animations.iter().enumerate() {
        let mut samplers = Vec::with_capacity(animation.samplers.len());
        for sampler in &animation.samplers {
            let times = read_accessor_f32(&view, buffers, sampler.input)?;
            let values = read_accessor_f32(&view, buffers, sampler.output)?;
            samplers.push(GltfAnimationSampler {
                times,
                values,
                interpolation: sampler
                    .interpolation
                    .clone()
                    .unwrap_or_else(|| "LINEAR".into()),
            });
        }
        animations.push(GltfAnimation {
            name: animation
                .name
                .clone()
                .unwrap_or_else(|| format!("animation_{index}")),
            channels: animation
                .channels
                .iter()
                .map(|channel| GltfAnimationChannel {
                    sampler: channel.sampler,
                    target_node: channel.target.node,
                    path: channel.target.path.clone(),
                })
                .collect(),
            samplers,
        });
    }

    Ok(GltfDocument {
        generator: root.asset.as_ref().and_then(|asset| asset.generator.clone()),
        default_scene: root.scene.unwrap_or(0),
        scenes,
        nodes,
        meshes,
        materials,
        images,
        textures,
        samplers,
        cameras,
        lights,
        skins,
        animations,
        extensions_used,
        extensions_required,
        meshopt_buffer_views: decoded_views.iter().filter(|view| view.is_some()).count(),
        decoded_images: Vec::new(),
    })
}

fn decode_primitive(
    view: &JsonRootView<'_>,
    buffers: &[Vec<u8>],
    primitive: &JsonPrimitive,
) -> Result<GltfPrimitive, LoadError> {
    // KHR_draco_mesh_compression replaces the accessor-backed streams with a
    // single compressed bufferView (P2-A6). The base accessors are only
    // placeholders and must not be read.
    if let Some(draco) = primitive
        .extensions
        .as_ref()
        .and_then(|ext| ext.draco.as_ref())
    {
        if !primitive.targets.is_empty() {
            return Err(LoadError::InvalidFormat(
                "KHR_draco_mesh_compression cannot be combined with morph targets".into(),
            ));
        }
        let mode = primitive.mode.unwrap_or(4);
        if mode != 4 {
            return Err(LoadError::InvalidFormat(format!(
                "KHR_draco_mesh_compression needs TRIANGLES (mode 4), got mode {mode}"
            )));
        }
        let bytes = view_slice(
            view,
            buffers,
            draco.buffer_view,
            "KHR_draco_mesh_compression",
        )?;
        let decoded = crate::draco::decode(bytes, &draco.attributes)?;
        return Ok(GltfPrimitive {
            mode,
            positions: decoded.positions,
            normals: decoded.normals,
            uvs: decoded.uvs,
            uvs1: Vec::new(),
            colors: decoded.colors,
            tangents: decoded.tangents,
            joints: decoded.joints,
            weights: decoded.weights,
            indices: Some(decoded.indices),
            material: primitive.material,
            morph_targets: Vec::new(),
            draco: true,
        });
    }

    let position_index = primitive.attributes.get("POSITION").ok_or_else(|| {
        LoadError::InvalidFormat("primitive is missing POSITION".into())
    })?;
    let positions_f = read_accessor_f32(view, buffers, *position_index)?;
    if positions_f.len() % 3 != 0 {
        return Err(LoadError::InvalidFormat(
            "POSITION is not a VEC3 accessor".into(),
        ));
    }
    let positions: Vec<[f32; 3]> = positions_f
        .chunks_exact(3)
        .map(|chunk| [chunk[0], chunk[1], chunk[2]])
        .collect();

    let read_vec3 = |attribute: &str| -> Result<Vec<[f32; 3]>, LoadError> {
        let Some(index) = primitive.attributes.get(attribute) else {
            return Ok(Vec::new());
        };
        let values = read_accessor_f32(view, buffers, *index)?;
        if values.len() % 3 != 0 {
            return Err(LoadError::InvalidFormat(format!(
                "{attribute} is not a VEC3 accessor"
            )));
        }
        Ok(values
            .chunks_exact(3)
            .map(|chunk| [chunk[0], chunk[1], chunk[2]])
            .collect())
    };

    let read_vec2 = |attribute: &str| -> Result<Vec<[f32; 2]>, LoadError> {
        let Some(index) = primitive.attributes.get(attribute) else {
            return Ok(Vec::new());
        };
        let values = read_accessor_f32(view, buffers, *index)?;
        if values.len() % 2 != 0 {
            return Err(LoadError::InvalidFormat(format!(
                "{attribute} is not a VEC2 accessor"
            )));
        }
        Ok(values
            .chunks_exact(2)
            .map(|chunk| [chunk[0], chunk[1]])
            .collect())
    };

    let normals = read_vec3("NORMAL")?;
    let uvs = read_vec2("TEXCOORD_0")?;
    let uvs1 = read_vec2("TEXCOORD_1")?;
    let tangents = {
        let values = match primitive.attributes.get("TANGENT") {
            None => Vec::new(),
            Some(index) => read_accessor_f32(view, buffers, *index)?,
        };
        values
            .chunks_exact(4)
            .map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3]])
            .collect()
    };
    let colors = {
        let (values, components) = match primitive.attributes.get("COLOR_0") {
            None => (Vec::new(), 4),
            Some(index) => {
                let accessor = view.accessor(*index)?;
                let components = type_components(&accessor.kind)?;
                if !(3..=4).contains(&components) {
                    return Err(LoadError::InvalidFormat(
                        "COLOR_0 must be VEC3 or VEC4".into(),
                    ));
                }
                (read_accessor_f32(view, buffers, *index)?, components)
            }
        };
        values
            .chunks_exact(components)
            .map(|chunk| {
                if components == 4 {
                    [chunk[0], chunk[1], chunk[2], chunk[3]]
                } else {
                    [chunk[0], chunk[1], chunk[2], 1.0]
                }
            })
            .collect()
    };

    let read_joint_set = |set: &str| -> Result<Option<(Vec<[u16; 4]>, Vec<[f32; 4]>)>, LoadError> {
        let joints_name = format!("JOINTS_{set}");
        let weights_name = format!("WEIGHTS_{set}");
        match (
            primitive.attributes.get(&joints_name),
            primitive.attributes.get(&weights_name),
        ) {
            (None, None) => Ok(None),
            (Some(joints), Some(weights)) => {
                let joint_accessor = view.accessor(*joints)?;
                if type_components(&joint_accessor.kind)? != 4 {
                    return Err(LoadError::InvalidFormat(format!(
                        "{joints_name} must be a VEC4 accessor"
                    )));
                }
                if joint_accessor.normalized {
                    return Err(LoadError::InvalidFormat(format!(
                        "{joints_name} must not be normalized"
                    )));
                }
                if !matches!(joint_accessor.component_type, 5121 | 5123) {
                    return Err(LoadError::InvalidFormat(format!(
                        "{joints_name} must use UNSIGNED_BYTE or UNSIGNED_SHORT"
                    )));
                }
                if type_components(&view.accessor(*weights)?.kind)? != 4 {
                    return Err(LoadError::InvalidFormat(format!(
                        "{weights_name} must be a VEC4 accessor"
                    )));
                }

                let flat_joints = read_accessor_f32(view, buffers, *joints)?;
                let joints: Vec<[u16; 4]> = flat_joints
                    .chunks_exact(4)
                    .map(|chunk| [chunk[0] as u16, chunk[1] as u16, chunk[2] as u16, chunk[3] as u16])
                    .collect();
                let flat_weights = read_accessor_f32(view, buffers, *weights)?;
                let weights: Vec<[f32; 4]> = flat_weights
                    .chunks_exact(4)
                    .map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3]])
                    .collect();

                if joints.len() != positions.len() || weights.len() != positions.len() {
                    return Err(LoadError::InvalidFormat(format!(
                        "{joints_name}/{weights_name} count ({}/{}) does not match POSITION count ({})",
                        joints.len(),
                        weights.len(),
                        positions.len()
                    )));
                }
                Ok(Some((joints, weights)))
            }
            _ => Err(LoadError::InvalidFormat(format!(
                "{joints_name} and {weights_name} must appear together"
            ))),
        }
    };

    let (joints, weights) = match (read_joint_set("0")?, read_joint_set("1")?) {
        (None, None) => (Vec::new(), Vec::new()),
        (Some((joints, weights)), None) => (joints, weights),
        (None, Some((joints, weights))) => (joints, weights),
        (Some((joints0, weights0)), Some((joints1, weights1))) => {
            // The engine skin layout carries four influences per vertex.
            // Merge the secondary set and keep the four strongest weights so
            // assets authored for eight influences still deform correctly.
            let mut joints_out = Vec::with_capacity(positions.len());
            let mut weights_out = Vec::with_capacity(positions.len());
            for vertex in 0..positions.len() {
                let mut influences: Vec<(u16, f32)> = Vec::with_capacity(8);
                for index in 0..4 {
                    if weights0[vertex][index] > 0.0 {
                        influences.push((joints0[vertex][index], weights0[vertex][index]));
                    }
                    if weights1[vertex][index] > 0.0 {
                        influences.push((joints1[vertex][index], weights1[vertex][index]));
                    }
                }
                influences.sort_by(|a, b| b.1.total_cmp(&a.1));
                let mut joint = [0u16; 4];
                let mut weight = [0.0f32; 4];
                for (slot, (j, w)) in influences.into_iter().take(4).enumerate() {
                    joint[slot] = j;
                    weight[slot] = w;
                }
                joints_out.push(joint);
                weights_out.push(weight);
            }
            (joints_out, weights_out)
        }
    };

    let indices = match primitive.indices {
        None => None,
        Some(index) => Some(read_accessor_u32(view, buffers, index)?),
    };

    if !positions.is_empty() && normals.len() > positions.len() {
        return Err(LoadError::InvalidFormat(
            "NORMAL has more entries than POSITION".into(),
        ));
    }

    // Morph targets (P2-A5): every attribute is a delta against the base
    // vertex streams, so each target must cover exactly the same vertex count.
    let read_target_vec3 =
        |target: &BTreeMap<String, usize>, attribute: &str| -> Result<Vec<[f32; 3]>, LoadError> {
            let Some(index) = target.get(attribute) else {
                return Ok(Vec::new());
            };
            let values = read_accessor_f32(view, buffers, *index)?;
            if values.len() % 3 != 0 {
                return Err(LoadError::InvalidFormat(format!(
                    "morph target {attribute} is not a VEC3 accessor"
                )));
            }
            let deltas: Vec<[f32; 3]> = values
                .chunks_exact(3)
                .map(|chunk| [chunk[0], chunk[1], chunk[2]])
                .collect();
            if deltas.len() != positions.len() {
                return Err(LoadError::InvalidFormat(format!(
                    "morph target {attribute} has {} entries for {} vertices",
                    deltas.len(),
                    positions.len()
                )));
            }
            Ok(deltas)
        };
    let mut morph_targets = Vec::with_capacity(primitive.targets.len());
    for target in &primitive.targets {
        let mut positions_delta = read_target_vec3(target, "POSITION")?;
        if positions_delta.is_empty() {
            // POSITION is optional in a target; a missing stream means "no
            // displacement", which keeps the CPU blend branch-free.
            positions_delta = vec![[0.0; 3]; positions.len()];
        }
        morph_targets.push(GltfMorphTarget {
            positions: positions_delta,
            normals: read_target_vec3(target, "NORMAL")?,
            tangents: read_target_vec3(target, "TANGENT")?,
        });
    }

    Ok(GltfPrimitive {
        mode: primitive.mode.unwrap_or(4),
        positions,
        normals,
        uvs,
        uvs1,
        colors,
        tangents,
        joints,
        weights,
        indices,
        material: primitive.material,
        morph_targets,
        draco: false,
    })
}

// ---------------------------------------------------------------------------
// Image decoding (P2-A2)
// ---------------------------------------------------------------------------

/// PNG, JPEG or KTX2 bytes → tightly packed RGBA8.
///
/// KTX2 / Basis Universal payloads are transcoded to RGBA8 and keep their
/// embedded mip chain. Anything else is a hard error so callers never sample
/// half-decoded pixels.
pub fn decode_image_bytes(bytes: &[u8]) -> Result<DecodedImage, LoadError> {
    if crate::ktx2::is_ktx2(bytes) {
        let decoded = crate::ktx2::decode(bytes)?;
        let mut levels = decoded.levels;
        let pixels = levels.remove(0);
        Ok(DecodedImage {
            width: decoded.width,
            height: decoded.height,
            pixels,
            mips: levels,
        })
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        decode_png(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(bytes)
    } else {
        Err(LoadError::InvalidFormat(
            "unsupported image format: expected PNG, JPEG or KTX2".into(),
        ))
    }
}

fn decode_png(bytes: &[u8]) -> Result<DecodedImage, LoadError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // EXPAND turns palette/gray/tRNS into 8-bit RGB(A); STRIP_16 halves
    // 16-bit channels. Between them every legal PNG lands on RGB8/RGBA8.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| LoadError::ParseError(format!("png header: {error}")))?;
    let mut buffer = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| LoadError::ParseError(format!("png frame: {error}")))?;

    let width = info.width;
    let height = info.height;
    let used = info.buffer_size();
    let pixels = match info.color_type {
        png::ColorType::Rgba => buffer[..used].to_vec(),
        png::ColorType::Rgb => expand_to_rgba(&buffer[..used], 3, width, height),
        png::ColorType::Grayscale => expand_to_rgba(&buffer[..used], 1, width, height),
        png::ColorType::GrayscaleAlpha => expand_to_rgba(&buffer[..used], 2, width, height),
        other => {
            return Err(LoadError::InvalidFormat(format!(
                "unsupported png colour type {other:?}"
            )))
        }
    };
    Ok(DecodedImage {
        width,
        height,
        pixels,
        mips: Vec::new(),
    })
}

fn decode_jpeg(bytes: &[u8]) -> Result<DecodedImage, LoadError> {
    let mut decoder = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    let pixels = decoder
        .decode()
        .map_err(|error| LoadError::ParseError(format!("jpeg: {error}")))?;
    let info = decoder
        .info()
        .ok_or_else(|| LoadError::ParseError("jpeg: no frame info".into()))?;
    let width = info.width as u32;
    let height = info.height as u32;

    let rgba = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => expand_to_rgba(&pixels, 3, width, height),
        jpeg_decoder::PixelFormat::L8 => expand_to_rgba(&pixels, 1, width, height),
        other => {
            return Err(LoadError::InvalidFormat(format!(
                "unsupported jpeg pixel format {other:?}"
            )))
        }
    };
    Ok(DecodedImage {
        width,
        height,
        pixels: rgba,
        mips: Vec::new(),
    })
}

/// Repack `components`-per-pixel data as RGBA8 (alpha 255 when absent).
fn expand_to_rgba(source: &[u8], components: usize, width: u32, height: u32) -> Vec<u8> {
    let pixels = width as usize * height as usize;
    let mut out = Vec::with_capacity(pixels * 4);
    for index in 0..pixels {
        let base = index * components;
        if base + components > source.len() {
            break; // truncated input: keep what we have rather than panic
        }
        match components {
            1 => {
                let value = source[base];
                out.extend_from_slice(&[value, value, value, 255]);
            }
            2 => {
                let value = source[base];
                out.extend_from_slice(&[value, value, value, source[base + 1]]);
            }
            3 => out.extend_from_slice(&[source[base], source[base + 1], source[base + 2], 255]),
            _ => out.extend_from_slice(&source[base..base + 4]),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// World-transform helpers
// ---------------------------------------------------------------------------

impl GltfDocument {
    /// Decode image `index` to RGBA8 (PNG or JPEG, P2-A2).
    pub fn decode_image(&self, index: usize) -> Result<DecodedImage, LoadError> {
        let image = self.images.get(index).ok_or_else(|| {
            LoadError::InvalidFormat(format!("image {index} out of range"))
        })?;
        let payload = image.payload.as_ref().ok_or_else(|| {
            LoadError::InvalidFormat(format!(
                "image `{}` has no payload (nothing to decode)",
                image.name
            ))
        })?;
        decode_image_bytes(payload)
    }
    /// World matrix of `node_index` (parents applied, `node_index` included).
    pub fn node_world_matrix(&self, node_index: usize) -> Mat4 {
        // Walk up collecting indices, then compose root → leaf.
        let mut chain = Vec::new();
        let mut current = Some(node_index);
        while let Some(index) = current {
            chain.push(index);
            current = self.parent_of(index);
        }
        chain.reverse();
        let mut world = Mat4::IDENTITY;
        for index in chain {
            world *= self.nodes[index].local_matrix();
        }
        world
    }

    /// Direct parent of `node_index`, if any.
    pub fn parent_of(&self, node_index: usize) -> Option<usize> {
        self.nodes.iter().position(|node| node.children.contains(&node_index))
    }

    /// Nodes of the default scene (empty when the file has no scene).
    pub fn default_scene_roots(&self) -> &[usize] {
        self.scenes
            .get(self.default_scene)
            .map(|scene| scene.nodes.as_slice())
            .unwrap_or(&[])
    }

    /// Decompose a world matrix as `(translation, rotation, scale)` — the
    /// intuitive order (glam itself returns scale first).
    pub fn decompose(matrix: Mat4) -> (Vec3, Quat, Vec3) {
        let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
        (translation, rotation, scale)
    }

    /// Euler XYZ (radians) for a quaternion — matches the engine's convention.
    pub fn euler_xyz(rotation: Quat) -> [f32; 3] {
        let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
        [x, y, z]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base64_round_trip() {
        let encoded = "aGVsbG8gd29ybGQ=";
        assert_eq!(base64_decode(encoded).unwrap(), b"hello world");
        assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
        assert!(base64_decode("!").is_err());
    }

    #[test]
    fn base64_and_percent_decoding() {
        base64_round_trip();
        assert_eq!(percent_decode(b"a%20b%2Fc"), b"a b/c");
        assert_eq!(percent_decode(b"plain"), b"plain");
    }

    #[test]
    fn rejects_unknown_component_type() {
        assert!(component_size(1234).is_err());
        assert_eq!(component_size(5126).unwrap(), 4);
        assert_eq!(type_components("MAT4").unwrap(), 16);
        assert!(type_components("MAT5").is_err());
    }

    #[test]
    fn truncated_glb_is_reported() {
        let error = parse_glb(&[b'g', b'l', b'T', b'F', 2, 0, 0, 0]).unwrap_err();
        assert!(matches!(error, LoadError::InvalidFormat(_)));
    }

    #[test]
    fn rejects_non_gltf_json() {
        let error = parse_gltf(br#"{"hello":"world"}"#, None).unwrap_err();
        assert!(matches!(error, LoadError::InvalidFormat(_)));
    }
}
