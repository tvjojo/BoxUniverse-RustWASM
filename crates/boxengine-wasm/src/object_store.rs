//! Name-keyed object storage backed by the generational [`Arena`] and the
//! [`SceneGraph`] hierarchy (P1-A2/A3 + P1-B1).
//!
//! The JS facade addresses objects by name (three.js style), so the engine keeps
//! a `name -> Handle` map. The arena owns the payload: replacing or removing an
//! object bumps the slot generation, which means any internal handle obtained
//! before the change can no longer resolve. Slots are reused, so churn does not
//! grow memory.
//!
//! Every object owns one scene-graph node; transforms, visibility and hierarchy
//! live there (single source of truth), while the store keeps render/physics
//! attributes that have no graph equivalent.

use std::collections::HashMap;

use boxengine_core::{Arena, Handle, NodeId, SceneGraph};

use crate::material::MaterialParams;

/// Per-object data rendered by the scene path.
pub(crate) struct ObjectData {
    /// Scene-graph node carrying transform / visibility / hierarchy.
    pub(crate) node: NodeId,
    pub(crate) mesh_type: String,
    pub(crate) color: [f32; 4],
    pub(crate) physics_body_id: Option<u64>,
    /// Set when the object is a light rather than a drawable mesh.
    pub(crate) light: Option<LightSpec>,
    /// Shader variant this object's mesh is drawn with (P1-C5/C6).
    pub(crate) material: MaterialParams,
    /// Base-colour texture slot in the renderer registry (P2-A2); set
    /// together with `material.textured`.
    pub(crate) texture: Option<u32>,
    /// glTF PBR secondary map slots (metallicRoughness / normal / occlusion /
    /// emissive), their UV selection and KHR_texture_transform tables.
    pub(crate) maps: MaterialMapSlots,
    /// glTF `doubleSided`: draws with back-face culling disabled.
    pub(crate) double_sided: bool,
    /// Alpha-test threshold (0 = blend path, > 0 = cutout).
    pub(crate) alpha_cutoff: f32,
    /// `(repeat.x, repeat.y, offset.x, offset.y)` for the base-colour map.
    pub(crate) uv_transform: [f32; 4],
    /// `(cos, sin, center.x, center.y)` for the base-colour map
    /// (three.js `texture.rotation` / `texture.center`).
    pub(crate) uv_rotation: [f32; 4],
    /// Whether this object contributes to shadow maps (three.js `castShadow`).
    pub(crate) cast_shadows: bool,
    /// Opt-in per-view triangle sorting for transparent meshes (self-overlap).
    pub(crate) triangle_sort: bool,
    /// Uploaded geometry slot (P2-A3) when the object draws a custom mesh
    /// instead of one of the seven built-in primitives.
    pub(crate) mesh_slot: Option<u32>,
    /// Skeleton binding for CPU skinning (P2-A4).
    pub(crate) skin: Option<SkinBinding>,
    /// Morph-target binding for CPU blending (P2-A5).
    pub(crate) morph: Option<MorphBinding>,
}

/// glTF `KHR_texture_transform` for one map:
/// `uv' = rotate(uv) * scale + offset` (matching the renderer's UV formula).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvTransform {
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    pub rotation: f32,
}

impl Default for UvTransform {
    fn default() -> Self {
        Self {
            scale: [1.0, 1.0],
            offset: [0.0, 0.0],
            rotation: 0.0,
        }
    }
}

impl UvTransform {
    /// `(scale.x, scale.y, offset.x, offset.y)` for the shader `a` slot.
    pub(crate) fn scale_offset(&self) -> [f32; 4] {
        [self.scale[0], self.scale[1], self.offset[0], self.offset[1]]
    }

    /// `(cos, sin, 0, 0)` for the shader `b` slot.
    pub(crate) fn rotation_row(&self) -> [f32; 4] {
        let (sin, cos) = self.rotation.sin_cos();
        [cos, sin, 0.0, 0.0]
    }
}

/// Material map slots addressable through the public engine API.
///
/// `base` is the legacy base-colour slot (`ObjectData::texture`); the rest
/// live in [`MaterialMapSlots`]. glTF only uses the first five slots, while
/// the compat layer also exposes separate roughness / metalness / alpha maps
/// for three.js materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialMapKind {
    Base,
    MetallicRoughness,
    Normal,
    Occlusion,
    Emissive,
    Roughness,
    Metalness,
    Alpha,
}

impl MaterialMapKind {
    /// Parse a public map name. Accepts snake_case and three.js-oriented
    /// aliases (`ao` -> occlusion, `metallic` -> metalness).
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "base" | "map" | "base_color" | "baseColor" => Some(Self::Base),
            "metallic_roughness" | "metallicRoughness" | "mr" => {
                Some(Self::MetallicRoughness)
            }
            "normal" => Some(Self::Normal),
            "occlusion" | "ao" => Some(Self::Occlusion),
            "emissive" => Some(Self::Emissive),
            "roughness" => Some(Self::Roughness),
            "metalness" | "metallic" => Some(Self::Metalness),
            "alpha" => Some(Self::Alpha),
            _ => None,
        }
    }
}

/// Secondary material map bindings. Each map carries its own texture slot,
/// UV set and UV transform so texture slots and samplers never drift apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialMapSlots {
    pub metallic_roughness: Option<u32>,
    pub normal: Option<u32>,
    pub occlusion: Option<u32>,
    pub emissive: Option<u32>,
    /// Separate compat-layer roughness map (green channel), independent of
    /// the packed glTF metallic-roughness map.
    pub roughness: Option<u32>,
    /// Separate compat-layer metalness map (blue channel).
    pub metalness: Option<u32>,
    /// Compat-layer alpha map (green channel).
    pub alpha: Option<u32>,
    /// TEXCOORD index for the base-colour map (0 or 1).
    pub base_uv_set: u32,
    /// TEXCOORD index for `[metallic_roughness, normal, occlusion, emissive,
    /// roughness, metalness, alpha]`.
    pub uv_sets: [u32; 7],
    /// Transform for the base map when it samples TEXCOORD_1 (TEXCOORD_0 uses
    /// the legacy `uv_transform` / `uv_rotation` object fields).
    pub base_uv_transform: UvTransform,
    /// Transform for `[metallic_roughness, normal, occlusion, emissive,
    /// roughness, metalness, alpha]`.
    pub uv_transforms: [UvTransform; 7],
    pub normal_scale: [f32; 2],
    pub occlusion_strength: f32,
}

impl Default for MaterialMapSlots {
    fn default() -> Self {
        Self {
            metallic_roughness: None,
            normal: None,
            occlusion: None,
            emissive: None,
            roughness: None,
            metalness: None,
            alpha: None,
            base_uv_set: 0,
            uv_sets: [0; 7],
            base_uv_transform: UvTransform::default(),
            uv_transforms: [UvTransform::default(); 7],
            normal_scale: [1.0, 1.0],
            occlusion_strength: 1.0,
        }
    }
}

impl MaterialMapSlots {
    pub(crate) fn any(&self) -> bool {
        self.metallic_roughness.is_some()
            || self.normal.is_some()
            || self.occlusion.is_some()
            || self.emissive.is_some()
            || self.roughness.is_some()
            || self.metalness.is_some()
            || self.alpha.is_some()
    }

    /// Bitmask matching the shader `u_map_uv_mask`: bit 0 base,
    /// 1 metallicRoughness, 2 normal, 3 occlusion, 4 emissive,
    /// 5 roughness, 6 metalness, 7 alpha.
    pub(crate) fn uv_mask(&self, base: Option<u32>) -> i32 {
        let mut mask = 0i32;
        if base.is_some() && self.base_uv_set == 1 {
            mask |= 1;
        }
        let slots = [
            self.metallic_roughness.is_some(),
            self.normal.is_some(),
            self.occlusion.is_some(),
            self.emissive.is_some(),
            self.roughness.is_some(),
            self.metalness.is_some(),
            self.alpha.is_some(),
        ];
        for (index, present) in slots.into_iter().enumerate() {
            if present && self.uv_sets[index] == 1 {
                mask |= 1 << (index + 1);
            }
        }
        mask
    }

    /// Eight `a` rows (scale/offset) in shader slot order: base,
    /// metallicRoughness, normal, occlusion, emissive, roughness, metalness,
    /// alpha.
    pub(crate) fn shader_uv_a(&self) -> [[f32; 4]; 8] {
        [
            self.base_uv_transform.scale_offset(),
            self.uv_transforms[0].scale_offset(),
            self.uv_transforms[1].scale_offset(),
            self.uv_transforms[2].scale_offset(),
            self.uv_transforms[3].scale_offset(),
            self.uv_transforms[4].scale_offset(),
            self.uv_transforms[5].scale_offset(),
            self.uv_transforms[6].scale_offset(),
        ]
    }

    /// Eight `b` rows (rotation cos/sin) in the same order as
    /// [`Self::shader_uv_a`].
    pub(crate) fn shader_uv_b(&self) -> [[f32; 4]; 8] {
        [
            self.base_uv_transform.rotation_row(),
            self.uv_transforms[0].rotation_row(),
            self.uv_transforms[1].rotation_row(),
            self.uv_transforms[2].rotation_row(),
            self.uv_transforms[3].rotation_row(),
            self.uv_transforms[4].rotation_row(),
            self.uv_transforms[5].rotation_row(),
            self.uv_transforms[6].rotation_row(),
        ]
    }

    /// Shader slot index for a non-base map kind.
    pub(crate) fn slot_index(kind: MaterialMapKind) -> Option<usize> {
        match kind {
            MaterialMapKind::Base => None,
            MaterialMapKind::MetallicRoughness => Some(0),
            MaterialMapKind::Normal => Some(1),
            MaterialMapKind::Occlusion => Some(2),
            MaterialMapKind::Emissive => Some(3),
            MaterialMapKind::Roughness => Some(4),
            MaterialMapKind::Metalness => Some(5),
            MaterialMapKind::Alpha => Some(6),
        }
    }

    pub(crate) fn set_slot(&mut self, kind: MaterialMapKind, slot: Option<u32>) {
        match kind {
            MaterialMapKind::Base => {}
            MaterialMapKind::MetallicRoughness => self.metallic_roughness = slot,
            MaterialMapKind::Normal => self.normal = slot,
            MaterialMapKind::Occlusion => self.occlusion = slot,
            MaterialMapKind::Emissive => self.emissive = slot,
            MaterialMapKind::Roughness => self.roughness = slot,
            MaterialMapKind::Metalness => self.metalness = slot,
            MaterialMapKind::Alpha => self.alpha = slot,
        }
    }

    pub(crate) fn set_transform(&mut self, kind: MaterialMapKind, transform: UvTransform) -> bool {
        let Some(index) = Self::slot_index(kind) else {
            return false;
        };
        self.uv_transforms[index] = transform;
        true
    }
}

fn refresh_textured_flags(object: &mut ObjectData) {
    object.material.textured = object.texture.is_some() || object.maps.any();
    object.material.emissive_textured = object.maps.emissive.is_some();
}

/// Joint object names and inverse bind matrices for a skinned object.
#[derive(Debug, Clone)]
pub(crate) struct SkinBinding {
    /// Engine object names in skin-joint order.
    pub(crate) joints: Vec<String>,
    /// Column-major inverse bind matrices, parallel to `joints`.
    pub(crate) inverse_bind: Vec<[f32; 16]>,
}

/// Per-object morph-target weights (P2-A5).
#[derive(Debug, Clone, Default)]
pub(crate) struct MorphBinding {
    /// Number of morph targets on the object's mesh.
    pub(crate) target_count: usize,
    /// One weight per target; always `target_count` long.
    pub(crate) weights: Vec<f32>,
}

/// Which light model an object uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LightKind {
    Directional,
    Point,
    Spot,
    Hemisphere,
}

impl LightKind {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "directional" => Some(Self::Directional),
            "point" => Some(Self::Point),
            "spot" => Some(Self::Spot),
            "hemisphere" => Some(Self::Hemisphere),
            _ => None,
        }
    }
}

/// Light parameters stored alongside the object's transform and colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LightSpec {
    pub kind: LightKind,
    /// Multiplies the object's RGB colour into radiance.
    pub intensity: f32,
    /// Attenuation range for point/spot; `0` = inverse squared only.
    pub range: f32,
    /// Spot cone half-angles in **radians**.
    pub inner_rad: f32,
    pub outer_rad: f32,
    /// Direction in the light node's local space; the world direction is this
    /// vector rotated by the node's world rotation (three.js convention).
    pub local_direction: [f32; 3],
    /// Hemisphere ground colour (sky comes from the object colour).
    pub ground: [f32; 3],
}

impl Default for LightSpec {
    fn default() -> Self {
        Self {
            kind: LightKind::Directional,
            intensity: 1.0,
            range: 0.0,
            inner_rad: 0.3,
            outer_rad: 0.5,
            // three.js lights shine down their local -Z.
            local_direction: [0.0, 0.0, -1.0],
            ground: [0.15, 0.15, 0.18],
        }
    }
}

/// Name-addressed object store with generational slots underneath.
pub(crate) struct ObjectStore {
    arena: Arena<ObjectData>,
    by_name: HashMap<String, Handle<ObjectData>>,
    graph: SceneGraph,
    next_id: u32,
    /// Bumped by object/metadata mutations; pairs with `SceneGraph::revision`
    /// for the renderer's static-frame fast path.
    revision: u64,
    /// Names of objects whose node emitted a `Removed` event, in order.
    removed_names: Vec<String>,
}

impl ObjectStore {
    pub(crate) fn new() -> Self {
        Self {
            arena: Arena::new(),
            by_name: HashMap::new(),
            graph: SceneGraph::new(),
            next_id: 0,
            revision: 0,
            removed_names: Vec::new(),
        }
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Pop the oldest captured removal name (paired with a `Removed` event).
    pub(crate) fn take_removed_name(&mut self) -> Option<String> {
        if self.removed_names.is_empty() {
            None
        } else {
            Some(self.removed_names.remove(0))
        }
    }

    /// Record the name of an object that is about to lose its node, but only
    /// when that node actually listens for `Removed` (so queue and names stay
    /// paired).
    fn record_removal(&mut self, name: &str, node: NodeId) {
        let listens = self
            .graph
            .node(node)
            .map(|n| n.listeners().contains(boxengine_core::EventMask::REMOVED))
            .unwrap_or(false);
        if listens {
            self.removed_names.push(name.to_string());
        }
    }

    /// Insert an object, returning the monotonically increasing object id.
    ///
    /// Re-using a name replaces the previous object: its slot generation is
    /// bumped, so stale handles never alias the replacement.
    pub(crate) fn create(&mut self, name: &str, mesh_type: &str, color: [f32; 4]) -> u32 {
        self.insert_object(name, mesh_type, color, None)
    }

    /// Create a light object (no drawable mesh).
    pub(crate) fn create_light(
        &mut self,
        name: &str,
        spec: LightSpec,
        color: [f32; 4],
    ) -> u32 {
        self.insert_object(name, "light", color, Some(spec))
    }

    fn insert_object(
        &mut self,
        name: &str,
        mesh_type: &str,
        color: [f32; 4],
        light: Option<LightSpec>,
    ) -> u32 {
        if let Some(old) = self.by_name.remove(name) {
            if let Some(old_data) = self.arena.remove(old) {
                self.record_removal(name, old_data.node);
                let _ = self.graph.remove_node(old_data.node);
            }
        }

        let node = self
            .graph
            .add_node(None, boxengine_core::EventMask::NONE)
            .expect("root node cannot fail");

        self.next_id += 1;
        let id = self.next_id;
        let data = ObjectData {
            node,
            mesh_type: mesh_type.to_string(),
            color,
            physics_body_id: None,
            light,
            material: MaterialParams::default(),
            texture: None,
            maps: MaterialMapSlots::default(),
            double_sided: false,
            alpha_cutoff: 0.0,
            uv_transform: [1.0, 1.0, 0.0, 0.0],
            uv_rotation: [1.0, 0.0, 0.0, 0.0],
            cast_shadows: true,
            triangle_sort: false,
            mesh_slot: None,
            skin: None,
            morph: None,
        };
        let handle = self.arena.insert(data);
        self.by_name.insert(name.to_string(), handle);
        self.bump_revision();
        id
    }

    pub(crate) fn get(&self, name: &str) -> Option<&ObjectData> {
        self.by_name
            .get(name)
            .and_then(|handle| self.arena.get(*handle))
    }

    pub(crate) fn get_mut(&mut self, name: &str) -> Option<&mut ObjectData> {
        let handle = *self.by_name.get(name)?;
        if self.arena.get(handle).is_some() {
            self.bump_revision();
        }
        self.arena.get_mut(handle)
    }

    /// Scene-graph node of a live object.
    pub(crate) fn node(&self, name: &str) -> Option<NodeId> {
        self.by_name
            .get(name)
            .and_then(|handle| self.arena.get(*handle))
            .map(|data| data.node)
    }

    pub(crate) fn graph(&self) -> &SceneGraph {
        &self.graph
    }

    pub(crate) fn graph_mut(&mut self) -> &mut SceneGraph {
        &mut self.graph
    }

    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    pub(crate) fn remove(&mut self, name: &str) -> bool {
        match self.by_name.remove(name) {
            Some(handle) => match self.arena.remove(handle) {
                Some(data) => {
                    self.record_removal(name, data.node);
                    let _ = self.graph.remove_node(data.node);
                    self.bump_revision();
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.arena.clear();
        self.by_name.clear();
        self.graph.clear();
        self.removed_names.clear();
        self.bump_revision();
    }

    pub(crate) fn len(&self) -> usize {
        self.arena.len()
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &String> {
        self.by_name.keys()
    }

    /// Alias of [`Self::keys`] that reads better in load reports/tests.
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        self.by_name.keys()
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &ObjectData> {
        self.arena.iter().map(|(_, value)| value)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &ObjectData)> {
        self.by_name.iter().map(|(name, handle)| {
            let value = self
                .arena
                .get(*handle)
                .expect("name map points at a live slot");
            (name, value)
        })
    }

    /// Handle of a live object (used by tests and upcoming handle-based APIs).
    #[cfg(test)]
    pub(crate) fn handle(&self, name: &str) -> Option<Handle<ObjectData>> {
        self.by_name.get(name).copied()
    }

    // --- glTF loading helpers (P2-A3) ------------------------------------

    /// Local transform of an object's node.
    pub(crate) fn set_local_transform(
        &mut self,
        name: &str,
        translation: glam::Vec3,
        rotation: glam::Quat,
        scale: glam::Vec3,
    ) -> Result<(), String> {
        let node = self
            .node(name)
            .ok_or_else(|| format!("unknown object `{name}`"))?;
        let graph = &mut self.graph;
        graph
            .set_position(node, translation)
            .map_err(|error| format!("position `{name}`: {error}"))?;
        graph
            .set_rotation(node, rotation)
            .map_err(|error| format!("rotation `{name}`: {error}"))?;
        graph
            .set_scale(node, scale)
            .map_err(|error| format!("scale `{name}`: {error}"))?;
        Ok(())
    }

    /// Reparent by name (both objects must exist).
    pub(crate) fn set_parent_by_name(&mut self, child: &str, parent: &str) -> Result<(), String> {
        let child_node = self
            .node(child)
            .ok_or_else(|| format!("unknown child `{child}`"))?;
        let parent_node = self
            .node(parent)
            .ok_or_else(|| format!("unknown parent `{parent}`"))?;
        self.graph
            .set_parent(child_node, Some(parent_node))
            .map_err(|error| format!("reparent `{child}`: {error}"))
    }

    /// Hide a transform-only node (it exists purely for hierarchy).
    pub(crate) fn set_visible_flag(&mut self, name: &str, visible: bool) -> bool {
        let Some(node) = self.node(name) else {
            return false;
        };
        self.graph.set_visible(node, visible).is_ok()
    }

    /// Uploaded geometry slot bound to this object (P2-A3).
    pub(crate) fn mesh_slot(&self, name: &str) -> Option<u32> {
        self.get(name)?.mesh_slot
    }

    pub(crate) fn set_mesh_slot(&mut self, name: &str, slot: Option<u32>) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.mesh_slot = slot;
        true
    }

    /// Skeleton binding of a skinned object (P2-A4).
    pub(crate) fn skin_binding(&self, name: &str) -> Option<&SkinBinding> {
        self.get(name)?.skin.as_ref()
    }

    pub(crate) fn set_skin_binding(&mut self, name: &str, binding: SkinBinding) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.skin = Some(binding);
        true
    }

    /// Morph-target binding of an object (P2-A5).
    pub(crate) fn morph_binding(&self, name: &str) -> Option<&MorphBinding> {
        self.get(name)?.morph.as_ref()
    }

    pub(crate) fn set_morph_binding(&mut self, name: &str, binding: MorphBinding) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.morph = Some(binding);
        true
    }

    /// Overwrite one morph weight. Non-finite values become zero (glTF weights
    /// are unconstrained, so negatives and values above 1 are preserved).
    pub(crate) fn set_morph_weight(&mut self, name: &str, target: usize, weight: f32) -> bool {
        let Some(binding) = self.get_mut(name).and_then(|object| object.morph.as_mut()) else {
            return false;
        };
        let Some(slot) = binding.weights.get_mut(target) else {
            return false;
        };
        *slot = if weight.is_finite() { weight } else { 0.0 };
        true
    }

    /// Replace every weight; missing entries default to zero.
    pub(crate) fn set_morph_weights(&mut self, name: &str, weights: &[f32]) -> bool {
        let Some(binding) = self.get_mut(name).and_then(|object| object.morph.as_mut()) else {
            return false;
        };
        for (index, slot) in binding.weights.iter_mut().enumerate() {
            *slot = weights
                .get(index)
                .copied()
                .filter(|value| value.is_finite())
                .unwrap_or(0.0);
        }
        true
    }

    /// Uploaded texture slot bound to this object (P2-A2).
    pub(crate) fn texture_slot(&self, name: &str) -> Option<u32> {
        self.get(name)?.texture
    }

    pub(crate) fn set_texture_slot(&mut self, name: &str, slot: Option<u32>) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.texture = slot;
        refresh_textured_flags(object);
        true
    }

    /// Bind the secondary glTF texture slots + UV metadata in one call.
    pub(crate) fn set_material_maps(&mut self, name: &str, maps: MaterialMapSlots) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.maps = maps;
        refresh_textured_flags(object);
        true
    }

    /// Bind or clear one public material map slot.
    pub(crate) fn set_material_map_slot(
        &mut self,
        name: &str,
        kind: MaterialMapKind,
        slot: Option<u32>,
    ) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        if kind == MaterialMapKind::Base {
            object.texture = slot;
        } else {
            object.maps.set_slot(kind, slot);
        }
        refresh_textured_flags(object);
        true
    }

    /// Set the UV transform of one material map slot.
    ///
    /// The base map keeps using the legacy vertex-stage `u_uv_transform` /
    /// `u_uv_rotation` pair (no center in this API); the other maps update the
    /// per-map shader table.
    pub(crate) fn set_material_map_transform(
        &mut self,
        name: &str,
        kind: MaterialMapKind,
        transform: UvTransform,
    ) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        if kind == MaterialMapKind::Base {
            object.uv_transform =
                [transform.scale[0], transform.scale[1], transform.offset[0], transform.offset[1]];
            let (sin, cos) = transform.rotation.sin_cos();
            object.uv_rotation = [cos, sin, 0.0, 0.0];
            return true;
        }
        object.maps.set_transform(kind, transform)
    }

    /// Set the tangent-space normal map strength `(x, y)`.
    pub(crate) fn set_material_normal_scale(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
    ) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.maps.normal_scale = [x, y];
        true
    }

    /// Set the occlusion map strength (`aoMapIntensity`).
    pub(crate) fn set_material_occlusion_strength(&mut self, name: &str, strength: f32) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.maps.occlusion_strength = strength.clamp(0.0, 1.0);
        true
    }

    /// Effective `[base, MR, normal, occlusion, emissive, roughness,
    /// metalness, alpha]` texture slots (`-1` = unbound).
    pub(crate) fn material_map_slots(&self, name: &str) -> Option<[i32; 8]> {
        let object = self.get(name)?;
        let slot = |value: Option<u32>| value.map(|slot| slot as i32).unwrap_or(-1);
        Some([
            slot(object.texture),
            slot(object.maps.metallic_roughness),
            slot(object.maps.normal),
            slot(object.maps.occlusion),
            slot(object.maps.emissive),
            slot(object.maps.roughness),
            slot(object.maps.metalness),
            slot(object.maps.alpha),
        ])
    }

    /// Apply glTF `doubleSided`.
    pub(crate) fn set_double_sided(&mut self, name: &str, double_sided: bool) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.double_sided = double_sided;
        true
    }

    /// Set the base-colour UV transform (compat / glTF TEXCOORD_0 route).
    pub(crate) fn set_uv_transform(
        &mut self,
        name: &str,
        uv_transform: [f32; 4],
        uv_rotation: [f32; 4],
    ) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        object.uv_transform = uv_transform;
        object.uv_rotation = uv_rotation;
        true
    }

    /// `(shade, metallic, roughness, emissive)` snapshot for tests/reports.
    pub(crate) fn material_snapshot(&self, name: &str) -> (String, f32, f32, [f32; 3]) {
        let material = &self.get(name).expect("live object").material;
        (
            material.shade.as_str().to_string(),
            material.metallic,
            material.roughness,
            material.emissive,
        )
    }

    /// Apply glTF PBR factors in one call.
    pub(crate) fn set_material_params(
        &mut self,
        name: &str,
        shade: &str,
        metallic: f32,
        roughness: f32,
        emissive: [f32; 3],
    ) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        if let Some(parsed) = crate::material::ShadeModel::parse(shade) {
            object.material.shade = parsed;
        }
        object.material.metallic = metallic;
        object.material.roughness = roughness;
        object.material.emissive = emissive;
        true
    }

    /// Apply a glTF `alphaMode` to the object's blend/cutout state.
    ///
    /// * `OPAQUE` (default): force alpha 1 and ignore texture alpha (`-1`
    ///   sentinel).
    /// * `MASK`: alpha test at `alpha_cutoff` (clamped away from 0).
    /// * `BLEND`: keep base-colour/texture alpha on the blended path.
    pub(crate) fn set_alpha_mode(&mut self, name: &str, mode: &str, cutoff: f32) -> bool {
        let Some(object) = self.get_mut(name) else {
            return false;
        };
        match mode.to_ascii_uppercase().as_str() {
            "MASK" => {
                object.alpha_cutoff = cutoff.clamp(0.0001, 1.0);
            }
            "BLEND" => {
                object.alpha_cutoff = 0.0;
            }
            _ => {
                object.alpha_cutoff = -1.0;
                object.color[3] = 1.0;
            }
        }
        true
    }

    /// Packed RGBA of an object.
    pub(crate) fn color_of(&self, name: &str) -> [f32; 4] {
        self.get(name).map(|object| object.color).unwrap_or([0.0; 4])
    }

    /// Local scale of an object's node (mirrors show up here).
    pub(crate) fn scale_of(&self, name: &str) -> Option<[f32; 3]> {
        let node = self.node(name)?;
        let scale = self.graph.node(node)?.scale();
        Some([scale.x, scale.y, scale.z])
    }

    /// Parent object name, if any.
    pub(crate) fn parent_name(&self, name: &str) -> Option<String> {
        let node = self.node(name)?;
        let parent = self.graph.node(node)?.parent()?;
        self.iter()
            .find(|(_, object)| object.node == parent)
            .map(|(parent_name, _)| parent_name.clone())
    }

    /// `true` when the object is a light rather than a drawable mesh.
    pub(crate) fn is_light(&self, name: &str) -> bool {
        self.get(name).is_some_and(|object| object.light.is_some())
    }

    /// `(kind, intensity, range)` of a light object.
    pub(crate) fn light_snapshot(&self, name: &str) -> (String, f32, f32) {
        let object = self.get(name).expect("live light");
        let spec = object.light.expect("is a light");
        (
            match spec.kind {
                LightKind::Directional => "directional",
                LightKind::Point => "point",
                LightKind::Spot => "spot",
                LightKind::Hemisphere => "hemisphere",
            }
            .to_string(),
            spec.intensity,
            spec.range,
        )
    }

    /// Allocated slot count; stable under remove/insert churn.
    #[cfg(test)]
    pub(crate) fn slot_capacity(&self) -> usize {
        self.arena.capacity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [f32; 4] = [1.0; 4];

    #[test]
    fn create_get_and_remove_round_trip() {
        let mut store = ObjectStore::new();
        let id = store.create("cube", "box", WHITE);

        assert_eq!(id, 1);
        assert_eq!(store.len(), 1);
        assert!(store.contains_key("cube"));
        assert_eq!(store.get("cube").unwrap().mesh_type, "box");
        assert!(store.node("cube").is_some());
        assert!(store.remove("cube"));
        assert!(!store.remove("cube"));
        assert_eq!(store.len(), 0);
        assert!(store.get("cube").is_none());
        assert!(store.node("cube").is_none());
        assert_eq!(store.graph().len(), 0, "removing an object removes its node");
    }

    #[test]
    fn uv_transform_defaults_to_identity() {
        let mut store = ObjectStore::new();
        store.create("cube", "box", WHITE);
        assert_eq!(
            store.get("cube").unwrap().uv_transform,
            [1.0, 1.0, 0.0, 0.0],
            "a fresh object samples the map without repeat/offset"
        );
        assert_eq!(
            store.get("cube").unwrap().uv_rotation,
            [1.0, 0.0, 0.0, 0.0],
            "a fresh object samples the map without rotation/pivot"
        );
    }

    #[test]
    fn transparent_triangle_sort_is_opt_in() {
        let mut store = ObjectStore::new();
        store.create("glass", "sphere", [0.5, 0.8, 1.0, 0.4]);
        assert!(
            !store.get("glass").unwrap().triangle_sort,
            "intra-mesh sorting must stay off unless requested"
        );
        store.get_mut("glass").unwrap().triangle_sort = true;
        assert!(store.get("glass").unwrap().triangle_sort);
    }

    #[test]
    fn gltf_alpha_modes_set_opacity_and_cutoff() {
        let mut store = ObjectStore::new();
        store.create("mask", "box", [1.0, 0.5, 0.25, 0.8]);
        assert!(store.set_alpha_mode("mask", "MASK", 0.25));
        let mask = store.get("mask").unwrap();
        assert_eq!(mask.alpha_cutoff, 0.25);
        assert_eq!(mask.color[3], 0.8, "MASK keeps base-colour alpha");

        store.create("blend", "box", [0.2, 0.6, 0.9, 0.6]);
        assert!(store.set_alpha_mode("blend", "blend", 0.5));
        let blend = store.get("blend").unwrap();
        assert_eq!(blend.alpha_cutoff, 0.0);
        assert_eq!(blend.color[3], 0.6, "BLEND keeps base-colour alpha");

        store.create("solid", "box", [0.3, 0.7, 0.4, 0.4]);
        assert!(store.set_alpha_mode("solid", "OPAQUE", 0.5));
        let solid = store.get("solid").unwrap();
        assert_eq!(solid.alpha_cutoff, -1.0, "OPAQUE uses the force-alpha sentinel");
        assert_eq!(solid.color[3], 1.0, "OPAQUE ignores base-colour alpha");

        assert!(!store.set_alpha_mode("missing", "MASK", 0.5));
    }

    #[test]
    fn replacing_a_name_advances_the_generation() {
        let mut store = ObjectStore::new();
        store.create("cube", "box", WHITE);
        let old = store.handle("cube").unwrap();
        let old_node = store.node("cube").unwrap();

        store.create("cube", "sphere", WHITE);
        let new = store.handle("cube").unwrap();

        assert_eq!(old.index(), new.index(), "slot should be reused");
        assert_ne!(old.generation(), new.generation());
        assert!(store.arena.get(old).is_none(), "stale handle must not resolve");
        assert!(
            store.graph().world_matrix(old_node).is_none(),
            "stale node must not resolve"
        );
        assert_eq!(store.get("cube").unwrap().mesh_type, "sphere");
        assert_eq!(store.len(), 1, "replacement must not grow the store");
        assert_eq!(store.graph().len(), 1, "old node was removed");
    }

    #[test]
    fn ten_thousand_creates_and_removes_leave_no_slots_live() {
        let mut store = ObjectStore::new();
        for i in 0..10_000 {
            store.create(&format!("object_{i}"), "box", WHITE);
        }
        assert_eq!(store.len(), 10_000);
        assert_eq!(store.slot_capacity(), 10_000);
        assert_eq!(store.graph().len(), 10_000);

        for i in 0..10_000 {
            assert!(store.remove(&format!("object_{i}")));
        }
        assert_eq!(store.len(), 0);
        assert!(store.keys().next().is_none());
        assert_eq!(store.slot_capacity(), 10_000, "free slots stay in the pool");
        assert_eq!(store.graph().len(), 0, "graph nodes are freed with objects");
    }

    #[test]
    fn same_name_churn_reuses_one_slot() {
        let mut store = ObjectStore::new();
        for i in 0..10_000 {
            store.create("particle", "box", WHITE);
            assert_eq!(store.len(), 1);
            assert!(store.remove("particle"));
            assert_eq!(store.len(), 0);
            assert_eq!(store.slot_capacity(), 1, "iteration {i} grew the arena");
            assert_eq!(store.graph().len(), 0, "iteration {i} leaked a node");
        }
    }

    #[test]
    fn clear_removes_names_and_invalidates_handles() {
        let mut store = ObjectStore::new();
        store.create("a", "box", WHITE);
        store.create("b", "sphere", WHITE);
        let handle = store.handle("a").unwrap();
        let node = store.node("a").unwrap();

        store.clear();

        assert_eq!(store.len(), 0);
        assert!(store.keys().next().is_none());
        assert!(store.arena.get(handle).is_none());
        assert!(store.graph().world_matrix(node).is_none());
        assert!(store.create("c", "box", WHITE) > 2, "ids stay monotonic");
        assert_eq!(store.len(), 1);
        assert_eq!(store.slot_capacity(), 2, "clear keeps the slot pool");
        assert_eq!(store.graph().len(), 1);
    }

    #[test]
    fn hierarchy_between_objects_is_preserved_on_removal() {
        let mut store = ObjectStore::new();
        store.create("parent", "box", WHITE);
        store.create("child", "box", WHITE);

        let parent = store.node("parent").unwrap();
        let child = store.node("child").unwrap();
        store
            .graph_mut()
            .set_parent(child, Some(parent))
            .expect("reparent");

        store.graph_mut().set_position(parent, glam::Vec3::Y * 4.0).unwrap();
        store.graph_mut().set_position(child, glam::Vec3::X).unwrap();
        store.graph_mut().update_world_transforms();
        let world = store.graph().world_position(child).unwrap();
        assert!(world.distance(glam::Vec3::new(1.0, 4.0, 0.0)) < 1e-5, "{world:?}");

        // Removing the parent must not delete the child.
        store.remove("parent");
        store.graph_mut().update_world_transforms();
        assert!(store.get("child").is_some());
        let world = store.graph().world_position(child).unwrap();
        assert!(world.distance(glam::Vec3::new(1.0, 0.0, 0.0)) < 1e-5, "{world:?}");
    }

    #[test]
    fn material_map_kinds_parse_and_bind_all_slots() {
        for (name, kind) in [
            ("base", MaterialMapKind::Base),
            ("metallic_roughness", MaterialMapKind::MetallicRoughness),
            ("metallicRoughness", MaterialMapKind::MetallicRoughness),
            ("normal", MaterialMapKind::Normal),
            ("occlusion", MaterialMapKind::Occlusion),
            ("ao", MaterialMapKind::Occlusion),
            ("emissive", MaterialMapKind::Emissive),
            ("roughness", MaterialMapKind::Roughness),
            ("metalness", MaterialMapKind::Metalness),
            ("alpha", MaterialMapKind::Alpha),
        ] {
            assert_eq!(MaterialMapKind::parse(name), Some(kind), "{name}");
        }
        assert_eq!(MaterialMapKind::parse("unknown"), None);

        let mut store = ObjectStore::new();
        store.create("ball", "sphere", WHITE);
        assert_eq!(
            store.material_map_slots("ball"),
            Some([-1; 8]),
            "fresh object has no bound maps"
        );
        assert!(store.set_material_map_slot("ball", MaterialMapKind::Base, Some(0)));
        assert!(store.set_material_map_slot("ball", MaterialMapKind::MetallicRoughness, Some(1)));
        assert!(store.set_material_map_slot("ball", MaterialMapKind::Normal, Some(2)));
        assert!(store.set_material_map_slot("ball", MaterialMapKind::Occlusion, Some(3)));
        assert!(store.set_material_map_slot("ball", MaterialMapKind::Emissive, Some(4)));
        assert!(store.set_material_map_slot("ball", MaterialMapKind::Roughness, Some(5)));
        assert!(store.set_material_map_slot("ball", MaterialMapKind::Metalness, Some(6)));
        assert!(store.set_material_map_slot("ball", MaterialMapKind::Alpha, Some(7)));
        assert_eq!(
            store.material_map_slots("ball"),
            Some([0, 1, 2, 3, 4, 5, 6, 7])
        );
        let ball = store.get("ball").unwrap();
        assert!(ball.material.textured, "secondary maps enable the textured variant");
        assert!(ball.material.emissive_textured);
        // Roughness/metalness/alpha use shader slots 5/6/7.
        assert_eq!(ball.maps.shader_uv_a().len(), 8);
        assert_eq!(ball.maps.shader_uv_b().len(), 8);

        // Clearing falls back to the untextured path when no map remains.
        for kind in [
            MaterialMapKind::Base,
            MaterialMapKind::MetallicRoughness,
            MaterialMapKind::Normal,
            MaterialMapKind::Occlusion,
            MaterialMapKind::Emissive,
            MaterialMapKind::Roughness,
            MaterialMapKind::Metalness,
            MaterialMapKind::Alpha,
        ] {
            assert!(store.set_material_map_slot("ball", kind, None));
        }
        assert_eq!(store.material_map_slots("ball"), Some([-1; 8]));
        let ball = store.get("ball").unwrap();
        assert!(!ball.material.textured);
        assert!(!ball.material.emissive_textured);
    }

    #[test]
    fn material_map_transforms_and_scalars_round_trip() {
        let mut store = ObjectStore::new();
        store.create("ball", "sphere", WHITE);
        let transform = UvTransform {
            scale: [2.0, 3.0],
            offset: [0.25, 0.5],
            rotation: 0.75,
        };
        assert!(store.set_material_map_transform(
            "ball",
            MaterialMapKind::Roughness,
            transform
        ));
        assert!(store.set_material_map_transform(
            "ball",
            MaterialMapKind::Normal,
            UvTransform::default()
        ));
        let ball = store.get("ball").unwrap();
        assert_eq!(ball.maps.uv_transforms[4], transform, "roughness slot = 4");
        assert_eq!(ball.maps.shader_uv_a()[5], [2.0, 3.0, 0.25, 0.5]);
        let (sin, cos) = 0.75f32.sin_cos();
        assert!((ball.maps.shader_uv_b()[5][0] - cos).abs() < 1e-5);
        assert!((ball.maps.shader_uv_b()[5][1] - sin).abs() < 1e-5);

        // Base transforms keep the legacy vertex-stage fields.
        assert!(store.set_material_map_transform(
            "ball",
            MaterialMapKind::Base,
            transform
        ));
        assert_eq!(store.get("ball").unwrap().uv_transform, [2.0, 3.0, 0.25, 0.5]);

        assert!(store.set_material_normal_scale("ball", 0.5, 0.25));
        assert!(store.set_material_occlusion_strength("ball", 0.35));
        assert_eq!(store.get("ball").unwrap().maps.normal_scale, [0.5, 0.25]);
        assert!((store.get("ball").unwrap().maps.occlusion_strength - 0.35).abs() < 1e-6);
    }
}
