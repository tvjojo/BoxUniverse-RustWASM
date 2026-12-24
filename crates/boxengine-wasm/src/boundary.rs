//! Batched JS↔Rust transform commit (Spike 1).
//!
//! three.js-style APIs let users write `mesh.position.x = 1` freely. If every
//! such write crossed the WASM boundary we would pay hundreds of thousands of
//! calls per frame. Instead the JS layer keeps a local mirror, marks nodes
//! dirty, and once per frame packs the dirty set into a single `Float32Array`
//! that is handed over in **one** call.
//!
//! Layout of the packed buffer (11 floats per node):
//!
//! ```text
//! [ node_id, px, py, pz, qx, qy, qz, qw, sx, sy, sz ]
//! ```
//!
//! The scene graph is kept in flat `Vec`s so that parent indices always precede
//! child indices; a single linear pass then rebuilds every dirty world matrix.

use glam::{Mat4, Quat, Vec3};

/// Floats consumed per node by [`SceneGraph::apply_transform_batch`].
pub const FLOATS_PER_NODE: usize = 11;

/// Index of the node id inside a packed record.
const OFFSET_ID: usize = 0;
const OFFSET_POS: usize = 1;
const OFFSET_ROT: usize = 4;
const OFFSET_SCALE: usize = 7;

/// Sentinel parent index for a root node.
pub const ROOT: u32 = u32::MAX;

struct Node {
    parent: u32,
    position: Vec3,
    rotation: Quat,
    scale: Vec3,
    world: Mat4,
    dirty: bool,
}

impl Node {
    fn new(parent: u32) -> Self {
        Self {
            parent,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            world: Mat4::IDENTITY,
            dirty: true,
        }
    }

    fn local_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
}

/// Flat, hierarchy-aware scene graph with a batched dirty-flag update.
pub struct SceneGraph {
    nodes: Vec<Node>,
    /// Scratch buffer reused across frames so the hot path allocates nothing.
    changed: Vec<bool>,
    /// Number of nodes committed by the most recent batch.
    last_batch_nodes: usize,
}

impl SceneGraph {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(capacity),
            changed: Vec::with_capacity(capacity),
            last_batch_nodes: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Add a node. `parent` must already exist (or be [`ROOT`]) and must have a
    /// smaller index, which keeps the flat iteration order valid.
    pub fn add_node(&mut self, parent: u32) -> Result<u32, String> {
        if parent != ROOT {
            let index = parent as usize;
            if index >= self.nodes.len() {
                return Err(format!("parent {parent} does not exist"));
            }
            if index >= self.nodes.len() {
                return Err(format!("parent {parent} must precede its child"));
            }
        }
        let id = self.nodes.len() as u32;
        self.nodes.push(Node::new(parent));
        Ok(id)
    }

    /// Commit a packed batch of transforms in one call.
    ///
    /// Returns the number of nodes marked dirty. Malformed records are skipped
    /// rather than panicking, because the buffer comes from across the boundary.
    pub fn apply_transform_batch(&mut self, data: &[f32]) -> usize {
        let mut count = 0usize;
        let mut cursor = 0usize;

        while cursor + FLOATS_PER_NODE <= data.len() {
            let record = &data[cursor..cursor + FLOATS_PER_NODE];
            cursor += FLOATS_PER_NODE;

            let id = record[OFFSET_ID] as u32 as usize;
            if id >= self.nodes.len() {
                continue;
            }

            let node = &mut self.nodes[id];
            node.position = Vec3::new(
                record[OFFSET_POS],
                record[OFFSET_POS + 1],
                record[OFFSET_POS + 2],
            );
            node.rotation = Quat::from_xyzw(
                record[OFFSET_ROT],
                record[OFFSET_ROT + 1],
                record[OFFSET_ROT + 2],
                record[OFFSET_ROT + 3],
            );
            node.scale = Vec3::new(
                record[OFFSET_SCALE],
                record[OFFSET_SCALE + 1],
                record[OFFSET_SCALE + 2],
            );
            node.dirty = true;
            count += 1;
        }

        self.last_batch_nodes = count;
        count
    }

    /// Rebuild world matrices for every dirty node **and its descendants**.
    ///
    /// Runs in a single linear pass because parent indices precede child
    /// indices. Reuses the scratch buffer, so a steady-state frame allocates.
    pub fn update_world_transforms(&mut self) {
        let n = self.nodes.len();
        if n == 0 {
            return;
        }
        if self.changed.len() != n {
            self.changed.resize(n, false);
        } else {
            self.changed.fill(false);
        }

        // Split borrows: read parent/world via index arithmetic.
        for i in 0..n {
            let parent = self.nodes[i].parent;
            let parent_changed = parent != ROOT && self.changed[parent as usize];
            if !self.nodes[i].dirty && !parent_changed {
                continue;
            }

            let local = if parent == ROOT {
                self.nodes[i].local_matrix()
            } else {
                let parent_world = self.nodes[parent as usize].world;
                parent_world * self.nodes[i].local_matrix()
            };

            self.nodes[i].world = local;
            self.nodes[i].dirty = false;
            self.changed[i] = true;
        }
    }

    /// World matrix of a node (identity if the id is unknown).
    pub fn world_matrix(&self, id: u32) -> Mat4 {
        self.nodes
            .get(id as usize)
            .map(|n| n.world)
            .unwrap_or(Mat4::IDENTITY)
    }

    /// Local position of a node.
    pub fn position(&self, id: u32) -> Vec3 {
        self.nodes.get(id as usize).map(|n| n.position).unwrap_or(Vec3::ZERO)
    }

    /// How many nodes the last [`Self::apply_transform_batch`] touched.
    pub fn last_batch_nodes(&self) -> usize {
        self.last_batch_nodes
    }

    /// Number of nodes whose world matrix changed in the last update.
    pub fn last_updated_nodes(&self) -> usize {
        self.changed.iter().filter(|&&c| c).count()
    }

    /// Pack a single node record into `out` (11 floats), ready for
    /// [`Self::apply_transform_batch`]. Mirrors what the JS façade does.
    pub fn write_record(out: &mut [f32], index: usize, id: u32, pos: Vec3, rot: Quat, scale: Vec3) {
        let base = index * FLOATS_PER_NODE;
        out[base + OFFSET_ID] = id as f32;
        out[base + OFFSET_POS] = pos.x;
        out[base + OFFSET_POS + 1] = pos.y;
        out[base + OFFSET_POS + 2] = pos.z;
        out[base + OFFSET_ROT] = rot.x;
        out[base + OFFSET_ROT + 1] = rot.y;
        out[base + OFFSET_ROT + 2] = rot.z;
        out[base + OFFSET_ROT + 3] = rot.w;
        out[base + OFFSET_SCALE] = scale.x;
        out[base + OFFSET_SCALE + 1] = scale.y;
        out[base + OFFSET_SCALE + 2] = scale.z;
    }
}

/// Build a chain of `depth` nodes where each node is the parent of the next.
///
/// Used by the benchmark and by the correctness tests.
pub fn build_chain(depth: usize) -> SceneGraph {
    let mut graph = SceneGraph::with_capacity(depth);
    let mut parent = ROOT;
    for _ in 0..depth {
        parent = graph.add_node(parent).expect("chain build cannot fail");
    }
    graph
}

/// Build a balanced `branching`-ary tree with roughly `total` nodes.
pub fn build_tree(total: usize, branching: usize) -> SceneGraph {
    let mut graph = SceneGraph::with_capacity(total);
    if total == 0 {
        return graph;
    }
    graph.add_node(ROOT).expect("root");
    let mut frontier = vec![0u32];
    let mut next = 1u32;
    while (next as usize) < total && !frontier.is_empty() {
        let mut new_frontier = Vec::new();
        for &parent in &frontier {
            for _ in 0..branching {
                if (next as usize) >= total {
                    break;
                }
                graph.add_node(parent).expect("tree build");
                new_frontier.push(next);
                next += 1;
            }
        }
        frontier = new_frontier;
    }
    graph
}
