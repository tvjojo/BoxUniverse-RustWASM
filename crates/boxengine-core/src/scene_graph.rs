//! Scene graph kernel (P1-B): hierarchy, components, dirty propagation, events.
//!
//! Design notes:
//! - Nodes live in the generational [`Arena`] from P1-A, so a stale handle can
//!   never alias a replacement node.
//! - Parent indices carry **no ordering requirement**: `update_world_transforms`
//!   performs an iterative DFS to obtain a parent-before-child order, then does
//!   a single linear pass. That keeps deep chains stack-safe and allows slots to
//!   be reused freely.
//! - Only dirty nodes (or nodes whose parent changed this pass) rebuild their
//!   world matrix, which is the P1-B2 dirty-propagation gate.
//! - All angles are **radians** (P1-A1); camera FOV is the one degree-valued
//!   field and says so in its name.

use std::collections::HashSet;

use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::{Arena, Handle};

/// Stable id of a scene-graph node.
pub type NodeId = Handle<SceneNode>;

/// Upper bound on undrained events; protects against a consumer that never
/// calls [`SceneGraph::drain_events`].
const MAX_PENDING_EVENTS: usize = 4096;

/// Which node events a node listens for.
///
/// `Added` is delivered to the **parent** (a node cannot listen for its own
/// creation); `Removed` / `BeforeRender` are delivered to the node itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct EventMask(u8);

impl EventMask {
    pub const NONE: Self = Self(0);
    pub const ADDED: Self = Self(0b001);
    pub const REMOVED: Self = Self(0b010);
    pub const BEFORE_RENDER: Self = Self(0b100);
    pub const ALL: Self = Self(0b111);

    pub fn from_bits(bits: u8) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl std::ops::BitOr for EventMask {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Node lifecycle events. Only nodes registered with the matching
/// [`EventMask`] bit produce events.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeEvent {
    /// A child was added under a parent that listens for `ADDED`.
    Added { parent: NodeId, child: NodeId },
    /// A node with a `REMOVED` listener was removed.
    Removed(NodeId),
    /// A node with a `BEFORE_RENDER` listener was asked to render this frame.
    BeforeRender(NodeId),
}

/// Errors reported by [`SceneGraph`] mutations.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SceneGraphError {
    #[error("node handle is stale or belongs to another scene graph")]
    InvalidNode,
    #[error("parent would create a cycle")]
    Cycle,
}

/// Primitive rendered by a mesh component.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MeshType {
    Box,
    Sphere,
    Plane,
}

impl MeshType {
    pub fn parse(name: &str) -> Self {
        match name {
            "sphere" => Self::Sphere,
            "plane" => Self::Plane,
            _ => Self::Box,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Sphere => "sphere",
            Self::Plane => "plane",
        }
    }
}

/// Mesh component: primitive + base colour (linear RGBA).
#[derive(Clone, Debug, PartialEq)]
pub struct MeshComponent {
    pub mesh_type: MeshType,
    pub color: [f32; 4],
}

impl Default for MeshComponent {
    fn default() -> Self {
        Self {
            mesh_type: MeshType::Box,
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }
}

/// Light kinds carried by a light component (rendering lands in P1-D4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LightKind {
    Directional,
    Point,
    Spot,
    Hemisphere,
}

/// Light component attached to a node.
#[derive(Clone, Debug, PartialEq)]
pub struct LightComponent {
    pub kind: LightKind,
    pub color: [f32; 3],
    pub intensity: f32,
}

impl Default for LightComponent {
    fn default() -> Self {
        Self {
            kind: LightKind::Directional,
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
        }
    }
}

/// Camera component. `fov_degrees` is degrees because that is the WebGL
/// convention; everything else in the kernel is radians.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraComponent {
    pub fov_degrees: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for CameraComponent {
    fn default() -> Self {
        Self {
            fov_degrees: 50.0,
            near: 0.1,
            far: 1000.0,
        }
    }
}

/// Per-node render flags (P1-B3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeMeta {
    pub visible: bool,
    /// Bitmask of layers this node belongs to (bit 0 = layer 0).
    pub layers: u32,
    /// Stable sort key for draw ordering; higher draws later.
    pub render_order: i32,
    /// Whether the renderer may skip this node when it is outside the frustum.
    pub frustum_culled: bool,
}

impl Default for NodeMeta {
    fn default() -> Self {
        Self {
            visible: true,
            layers: 1,
            render_order: 0,
            frustum_culled: true,
        }
    }
}

/// A single scene-graph node.
pub struct SceneNode {
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    position: Vec3,
    rotation: Quat,
    scale: Vec3,
    world: Mat4,
    dirty: bool,
    /// Set when this node rebuilt its world matrix in the current pass; its
    /// children read the flag instead of scanning a changed-set.
    pass_updated: bool,
    meta: NodeMeta,
    listeners: EventMask,
    mesh: Option<MeshComponent>,
    light: Option<LightComponent>,
    camera: Option<CameraComponent>,
}

impl Default for SceneNode {
    fn default() -> Self {
        Self {
            parent: None,
            children: Vec::new(),
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            world: Mat4::IDENTITY,
            dirty: true,
            pass_updated: false,
            meta: NodeMeta::default(),
            listeners: EventMask::NONE,
            mesh: None,
            light: None,
            camera: None,
        }
    }
}

impl SceneNode {
    pub fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }

    pub fn rotation(&self) -> Quat {
        self.rotation
    }

    /// Local Euler angles in radians, XYZ order (matches the renderer).
    pub fn euler_xyz(&self) -> [f32; 3] {
        let (x, y, z) = self.rotation.to_euler(EulerRot::XYZ);
        [x, y, z]
    }

    pub fn scale(&self) -> Vec3 {
        self.scale
    }

    pub fn world_matrix(&self) -> Mat4 {
        self.world
    }

    pub fn world_position(&self) -> Vec3 {
        self.world.w_axis.truncate()
    }

    pub fn meta(&self) -> &NodeMeta {
        &self.meta
    }

    pub fn listeners(&self) -> EventMask {
        self.listeners
    }

    pub fn mesh(&self) -> Option<&MeshComponent> {
        self.mesh.as_ref()
    }

    pub fn light(&self) -> Option<&LightComponent> {
        self.light.as_ref()
    }

    pub fn camera(&self) -> Option<&CameraComponent> {
        self.camera.as_ref()
    }
}

/// Hierarchy-aware scene graph with dirty propagation and node events.
pub struct SceneGraph {
    nodes: Arena<SceneNode>,
    roots: Vec<NodeId>,
    events: Vec<NodeEvent>,
    /// Bumped by every transform/meta/hierarchy mutation. The renderer uses it
    /// to skip rebuilding instance arrays when the scene is unchanged.
    revision: u64,
    // Scratch reused by every update so the hot path allocates nothing.
    order: Vec<NodeId>,
    stack: Vec<NodeId>,
    visited: Vec<bool>,
}

impl SceneGraph {
    pub fn new() -> Self {
        Self::with_capacity(0)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            nodes: Arena::with_capacity(capacity),
            roots: Vec::new(),
            events: Vec::new(),
            revision: 0,
            order: Vec::with_capacity(capacity),
            stack: Vec::new(),
            visited: Vec::new(),
        }
    }

    /// Monotonic revision of transform/meta/hierarchy state.
    ///
    /// `update_world_transforms` deliberately does not bump it; renderers
    /// compare the value between frames and reuse cached instance arrays when
    /// nothing changed.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Create a node. `parent` must be live (or `None` for a root); the new
    /// node receives `listeners` for future events.
    pub fn add_node(
        &mut self,
        parent: Option<NodeId>,
        listeners: EventMask,
    ) -> Result<NodeId, SceneGraphError> {
        if let Some(p) = parent {
            if self.nodes.get(p).is_none() {
                return Err(SceneGraphError::InvalidNode);
            }
        }

        let mut node = SceneNode::default();
        node.listeners = listeners;
        node.parent = parent;
        let child = self.nodes.insert(node);

        match parent {
            Some(p) => {
                let parent_listeners = self.nodes.get(p).map(|n| n.listeners).unwrap_or(EventMask::NONE);
                self.nodes
                    .get_mut(p)
                    .expect("parent verified above")
                    .children
                    .push(child);
                if parent_listeners.contains(EventMask::ADDED) {
                    self.events.push(NodeEvent::Added { parent: p, child });
                }
            }
            None => self.roots.push(child),
        }

        self.bump_revision();
        Ok(child)
    }

    /// Detach `child` from its current parent and attach it to `parent`
    /// (`None` makes it a root). Cycles are rejected.
    pub fn set_parent(&mut self, child: NodeId, parent: Option<NodeId>) -> Result<(), SceneGraphError> {
        if self.nodes.get(child).is_none() {
            return Err(SceneGraphError::InvalidNode);
        }
        if let Some(p) = parent {
            if self.nodes.get(p).is_none() {
                return Err(SceneGraphError::InvalidNode);
            }
            // Walk up from the prospective parent; hitting `child` means the
            // reparent would create a cycle.
            let mut cursor = Some(p);
            let mut guard = 0usize;
            while let Some(node) = cursor {
                if node == child {
                    return Err(SceneGraphError::Cycle);
                }
                cursor = self.nodes.get(node).and_then(|n| n.parent);
                guard += 1;
                if guard > self.nodes.len() + 1 {
                    return Err(SceneGraphError::Cycle);
                }
            }
        }

        self.detach(child);
        if let Some(p) = parent {
            let parent_listeners = self.nodes.get(p).map(|n| n.listeners).unwrap_or(EventMask::NONE);
            self.nodes
                .get_mut(p)
                .expect("parent verified above")
                .children
                .push(child);
            if parent_listeners.contains(EventMask::ADDED) {
                self.events.push(NodeEvent::Added { parent: p, child });
            }
        } else {
            self.roots.push(child);
        }
        if let Some(node) = self.nodes.get_mut(child) {
            node.parent = parent;
            node.dirty = true;
        }
        self.bump_revision();
        Ok(())
    }

    /// Remove a node. Its children are re-attached to its parent (subtree is
    /// kept alive); a `REMOVED` event fires only for the node itself.
    pub fn remove_node(&mut self, child: NodeId) -> Result<(), SceneGraphError> {
        let (parent, listeners, children) = match self.nodes.get(child) {
            Some(node) => (node.parent, node.listeners, node.children.clone()),
            None => return Err(SceneGraphError::InvalidNode),
        };

        self.detach(child);
        for grandchild in &children {
            if let Some(node) = self.nodes.get_mut(*grandchild) {
                node.parent = parent;
                node.dirty = true;
            }
        }
        match parent {
            Some(p) => {
                if let Some(node) = self.nodes.get_mut(p) {
                    node.children.extend(children);
                }
            }
            None => self.roots.extend(children),
        }

        self.nodes.remove(child);
        if listeners.contains(EventMask::REMOVED) {
            self.events.push(NodeEvent::Removed(child));
        }
        self.bump_revision();
        Ok(())
    }

    fn detach(&mut self, child: NodeId) {
        if let Some(node) = self.nodes.get(child) {
            if let Some(p) = node.parent {
                if let Some(parent) = self.nodes.get_mut(p) {
                    parent.children.retain(|&c| c != child);
                }
                return;
            }
        }
        self.roots.retain(|&r| r != child);
    }

    // --- local transform ---------------------------------------------------

    pub fn set_position(&mut self, node: NodeId, position: Vec3) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.position = position;
        target.dirty = true;
        self.bump_revision();
        Ok(())
    }

    pub fn set_rotation(&mut self, node: NodeId, rotation: Quat) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.rotation = rotation;
        target.dirty = true;
        self.bump_revision();
        Ok(())
    }

    /// Set local rotation from XYZ Euler angles in **radians**.
    pub fn set_euler_xyz(&mut self, node: NodeId, euler: [f32; 3]) -> Result<(), SceneGraphError> {
        self.set_rotation(node, Quat::from_euler(EulerRot::XYZ, euler[0], euler[1], euler[2]))
    }

    pub fn set_scale(&mut self, node: NodeId, scale: Vec3) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.scale = scale;
        target.dirty = true;
        self.bump_revision();
        Ok(())
    }

    // --- meta / components -------------------------------------------------

    pub fn set_meta(&mut self, node: NodeId, meta: NodeMeta) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.meta = meta;
        self.bump_revision();
        Ok(())
    }

    pub fn set_visible(&mut self, node: NodeId, visible: bool) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.meta.visible = visible;
        self.bump_revision();
        Ok(())
    }

    pub fn set_layers(&mut self, node: NodeId, layers: u32) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.meta.layers = layers;
        self.bump_revision();
        Ok(())
    }

    pub fn set_render_order(&mut self, node: NodeId, order: i32) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.meta.render_order = order;
        self.bump_revision();
        Ok(())
    }

    pub fn set_frustum_culled(&mut self, node: NodeId, culled: bool) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.meta.frustum_culled = culled;
        self.bump_revision();
        Ok(())
    }

    pub fn set_listeners(&mut self, node: NodeId, mask: EventMask) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.listeners = mask;
        Ok(())
    }

    pub fn set_mesh(&mut self, node: NodeId, mesh: Option<MeshComponent>) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.mesh = mesh;
        Ok(())
    }

    pub fn set_light(&mut self, node: NodeId, light: Option<LightComponent>) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.light = light;
        Ok(())
    }

    pub fn set_camera(&mut self, node: NodeId, camera: Option<CameraComponent>) -> Result<(), SceneGraphError> {
        let target = self.nodes.get_mut(node).ok_or(SceneGraphError::InvalidNode)?;
        target.camera = camera;
        Ok(())
    }

    // --- queries -----------------------------------------------------------

    pub fn node(&self, node: NodeId) -> Option<&SceneNode> {
        self.nodes.get(node)
    }

    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &SceneNode)> {
        self.nodes.iter()
    }

    /// World matrix of a node; call [`Self::update_world_transforms`] first.
    pub fn world_matrix(&self, node: NodeId) -> Option<Mat4> {
        self.nodes.get(node).map(|n| n.world)
    }

    /// World position of a node (camera/light world placement, P1-B5).
    pub fn world_position(&self, node: NodeId) -> Option<Vec3> {
        self.nodes.get(node).map(|n| n.world_position())
    }

    /// Local position of a node.
    pub fn position(&self, node: NodeId) -> Option<Vec3> {
        self.nodes.get(node).map(|n| n.position)
    }

    /// Nodes that carry a mesh component (render list input).
    pub fn mesh_nodes(&self) -> impl Iterator<Item = (NodeId, &MeshComponent, &NodeMeta)> {
        self.nodes.iter().filter_map(|(id, node)| {
            node.mesh
                .as_ref()
                .map(|mesh| (id, mesh, &node.meta))
        })
    }

    // --- events ------------------------------------------------------------

    /// Dispatch `BeforeRender` to every node registered for it. Call once per
    /// frame before collecting the render list.
    ///
    /// The queue is capped so a page that never drains still cannot grow the
    /// heap without bound.
    pub fn dispatch_before_render(&mut self) {
        if self.events.len() >= MAX_PENDING_EVENTS {
            return;
        }
        let events = &mut self.events;
        for (id, node) in self.nodes.iter() {
            if node.listeners.contains(EventMask::BEFORE_RENDER) {
                events.push(NodeEvent::BeforeRender(id));
                if events.len() >= MAX_PENDING_EVENTS {
                    break;
                }
            }
        }
    }

    /// Take (and clear) the pending event queue.
    pub fn drain_events(&mut self) -> Vec<NodeEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn pending_events(&self) -> usize {
        self.events.len()
    }

    // --- world transform update -------------------------------------------

    /// Rebuild world matrices for dirty nodes and their descendants.
    ///
    /// Returns the number of nodes whose world matrix changed. Runs in two
    /// linear phases: an iterative DFS that records a parent-before-child
    /// order, then a single pass that multiplies only where needed.
    pub fn update_world_transforms(&mut self) -> usize {
        let capacity = self.nodes.capacity();
        if self.visited.len() != capacity {
            self.visited.resize(capacity, false);
        } else {
            self.visited.fill(false);
        }
        self.order.clear();
        self.stack.clear();

        for &root in self.roots.iter().rev() {
            self.stack.push(root);
        }
        while let Some(id) = self.stack.pop() {
            let index = id.index() as usize;
            if index >= self.visited.len() || self.visited[index] {
                continue;
            }
            if self.nodes.get(id).is_none() {
                continue;
            }
            self.visited[index] = true;
            self.order.push(id);
            if let Some(node) = self.nodes.get(id) {
                for &child in node.children.iter().rev() {
                    self.stack.push(child);
                }
            }
        }

        let mut updated = 0usize;
        for i in 0..self.order.len() {
            let id = self.order[i];
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            let parent_changed = node
                .parent
                .and_then(|p| self.nodes.get(p))
                .map_or(false, |p| p.pass_updated);
            let needs = node.dirty || parent_changed;

            if !needs {
                if let Some(node) = self.nodes.get_mut(id) {
                    node.pass_updated = false;
                }
                continue;
            }

            let local =
                Mat4::from_scale_rotation_translation(node.scale, node.rotation, node.position);
            let parent_world = node
                .parent
                .and_then(|p| self.nodes.get(p))
                .map_or(Mat4::IDENTITY, |p| p.world);
            let world = parent_world * local;

            if let Some(node) = self.nodes.get_mut(id) {
                node.world = world;
                node.dirty = false;
                node.pass_updated = true;
            }
            updated += 1;
        }

        updated
    }

    /// Drop every node and event. All previously issued ids become stale.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.roots.clear();
        self.events.clear();
        self.order.clear();
        self.stack.clear();
        self.visited.clear();
        self.bump_revision();
    }

    /// Distinct node ids currently reachable from the roots (integrity check).
    pub fn reachable_count(&self) -> usize {
        let mut seen = HashSet::new();
        let mut stack: Vec<NodeId> = self.roots.clone();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            if let Some(node) = self.nodes.get(id) {
                stack.extend(node.children.iter().copied());
            }
        }
        seen.len()
    }
}

impl Default for SceneGraph {
    fn default() -> Self {
        Self::new()
    }
}
