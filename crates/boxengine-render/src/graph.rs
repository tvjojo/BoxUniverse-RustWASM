//! Backend-agnostic frame graph (P4-1).
//!
//! A frame is declared as resources plus passes. Each pass lists the textures
//! it reads/writes and the attachments it renders into. `validate()` builds a
//! dependency DAG, checks attachment usage and returns a deterministic
//! topological execution plan.
//!
//! The graph owns no GPU handles and has no `wgpu`/`glow` types: the WebGL2
//! renderer executes the plan today, and a future WebGPU backend can consume
//! the same descriptions.

use std::collections::{HashMap, HashSet, VecDeque};

use thiserror::Error;

/// Stable resource handle inside one graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResourceId(pub u32);

/// Stable pass handle inside one graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PassId(pub u32);

/// Texture formats the engine currently needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureFormat {
    Rgba8,
    Rgba16F,
    Rgba32F,
    Depth24,
}

/// Bitmask of what a texture is used for in the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureUsage(pub u32);

impl TextureUsage {
    pub const SAMPLED: Self = Self(1);
    pub const COLOR_ATTACHMENT: Self = Self(2);
    pub const DEPTH_ATTACHMENT: Self = Self(4);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// Description of a graph texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureDesc {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub format: TextureFormat,
    pub usage: TextureUsage,
    pub layers: u32,
    pub mip_levels: u32,
}

impl TextureDesc {
    pub fn new(
        name: impl Into<String>,
        width: u32,
        height: u32,
        format: TextureFormat,
        usage: TextureUsage,
    ) -> Self {
        Self {
            name: name.into(),
            width: width.max(1),
            height: height.max(1),
            format,
            usage,
            layers: 1,
            mip_levels: 1,
        }
    }
}

/// What a resource is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceDesc {
    Texture(TextureDesc),
    Buffer { name: String, size: u64 },
    /// Swapchain / canvas surface. It is always available and never has a
    /// producer inside the graph.
    Surface { name: String },
}

impl ResourceDesc {
    pub fn name(&self) -> &str {
        match self {
            Self::Texture(texture) => &texture.name,
            Self::Buffer { name, .. } => name,
            Self::Surface { name } => name,
        }
    }

    pub fn is_surface(&self) -> bool {
        matches!(self, Self::Surface { .. })
    }
}

/// What happens to an attachment at the start of a pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoadOp {
    Clear([f32; 4]),
    Load,
    DontCare,
}

/// What happens to an attachment at the end of a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreOp {
    Store,
    Discard,
}

/// One colour attachment of a pass.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorAttachment {
    pub resource: ResourceId,
    pub load: LoadOp,
    pub store: StoreOp,
}

/// Optional depth attachment of a pass.
#[derive(Debug, Clone, PartialEq)]
pub struct DepthAttachment {
    pub resource: ResourceId,
    pub load: LoadOp,
    pub store: StoreOp,
}

/// Viewport in pixels; `None` means the full attachment size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// One graph node.
#[derive(Debug, Clone, PartialEq)]
pub struct PassNode {
    pub id: PassId,
    /// Human-readable name for diagnostics.
    pub name: String,
    /// Backend-neutral tag chosen by the caller (the WebGL2 adapter maps it
    /// back to a concrete pass executor).
    pub tag: u32,
    pub colors: Vec<ColorAttachment>,
    pub depth: Option<DepthAttachment>,
    /// Explicit sampled/buffer reads in addition to `Load` attachments.
    pub reads: Vec<ResourceId>,
    /// Explicit writes beyond colour/depth attachments (blits, compute).
    pub writes: Vec<ResourceId>,
    pub viewport: Option<Viewport>,
}

/// Validated execution plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    order: Vec<PassId>,
}

impl ExecutionPlan {
    pub fn order(&self) -> &[PassId] {
        &self.order
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum GraphError {
    #[error("graph references unknown resource {0:?}")]
    UnknownResource(ResourceId),
    #[error("graph references unknown pass {0:?}")]
    UnknownPass(PassId),
    #[error("pass {pass:?} reads resource {resource:?} before any pass produces it")]
    MissingProducer {
        pass: PassId,
        resource: ResourceId,
    },
    #[error("resource {resource:?} ({expected}) has the wrong usage")]
    UsageMismatch {
        resource: ResourceId,
        expected: &'static str,
    },
    #[error("depth attachment {0:?} must use Depth24")]
    InvalidDepthFormat(ResourceId),
    #[error("frame graph contains a cycle involving {0:?}")]
    Cycle(Vec<PassId>),
}

/// A frame graph under construction.
#[derive(Debug, Default, Clone)]
pub struct RenderGraph {
    resources: Vec<ResourceDesc>,
    passes: Vec<PassNode>,
}

impl RenderGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_texture(&mut self, desc: TextureDesc) -> ResourceId {
        let id = ResourceId(self.resources.len() as u32);
        self.resources.push(ResourceDesc::Texture(desc));
        id
    }

    pub fn add_buffer(&mut self, name: impl Into<String>, size: u64) -> ResourceId {
        let id = ResourceId(self.resources.len() as u32);
        self.resources
            .push(ResourceDesc::Buffer { name: name.into(), size });
        id
    }

    pub fn add_surface(&mut self, name: impl Into<String>) -> ResourceId {
        let id = ResourceId(self.resources.len() as u32);
        self.resources.push(ResourceDesc::Surface { name: name.into() });
        id
    }

    pub fn add_pass(&mut self, name: impl Into<String>, tag: u32) -> PassId {
        let id = PassId(self.passes.len() as u32);
        self.passes.push(PassNode {
            id,
            name: name.into(),
            tag,
            colors: Vec::new(),
            depth: None,
            reads: Vec::new(),
            writes: Vec::new(),
            viewport: None,
        });
        id
    }

    pub fn resource(&self, id: ResourceId) -> Option<&ResourceDesc> {
        self.resources.get(id.0 as usize)
    }

    pub fn pass(&self, id: PassId) -> Option<&PassNode> {
        self.passes.get(id.0 as usize)
    }

    pub fn passes(&self) -> &[PassNode] {
        &self.passes
    }

    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    fn resource_mut(&mut self, id: ResourceId) -> Result<&ResourceDesc, GraphError> {
        self.resource(id).ok_or(GraphError::UnknownResource(id))
    }

    fn pass_mut(&mut self, id: PassId) -> Result<&mut PassNode, GraphError> {
        self.passes
            .get_mut(id.0 as usize)
            .ok_or(GraphError::UnknownPass(id))
    }

    pub fn add_color(
        &mut self,
        pass: PassId,
        resource: ResourceId,
        load: LoadOp,
        store: StoreOp,
    ) -> Result<(), GraphError> {
        self.resource_mut(resource)?;
        self.pass_mut(pass)?.colors.push(ColorAttachment {
            resource,
            load,
            store,
        });
        Ok(())
    }

    pub fn set_depth(
        &mut self,
        pass: PassId,
        resource: ResourceId,
        load: LoadOp,
        store: StoreOp,
    ) -> Result<(), GraphError> {
        self.resource_mut(resource)?;
        self.pass_mut(pass)?.depth = Some(DepthAttachment {
            resource,
            load,
            store,
        });
        Ok(())
    }

    pub fn read(&mut self, pass: PassId, resource: ResourceId) -> Result<(), GraphError> {
        self.resource_mut(resource)?;
        self.pass_mut(pass)?.reads.push(resource);
        Ok(())
    }

    pub fn write(&mut self, pass: PassId, resource: ResourceId) -> Result<(), GraphError> {
        self.resource_mut(resource)?;
        self.pass_mut(pass)?.writes.push(resource);
        Ok(())
    }

    pub fn set_viewport(&mut self, pass: PassId, viewport: Viewport) -> Result<(), GraphError> {
        self.pass_mut(pass)?.viewport = Some(viewport);
        Ok(())
    }

    /// Declaration order; useful as a fallback if validation ever fails.
    pub fn declaration_order(&self) -> Vec<PassId> {
        self.passes.iter().map(|pass| pass.id).collect()
    }

    /// Validate usages/dependencies and return a deterministic topological
    /// order. Producers must be declared before consumers.
    pub fn validate(&self) -> Result<ExecutionPlan, GraphError> {
        for pass in &self.passes {
            for attachment in &pass.colors {
                let resource = self
                    .resource(attachment.resource)
                    .ok_or(GraphError::UnknownResource(attachment.resource))?;
                match resource {
                    ResourceDesc::Texture(texture) => {
                        if !texture.usage.contains(TextureUsage::COLOR_ATTACHMENT) {
                            return Err(GraphError::UsageMismatch {
                                resource: attachment.resource,
                                expected: "colour attachment",
                            });
                        }
                    }
                    ResourceDesc::Surface { .. } => {}
                    ResourceDesc::Buffer { .. } => {
                        return Err(GraphError::UsageMismatch {
                            resource: attachment.resource,
                            expected: "texture or surface",
                        });
                    }
                }
            }
            if let Some(depth) = &pass.depth {
                let resource = self
                    .resource(depth.resource)
                    .ok_or(GraphError::UnknownResource(depth.resource))?;
                match resource {
                    ResourceDesc::Texture(texture)
                        if texture.usage.contains(TextureUsage::DEPTH_ATTACHMENT) =>
                    {
                        if texture.format != TextureFormat::Depth24 {
                            return Err(GraphError::InvalidDepthFormat(depth.resource));
                        }
                    }
                    _ => {
                        return Err(GraphError::UsageMismatch {
                            resource: depth.resource,
                            expected: "depth texture",
                        });
                    }
                }
            }
            for resource_id in pass.reads.iter().chain(pass.writes.iter()) {
                self.resource(*resource_id)
                    .ok_or(GraphError::UnknownResource(*resource_id))?;
            }
        }

        let mut writer: HashMap<ResourceId, PassId> = HashMap::new();
        let mut readers: HashMap<ResourceId, Vec<PassId>> = HashMap::new();
        let mut dependencies: Vec<HashSet<PassId>> = vec![HashSet::new(); self.passes.len()];

        for pass in &self.passes {
            let index = pass.id.0 as usize;
            let mut writes: Vec<ResourceId> = pass.colors.iter().map(|c| c.resource).collect();
            if let Some(depth) = &pass.depth {
                writes.push(depth.resource);
            }
            writes.extend(pass.writes.iter().copied());

            let mut reads = pass.reads.clone();
            for attachment in &pass.colors {
                if matches!(attachment.load, LoadOp::Load) {
                    reads.push(attachment.resource);
                }
            }
            if let Some(depth) = &pass.depth {
                if matches!(depth.load, LoadOp::Load) {
                    reads.push(depth.resource);
                }
            }

            for resource in &reads {
                let is_surface = self
                    .resource(*resource)
                    .map(ResourceDesc::is_surface)
                    .unwrap_or(false);
                if let Some(producer) = writer.get(resource) {
                    if *producer != pass.id {
                        dependencies[index].insert(*producer);
                    }
                } else if !is_surface {
                    return Err(GraphError::MissingProducer {
                        pass: pass.id,
                        resource: *resource,
                    });
                }
            }

            for resource in &writes {
                if let Some(producer) = writer.get(resource) {
                    if *producer != pass.id {
                        dependencies[index].insert(*producer);
                    }
                }
                if let Some(previous_readers) = readers.get(resource) {
                    for reader in previous_readers {
                        if *reader != pass.id {
                            dependencies[index].insert(*reader);
                        }
                    }
                }
                writer.insert(*resource, pass.id);
                readers.entry(*resource).or_default().clear();
            }

            for resource in &reads {
                readers.entry(*resource).or_default().push(pass.id);
            }
        }

        let mut dependents: Vec<Vec<PassId>> = vec![Vec::new(); self.passes.len()];
        let mut in_degree = vec![0usize; self.passes.len()];
        for (index, deps) in dependencies.iter().enumerate() {
            in_degree[index] = deps.len();
            for dependency in deps {
                dependents[dependency.0 as usize].push(PassId(index as u32));
            }
        }

        // Stable queue: lower pass ids first for deterministic output.
        let mut ready: VecDeque<PassId> = (0..self.passes.len())
            .filter(|index| in_degree[*index] == 0)
            .map(|index| PassId(index as u32))
            .collect();
        let mut order = Vec::with_capacity(self.passes.len());
        while let Some(pass) = ready.pop_front() {
            order.push(pass);
            for dependent in &dependents[pass.0 as usize] {
                let index = dependent.0 as usize;
                in_degree[index] = in_degree[index].saturating_sub(1);
                if in_degree[index] == 0 {
                    ready.push_back(*dependent);
                }
            }
        }

        if order.len() != self.passes.len() {
            let remaining = (0..self.passes.len())
                .filter(|index| in_degree[*index] > 0)
                .map(|index| PassId(index as u32))
                .collect();
            return Err(GraphError::Cycle(remaining));
        }

        Ok(ExecutionPlan { order })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORLD: u32 = 1;
    const RESOLVE: u32 = 2;
    const SSAO: u32 = 3;
    const BLOOM: u32 = 4;
    const POST: u32 = 5;
    const FXAA: u32 = 6;

    fn texture(name: &str, usage: TextureUsage) -> TextureDesc {
        TextureDesc::new(name, 128, 128, TextureFormat::Rgba8, usage)
    }

    fn chain_graph() -> RenderGraph {
        let mut graph = RenderGraph::new();
        let surface = graph.add_surface("surface");
        let msaa = graph.add_texture(texture(
            "scene_msaa",
            TextureUsage::COLOR_ATTACHMENT.union(TextureUsage::SAMPLED),
        ));
        let colour = graph.add_texture(texture(
            "scene_color",
            TextureUsage::COLOR_ATTACHMENT.union(TextureUsage::SAMPLED),
        ));
        let ldr = graph.add_texture(texture(
            "post_ldr",
            TextureUsage::COLOR_ATTACHMENT.union(TextureUsage::SAMPLED),
        ));

        let world = graph.add_pass("World", WORLD);
        graph
            .add_color(world, msaa, LoadOp::Clear([0.0; 4]), StoreOp::Store)
            .unwrap();
        let resolve = graph.add_pass("Resolve", RESOLVE);
        graph.read(resolve, msaa).unwrap();
        graph.write(resolve, colour).unwrap();
        let post = graph.add_pass("Post", POST);
        graph.read(post, colour).unwrap();
        graph
            .add_color(post, ldr, LoadOp::DontCare, StoreOp::Store)
            .unwrap();
        let fxaa = graph.add_pass("FXAA", FXAA);
        graph.read(fxaa, ldr).unwrap();
        graph
            .add_color(fxaa, surface, LoadOp::DontCare, StoreOp::Store)
            .unwrap();
        graph
    }

    #[test]
    fn linear_chain_is_ordered_by_dependencies() {
        let graph = chain_graph();
        let plan = graph.validate().unwrap();
        let names: Vec<&str> = plan
            .order()
            .iter()
            .map(|id| graph.pass(*id).unwrap().name.as_str())
            .collect();
        assert_eq!(names, vec!["World", "Resolve", "Post", "FXAA"]);
    }

    #[test]
    fn independent_effects_run_between_world_and_post() {
        let mut graph = RenderGraph::new();
        let surface = graph.add_surface("surface");
        let colour = graph.add_texture(texture(
            "scene_color",
            TextureUsage::COLOR_ATTACHMENT.union(TextureUsage::SAMPLED),
        ));
        let depth = graph.add_texture(TextureDesc::new(
            "post_depth",
            128,
            128,
            TextureFormat::Depth24,
            TextureUsage::DEPTH_ATTACHMENT.union(TextureUsage::SAMPLED),
        ));
        let ao = graph.add_texture(texture(
            "ssao",
            TextureUsage::COLOR_ATTACHMENT.union(TextureUsage::SAMPLED),
        ));
        let bloom = graph.add_texture(texture(
            "bloom",
            TextureUsage::COLOR_ATTACHMENT.union(TextureUsage::SAMPLED),
        ));

        let world = graph.add_pass("World", WORLD);
        graph
            .add_color(world, colour, LoadOp::Clear([0.0; 4]), StoreOp::Store)
            .unwrap();
        graph.write(world, depth).unwrap();
        let ssao = graph.add_pass("SSAO", SSAO);
        graph.read(ssao, depth).unwrap();
        graph.write(ssao, ao).unwrap();
        let bloom_pass = graph.add_pass("Bloom", BLOOM);
        graph.read(bloom_pass, colour).unwrap();
        graph.write(bloom_pass, bloom).unwrap();
        let post = graph.add_pass("Post", POST);
        graph.read(post, colour).unwrap();
        graph.read(post, ao).unwrap();
        graph.read(post, bloom).unwrap();
        graph
            .add_color(post, surface, LoadOp::DontCare, StoreOp::Store)
            .unwrap();

        let plan = graph.validate().unwrap();
        let names: Vec<&str> = plan
            .order()
            .iter()
            .map(|id| graph.pass(*id).unwrap().name.as_str())
            .collect();
        assert_eq!(names[0], "World");
        assert_eq!(names.last(), Some(&"Post"));
        assert!(names.contains(&"SSAO"));
        assert!(names.contains(&"Bloom"));
        assert!(names.iter().position(|n| *n == "SSAO") < names.iter().position(|n| *n == "Post"));
        assert!(
            names.iter().position(|n| *n == "Bloom") < names.iter().position(|n| *n == "Post")
        );
    }

    #[test]
    fn reading_an_unproduced_texture_is_rejected() {
        let mut graph = RenderGraph::new();
        let texture = graph.add_texture(texture("orphan", TextureUsage::SAMPLED));
        let pass = graph.add_pass("Bad", POST);
        graph.read(pass, texture).unwrap();
        assert_eq!(
            graph.validate(),
            Err(GraphError::MissingProducer {
                pass,
                resource: texture
            })
        );
    }

    #[test]
    fn colour_attachment_requires_the_usage_bit() {
        let mut graph = RenderGraph::new();
        let texture = graph.add_texture(texture("sample_only", TextureUsage::SAMPLED));
        let pass = graph.add_pass("Bad", POST);
        graph
            .add_color(pass, texture, LoadOp::DontCare, StoreOp::Store)
            .unwrap();
        assert_eq!(
            graph.validate(),
            Err(GraphError::UsageMismatch {
                resource: texture,
                expected: "colour attachment"
            })
        );
    }

    #[test]
    fn depth_attachment_requires_depth24() {
        let mut graph = RenderGraph::new();
        let texture = graph.add_texture(TextureDesc::new(
            "rgba_depth",
            64,
            64,
            TextureFormat::Rgba8,
            TextureUsage::DEPTH_ATTACHMENT,
        ));
        let pass = graph.add_pass("Bad", WORLD);
        graph
            .set_depth(pass, texture, LoadOp::Clear([1.0; 4]), StoreOp::Store)
            .unwrap();
        assert_eq!(
            graph.validate(),
            Err(GraphError::InvalidDepthFormat(texture))
        );
    }

    #[test]
    fn surfaces_never_need_a_producer() {
        let mut graph = RenderGraph::new();
        let surface = graph.add_surface("surface");
        let pass = graph.add_pass("World", WORLD);
        graph.read(pass, surface).unwrap();
        graph
            .add_color(pass, surface, LoadOp::Clear([0.0; 4]), StoreOp::Store)
            .unwrap();
        assert!(graph.validate().is_ok());
    }

    #[test]
    fn viewport_and_tags_round_trip() {
        let mut graph = RenderGraph::new();
        let surface = graph.add_surface("surface");
        let pass = graph.add_pass("World", 42);
        graph
            .set_viewport(
                pass,
                Viewport {
                    x: 1,
                    y: 2,
                    width: 3,
                    height: 4,
                },
            )
            .unwrap();
        graph
            .add_color(pass, surface, LoadOp::DontCare, StoreOp::Store)
            .unwrap();
        let node = graph.pass(pass).unwrap();
        assert_eq!(node.tag, 42);
        assert_eq!(node.viewport.unwrap().width, 3);
        assert_eq!(graph.declaration_order(), vec![pass]);
    }
}