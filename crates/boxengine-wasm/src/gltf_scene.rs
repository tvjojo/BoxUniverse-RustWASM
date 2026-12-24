//! glTF document →engine objects (P2-A3/A4).
//!
//! The conversion is split from [`crate::BoxEngineWasm`] so it can run on the
//! host: everything GL-shaped goes through the [`GltfTarget`] trait, and the
//! scene-graph side talks to [`ObjectStore`] directly. The WASM entry point
//! only wires the real renderer in.
//!
//! Naming: every generated name carries a caller-supplied `prefix`, so
//! several documents can be loaded into one scene without colliding.
//!
//! Skins are uploaded as one mesh copy per skinned node (joint matrices are
//! per instance), and animation tracks are returned with their engine object
//! names already resolved, so the caller can register them with a mixer.

use boxengine_core::{Interpolation, KeyframeTrack, TrackPath};
use boxengine_loader::{
    DecodedImage, GltfDocument, GltfMaterial, GltfMorphTarget, GltfNode, GltfPrimitive,
    GltfTextureInfo,
};
use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::geometry::MorphTarget;
use crate::object_store::{
    LightKind, LightSpec, MaterialMapSlots, ObjectStore, UvTransform,
};
use crate::webgl2::WebGl2Renderer;

/// Adapts the real renderer to [`GltfTarget`] (the WASM entry point wires
/// this; tests use a fake).
pub(crate) struct RendererTarget<'a>(pub(crate) &'a mut WebGl2Renderer);

impl GltfTarget for RendererTarget<'_> {
    fn upload_mesh(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        indices: &[u32],
    ) -> Result<u32, String> {
        let flat_positions: Vec<f32> = positions.iter().flatten().copied().collect();
        let flat_normals: Vec<f32> = normals.iter().flatten().copied().collect();
        let flat_uvs: Vec<f32> = uvs.iter().flatten().copied().collect();
        self.0
            .upload_mesh_data(name, &flat_positions, &flat_normals, &flat_uvs, indices)
    }

    fn upload_mesh_with_attributes(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        uvs1: &[[f32; 2]],
        colors: &[[f32; 4]],
        tangents: &[[f32; 4]],
        indices: &[u32],
    ) -> Result<u32, String> {
        let flat_positions: Vec<f32> = positions.iter().flatten().copied().collect();
        let flat_normals: Vec<f32> = normals.iter().flatten().copied().collect();
        let flat_uvs: Vec<f32> = uvs.iter().flatten().copied().collect();
        let flat_uvs1: Vec<f32> = uvs1.iter().flatten().copied().collect();
        let flat_colors: Vec<f32> = colors.iter().flatten().copied().collect();
        let flat_tangents: Vec<f32> = tangents.iter().flatten().copied().collect();
        self.0.upload_mesh_data_with_attributes(
            name,
            &flat_positions,
            &flat_normals,
            &flat_uvs,
            &flat_uvs1,
            &flat_colors,
            &flat_tangents,
            indices,
        )
    }

    fn upload_skinned_mesh(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        indices: &[u32],
        joints: &[[u16; 4]],
        weights: &[[f32; 4]],
    ) -> Result<u32, String> {
        let flat_positions: Vec<f32> = positions.iter().flatten().copied().collect();
        let flat_normals: Vec<f32> = normals.iter().flatten().copied().collect();
        let flat_uvs: Vec<f32> = uvs.iter().flatten().copied().collect();
        self.0.upload_skinned_mesh_data(
            name,
            &flat_positions,
            &flat_normals,
            &flat_uvs,
            indices,
            joints,
            weights,
        )
    }

    fn upload_skinned_mesh_with_attributes(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        uvs1: &[[f32; 2]],
        colors: &[[f32; 4]],
        tangents: &[[f32; 4]],
        indices: &[u32],
        joints: &[[u16; 4]],
        weights: &[[f32; 4]],
    ) -> Result<u32, String> {
        let flat_positions: Vec<f32> = positions.iter().flatten().copied().collect();
        let flat_normals: Vec<f32> = normals.iter().flatten().copied().collect();
        let flat_uvs: Vec<f32> = uvs.iter().flatten().copied().collect();
        let flat_uvs1: Vec<f32> = uvs1.iter().flatten().copied().collect();
        let flat_colors: Vec<f32> = colors.iter().flatten().copied().collect();
        let flat_tangents: Vec<f32> = tangents.iter().flatten().copied().collect();
        self.0.upload_skinned_mesh_data_with_attributes(
            name,
            &flat_positions,
            &flat_normals,
            &flat_uvs,
            &flat_uvs1,
            &flat_colors,
            &flat_tangents,
            indices,
            joints,
            weights,
        )
    }

    fn upload_texture(
        &mut self,
        name: &str,
        image: &DecodedImage,
        mips: &[Vec<u8>],
        wrap_s: &str,
        wrap_t: &str,
        filter: &str,
    ) -> Result<u32, String> {
        self.0.upload_texture_mips(
            name,
            image.width,
            image.height,
            &image.pixels,
            mips,
            wrap_s,
            wrap_t,
            filter,
        )
    }

    fn upload_texture_sampled(
        &mut self,
        name: &str,
        image: &DecodedImage,
        mips: &[Vec<u8>],
        wrap_s: &str,
        wrap_t: &str,
        min_filter: &str,
        mag_filter: &str,
    ) -> Result<u32, String> {
        self.0.upload_texture_mips_sampled(
            name,
            image.width,
            image.height,
            &image.pixels,
            mips,
            wrap_s,
            wrap_t,
            min_filter,
            mag_filter,
        )
    }

    fn set_morph_targets(
        &mut self,
        slot: u32,
        targets: &[GltfMorphTarget],
    ) -> Result<(), String> {
        let targets: Vec<MorphTarget> = targets
            .iter()
            .map(|target| MorphTarget {
                positions: target.positions.clone(),
                normals: target.normals.clone(),
            })
            .collect();
        if self.0.set_morph_targets(slot, targets) {
            Ok(())
        } else {
            Err(format!("mesh slot {slot}: morph target data rejected"))
        }
    }
}

/// What the loader needs from the (GL-owning) engine.
pub(crate) trait GltfTarget {
    fn upload_mesh(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        indices: &[u32],
    ) -> Result<u32, String>;

    /// Upload geometry including the optional glTF vertex streams. The
    /// default ignores the extras so existing test doubles stay compatible;
    /// the real renderer overrides this to fill every vertex slot.
    #[allow(clippy::too_many_arguments)]
    fn upload_mesh_with_attributes(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        _uvs1: &[[f32; 2]],
        _colors: &[[f32; 4]],
        _tangents: &[[f32; 4]],
        indices: &[u32],
    ) -> Result<u32, String> {
        self.upload_mesh(name, positions, normals, uvs, indices)
    }

    fn upload_skinned_mesh(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        indices: &[u32],
        joints: &[[u16; 4]],
        weights: &[[f32; 4]],
    ) -> Result<u32, String>;

    #[allow(clippy::too_many_arguments)]
    fn upload_skinned_mesh_with_attributes(
        &mut self,
        name: &str,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        _uvs1: &[[f32; 2]],
        _colors: &[[f32; 4]],
        _tangents: &[[f32; 4]],
        indices: &[u32],
        joints: &[[u16; 4]],
        weights: &[[f32; 4]],
    ) -> Result<u32, String> {
        self.upload_skinned_mesh(name, positions, normals, uvs, indices, joints, weights)
    }

    fn upload_texture(
        &mut self,
        name: &str,
        image: &DecodedImage,
        mips: &[Vec<u8>],
        wrap_s: &str,
        wrap_t: &str,
        filter: &str,
    ) -> Result<u32, String>;

    /// Upload a texture with independent min/mag filters. Default forwards
    /// the min filter as the combined filter string.
    #[allow(clippy::too_many_arguments)]
    fn upload_texture_sampled(
        &mut self,
        name: &str,
        image: &DecodedImage,
        mips: &[Vec<u8>],
        wrap_s: &str,
        wrap_t: &str,
        min_filter: &str,
        _mag_filter: &str,
    ) -> Result<u32, String> {
        self.upload_texture(name, image, mips, wrap_s, wrap_t, min_filter)
    }

    /// Attach morph-target deltas to an already uploaded mesh (P2-A5).
    fn set_morph_targets(
        &mut self,
        slot: u32,
        targets: &[GltfMorphTarget],
    ) -> Result<(), String>;
}

/// One animation track resolved to an engine object name.
#[derive(Debug, Clone)]
pub(crate) struct LoadedTrack {
    pub target: String,
    pub track: KeyframeTrack,
}

/// One glTF animation, ready for the mixer.
#[derive(Debug, Clone)]
pub(crate) struct LoadedClip {
    pub name: String,
    pub tracks: Vec<LoadedTrack>,
}

/// Skin binding for one skinned object (P2-A4).
#[derive(Debug, Clone)]
pub(crate) struct LoadedSkinBinding {
    pub object: String,
    /// Joint object names in skin-joint order.
    pub joints: Vec<String>,
    /// Column-major inverse bind matrices, parallel to `joints`.
    pub inverse_bind: Vec<[f32; 16]>,
}

/// Morph binding for one morphed object (P2-A5).
#[derive(Debug, Clone)]
pub(crate) struct LoadedMorphBinding {
    pub object: String,
    /// Number of targets on the object's mesh copy.
    pub target_count: usize,
    /// Initial weights (node override, else mesh defaults, else zero).
    pub weights: Vec<f32>,
}

/// What one loaded document produced.
#[derive(Debug, Default, Clone)]
pub(crate) struct GltfLoadReport {
    pub objects: usize,
    pub meshes: usize,
    pub textures: usize,
    pub lights: usize,
    pub cameras: usize,
    /// Animation clips with at least one supported track.
    pub animations: usize,
    /// Skinned objects with a fully resolved joint list.
    pub skins: usize,
    /// Objects with morph targets (P2-A5).
    pub morphs: usize,
    /// Primitives decoded from `KHR_draco_mesh_compression` (P2-A6).
    pub draco: usize,
    /// Images decoded from KTX2 / Basis Universal (P2-A7).
    pub ktx2: usize,
    /// BufferViews decoded from `EXT_meshopt_compression` (P2-A8).
    pub meshopt: usize,
    pub clips: Vec<LoadedClip>,
    pub skin_bindings: Vec<LoadedSkinBinding>,
    pub morph_bindings: Vec<LoadedMorphBinding>,
    /// First camera found, as `(position, target, vertical fov degrees)`.
    pub first_camera: Option<([f32; 3], [f32; 3], f32)>,
}

/// Load `document` into `store`, uploading geometry and images through `target`.
pub(crate) fn load_gltf_into<T: GltfTarget>(
    document: &GltfDocument,
    store: &mut ObjectStore,
    target: &mut T,
    prefix: &str,
) -> Result<GltfLoadReport, String> {
    let mut report = GltfLoadReport::default();
    report.meshopt = document.meshopt_buffer_views;
    let mut used_names: std::collections::HashSet<String> = std::collections::HashSet::new();

    // --- Geometry --------------------------------------------------------
    // One uploaded mesh slot per (mesh, primitive); line/point primitives have
    // no triangle representation and are skipped rather than mis-rendered.
    let mut mesh_slots: Vec<Vec<Option<u32>>> = Vec::with_capacity(document.meshes.len());
    for (mesh_index, mesh) in document.meshes.iter().enumerate() {
        let mut slots = Vec::with_capacity(mesh.primitives.len());
        for (primitive_index, primitive) in mesh.primitives.iter().enumerate() {
            if primitive.is_line_or_point() {
                slots.push(None);
                continue;
            }
            let indices = match primitive.triangle_indices() {
                Some(indices) => indices,
                None => {
                    slots.push(None);
                    continue;
                }
            };
            let name = format!("{prefix}mesh_{mesh_index}_prim_{primitive_index}");
            let positions: Vec<[f32; 3]> = primitive.positions.clone();
            let normals: Vec<[f32; 3]> = primitive.normals.clone();
            let uvs: Vec<[f32; 2]> = primitive.uvs.clone();
            if primitive.draco {
                report.draco += 1;
            }
            match target.upload_mesh_with_attributes(
                &name,
                &positions,
                &normals,
                &uvs,
                &primitive.uvs1,
                &primitive.colors,
                &primitive.tangents,
                &indices,
            ) {
                Ok(slot) => {
                    report.meshes += 1;
                    slots.push(Some(slot));
                }
                Err(error) => {
                    // A single bad primitive must not abort the whole load:
                    // the object simply falls back to a built-in cube.
                    slots.push(None);
                    if report.meshes == 0 && primitive_index == 0 {
                        return Err(format!("mesh `{mesh_index}`: {error}"));
                    }
                }
            }
        }
        mesh_slots.push(slots);
    }

    // --- Images / textures ---------------------------------------------
    // Upload one renderer slot per glTF *texture* (not per image): textures
    // that reuse an image with a different sampler get their own aligned slot.
    let mut decoded_owned: Vec<Option<DecodedImage>> = vec![None; document.images.len()];
    for (image_index, image) in document.images.iter().enumerate() {
        if matches!(document.decoded_images.get(image_index), Some(Some(_))) {
            continue;
        }
        if image.payload.is_none() {
            continue;
        }
        let decoded = document
            .decode_image(image_index)
            .map_err(|error| format!("image `{image_index}`: {error}"))?;
        decoded_owned[image_index] = Some(decoded);
    }
    let mut texture_slots: Vec<Option<u32>> = vec![None; document.textures.len()];
    let mut image_upload_count = vec![0usize; document.images.len()];
    for (texture_index, texture) in document.textures.iter().enumerate() {
        let Some(image_index) = texture.source else {
            continue;
        };
        let Some(image) = document.images.get(image_index) else {
            continue;
        };
        let decoded = if let Some(Some(cached)) = document.decoded_images.get(image_index) {
            cached
        } else if let Some(owned) = decoded_owned[image_index].as_ref() {
            owned
        } else {
            continue;
        };
        if image_upload_count[image_index] == 0
            && image
                .payload
                .as_ref()
                .is_some_and(|payload| payload.starts_with(&[0xAB, 0x4B, 0x54, 0x58]))
        {
            report.ktx2 += 1;
        }
        let name = if image_upload_count[image_index] == 0 {
            format!("{prefix}image_{image_index}")
        } else {
            format!("{prefix}image_{image_index}_tex_{texture_index}")
        };
        image_upload_count[image_index] += 1;
        let (wrap_s, wrap_t, min_filter, mag_filter) =
            texture_sampler(document, texture_index);
        match target.upload_texture_sampled(
            &name,
            decoded,
            &decoded.mips,
            wrap_s,
            wrap_t,
            min_filter,
            mag_filter,
        ) {
            Ok(slot) => {
                texture_slots[texture_index] = Some(slot);
                report.textures += 1;
            }
            Err(error) => return Err(format!("texture `{name}`: {error}")),
        }
    }

    // --- Nodes -----------------------------------------------------------
    let mut node_names: Vec<Option<String>> = vec![None; document.nodes.len()];
    let mut node_morph_objects: Vec<Vec<String>> = vec![Vec::new(); document.nodes.len()];
    let mut skin_jobs: Vec<(String, usize)> = Vec::new();
    for &root in document.default_scene_roots() {
        emit_node(
            document,
            root,
            None,
            store,
            target,
            prefix,
            &mut used_names,
            &mesh_slots,
            &texture_slots,
            &mut node_names,
            &mut node_morph_objects,
            &mut skin_jobs,
            &mut report,
        )?;
    }

    // --- Skins (P2-A4) ---------------------------------------------------
    // Resolve each skinned node's joint list into engine object names. A skin
    // whose joints live outside the emitted scene is skipped rather than
    // creating an object that can never deform.
    for (object, skin_index) in skin_jobs {
        let Some(skin) = document.skins.get(skin_index) else {
            continue;
        };
        let mut joints = Vec::with_capacity(skin.joints.len());
        let mut resolved = true;
        for &joint in &skin.joints {
            match node_names.get(joint).and_then(|name| name.clone()) {
                Some(name) => joints.push(name),
                None => {
                    resolved = false;
                    break;
                }
            }
        }
        if !resolved {
            continue;
        }
        report.skin_bindings.push(LoadedSkinBinding {
            object,
            joints,
            inverse_bind: skin.inverse_bind_matrices.clone(),
        });
    }
    report.skins = report.skin_bindings.len();

    // --- Animations (P2-A4) ----------------------------------------------
    // Track targets are node names, so the mixer can address scene objects
    // without knowing anything about glTF indices.
    for animation in &document.animations {
        let mut tracks = Vec::new();
        for channel in &animation.channels {
            let Some(target_node) = channel.target_node else {
                continue;
            };
            let Some(path) = TrackPath::parse(&channel.path) else {
                continue;
            };
            let Some(sampler) = animation.samplers.get(channel.sampler) else {
                continue;
            };
            let interpolation = Interpolation::parse(&sampler.interpolation)
                .unwrap_or(Interpolation::Linear);
            let Some(primary_target) = node_names.get(target_node).and_then(|name| name.clone())
            else {
                continue;
            };
            let track = match KeyframeTrack::new(
                path,
                sampler.times.clone(),
                sampler.values.clone(),
                interpolation,
            ) {
                Ok(track) => track,
                Err(error) => {
                    // One malformed channel must not discard the whole clip.
                    tracing::warn!("animation `{}` channel skipped: {error}", animation.name);
                    continue;
                }
            };
            if path == TrackPath::Weights {
                // glTF stores one weight per morph target; a track that does
                // not cover the node's targets cannot drive the mesh.
                let expected = node_morph_target_count(document, target_node);
                if expected == 0 || track.components != expected {
                    tracing::warn!(
                        "animation `{}`: {} weight components for {expected} targets",
                        animation.name,
                        track.components
                    );
                    continue;
                }
                // Multi-primitive morphed nodes own one object per primitive;
                // every copy needs the same weights track.
                let objects = node_morph_objects
                    .get(target_node)
                    .filter(|objects| !objects.is_empty());
                match objects {
                    Some(objects) => {
                        for object in objects {
                            tracks.push(LoadedTrack {
                                target: object.clone(),
                                track: track.clone(),
                            });
                        }
                    }
                    None => tracks.push(LoadedTrack {
                        target: primary_target,
                        track,
                    }),
                }
            } else {
                tracks.push(LoadedTrack {
                    target: primary_target,
                    track,
                });
            }
        }
        if !tracks.is_empty() {
            report.clips.push(LoadedClip {
                name: animation.name.clone(),
                tracks,
            });
        }
    }
    report.animations = report.clips.len();

    Ok(report)
}

/// glTF sampler state → engine wrap / min / mag filter names (P2-A2/A3).
fn texture_sampler(
    document: &GltfDocument,
    texture_index: usize,
) -> (&'static str, &'static str, &'static str, &'static str) {
    let sampler = document
        .textures
        .get(texture_index)
        .and_then(|texture| texture.sampler)
        .and_then(|index| document.samplers.get(index));

    let wrap = |value: Option<u32>| match value {
        Some(33071) => "clamp",
        Some(33648) => "mirror",
        _ => "repeat", // glTF default and unknown values
    };
    let wrap_s = wrap(sampler.map(|sampler| sampler.wrap_s));
    let wrap_t = wrap(sampler.map(|sampler| sampler.wrap_t));

    // glTF's default min filter is LINEAR_MIPMAP_LINEAR, so an absent
    // sampler still gets a mip chain.
    let min_filter = match sampler.and_then(|sampler| sampler.min_filter) {
        None | Some(9987) | Some(9984) | Some(9985) | Some(9986) => "mipmap",
        Some(9728) => "nearest",
        Some(_) => "linear",
    };
    // glTF default mag filter is LINEAR (9729).
    let mag_filter = match sampler.and_then(|sampler| sampler.mag_filter) {
        Some(9728) => "nearest",
        _ => "linear",
    };
    (wrap_s, wrap_t, min_filter, mag_filter)
}

fn full_texture_info(
    info: Option<&GltfTextureInfo>,
    legacy: Option<usize>,
) -> Option<GltfTextureInfo> {
    if let Some(info) = info {
        return Some(info.clone());
    }
    legacy.map(|index| GltfTextureInfo {
        index,
        tex_coord: 0,
        offset: [0.0, 0.0],
        rotation: 0.0,
        scale: [1.0, 1.0],
    })
}

fn uv_transform_of(info: &GltfTextureInfo) -> UvTransform {
    // The renderer's UV rotation formula follows three.js's convention
    // (x' = x cos + y sin, y' = y cos - x sin). The KHR_texture_transform
    // matrix is the opposite handedness, so negate the authored angle once
    // here and every sampled map lines up with the spec.
    UvTransform {
        scale: info.scale,
        offset: info.offset,
        rotation: -info.rotation,
    }
}

/// Apply one glTF material to an engine object: scalar PBR factors, alpha
/// mode, double-sidedness, all five texture slots, texCoord selection and
/// KHR_texture_transform data.
fn apply_material(
    document: &GltfDocument,
    store: &mut ObjectStore,
    object: &str,
    material_index: Option<usize>,
    texture_slots: &[Option<u32>],
) {
    let Some(material_index) = material_index else {
        return;
    };
    let Some(material): Option<&GltfMaterial> = document.materials.get(material_index) else {
        return;
    };

    store.set_material_params(
        object,
        "standard",
        material.metallic,
        material.roughness,
        material.emissive,
    );
    store.set_alpha_mode(object, &material.alpha_mode, material.alpha_cutoff);
    store.set_double_sided(object, material.double_sided);

    let resolve = |info: &Option<GltfTextureInfo>| -> Option<u32> {
        let info = info.as_ref()?;
        if info.tex_coord > 1 {
            return None;
        }
        texture_slots.get(info.index).copied().flatten()
    };

    let base_info = full_texture_info(
        material.base_color_texture_info.as_ref(),
        material.base_color_texture,
    );
    let base_slot = resolve(&base_info);
    store.set_texture_slot(object, base_slot);

    let mut maps = MaterialMapSlots {
        normal_scale: [material.normal_scale, material.normal_scale],
        occlusion_strength: material.occlusion_strength,
        ..MaterialMapSlots::default()
    };
    if let Some(info) = base_info.as_ref() {
        if info.tex_coord == 0 {
            let (sin, cos) = (-info.rotation).sin_cos();
            store.set_uv_transform(
                object,
                [info.scale[0], info.scale[1], info.offset[0], info.offset[1]],
                [cos, sin, 0.0, 0.0],
            );
        } else if info.tex_coord == 1 {
            maps.base_uv_set = 1;
            maps.base_uv_transform = uv_transform_of(info);
        }
    }

    let mr_info = full_texture_info(
        material.metallic_roughness_texture_info.as_ref(),
        material.metallic_roughness_texture,
    );
    maps.metallic_roughness = resolve(&mr_info);
    if let Some(info) = mr_info.as_ref() {
        maps.uv_sets[0] = info.tex_coord;
        maps.uv_transforms[0] = uv_transform_of(info);
    }

    let normal_info = full_texture_info(
        material.normal_texture_info.as_ref(),
        material.normal_texture,
    );
    maps.normal = resolve(&normal_info);
    if let Some(info) = normal_info.as_ref() {
        maps.uv_sets[1] = info.tex_coord;
        maps.uv_transforms[1] = uv_transform_of(info);
    }

    let occlusion_info = full_texture_info(
        material.occlusion_texture_info.as_ref(),
        material.occlusion_texture,
    );
    maps.occlusion = resolve(&occlusion_info);
    if let Some(info) = occlusion_info.as_ref() {
        maps.uv_sets[2] = info.tex_coord;
        maps.uv_transforms[2] = uv_transform_of(info);
    }

    let emissive_info = full_texture_info(
        material.emissive_texture_info.as_ref(),
        material.emissive_texture,
    );
    maps.emissive = resolve(&emissive_info);
    if let Some(info) = emissive_info.as_ref() {
        maps.uv_sets[3] = info.tex_coord;
        maps.uv_transforms[3] = uv_transform_of(info);
    }

    store.set_material_maps(object, maps);
}

/// Attach one glTF primitive to an already-created object: upload/copy its
/// mesh slot, bind skin/morph data and apply its material.
#[allow(clippy::too_many_arguments)]
fn attach_primitive<T: GltfTarget>(
    document: &GltfDocument,
    node_index: usize,
    node: &GltfNode,
    primitive_index: usize,
    primitive: &GltfPrimitive,
    shared_slot: u32,
    object_name: &str,
    store: &mut ObjectStore,
    target: &mut T,
    prefix: &str,
    texture_slots: &[Option<u32>],
    skin_jobs: &mut Vec<(String, usize)>,
    node_morph_objects: &mut [Vec<String>],
    report: &mut GltfLoadReport,
) -> Result<(), String> {
    let indices = match primitive.triangle_indices() {
        Some(indices) if !indices.is_empty() => indices,
        _ => return Ok(()),
    };
    let has_morph = !primitive.morph_targets.is_empty();
    let skin_index = node.skin.filter(|&skin| {
        !primitive.joints.is_empty() && document.skins.get(skin).is_some()
    });

    let mut mesh_slot = shared_slot;
    if has_morph || skin_index.is_some() {
        let copy_name = if skin_index.is_some() {
            if primitive_index == 0 {
                format!("{prefix}skin_{node_index}")
            } else {
                format!("{prefix}skin_{node_index}_p{primitive_index}")
            }
        } else if primitive_index == 0 {
            format!("{prefix}morph_{node_index}")
        } else {
            format!("{prefix}morph_{node_index}_p{primitive_index}")
        };
        mesh_slot = if let Some(skin_index) = skin_index {
            let slot = target.upload_skinned_mesh_with_attributes(
                &copy_name,
                &primitive.positions,
                &primitive.normals,
                &primitive.uvs,
                &primitive.uvs1,
                &primitive.colors,
                &primitive.tangents,
                &indices,
                &primitive.joints,
                &primitive.weights,
            )?;
            skin_jobs.push((object_name.to_string(), skin_index));
            slot
        } else {
            target.upload_mesh_with_attributes(
                &copy_name,
                &primitive.positions,
                &primitive.normals,
                &primitive.uvs,
                &primitive.uvs1,
                &primitive.colors,
                &primitive.tangents,
                &indices,
            )?
        };
        report.meshes += 1;

        if has_morph {
            target.set_morph_targets(mesh_slot, &primitive.morph_targets)?;
            let mut weights = node
                .weights
                .clone()
                .or_else(|| {
                    node.mesh
                        .and_then(|mesh| document.meshes.get(mesh))
                        .map(|mesh| mesh.weights.clone())
                })
                .unwrap_or_default();
            weights.resize(primitive.morph_targets.len(), 0.0);
            report.morph_bindings.push(LoadedMorphBinding {
                object: object_name.to_string(),
                target_count: primitive.morph_targets.len(),
                weights,
            });
            if let Some(objects) = node_morph_objects.get_mut(node_index) {
                objects.push(object_name.to_string());
            }
            report.morphs += 1;
        }
    }

    store.set_mesh_slot(object_name, Some(mesh_slot));
    apply_material(
        document,
        store,
        object_name,
        primitive.material,
        texture_slots,
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn emit_node<T: GltfTarget>(
    document: &GltfDocument,
    index: usize,
    parent: Option<&str>,
    store: &mut ObjectStore,
    target: &mut T,
    prefix: &str,
    used_names: &mut std::collections::HashSet<String>,
    mesh_slots: &[Vec<Option<u32>>],
    texture_slots: &[Option<u32>],
    node_names: &mut [Option<String>],
    node_morph_objects: &mut [Vec<String>],
    skin_jobs: &mut Vec<(String, usize)>,
    report: &mut GltfLoadReport,
) -> Result<(), String> {
    let Some(node) = document.nodes.get(index) else {
        return Ok(());
    };

    let name = unique_name(&format!("{prefix}{}", node.name), used_names);
    if let Some(slot) = node_names.get_mut(index) {
        *slot = Some(name.clone());
    }

    // --- transform (local, the graph composes worlds) --------------------
    let (translation, rotation, scale) = local_trs(node);

    // --- light-only node --------------------------------------------------
    let light = node.light.and_then(|light| document.lights.get(light));
    if light.is_some() && node.mesh.is_none() {
        let light = light.expect("checked above");
        let spec = light_spec(light)?;
        store.create_light(&name, spec, [
            light.color[0],
            light.color[1],
            light.color[2],
            1.0,
        ]);
        report.objects += 1;
        report.lights += 1;
        store.set_local_transform(&name, translation, rotation, scale)?;
        if let Some(parent) = parent {
            store.set_parent_by_name(&name, parent)?;
        }
        for &child in &node.children {
            emit_node(
                document,
                child,
                Some(&name),
                store,
                target,
                prefix,
                used_names,
                mesh_slots,
                texture_slots,
                node_names,
                node_morph_objects,
                skin_jobs,
                report,
            )?;
        }
        return Ok(());
    }

    // --- drawable primitives ---------------------------------------------
    // Every primitive with a usable triangle mesh gets its own object:
    // the first keeps the node name (so animations/skins target it), later
    // primitives become transform-free children with their own material.
    let mut primitives: Vec<(usize, &GltfPrimitive, u32)> = Vec::new();
    if let Some(mesh_index) = node.mesh {
        if let (Some(mesh), Some(slots)) = (
            document.meshes.get(mesh_index),
            mesh_slots.get(mesh_index),
        ) {
            for (primitive_index, primitive) in mesh.primitives.iter().enumerate() {
                let Some(indices) = primitive.triangle_indices() else {
                    continue;
                };
                if indices.is_empty() {
                    continue;
                }
                if let Some(Some(slot)) = slots.get(primitive_index) {
                    primitives.push((primitive_index, primitive, *slot));
                }
            }
        }
    }

    let drawable = !primitives.is_empty();
    let (mesh_type, color) = match primitives.first() {
        Some((_, primitive, _)) => ("box", base_color(document, primitive.material)),
        None => ("box", [1.0, 1.0, 1.0, 1.0]),
    };

    store.create(&name, mesh_type, color);
    report.objects += 1;
    store.set_local_transform(&name, translation, rotation, scale)?;

    // Transform / camera-only nodes exist for hierarchy: they must not draw.
    if !drawable {
        store.set_visible_flag(&name, false);
    }

    if let Some((primitive_index, primitive, slot)) = primitives.first() {
        attach_primitive(
            document,
            index,
            node,
            *primitive_index,
            primitive,
            *slot,
            &name,
            store,
            target,
            prefix,
            texture_slots,
            skin_jobs,
            node_morph_objects,
            report,
        )?;
    }

    for &(primitive_index, primitive, slot) in primitives.iter().skip(1) {
        let child_name = unique_name(&format!("{name}_prim_{primitive_index}"), used_names);
        let child_color = base_color(document, primitive.material);
        store.create(&child_name, "box", child_color);
        report.objects += 1;
        // The primary object carries the node's transform; children only
        // contribute extra material/mesh slots and inherit the transform.
        store.set_parent_by_name(&child_name, &name)?;
        attach_primitive(
            document,
            index,
            node,
            primitive_index,
            primitive,
            slot,
            &child_name,
            store,
            target,
            prefix,
            texture_slots,
            skin_jobs,
            node_morph_objects,
            report,
        )?;
    }

    // --- lights (on a node that also draws a mesh) -----------------------
    if let (Some(light), true) = (light, drawable) {
        let spec = light_spec(light)?;
        let light_name = unique_name(&format!("{name}_light"), used_names);
        store.create_light(&light_name, spec, [
            light.color[0],
            light.color[1],
            light.color[2],
            1.0,
        ]);
        report.objects += 1;
        report.lights += 1;
        // Child light inherits the node transform from its parent object.
        store.set_parent_by_name(&light_name, &name)?;
    }

    // --- cameras ---------------------------------------------------------
    if let Some(camera_index) = node.camera {
        if let Some(camera) = document.cameras.get(camera_index) {
            report.cameras += 1;
            if report.first_camera.is_none() {
                // World transform: the graph has not composed parents yet, so
                // derive it from the document directly.
                let world = document.node_world_matrix(index);
                let position = world.transform_point3(Vec3::ZERO);
                let forward = world
                    .transform_vector3(Vec3::new(0.0, 0.0, -1.0))
                    .normalize_or_zero();
                report.first_camera = Some((
                    [position.x, position.y, position.z],
                    [
                        position.x + forward.x,
                        position.y + forward.y,
                        position.z + forward.z,
                    ],
                    camera.yfov.to_degrees(),
                ));
            }
        }
    }

    // --- hierarchy -------------------------------------------------------
    if let Some(parent) = parent {
        store.set_parent_by_name(&name, parent)?;
    }

    for &child in &node.children {
        emit_node(
            document,
            child,
            Some(&name),
            store,
            target,
            prefix,
            used_names,
            mesh_slots,
            texture_slots,
            node_names,
            node_morph_objects,
            skin_jobs,
            report,
        )?;
    }

    Ok(())
}

/// glTF punctual light →engine light spec.
fn light_spec(light: &boxengine_loader::GltfLight) -> Result<LightSpec, String> {
    let kind = LightKind::parse(&light.kind)
        .ok_or_else(|| format!("unsupported light kind `{}`", light.kind))?;
    Ok(LightSpec {
        kind,
        intensity: light.intensity,
        range: light.range.unwrap_or(0.0),
        inner_rad: light.inner_cone,
        outer_rad: light.outer_cone,
        ..LightSpec::default()
    })
}

/// Names must be unique: the engine addresses objects by name.
fn unique_name(base: &str, used: &mut std::collections::HashSet<String>) -> String {
    let mut name = base.to_string();
    let mut suffix = 1usize;
    while used.contains(&name) {
        name = format!("{base}#{suffix}");
        suffix += 1;
    }
    used.insert(name.clone());
    name
}

/// Local TRS of a node: explicit `matrix` wins over translation/rotation/scale.
/// Number of morph targets on the first primitive of `node`'s mesh (P2-A5).
fn node_morph_target_count(document: &GltfDocument, node: usize) -> usize {
    document
        .nodes
        .get(node)
        .and_then(|node| node.mesh)
        .and_then(|mesh| document.meshes.get(mesh))
        .and_then(|mesh| mesh.primitives.first())
        .map(|primitive| primitive.morph_targets.len())
        .unwrap_or(0)
}

fn local_trs(node: &GltfNode) -> (Vec3, Quat, Vec3) {
    if let Some(matrix) = &node.matrix {
        // glam decomposes as (scale, rotation, translation); relabel so the
        // caller gets the intuitive (translation, rotation, scale) order.
        let (scale, rotation, translation) =
            Mat4::from_cols_array(matrix).to_scale_rotation_translation();
        return (translation, rotation, scale);
    }
    (
        Vec3::from_array(node.translation),
        Quat::from_array(node.rotation),
        Vec3::from_array(node.scale),
    )
}

/// glTF base colour factor (linear) for the engine's object colour.
fn base_color(document: &GltfDocument, material_index: Option<usize>) -> [f32; 4] {
    material_index
        .and_then(|index| document.materials.get(index))
        .map(|material| material.base_color)
        .unwrap_or([1.0, 1.0, 1.0, 1.0])
}

#[allow(dead_code)]
fn euler_xyz(rotation: Quat) -> [f32; 3] {
    let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
    [x, y, z]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    use boxengine_loader::{parse_gltf_file, LoadError};

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("boxengine-loader")
            .join("tests")
            .join("fixtures")
            .join("gltf")
            .join(name)
    }

    fn document(name: &str) -> GltfDocument {
        parse_gltf_file(&fixture(name))
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    /// Records what the engine would upload; no GL involved.
    struct FakeTarget {
        meshes: Vec<(String, usize, usize, usize, usize)>,
        /// `(name, uvs1, colors, tangents)` counts passed to the extended
        /// upload path.
        attributes: Vec<(String, usize, usize, usize)>,
        textures: Vec<(String, u32, u32, String, String, String)>,
        /// `(name, wrap_s, wrap_t, min_filter, mag_filter)` passed to the
        /// independent-sampler upload path.
        sampled: Vec<(String, String, String, String, String)>,
        texture_mips: Vec<usize>,
        skinned: Vec<(String, usize, usize, usize)>,
        morphs: Vec<(u32, usize)>,
    }

    impl FakeTarget {
        fn new() -> Self {
            Self {
                meshes: Vec::new(),
                attributes: Vec::new(),
                textures: Vec::new(),
                sampled: Vec::new(),
                texture_mips: Vec::new(),
                skinned: Vec::new(),
                morphs: Vec::new(),
            }
        }
    }

    impl GltfTarget for FakeTarget {
        fn upload_mesh(
            &mut self,
            name: &str,
            positions: &[[f32; 3]],
            normals: &[[f32; 3]],
            uvs: &[[f32; 2]],
            indices: &[u32],
        ) -> Result<u32, String> {
            if positions.is_empty() {
                return Err("no vertices".into());
            }
            let slot = self.meshes.len() as u32;
            self.meshes.push((
                name.to_string(),
                positions.len(),
                normals.len(),
                uvs.len(),
                indices.len(),
            ));
            Ok(slot)
        }

        #[allow(clippy::too_many_arguments)]
        fn upload_mesh_with_attributes(
            &mut self,
            name: &str,
            positions: &[[f32; 3]],
            normals: &[[f32; 3]],
            uvs: &[[f32; 2]],
            uvs1: &[[f32; 2]],
            colors: &[[f32; 4]],
            tangents: &[[f32; 4]],
            indices: &[u32],
        ) -> Result<u32, String> {
            self.attributes
                .push((name.to_string(), uvs1.len(), colors.len(), tangents.len()));
            self.upload_mesh(name, positions, normals, uvs, indices)
        }

        fn upload_skinned_mesh(
            &mut self,
            name: &str,
            positions: &[[f32; 3]],
            normals: &[[f32; 3]],
            uvs: &[[f32; 2]],
            indices: &[u32],
            joints: &[[u16; 4]],
            weights: &[[f32; 4]],
        ) -> Result<u32, String> {
            if joints.len() != positions.len() || weights.len() != positions.len() {
                return Err("joint/weight count mismatch".into());
            }
            let slot = self.upload_mesh(name, positions, normals, uvs, indices)?;
            self.skinned
                .push((name.to_string(), positions.len(), joints.len(), weights.len()));
            Ok(slot)
        }

        fn upload_texture(
            &mut self,
            name: &str,
            image: &DecodedImage,
            mips: &[Vec<u8>],
            wrap_s: &str,
            wrap_t: &str,
            filter: &str,
        ) -> Result<u32, String> {
            if image.pixels.is_empty() {
                return Err("empty image".into());
            }
            let slot = self.textures.len() as u32;
            self.textures.push((
                name.to_string(),
                image.width,
                image.height,
                wrap_s.to_string(),
                wrap_t.to_string(),
                filter.to_string(),
            ));
            self.texture_mips.push(mips.len());
            Ok(slot)
        }

        #[allow(clippy::too_many_arguments)]
        fn upload_texture_sampled(
            &mut self,
            name: &str,
            image: &DecodedImage,
            mips: &[Vec<u8>],
            wrap_s: &str,
            wrap_t: &str,
            min_filter: &str,
            mag_filter: &str,
        ) -> Result<u32, String> {
            self.sampled.push((
                name.to_string(),
                wrap_s.to_string(),
                wrap_t.to_string(),
                min_filter.to_string(),
                mag_filter.to_string(),
            ));
            self.upload_texture(name, image, mips, wrap_s, wrap_t, min_filter)
        }

        fn set_morph_targets(
            &mut self,
            slot: u32,
            targets: &[GltfMorphTarget],
        ) -> Result<(), String> {
            if targets.is_empty() || targets.iter().any(|target| target.positions.is_empty()) {
                return Err("empty morph target".into());
            }
            self.morphs.push((slot, targets.len()));
            Ok(())
        }
    }

    #[test]
    fn pbr_slots_align_texture_slots_uv_streams_and_multi_primitives() {
        let doc = document("pbr-slots.gltf");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "p_").expect("load");

        // One glTF texture -> one renderer slot (5 textures all reuse image 0).
        assert_eq!(report.textures, 5);
        assert_eq!(target.textures.len(), 5);
        assert_eq!(target.sampled.len(), 5);
        assert_eq!(target.textures[0].0, "p_image_0");
        for index in 1..5 {
            assert_eq!(target.textures[index].0, format!("p_image_0_tex_{index}"));
        }
        // Independent min/mag samplers and per-texture wrap modes.
        assert_eq!(target.sampled[0].1, "clamp");
        assert_eq!(target.sampled[0].2, "clamp");
        assert_eq!(target.sampled[0].3, "nearest");
        assert_eq!(target.sampled[0].4, "nearest");
        assert_eq!(target.sampled[1].1, "clamp");
        assert_eq!(target.sampled[1].2, "mirror");
        assert_eq!(target.sampled[1].3, "nearest");
        assert_eq!(target.sampled[1].4, "linear");
        assert_eq!(target.sampled[2].1, "mirror");
        assert_eq!(target.sampled[2].2, "clamp");
        assert_eq!(target.sampled[2].3, "mipmap");
        assert_eq!(target.sampled[2].4, "nearest");
        // No sampler -> glTF defaults (repeat/repeat, mipmap/linear).
        assert_eq!(target.sampled[3].1, "repeat");
        assert_eq!(target.sampled[3].2, "repeat");
        assert_eq!(target.sampled[3].3, "mipmap");
        assert_eq!(target.sampled[3].4, "linear");

        // Two primitives -> two engine objects + an inherited node light.
        assert_eq!(report.meshes, 2);
        assert_eq!(report.objects, 3, "primary + prim_1 + light child");
        assert_eq!(report.lights, 1);
        assert_eq!(
            target.meshes.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(),
            vec!["p_mesh_0_prim_0", "p_mesh_0_prim_1"]
        );
        // Strip -> 2 triangles (6 indices); fan -> 1 standalone triangle.
        assert_eq!(target.meshes[0].4, 6);
        assert_eq!(target.meshes[1].4, 3);
        // Optional vertex streams were forwarded to the extended upload path.
        assert_eq!(target.attributes[0].1, 4, "uvs1 count");
        assert_eq!(target.attributes[0].2, 4, "color count");
        assert_eq!(target.attributes[0].3, 4, "tangent count");
        assert_eq!(target.attributes[1].1, 0, "second primitive has UV0 only");

        // Primary object carries the material's five slots in glTF order.
        let primary = store.get("p_PbrNode").expect("primary object");
        assert!(primary.material.textured);
        assert!(primary.double_sided);
        assert_eq!(
            store.material_map_slots("p_PbrNode"),
            Some([0, 1, 2, 3, 4, -1, -1, -1]),
            "base, MR, normal, occlusion, emissive slots"
        );
        let maps = primary.maps;
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert_eq!(maps.base_uv_set, 1, "base samples TEXCOORD_1");
        assert_eq!(&maps.uv_sets[..5], &[1, 1, 0, 1, 0]);
        assert!(close(maps.base_uv_transform.scale[0], 1.5));
        assert!(close(maps.base_uv_transform.scale[1], 2.5));
        assert!(close(maps.base_uv_transform.offset[0], 0.05));
        assert!(close(maps.base_uv_transform.offset[1], 0.06));
        assert_eq!(maps.base_uv_transform.rotation, 0.0);
        // KHR_texture_transform rotation is negated once for the renderer's
        // three.js-compatible UV convention.
        assert!(close(maps.uv_transforms[0].rotation, -0.5));
        assert!(close(maps.uv_transforms[0].scale[0], 2.0));
        assert!(close(maps.uv_transforms[0].scale[1], 3.0));
        assert!(close(maps.uv_transforms[0].offset[0], 0.1));
        assert!(close(maps.uv_transforms[0].offset[1], 0.2));
        assert!(close(maps.uv_transforms[1].rotation, 0.25));
        assert!(close(maps.uv_transforms[2].offset[0], 0.3));
        assert!(close(maps.uv_transforms[2].offset[1], 0.4));
        assert!(close(maps.normal_scale[0], 0.4));
        assert!(close(maps.normal_scale[1], 0.4));
        assert!(close(maps.occlusion_strength, 0.35));
        assert!(close(primary.material.emissive[0], 0.2));
        assert!(close(primary.material.emissive[1], 0.3));
        assert!(close(primary.material.emissive[2], 0.4));
        assert!(close(primary.material.metallic, 0.8));
        assert!(close(primary.material.roughness, 0.7));

        // Multi-primitive children inherit the primary's transform.
        assert_eq!(store.parent_name("p_PbrNode_prim_1").as_deref(), Some("p_PbrNode"));
        let second = store.get("p_PbrNode_prim_1").expect("prim_1 child");
        assert!(!second.double_sided);
        assert_eq!(
            store.material_map_slots("p_PbrNode_prim_1"),
            Some([-1, -1, -1, -1, -1, -1, -1, -1])
        );
        // A mesh+light node gets the light as a child of the mesh object.
        assert_eq!(store.parent_name("p_PbrNode_light").as_deref(), Some("p_PbrNode"));
        assert!(store.is_light("p_PbrNode_light"));
    }

    #[test]
    fn rigged_bar_resolves_skin_joints_and_animation_tracks() {
        let doc = document("RiggedBar.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "g_").expect("load");

        // One skinned node with a two-joint skeleton.
        assert_eq!(report.skins, 1);
        assert_eq!(report.skin_bindings.len(), 1);
        let binding = &report.skin_bindings[0];
        assert!(binding.object.starts_with("g_"), "{}", binding.object);
        assert_eq!(binding.joints.len(), 2);
        assert!(binding.joints[0].starts_with("g_"));
        assert_eq!(binding.inverse_bind.len(), 2);

        // The node got its own skinned upload, not the shared primitive copy.
        assert_eq!(target.skinned.len(), 1);
        assert_eq!(target.skinned[0].1, 8, "vertices");
        assert_eq!(target.skinned[0].2, 8, "joints");
        assert_eq!(target.skinned[0].3, 8, "weights");

        // The animation resolves onto the child joint name.
        assert_eq!(report.animations, 2, "Bend + Sway");
        let bend = report
            .clips
            .iter()
            .find(|clip| clip.name == "Bend")
            .expect("Bend clip");
        assert_eq!(bend.tracks.len(), 1);
        assert_eq!(
            bend.tracks[0].target, binding.joints[1],
            "rotation targets the child joint"
        );
        assert_eq!(bend.tracks[0].track.path, TrackPath::Rotation);
        assert_eq!(bend.tracks[0].track.duration(), 1.0);

        let sway = report
            .clips
            .iter()
            .find(|clip| clip.name == "Sway")
            .expect("Sway clip");
        assert_eq!(sway.tracks.len(), 1);
        assert_eq!(sway.tracks[0].target, binding.joints[1]);
        assert_eq!(sway.tracks[0].track.path, TrackPath::Rotation);
        assert_eq!(sway.tracks[0].track.duration(), 1.0);
    }

    #[test]
    fn gltf_alpha_modes_drive_blend_and_cutout() {
        let doc = document("alpha-modes.gltf");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "a_").expect("load");
        assert_eq!(report.objects, 3);

        let mask = store.get("a_Masked").expect("masked node");
        assert!((mask.alpha_cutoff - 0.25).abs() < 1e-6, "MASK cutoff");
        assert!((mask.color[3] - 0.8).abs() < 1e-6, "MASK keeps base alpha");

        let blend = store.get("a_Blended").expect("blended node");
        assert_eq!(blend.alpha_cutoff, 0.0, "BLEND stays on the blend path");
        assert!((blend.color[3] - 0.6).abs() < 1e-6);

        let solid = store.get("a_Solid").expect("opaque node");
        assert_eq!(solid.alpha_cutoff, -1.0, "OPAQUE uses the force-alpha sentinel");
        assert_eq!(solid.color[3], 1.0, "OPAQUE ignores base alpha");
    }

    #[test]
    fn meshopt_sphere_uploads_decoded_geometry() {
        let doc = document("MeshoptSphere.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "o_").expect("load");

        assert_eq!(report.meshopt, 4, "three attributes + indices");
        assert_eq!(report.meshes, 1);
        assert_eq!(target.meshes.len(), 1);
        let (_, vertices, normals, uvs, indices) = &target.meshes[0];
        assert_eq!(*vertices, 153);
        assert_eq!(normals, vertices);
        assert_eq!(uvs, vertices);
        assert_eq!(*indices, 768);
    }

    #[test]
    fn draco_sphere_uploads_decoded_geometry() {
        let doc = document("DracoSphere.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "d_").expect("load");

        assert_eq!(report.draco, 1, "one compressed primitive");
        assert_eq!(report.meshes, 1);
        assert_eq!(target.meshes.len(), 1);
        let (name, vertices, normals, uvs, indices) = &target.meshes[0];
        assert!(name.starts_with("d_mesh_0"), "{name}");
        assert!(*vertices >= 325, "decoded {vertices} vertices");
        assert_eq!(normals, vertices);
        assert_eq!(uvs, vertices);
        assert_eq!(*indices, 24 * 12 * 6, "index buffer decoded too");
        assert_eq!(target.morphs.len(), 0);
    }

    #[test]
    fn predecoded_images_skip_payload_decode() {
        let mut doc = document("Ktx2Cube.glb");
        let decoded = doc.decode_image(0).expect("decode");
        doc.decoded_images = vec![Some(decoded)];
        // A poisoned payload proves the cached image is used: decoding it
        // again would fail.
        doc.images[0].payload = Some(vec![0xFF; 16]);

        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();
        let report = load_gltf_into(&doc, &mut store, &mut target, "p_").expect("load");

        assert_eq!(report.textures, 1);
        assert_eq!(target.texture_mips, vec![7]);
    }

    #[test]
    fn ktx2_cube_uploads_transcoded_mips() {
        let doc = document("Ktx2Cube.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "k_").expect("load");

        assert_eq!(report.textures, 1);
        assert_eq!(report.ktx2, 1);
        assert_eq!(target.textures.len(), 1);
        assert_eq!(
            target.texture_mips,
            vec![7],
            "128x128 -> seven extra levels"
        );
        let (name, width, height, wrap_s, wrap_t, filter) = &target.textures[0];
        assert!(name.contains("image_0"), "{name}");
        assert_eq!((*width, *height), (128, 128));
        assert_eq!((wrap_s.as_str(), wrap_t.as_str()), ("repeat", "repeat"));
        assert_eq!(filter, "mipmap");

        assert_eq!(target.meshes.len(), 1);
        assert_eq!(target.meshes[0].1, 24, "cube vertices");
        assert_eq!(target.meshes[0].4, 36, "cube indices");
    }

    #[test]
    fn morph_bar_binds_targets_weights_and_clip() {
        let doc = document("MorphBar.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "m_").expect("load");

        assert_eq!(report.morphs, 2, "both nodes carry the mesh's targets");
        assert_eq!(report.morph_bindings.len(), 2);
        assert_eq!(target.morphs.len(), 2);
        assert!(target.morphs.iter().all(|(_, count)| *count == 2));

        // Each node owns a separate mesh copy, plus the shared primitive.
        assert_eq!(report.meshes, 3);
        assert_eq!(
            target
                .meshes
                .iter()
                .filter(|mesh| mesh.0.contains("morph_"))
                .count(),
            2
        );

        // Node weights override mesh defaults; the flat node inherits zeros.
        let overridden = report
            .morph_bindings
            .iter()
            .find(|binding| binding.weights[0] > 0.0)
            .expect("overridden weights");
        assert_eq!(overridden.target_count, 2);
        assert_eq!(overridden.weights, vec![0.35, 0.0]);
        let inherited = report
            .morph_bindings
            .iter()
            .find(|binding| binding.weights[0] == 0.0)
            .expect("inherited weights");
        assert_eq!(inherited.weights, vec![0.0, 0.0]);

        // The weights channel is no longer skipped.
        assert_eq!(report.animations, 1);
        let clip = &report.clips[0];
        assert_eq!(clip.name, "Morph");
        assert_eq!(clip.tracks.len(), 1);
        assert_eq!(clip.tracks[0].track.path, TrackPath::Weights);
        assert_eq!(clip.tracks[0].track.components, 2);
        assert_eq!(clip.tracks[0].target, overridden.object);
    }

    #[test]
    fn box_animated_registers_clip_with_two_tracks() {
        let doc = document("BoxAnimated.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "").expect("load");
        assert_eq!(report.animations, 1, "BoxAnimated ships one clip");
        assert_eq!(report.clips[0].name, "animation_0");
        assert_eq!(report.clips[0].tracks.len(), 2, "two rotating boxes");
        assert!(report.clips.iter().all(|clip| !clip.tracks.is_empty()));
    }

    #[test]
    fn box_glb_creates_a_parented_object_with_uploaded_geometry() {
        let doc = document("Box.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "").expect("load");

        // Root transform node + mesh node.
        assert_eq!(report.objects, 2);
        assert_eq!(report.meshes, 1);
        assert_eq!(target.meshes[0].1, 24, "positions");
        assert_eq!(target.meshes[0].4, 36, "indices");

        // Parent link: the mesh node hangs off the transform node.
        let child = store.names().find(|name| store.mesh_slot(name).is_some()).expect("mesh object");
        let parent = store.parent_name(&child).expect("has a parent");
        assert!(parent.starts_with("node"), "parent = {parent}");

        // Uploaded geometry overrides the primitive slot.
        assert!(store.mesh_slot(child.as_str()).is_some());

        // The red "Box" material becomes a standard-shaded object.
        let (shade, metallic, roughness, emissive) = store.material_snapshot(child.as_str());
        assert_eq!(shade, "standard");
        assert_eq!(metallic, 0.0);
        assert_eq!(roughness, 1.0);
        assert_eq!(emissive, [0.0, 0.0, 0.0]);
        let colour = store.color_of(child.as_str());
        assert!((colour[0] - 0.8).abs() < 1e-6, "base colour {colour:?}");
        assert_eq!(colour[3], 1.0);
    }

    #[test]
    fn textured_box_binds_its_decoded_image() {
        let doc = document("BoxTextured.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "gltf_").expect("load");

        assert_eq!(report.textures, 1, "one PNG decoded and uploaded");
        let (name, width, height, wrap_s, wrap_t, filter) = &target.textures[0];
        assert_eq!(name, "gltf_image_0");
        assert!(*width > 0 && *height > 0);
        // glTF sampler absent -> REPEAT + trilinear (the spec defaults).
        assert_eq!(wrap_s, "repeat");
        assert_eq!(wrap_t, "repeat");
        assert_eq!(filter, "mipmap");

        let mesh_object = store
            .names()
            .find(|name| store.mesh_slot(name).is_some())
            .expect("mesh object");
        assert_eq!(
            store.texture_slot(mesh_object.as_str()),
            Some(0),
            "material binds the uploaded image"
        );
        // Names carry the prefix so a second load cannot collide.
        assert!(mesh_object.starts_with("gltf_"), "{mesh_object}");
    }

    #[test]
    fn punctual_lights_become_engine_lights() {
        let doc = document("PointLightIntensityTest.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let report = load_gltf_into(&doc, &mut store, &mut target, "").expect("load");
        assert!(report.lights >= 8, "lights = {}", report.lights);
        assert!(report.objects > report.lights, "nodes exist beyond lights");

        let light = store
            .names()
            .find(|name| store.is_light(name))
            .expect("at least one light");
        let (kind, intensity, range) = store.light_snapshot(light.as_str());
        assert_eq!(kind, "point");
        assert!(intensity > 0.0);
        assert!(range > 0.0, "range propagated: {range}");
    }

    #[test]
    fn negative_scale_survives_as_a_local_transform() {
        let doc = document("NegativeScaleTest.glb");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        load_gltf_into(&doc, &mut store, &mut target, "").expect("load");

        let mirrored = store
            .names()
            .find(|name| {
                store
                    .scale_of(name)
                    .map(|scale| scale.iter().any(|component| *component < 0.0))
                    .unwrap_or(false)
            })
            .expect("a mirrored object");
        assert!(!mirrored.is_empty());
    }

    #[test]
    fn prefix_keeps_two_loads_from_colliding() {
        let doc = document("SimpleMeshes.gltf");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        load_gltf_into(&doc, &mut store, &mut target, "a_").expect("first");
        load_gltf_into(&doc, &mut store, &mut target, "b_").expect("second");

        assert_eq!(store.names().count(), 4, "two nodes per load");
        assert_eq!(target.meshes.len(), 2, "geometry re-uploaded per load");
    }

    #[test]
    fn missing_mesh_data_falls_back_to_a_primitive() {
        // A primitive that decodes to zero vertices: the loader must report
        // an error rather than create a half-bound object.
        let json = r#"{
            "asset": { "version": "2.0" },
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
            "accessors": [
                { "byteOffset": 0, "componentType": 5126, "count": 0, "type": "VEC3" }
            ]
        }"#;
        let doc = boxengine_loader::parse_gltf(json.as_bytes(), None).expect("parse");
        let mut store = ObjectStore::new();
        let mut target = FakeTarget::new();

        let error = load_gltf_into(&doc, &mut store, &mut target, "").unwrap_err();
        assert!(error.contains("mesh"), "{error}");
        assert_eq!(store.names().count(), 0, "nothing half-created");
    }

    #[test]
    fn unresolvable_accessors_fail_during_parse() {
        // …and a document that references a missing accessor is rejected
        // before any object exists at all.
        let json = r#"{
            "asset": { "version": "2.0" },
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 4 } }] }],
            "accessors": []
        }"#;
        let error = boxengine_loader::parse_gltf(json.as_bytes(), None).unwrap_err();
        assert!(
            matches!(error, LoadError::InvalidFormat(ref message) if message.contains("accessor 4")),
            "{error:?}"
        );
    }
}

