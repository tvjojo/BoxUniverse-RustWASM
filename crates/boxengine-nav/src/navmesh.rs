//! Polygon-based navigation mesh with voxel heightfield generation.
//!
//! This module implements a full navmesh pipeline inspired by Recast/Detour:
//!
//! 1. Rasterize scene geometry into a voxel heightfield
//! 2. Filter walkable surfaces (slope, step height)
//! 3. Build compact heightfield with watershed regions
//! 4. Trace contours (marching squares)
//! 5. Build polygons from contours
//! 6. Build detail meshes (triangulate)
//! 7. Build BV-tree for spatial queries
//!
//! Then provides A* pathfinding with funnel smoothing and crowd management.

use glam::Vec3;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Sentinel value indicating "no neighbour" for polygon edges.
const NULL_POLY: u16 = u16::MAX;

/// Maximum vertices per polygon.
const MAX_VERTS_PER_POLY: usize = 6;

// ---------------------------------------------------------------------------
// AreaType
// ---------------------------------------------------------------------------

/// Surface area classification with associated movement cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AreaType {
    /// Default walkable terrain (cost 1.0).
    #[default]
    Walkable,
    /// Impassable region.
    Blocked,
    /// Shallow water (cost 2.0).
    Water,
    /// Paved road (cost 0.8).
    Road,
    /// Grass / soft ground (cost 1.2).
    Grass,
    /// Dirt / mud (cost 1.5).
    Dirt,
    /// Application-defined area with custom byte tag.
    Custom(u8),
}

impl AreaType {
    /// Default movement cost multiplier for this area type.
    pub fn base_cost(self) -> f32 {
        match self {
            Self::Walkable => 1.0,
            Self::Blocked => f32::INFINITY,
            Self::Water => 2.0,
            Self::Road => 0.8,
            Self::Grass => 1.2,
            Self::Dirt => 1.5,
            Self::Custom(_) => 1.0,
        }
    }

    /// Numeric tag for serialization (0 = Walkable, 1 = Blocked, etc.).
    pub fn tag(self) -> u8 {
        match self {
            Self::Walkable => 0,
            Self::Blocked => 1,
            Self::Water => 2,
            Self::Road => 3,
            Self::Grass => 4,
            Self::Dirt => 5,
            Self::Custom(v) => v,
        }
    }

    /// Decode from a tag byte.
    pub fn from_tag(tag: u8) -> Self {
        match tag {
            0 => Self::Walkable,
            1 => Self::Blocked,
            2 => Self::Water,
            3 => Self::Road,
            4 => Self::Grass,
            5 => Self::Dirt,
            v => Self::Custom(v),
        }
    }
}

// ---------------------------------------------------------------------------
// NavPolygon
// ---------------------------------------------------------------------------

/// A single convex polygon in the navmesh, stored in indexed form.
///
/// Each polygon references up to `MAX_VERTS_PER_POLY` (6) vertices from the
/// parent `CompactNavMesh::vertices` array. Adjacency is encoded in
/// `neighbours[i]` = the polygon index sharing edge `(vertices[i], vertices[(i+1) % n])`.
#[derive(Debug, Clone)]
pub struct NavPolygon {
    /// Vertex indices into `CompactNavMesh::vertices` (unused slots are 0).
    pub vertices: [u16; MAX_VERTS_PER_POLY],
    /// Number of valid vertices (3..=6).
    pub vertex_count: u8,
    /// Adjacent polygon indices per edge; `NULL_POLY` if no neighbour.
    pub neighbours: [u16; MAX_VERTS_PER_POLY],
    /// Surface classification.
    pub area_type: AreaType,
    /// Movement cost multiplier (overrides `AreaType::base_cost` when > 0).
    pub cost: f32,
}

impl NavPolygon {
    /// Create a new polygon with the given vertex indices and area.
    pub fn new(indices: &[u16], area_type: AreaType) -> Self {
        let mut vertices = [0u16; MAX_VERTS_PER_POLY];
        let count = indices.len().min(MAX_VERTS_PER_POLY);
        vertices[..count].copy_from_slice(&indices[..count]);
        Self {
            vertices,
            vertex_count: count as u8,
            neighbours: [NULL_POLY; MAX_VERTS_PER_POLY],
            area_type,
            cost: 0.0, // 0 means "use area base cost"
        }
    }

    /// Effective movement cost (falls back to `area_type.base_cost` if `cost` is 0).
    pub fn effective_cost(&self) -> f32 {
        if self.cost > 0.0 {
            self.cost
        } else {
            self.area_type.base_cost()
        }
    }

    /// Check whether this polygon is walkable (not blocked).
    pub fn is_walkable(&self) -> bool {
        self.area_type != AreaType::Blocked
    }
}

// ---------------------------------------------------------------------------
// DetailMesh
// ---------------------------------------------------------------------------

/// Detailed triangulation of a polygon (for rendering or precise queries).
///
/// The detail mesh adds additional interior vertices and a full triangle list
/// that fills the convex polygon exactly.
#[derive(Debug, Clone, Default)]
pub struct DetailMesh {
    /// Additional vertices local to this polygon (not shared with other polys).
    /// Stored as world-space positions.
    pub detail_verts: Vec<Vec3>,
    /// Triangle indices into a combined list: `[poly_vert_0..n, detail_vert_0..m]`.
    /// Every triple `(tri[i*3], tri[i*3+1], tri[i*3+2])` is one triangle.
    pub triangles: Vec<u16>,
    /// Number of triangles.
    pub tri_count: u32,
}

// ---------------------------------------------------------------------------
// BvTree (AABB tree)
// ---------------------------------------------------------------------------

/// Axis-aligned bounding box.
#[derive(Debug, Clone, Copy, Default)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    /// Compute AABB from a set of points.
    pub fn from_points(points: &[Vec3]) -> Self {
        if points.is_empty() {
            return Self::default();
        }
        let mut bmin = points[0];
        let mut bmax = points[0];
        for p in &points[1..] {
            bmin = Vec3::new(bmin.x.min(p.x), bmin.y.min(p.y), bmin.z.min(p.z));
            bmax = Vec3::new(bmax.x.max(p.x), bmax.y.max(p.y), bmax.z.max(p.z));
        }
        Self { min: bmin, max: bmax }
    }

    /// Expand to include another AABB.
    pub fn merge(&self, other: &Aabb) -> Aabb {
        Aabb {
            min: Vec3::new(
                self.min.x.min(other.min.x),
                self.min.y.min(other.min.y),
                self.min.z.min(other.min.z),
            ),
            max: Vec3::new(
                self.max.x.max(other.max.x),
                self.max.y.max(other.max.y),
                self.max.z.max(other.max.z),
            ),
        }
    }

    /// Test overlap with another AABB (inclusive).
    pub fn overlaps(&self, other: &Aabb) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
            && self.min.z <= other.max.z
            && self.max.z >= other.min.z
    }

    /// Test if a point is inside (inclusive).
    pub fn contains_point(&self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }

    /// Center of the AABB.
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
}

/// A node in the bounding-volume tree.
#[derive(Debug, Clone)]
pub struct BvNode {
    /// AABB of this node.
    pub aabb: Aabb,
    /// If this is a leaf, the polygon index. Otherwise `NULL_POLY`.
    pub poly_index: u16,
    /// Left child index (0 if leaf).
    pub child_left: u32,
    /// Right child index (0 if leaf).
    pub child_right: u32,
}

/// Bounding-volume tree over navmesh polygons for fast spatial queries.
#[derive(Debug, Clone, Default)]
pub struct BvTree {
    /// Flat array of BVH nodes.
    pub nodes: Vec<BvNode>,
    /// Index of the root node (always the last node pushed during build).
    pub root_index: u32,
}

impl BvTree {
    /// Build a BV-tree from per-polygon AABBs using a median-split SAH heuristic.
    pub fn build(poly_aabbs: &[(Aabb, u16)]) -> Self {
        if poly_aabbs.is_empty() {
            return Self { nodes: Vec::new(), root_index: 0 };
        }

        let mut nodes = Vec::with_capacity(poly_aabbs.len() * 2);
        let indices: Vec<usize> = (0..poly_aabbs.len()).collect();
        let root_index = Self::build_recursive(poly_aabbs, &indices, &mut nodes);
        Self { nodes, root_index }
    }

    fn build_recursive(items: &[(Aabb, u16)], indices: &[usize], nodes: &mut Vec<BvNode>) -> u32 {
        // Compute bounding box of all items in this subset.
        let mut bounds = items[indices[0]].0;
        for &i in &indices[1..] {
            bounds = bounds.merge(&items[i].0);
        }

        if indices.len() == 1 {
            // Leaf
            let node_idx = nodes.len() as u32;
            nodes.push(BvNode {
                aabb: bounds,
                poly_index: items[indices[0]].1,
                child_left: 0,
                child_right: 0,
            });
            return node_idx;
        }

        // Split along the longest axis using the center of THIS subset's bounds.
        let extent = bounds.max - bounds.min;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };

        let center = bounds.center();
        let mut left_indices = Vec::with_capacity(indices.len() / 2);
        let mut right_indices = Vec::with_capacity(indices.len() / 2);

        for &i in indices {
            let c = items[i].0.center();
            let coord = match axis {
                0 => c.x,
                1 => c.y,
                _ => c.z,
            };
            let mid = match axis {
                0 => center.x,
                1 => center.y,
                _ => center.z,
            };
            if coord < mid {
                left_indices.push(i);
            } else {
                right_indices.push(i);
            }
        }

        // Avoid empty splits: put everything into one side.
        if left_indices.is_empty() {
            left_indices.extend_from_slice(&right_indices);
            right_indices.clear();
            right_indices.push(left_indices.pop().unwrap());
        }
        if right_indices.is_empty() {
            right_indices.extend_from_slice(&left_indices);
            left_indices.clear();
            left_indices.push(right_indices.pop().unwrap());
        }

        // Build children first, then parent (parent gets higher index).
        let left_child = Self::build_recursive(items, &left_indices, nodes);
        let right_child = Self::build_recursive(items, &right_indices, nodes);

        let node_idx = nodes.len() as u32;
        nodes.push(BvNode {
            aabb: bounds,
            poly_index: NULL_POLY,
            child_left: left_child,
            child_right: right_child,
        });
        node_idx
    }

    /// Query all polygon indices whose AABB overlaps the given AABB.
    pub fn query_aabb(&self, query: &Aabb) -> Vec<u16> {
        let mut result = Vec::new();
        if self.nodes.is_empty() {
            return result;
        }
        self.query_aabb_recursive(self.root_index, query, &mut result);
        result
    }

    fn query_aabb_recursive(&self, node_idx: u32, query: &Aabb, result: &mut Vec<u16>) {
        let node = &self.nodes[node_idx as usize];
        if !node.aabb.overlaps(query) {
            return;
        }
        if node.poly_index != NULL_POLY {
            result.push(node.poly_index);
            return;
        }
        if node.child_left != 0 {
            self.query_aabb_recursive(node.child_left, query, result);
        }
        if node.child_right != 0 {
            self.query_aabb_recursive(node.child_right, query, result);
        }
    }
}

// ---------------------------------------------------------------------------
// HeightField (voxelized scene geometry)
// ---------------------------------------------------------------------------

/// A single column span in the heightfield.
#[derive(Debug, Clone, Default)]
pub struct Span {
    /// Minimum Y of this span.
    pub min_y: f32,
    /// Maximum Y of this span.
    pub max_y: f32,
    /// Area type assigned during filtering.
    pub area: AreaType,
    /// Next span in the same column (linked list), or None.
    pub next: Option<Box<Span>>,
}

/// Voxelized heightfield: a 2D grid where each cell has a linked list of
/// vertical spans representing solid geometry.
#[derive(Debug, Clone)]
pub struct HeightField {
    /// Number of cells along the X axis.
    pub width: u32,
    /// Number of cells along the Z axis.
    pub depth: u32,
    /// World-space origin of the grid.
    pub origin: Vec3,
    /// Cell size in XZ plane.
    pub cell_size: f32,
    /// Cell height in Y axis.
    pub cell_height: f32,
    /// Per-cell span lists. Index = z * width + x.
    pub spans: Vec<Option<Box<Span>>>,
}

impl HeightField {
    /// Create an empty heightfield covering the given AABB.
    pub fn new(origin: Vec3, size: Vec3, cell_size: f32, cell_height: f32) -> Self {
        let w = (size.x / cell_size).ceil() as u32;
        let d = (size.z / cell_size).ceil() as u32;
        Self {
            width: w,
            depth: d,
            origin,
            cell_size,
            cell_height,
            spans: vec![None; (w * d) as usize],
        }
    }

    /// Rasterize a triangle into the heightfield with proper2D intersection test.
    pub fn rasterize_triangle(&mut self, v0: Vec3, v1: Vec3, v2: Vec3, area: AreaType) {
        let inv_cs = 1.0 / self.cell_size;

        // Triangle AABB in cell coordinates.
        let bmin = Vec3::new(
            v0.x.min(v1.x).min(v2.x),
            v0.y.min(v1.y).min(v2.y),
            v0.z.min(v1.z).min(v2.z),
        );
        let bmax = Vec3::new(
            v0.x.max(v1.x).max(v2.x),
            v0.y.max(v1.y).max(v2.y),
            v0.z.max(v1.z).max(v2.z),
        );

        let x0 = ((bmin.x - self.origin.x) * inv_cs).floor() as i32;
        let x1 = ((bmax.x - self.origin.x) * inv_cs).floor() as i32;
        let z0 = ((bmin.z - self.origin.z) * inv_cs).floor() as i32;
        let z1 = ((bmax.z - self.origin.z) * inv_cs).floor() as i32;

        for z in z0.max(0)..=z1.min(self.depth as i32 - 1) {
            for x in x0.max(0)..=x1.min(self.width as i32 - 1) {
                // Cell AABB in XZ plane.
                let cx = self.origin.x + x as f32 * self.cell_size;
                let cz = self.origin.z + z as f32 * self.cell_size;
                let cell_x0 = cx;
                let cell_x1 = cx + self.cell_size;
                let cell_z0 = cz;
                let cell_z1 = cz + self.cell_size;

                // Proper2D triangle-cell overlap test (XZ plane).
                if !Self::tri_rect_overlap_xz(
                    v0, v1, v2, cell_x0, cell_z0, cell_x1, cell_z1,
                ) {
                    continue;
                }

                let idx = (z as u32 * self.width + x as u32) as usize;
                // V380 修复：span 至少占一个 voxel 高（`cell_height`）。此前直接用
                // 三角形自身的 Y 范围——**水平面得到零高 span**，邻接测试
                // `y_max > y_min` 恒假 ⇒ 每个 cell 自成一区 ⇒ 全被
                // `region_min_size` 拒 ⇒ bake 出 0 多边形（既有测试只断言
                // "不 panic"，掩盖了这条全链失效）。Recast 的 span 语义本就是
                // "至少一个 voxel 厚"。
                let span_min = bmin.y;
                let span_max = bmax.y.max(bmin.y + self.cell_height);
                self.insert_span(idx, span_min, span_max, area);
            }
        }
    }

    /// Test if a triangle (v0, v1, v2) overlaps an axis-aligned rectangle in the XZ plane.
    ///
    /// Uses the separating axis theorem (SAT) with the rectangle's axes and the
    /// triangle's edge normals. Also checks vertex containment for the "large
    /// triangle encloses cell" case.
    fn tri_rect_overlap_xz(
        v0: Vec3, v1: Vec3, v2: Vec3,
        rx0: f32, rz0: f32, rx1: f32, rz1: f32,
    ) -> bool {
        // --- Quick reject: if no triangle vertex is inside the cell AND no cell
        //     corner is inside the triangle, we still need edge-edge tests. ---

        // Test 1: Is any triangle vertex inside the cell?
        let tri_in_cell = |px: f32, pz: f32| -> bool {
            px >= rx0 && px <= rx1 && pz >= rz0 && pz <= rz1
        };
        if tri_in_cell(v0.x, v0.z)
            || tri_in_cell(v1.x, v1.z)
            || tri_in_cell(v2.x, v2.z)
        {
            return true;
        }

        // Test 2: Is any cell corner inside the triangle?
        let point_in_tri = |px: f32, pz: f32| -> bool {
            let d1 = (px - v1.x) * (v0.z - v1.z) - (v0.x - v1.x) * (pz - v1.z);
            let d2 = (px - v2.x) * (v1.z - v2.z) - (v1.x - v2.x) * (pz - v2.z);
            let d3 = (px - v0.x) * (v2.z - v0.z) - (v2.x - v0.x) * (pz - v0.z);
            let has_neg = (d1 < 0.0) || (d2 < 0.0) || (d3 < 0.0);
            let has_pos = (d1 > 0.0) || (d2 > 0.0) || (d3 > 0.0);
            !(has_neg && has_pos)
        };
        if point_in_tri(rx0, rz0)
            || point_in_tri(rx1, rz0)
            || point_in_tri(rx0, rz1)
            || point_in_tri(rx1, rz1)
        {
            return true;
        }

        // Test 3: Separating Axis Theorem with triangle edge normals.
        // For each triangle edge, compute the edge normal and project both
        // shapes. If there is a gap, the shapes do not overlap.
        let tri_verts = [(v0.x, v0.z), (v1.x, v1.z), (v2.x, v2.z)];
        let rect_verts = [
            (rx0, rz0), (rx1, rz0), (rx1, rz1), (rx0, rz1),
        ];

        for i in 0..3 {
            let (ax, az) = tri_verts[i];
            let (bx, bz) = tri_verts[(i + 1) % 3];
            // Edge direction.
            let ex = bx - ax;
            let ez = bz - az;
            // Normal to the edge (perpendicular in2D).
            let (nx, nz) = (-ez, ex);

            // Project triangle vertices onto the normal.
            let mut tri_min = f32::INFINITY;
            let mut tri_max = f32::NEG_INFINITY;
            for &(vx, vz) in &tri_verts {
                let proj = vx * nx + vz * nz;
                tri_min = tri_min.min(proj);
                tri_max = tri_max.max(proj);
            }

            // Project rectangle corners onto the normal.
            let mut rect_min = f32::INFINITY;
            let mut rect_max = f32::NEG_INFINITY;
            for &(rx, rz) in &rect_verts {
                let proj = rx * nx + rz * nz;
                rect_min = rect_min.min(proj);
                rect_max = rect_max.max(proj);
            }

            // Gap test: if the projections don't overlap, we have a separating axis.
            if tri_max < rect_min || rect_max < tri_min {
                return false;
            }
        }

        // No separating axis found: the triangle and rectangle overlap.
        true
    }

    /// Insert a span into the linked list at the given cell index, merging overlaps.
    fn insert_span(&mut self, idx: usize, min_y: f32, max_y: f32, area: AreaType) {
        let span = Span {
            min_y,
            max_y,
            area,
            next: None,
        };

        match &mut self.spans[idx] {
            None => {
                self.spans[idx] = Some(Box::new(span));
            }
            Some(existing) => {
                // Insert sorted by min_y, merging overlapping spans.
                Self::insert_span_into_list(existing, span);
            }
        }
    }

    fn insert_span_into_list(list: &mut Box<Span>, new_span: Span) {
        if new_span.min_y >= list.max_y {
            // New span is entirely above the current span.
            if let Some(ref mut next) = list.next {
                Self::insert_span_into_list(next, new_span);
            } else {
                list.next = Some(Box::new(new_span));
            }
        } else if new_span.max_y <= list.min_y {
            // New span is entirely below; we should insert before.
            // Swap data and recurse.
            let old_min_y = list.min_y;
            let old = Span {
                min_y: list.min_y,
                max_y: list.max_y,
                area: list.area,
                next: list.next.take(),
            };
            list.min_y = new_span.min_y;
            list.max_y = new_span.max_y;
            list.area = new_span.area;
            list.next = Some(Box::new(old));
            if let Some(ref mut next) = list.next {
                if next.min_y >= old_min_y {
                    // Already in order, no need to recurse.
                }
            }
        } else {
            // Overlapping: merge.
            list.min_y = list.min_y.min(new_span.min_y);
            list.max_y = list.max_y.max(new_span.max_y);
            if new_span.area != AreaType::Walkable {
                list.area = new_span.area;
            }
        }
    }

    /// Total number of cells.
    pub fn cell_count(&self) -> usize {
        (self.width * self.depth) as usize
    }
}

// ---------------------------------------------------------------------------
// CompactHeightField (region-based, after walkability filtering)
// ---------------------------------------------------------------------------

/// Compact heightfield with watershed regions for contour tracing.
#[derive(Debug, Clone)]
pub struct CompactHeightField {
    /// Number of cells along X.
    pub width: u32,
    /// Number of cells along Z.
    pub depth: u32,
    /// World origin.
    pub origin: Vec3,
    pub cell_size: f32,
    pub cell_height: f32,
    /// Compact spans (no linked list; flat array per cell).
    pub cells: Vec<CompactCell>,
    pub spans: Vec<CompactSpan>,
    /// Region ID per span (0 = unassigned, max = border).
    pub regions: Vec<u16>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CompactCell {
    /// Index into `spans` for the first span in this cell.
    pub span_index: u32,
    /// Number of spans in this cell.
    pub span_count: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CompactSpan {
    /// Minimum Y (integer in cell-height units).
    pub y_min: u16,
    /// Maximum Y (integer in cell-height units).
    pub y_max: u16,
    /// Neighbour span indices for the 4 cardinal directions.
    /// `dirs[i] = u32::MAX` means no neighbour (border or void).
    pub dirs: [u32; 4],
    /// Area type tag.
    pub area: u8,
}

impl CompactHeightField {
    /// Build a compact heightfield from a raw heightfield, applying walkability filters.
    pub fn from_heightfield(
        hf: &HeightField,
        _agent_height: f32,
        agent_max_climb: f32,
    ) -> Self {
        let w = hf.width;
        let d = hf.depth;
        let total = (w * d) as usize;

        // First pass: count spans per cell and build flat span array.
        let mut cells = vec![CompactCell::default(); total];
        let mut spans = Vec::new();

        for z in 0..d {
            for x in 0..w {
                let idx = (z * w + x) as usize;
                let span_index = spans.len() as u32;
                let mut count = 0u32;

                let mut current = hf.spans[idx].as_ref();
                while let Some(s) = current {
                    let ymin = ((s.min_y - hf.origin.y) / hf.cell_height).floor() as u16;
                    let ymax = ((s.max_y - hf.origin.y) / hf.cell_height).ceil() as u16;
                    spans.push(CompactSpan {
                        y_min: ymin,
                        y_max: ymax,
                        dirs: [u32::MAX; 4],
                        area: s.area.tag(),
                    });
                    count += 1;
                    current = s.next.as_ref();
                }

                cells[idx] = CompactCell { span_index, span_count: count };
            }
        }

        // Second pass: build neighbour connections.
        let span_count = spans.len();
        let regions = vec![0u16; span_count];

        for z in 0..d {
            for x in 0..w {
                let idx = (z * w + x) as usize;
                let cell = &cells[idx];

                for s in 0..cell.span_count {
                    let si = (cell.span_index + s) as usize;
                    // Check 4 directions: -x=0, +z=1, +x=2, -z=3
                    let offsets: [(i32, i32); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
                    for (dir, &(dx, dz)) in offsets.iter().enumerate() {
                        let nx = x as i32 + dx;
                        let nz = z as i32 + dz;
                        if nx < 0 || nx >= w as i32 || nz < 0 || nz >= d as i32 {
                            continue;
                        }
                        let nidx = (nz as u32 * w + nx as u32) as usize;
                        let ncell = &cells[nidx];

                        for ns in 0..ncell.span_count {
                            let ni = (ncell.span_index + ns) as usize;
                            // V704（UNI-15 修复）：邻居连接改为"span 顶面高差 ≤
                            // max_climb"（Recast 语义）。此前 Y 区间重叠判定在
                            // 陡坡地形（相邻列高差 > cell_height）下全部断连
                            // ⇒ region 碎片化 ⇒ 烘焙坍缩至水平面（UNI-13 真机
                            // 8388608 根因链）。
                            let climb_voxels =
                                (agent_max_climb / hf.cell_height).ceil() as i64;
                            let da = (spans[si].y_max as i64 - spans[ni].y_max as i64).abs();
                            if da <= climb_voxels {
                                spans[si].dirs[dir] = ni as u32;
                                break;
                            }
                        }
                    }
                }
            }
        }

        Self {
            width: w,
            depth: d,
            origin: hf.origin,
            cell_size: hf.cell_size,
            cell_height: hf.cell_height,
            cells,
            spans,
            regions,
        }
    }

    /// Assign region IDs using a simple watershed/flood-fill approach.
    pub fn build_regions(&mut self, min_region_size: u32, merge_region_size: u32) {
        let span_count = self.spans.len();

        // Step 1: mark border spans (those with any missing neighbour).
        for i in 0..span_count {
            let span = &self.spans[i];
            if span.area == AreaType::Blocked.tag() {
                self.regions[i] = u16::MAX; // border / blocked
            }
        }

        // Step 2: flood fill unvisited walkable spans.
        let mut current_region: u16 = 1;
        let mut visited = vec![false; span_count];

        for i in 0..span_count {
            if self.regions[i] != 0 || self.spans[i].area == AreaType::Blocked.tag() || visited[i] {
                continue;
            }

            // BFS flood fill.
            let mut queue = vec![i];
            let mut region_spans = vec![i];
            visited[i] = true;

            while let Some(si) = queue.pop() {
                for dir in 0..4 {
                    let ni = self.spans[si].dirs[dir];
                    if ni == u32::MAX {
                        continue;
                    }
                    let ni = ni as usize;
                    if visited[ni] || self.spans[ni].area == AreaType::Blocked.tag() {
                        continue;
                    }
                    visited[ni] = true;
                    queue.push(ni);
                    region_spans.push(ni);
                }
            }

            // Reject regions that are too small.
            if region_spans.len() < min_region_size as usize {
                for &si in &region_spans {
                    self.regions[si] = 0; // unassigned, will be merged
                }
                continue;
            }

            for &si in &region_spans {
                self.regions[si] = current_region;
            }
            if current_region < u16::MAX - 1 {
                current_region += 1;
            }
        }

        // Step 3: merge small unassigned spans into the nearest region.
        let _ = merge_region_size; // reserved for future refinement
        for i in 0..span_count {
            if self.regions[i] != 0 {
                continue;
            }
            // Find the first neighbour with a valid region.
            for dir in 0..4 {
                let ni = self.spans[i].dirs[dir];
                if ni == u32::MAX {
                    continue;
                }
                let ni = ni as usize;
                if self.regions[ni] != 0 && self.regions[ni] != u16::MAX {
                    self.regions[i] = self.regions[ni];
                    break;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// NavMeshConfig
// ---------------------------------------------------------------------------

/// Configuration for navmesh generation.
#[derive(Debug, Clone)]
pub struct NavMeshConfig {
    /// Voxel size in the XZ plane (default 0.3).
    pub cell_size: f32,
    /// Voxel size along Y (default 0.2).
    pub cell_height: f32,
    /// Agent radius for erosion (default 0.6).
    pub agent_radius: f32,
    /// Agent height for walkability test (default 2.0).
    pub agent_height: f32,
    /// Maximum walkable slope in degrees (default 45).
    pub agent_max_slope: f32,
    /// Maximum step height the agent can climb (default 0.9).
    pub agent_max_climb: f32,
    /// Minimum number of spans to form a region (default 8).
    pub region_min_size: u32,
    /// Regions smaller than this will be merged (default 20).
    pub region_merge_size: u32,
    /// Maximum edge length for polygon simplification (default 12.0).
    pub edge_max_length: f32,
    /// Detail mesh sampling distance (default 6.0).
    pub detail_sample_distance: f32,
    /// Maximum error for detail mesh simplification (default 1.0).
    pub detail_max_error: f32,
}

impl Default for NavMeshConfig {
    fn default() -> Self {
        Self {
            cell_size: 0.3,
            cell_height: 0.2,
            agent_radius: 0.6,
            agent_height: 2.0,
            agent_max_slope: 45.0,
            agent_max_climb: 0.9,
            region_min_size: 8,
            region_merge_size: 20,
            edge_max_length: 12.0,
            detail_sample_distance: 6.0,
            detail_max_error: 1.0,
        }
    }
}

// ---------------------------------------------------------------------------
// CompactNavMesh (the new-style navmesh from this module)
// ---------------------------------------------------------------------------

/// A compact, indexed navigation mesh built from voxel heightfield geometry.
///
/// Unlike the polygon soup in `lib.rs::NavMesh`, this mesh stores vertices in
/// a shared array and polygons as index tuples, enabling BVH queries and
/// memory-efficient storage.
#[derive(Debug, Clone, Default)]
pub struct CompactNavMesh {
    /// All unique vertices in the mesh.
    pub vertices: Vec<Vec3>,
    /// Walkable polygons.
    pub polygons: Vec<NavPolygon>,
    /// Per-polygon detail meshes (same length as `polygons`).
    pub detail_meshes: Vec<DetailMesh>,
    /// BV-tree for spatial queries.
    pub bv_tree: BvTree,
    /// Off-mesh links (jumps, teleports, doors, ladders).
    pub off_mesh_links: Vec<OffMeshLink>,
}

impl CompactNavMesh {
    /// Find the polygon containing a 2D point (projected onto XZ).
    pub fn find_polygon(&self, point: Vec3) -> Option<u16> {
        // First try BV-tree for fast narrowing.
        let half_height = 10.0;
        let query = Aabb {
            min: Vec3::new(point.x - 0.1, point.y - half_height, point.z - 0.1),
            max: Vec3::new(point.x + 0.1, point.y + half_height, point.z + 0.1),
        };
        let candidates = self.bv_tree.query_aabb(&query);

        for &pi in &candidates {
            let poly = &self.polygons[pi as usize];
            if self.point_in_polygon(point, poly) {
                return Some(pi);
            }
        }

        // Fallback: brute-force search.
        for (i, poly) in self.polygons.iter().enumerate() {
            if self.point_in_polygon(point, poly) {
                return Some(i as u16);
            }
        }
        None
    }

    /// Check if a 2D point (XZ) is inside a polygon.
    fn point_in_polygon(&self, point: Vec3, poly: &NavPolygon) -> bool {
        let n = poly.vertex_count as usize;
        if n < 3 {
            return false;
        }
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let vi = self.vertices[poly.vertices[i] as usize];
            let vj = self.vertices[poly.vertices[j] as usize];
            if ((vi.z > point.z) != (vj.z > point.z))
                && (point.x < (vj.x - vi.x) * (point.z - vi.z) / (vj.z - vi.z) + vi.x)
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    /// Compute the world-space center of a polygon.
    pub fn polygon_center(&self, poly_index: u16) -> Vec3 {
        let poly = &self.polygons[poly_index as usize];
        let n = poly.vertex_count as usize;
        if n == 0 {
            return Vec3::ZERO;
        }
        let mut sum = Vec3::ZERO;
        for i in 0..n {
            sum += self.vertices[poly.vertices[i] as usize];
        }
        sum / n as f32
    }

    /// Get the shared edge between two adjacent polygons, if any.
    pub fn shared_edge(&self, poly_a: u16, poly_b: u16) -> Option<(Vec3, Vec3)> {
        let a = &self.polygons[poly_a as usize];
        for i in 0..a.vertex_count as usize {
            if a.neighbours[i] == poly_b {
                let v0 = self.vertices[a.vertices[i] as usize];
                let v1 = self.vertices[a.vertices[(i + 1) % a.vertex_count as usize] as usize];
                return Some((v0, v1));
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// NavMeshBuilder
// ---------------------------------------------------------------------------

/// Builder that implements the full Recast-style navmesh pipeline.
///
/// # Usage
/// ```ignore
/// let config = NavMeshConfig::default();
/// let triangles = vec![/* (v0, v1, v2, area) */];
/// let navmesh = NavMeshBuilder::build_from_triangles(&triangles, &config);
/// ```
pub struct NavMeshBuilder;

impl NavMeshBuilder {
    /// Build a `CompactNavMesh` from a list of triangles with area types.
    ///
    /// Each triangle is `(v0, v1, v2, area_type)`.
    pub fn build_from_triangles(
        triangles: &[(Vec3, Vec3, Vec3, AreaType)],
        config: &NavMeshConfig,
    ) -> CompactNavMesh {
        // Step 1: Determine bounds and create heightfield.
        let (bounds_min, bounds_max) = Self::compute_bounds(triangles);
        let padding = config.agent_radius * 2.0;
        let origin = Vec3::new(
            bounds_min.x - padding,
            bounds_min.y,
            bounds_min.z - padding,
        );
        let size = Vec3::new(
            bounds_max.x - bounds_min.x + padding * 2.0,
            bounds_max.y - bounds_min.y,
            bounds_max.z - bounds_min.z + padding * 2.0,
        );

        let mut hf = HeightField::new(origin, size, config.cell_size, config.cell_height);

        // Step 2: Rasterize geometry.
        // V704（UNI-15）：agent_max_slope 实装——陡三角（法线 Y < cos(max_slope)）
        // 标记 Blocked，不参与寻路表面（Recast 惯例 rcMarkWalkableTriangles）。
        let max_slope_cos = config.agent_max_slope.to_radians().cos();
        for &(v0, v1, v2, mut area) in triangles {
            if area == AreaType::Walkable {
                let e1 = v1 - v0;
                let e2 = v2 - v0;
                let n = e1.cross(e2);
                let len = n.length();
                if len > 1e-8 {
                    let ny = (n.y / len).abs(); // y-up：法线 Y 分量（水平面 = 1.0）
                    if ny < max_slope_cos {
                        area = AreaType::Blocked;
                    }
                } else {
                    area = AreaType::Blocked;
                }
            }
            hf.rasterize_triangle(v0, v1, v2, area);
        }

        // Step 3: Build compact heightfield with regions.
        let mut chf = CompactHeightField::from_heightfield(
            &hf,
            config.agent_height,
            config.agent_max_climb,
        );
        chf.build_regions(config.region_min_size, config.region_merge_size);

        // Step 4-7: Build the navmesh from the compact heightfield.
        Self::build_navmesh_from_chf(&chf, config)
    }

    /// Build a `CompactNavMesh` from an existing `HeightField`.
    ///
    /// This is the main entry point when you already have a voxelized heightfield.
    pub fn build_from_heightfield(hf: &HeightField, config: &NavMeshConfig) -> CompactNavMesh {
        let mut chf = CompactHeightField::from_heightfield(
            hf,
            config.agent_height,
            config.agent_max_climb,
        );
        chf.build_regions(config.region_min_size, config.region_merge_size);
        Self::build_navmesh_from_chf(&chf, config)
    }

    /// Internal: compute AABB of all triangle vertices.
    fn compute_bounds(triangles: &[(Vec3, Vec3, Vec3, AreaType)]) -> (Vec3, Vec3) {
        let mut bmin = Vec3::splat(f32::MAX);
        let mut bmax = Vec3::splat(f32::MIN);
        for &(v0, v1, v2, _) in triangles {
            for v in [v0, v1, v2] {
                bmin = Vec3::new(bmin.x.min(v.x), bmin.y.min(v.y), bmin.z.min(v.z));
                bmax = Vec3::new(bmax.x.max(v.x), bmax.y.max(v.y), bmax.z.max(v.z));
            }
        }
        (bmin, bmax)
    }

    /// Step 4-7: From compact heightfield to navmesh.
    fn build_navmesh_from_chf(chf: &CompactHeightField, config: &NavMeshConfig) -> CompactNavMesh {
        // Step 4: Trace contours from regions.
        let contours = Self::trace_contours(chf);

        // Step 5: Build polygons from contours.
        let (mut vertices, mut polygons) = Self::build_polygons_from_contours(&contours, chf);

        // V380 / V705（UNI-15 根因修复）：轮廓追踪是粗糙近似——规则地板会产出 0 环；
        // 起伏地形/带障碍大地图还会产出少数凹边界环，被简单扇形三角化折叠成百余
        // 个破碎三角（丢掉 90%+ 可行走区域，w20261202_8a1c2b 真机 135 polys 坍缩根因）。
        // 当 0 多边形、存在 >MAX_VERTS_PER_POLY 的凹环扇形退化、或轮廓 XZ 面积不足
        // 可行走体素面积一半时，退回**逐 cell 四边形提取 + chf 四向坡面邻接**：
        // 完整覆盖、不跨障碍、缓坡连通、A* 可直接寻路。
        let walkable_spans = chf
            .spans
            .iter()
            .enumerate()
            .filter(|&(si, sp)| {
                let r = chf.regions[si];
                r != 0 && r != u16::MAX && AreaType::from_tag(sp.area) != AreaType::Blocked
            })
            .count();
        let walkable_area = walkable_spans as f32 * chf.cell_size * chf.cell_size;
        let contour_area: f32 = polygons
            .iter()
            .map(|p| {
                let n = p.vertex_count as usize;
                if n < 3 {
                    return 0.0;
                }
                let v0 = vertices[p.vertices[0] as usize];
                let mut sum = 0.0f32;
                for i in 1..n - 1 {
                    let a = vertices[p.vertices[i] as usize] - v0;
                    let b = vertices[p.vertices[i + 1] as usize] - v0;
                    sum += 0.5 * (a.x * b.z - a.z * b.x).abs();
                }
                sum
            })
            .sum();
        let contour_defective = polygons.is_empty()
            || contours.iter().any(|c| c.len() > MAX_VERTS_PER_POLY)
            || (walkable_spans >= 4 && contour_area < walkable_area * 0.5);
        if contour_defective {
            let (v, p) = Self::build_grid_polygons(chf);
            vertices = v;
            polygons = p;
        }

        // Step 6: Build detail meshes.
        let detail_meshes = Self::build_detail_meshes(&vertices, &polygons, config);

        // Step 7: Build BV-tree.
        let poly_aabbs: Vec<(Aabb, u16)> = polygons
            .iter()
            .enumerate()
            .map(|(i, poly)| {
                let n = poly.vertex_count as usize;
                let mut pts = Vec::with_capacity(n);
                for j in 0..n {
                    pts.push(vertices[poly.vertices[j] as usize]);
                }
                (Aabb::from_points(&pts), i as u16)
            })
            .collect();
        let bv_tree = BvTree::build(&poly_aabbs);

        CompactNavMesh {
            vertices,
            polygons,
            detail_meshes,
            bv_tree,
            off_mesh_links: Vec::new(),
        }
    }

    /// Step 4: Trace region contours using marching squares.
    ///
    /// Returns contour polygons as lists of world-space vertex loops.
    fn trace_contours(chf: &CompactHeightField) -> Vec<Vec<Vec3>> {
        let w = chf.width;
        let d = chf.depth;
        let mut contours = Vec::new();

        // For each region, trace its boundary.
        // Simplified approach: find span edges where region changes.
        let mut visited_edges = HashSet::new();

        for z in 0..d {
            for x in 0..w {
                let idx = (z * w + x) as usize;
                let cell = &chf.cells[idx];

                for s in 0..cell.span_count {
                    let si = (cell.span_index + s) as usize;
                    let region = chf.regions[si];
                    if region == 0 || region == u16::MAX {
                        continue;
                    }

                    // Check each direction for a boundary edge.
                    for dir in 0..4u8 {
                        let ni = chf.spans[si].dirs[dir as usize];
                        let neighbour_region = if ni == u32::MAX {
                            u16::MAX // border
                        } else {
                            chf.regions[ni as usize]
                        };

                        if neighbour_region != region {
                            let edge_key = (x, z, si, dir);
                            if visited_edges.contains(&edge_key) {
                                continue;
                            }

                            // Trace the contour starting from this edge.
                            let contour = Self::trace_single_contour(
                                chf, x, z, si, dir, region, &mut visited_edges,
                            );
                            if contour.len() >= 3 {
                                contours.push(contour);
                            }
                        }
                    }
                }
            }
        }

        contours
    }

    /// Trace a single contour starting from a boundary edge.
    fn trace_single_contour(
        chf: &CompactHeightField,
        start_x: u32,
        start_z: u32,
        start_span: usize,
        start_dir: u8,
        region: u16,
        visited: &mut HashSet<(u32, u32, usize, u8)>,
    ) -> Vec<Vec3> {
        let mut contour = Vec::new();
        let mut x = start_x;
        let mut z = start_z;
        let mut si = start_span;
        let mut dir = start_dir;
        let cs = chf.cell_size;
        let ch = chf.cell_height;

        for _ in 0..10000 {
            // safety limit
            visited.insert((x, z, si, dir));

            // Emit the edge vertex in world space.
            let y = (chf.spans[si].y_min as f32) * ch + chf.origin.y;
            let (vx, vz) = match dir {
                0 => (x as f32 * cs + chf.origin.x, z as f32 * cs + chf.origin.z), // -x edge
                1 => (
                    (x + 1) as f32 * cs + chf.origin.x,
                    z as f32 * cs + chf.origin.z,
                ), // +z edge
                2 => (
                    (x + 1) as f32 * cs + chf.origin.x,
                    (z + 1) as f32 * cs + chf.origin.z,
                ), // +x edge
                3 => (x as f32 * cs + chf.origin.x, (z + 1) as f32 * cs + chf.origin.z), // -z edge
                _ => (x as f32 * cs + chf.origin.x, z as f32 * cs + chf.origin.z),
            };

            let vert = Vec3::new(vx, y, vz);

            // Avoid duplicate consecutive vertices.
            if contour.last().map_or(true, |last: &Vec3| (*last - vert).length_squared() > 0.0001) {
                contour.push(vert);
            }

            // Try to continue along the same region boundary.
            // Turn right first (same direction), then try straight, then left.
            let mut found_next = false;
            for turn in [0i8, 1, -1] {
                let next_dir = ((dir as i8 + turn + 4) % 4) as u8;
                let (nx, nz) = match next_dir {
                    0 => (x.wrapping_sub(1), z),
                    1 => (x, z + 1),
                    2 => (x + 1, z),
                    3 => (x, z.wrapping_sub(1)),
                    _ => (x, z),
                };

                if nx >= chf.width || nz >= chf.depth {
                    continue;
                }

                let nidx = (nz * chf.width + nx) as usize;
                let ncell = &chf.cells[nidx];

                for ns in 0..ncell.span_count {
                    let ni = (ncell.span_index + ns) as usize;
                    if chf.regions[ni] == region {
                        // Check if this direction's edge is a boundary.
                        let opp_dir = (next_dir + 2) % 4;
                        let opp_neighbour = chf.spans[ni].dirs[opp_dir as usize];
                        let opp_region = if opp_neighbour == u32::MAX {
                            u16::MAX
                        } else {
                            chf.regions[opp_neighbour as usize]
                        };

                        if opp_region != region {
                            let edge_key = (nx, nz, ni, next_dir);
                            if !visited.contains(&edge_key) {
                                x = nx;
                                z = nz;
                                si = ni;
                                dir = next_dir;
                                found_next = true;
                                break;
                            }
                        }
                    }
                }

                if found_next {
                    break;
                }
            }

            if !found_next {
                break;
            }

            // Check if we've returned to the start.
            if x == start_x && z == start_z && si == start_span && dir == start_dir {
                break;
            }
        }

        contour
    }

    /// Step 5: Build indexed polygons from contour vertex loops.
    ///
    /// Returns `(vertices, polygons)` where polygons reference into the
    /// vertex array.
    fn build_polygons_from_contours(
        contours: &[Vec<Vec3>],
        _chf: &CompactHeightField,
    ) -> (Vec<Vec3>, Vec<NavPolygon>) {
        let mut vertices = Vec::new();
        let mut vert_map: HashMap<(i32, i32, i32), u16> = HashMap::new();
        let mut polygons = Vec::new();

        let quantize = |v: Vec3| -> (i32, i32, i32) {
            (
                (v.x * 1000.0) as i32,
                (v.y * 1000.0) as i32,
                (v.z * 1000.0) as i32,
            )
        };

        let get_or_insert = |vertices: &mut Vec<Vec3>,
                             vert_map: &mut HashMap<(i32, i32, i32), u16>,
                             v: Vec3|
         -> u16 {
            let key = quantize(v);
            if let Some(&idx) = vert_map.get(&key) {
                return idx;
            }
            let idx = vertices.len() as u16;
            vertices.push(v);
            vert_map.insert(key, idx);
            idx
        };

        for contour in contours {
            if contour.len() < 3 {
                continue;
            }

            // Triangulate the polygon using fan triangulation.
            // For polygons with <= MAX_VERTS_PER_POLY vertices, create a single polygon.
            if contour.len() <= MAX_VERTS_PER_POLY {
                let mut indices = Vec::with_capacity(contour.len());
                for &v in contour {
                    indices.push(get_or_insert(&mut vertices, &mut vert_map, v));
                }
                polygons.push(NavPolygon::new(&indices, AreaType::Walkable));
            } else {
                // Fan triangulation: create triangles from vertex 0.
                for i in 1..contour.len() - 1 {
                    let i0 = get_or_insert(&mut vertices, &mut vert_map, contour[0]);
                    let i1 = get_or_insert(&mut vertices, &mut vert_map, contour[i]);
                    let i2 = get_or_insert(&mut vertices, &mut vert_map, contour[i + 1]);
                    polygons.push(NavPolygon::new(&[i0, i1, i2], AreaType::Walkable));
                }
            }
        }

        // Build adjacency by matching shared edges.
        Self::build_adjacency(&mut polygons);

        (vertices, polygons)
    }

    /// V380：逐 cell 四边形提取（轮廓追踪的确定性回退路径）。
    ///
    /// 每个可行走 span 产出一个四边形（4 顶点，量化后共享），相邻 cell 通过
    /// [`Self::build_adjacency`] 自动连边。Y 取 span 底面（`y_min`，agent 脚
    /// 接触面）；面积标签随 span 保留。
    fn build_grid_polygons(chf: &CompactHeightField) -> (Vec<Vec3>, Vec<NavPolygon>) {
        let mut vertices = Vec::new();
        // V380：键用**整数格点坐标**（不是浮点位置）——相邻 cell 的共享角必须
        // 得到同一个键。此前按 `pos * 1000` 量化，0.3 cell 下 `origin + x*cs`
        // 与 `origin + (x-1)*cs + cs` 的末位误差会让共享角键不同 ⇒ 邻接全断
        // ⇒ A* 到不了相邻格（实测 20×20 地板寻路恒 partial）。
        // 键 = (格点 x, span 的整数 y, 格点 z)。
        let mut vert_map: HashMap<(i32, i32, i32), u16> = HashMap::new();
        let mut polygons = Vec::new();
        let mut span_to_poly = vec![NULL_POLY; chf.spans.len()];

        let mut get_or_insert = |vertices: &mut Vec<Vec3>,
                                 vert_map: &mut HashMap<(i32, i32, i32), u16>,
                                 key: (i32, i32, i32),
                                 v: Vec3|
         -> Option<u16> {
            if let Some(&idx) = vert_map.get(&key) {
                return Some(idx);
            }
            // `NavPolygon::vertices` 是 u16——到顶即停（返回 None，调用方跳过
            // 该 cell）。文档化的硬上限：约 (w+1)*(d+1) ≤ 65535 个格点。
            if vertices.len() >= u16::MAX as usize {
                return None;
            }
            let idx = vertices.len() as u16;
            vertices.push(v);
            vert_map.insert(key, idx);
            Some(idx)
        };

        let cs = chf.cell_size;
        let ch = chf.cell_height;
        'cells: for z in 0..chf.depth {
            for x in 0..chf.width {
                let idx = (z * chf.width + x) as usize;
                let cell = &chf.cells[idx];
                for s in 0..cell.span_count {
                    let si = (cell.span_index + s) as usize;
                    let region = chf.regions[si];
                    if region == 0 || region == u16::MAX {
                        continue;
                    }
                    let span = &chf.spans[si];
                    let area = AreaType::from_tag(span.area);
                    if area == AreaType::Blocked {
                        continue;
                    }
                    let y = span.y_min as f32 * ch + chf.origin.y;
                    // 四个角用整数格点 (x|z, x+1|z+1) 做键；位置由格点推导。
                    let corners = [
                        (x as i32, z as i32),
                        (x as i32, z as i32 + 1),
                        (x as i32 + 1, z as i32 + 1),
                        (x as i32 + 1, z as i32),
                    ];
                    let mut indices = [0u16; 4];
                    for (k, (cx, cz)) in corners.iter().enumerate() {
                        let v = Vec3::new(
                            chf.origin.x + *cx as f32 * cs,
                            y,
                            chf.origin.z + *cz as f32 * cs,
                        );
                        let key = (*cx, span.y_min as i32, *cz);
                        match get_or_insert(&mut vertices, &mut vert_map, key, v) {
                            Some(i) => indices[k] = i,
                            None => break 'cells,
                        }
                    }
                    if polygons.len() >= NULL_POLY as usize {
                        break 'cells;
                    }
                    let pi = polygons.len() as u16;
                    span_to_poly[si] = pi;
                    polygons.push(NavPolygon::new(&indices, area));
                }
            }
        }

        Self::build_adjacency(&mut polygons);
        // V705（UNI-15 坡面邻接修复）：`build_adjacency` 按精确顶点索引匹配共享边，
        // 缓坡相邻格 `y_min` 只要差 1 体素顶点键即不同 ⇒ 邻接恒断、每条等高线变孤岛。
        // `CompactHeightField` 已按 `agent_max_climb` 验证四向连通，且 `corners` 边序
        // `[0(-x), 1(+z), 2(+x), 3(-z)]` 与 `spans[si].dirs[0..4]` 逐一对应；直接回填
        // 邻接多边形 id（`CompactNavMesh::shared_edge` 只查 `neighbours`，无需同顶点）。
        for (si, &pi) in span_to_poly.iter().enumerate() {
            if pi == NULL_POLY {
                continue;
            }
            for dir in 0..4 {
                if polygons[pi as usize].neighbours[dir] != NULL_POLY {
                    continue;
                }
                let ni = chf.spans[si].dirs[dir];
                if ni != u32::MAX {
                    let npi = span_to_poly[ni as usize];
                    if npi != NULL_POLY && npi != pi {
                        polygons[pi as usize].neighbours[dir] = npi;
                    }
                }
            }
        }
        (vertices, polygons)
    }

    /// Build polygon adjacency by detecting shared edges.
    fn build_adjacency(polygons: &mut [NavPolygon]) {
        // Map edge (min_idx, max_idx) -> (poly_index, edge_index).
        let mut edge_map: HashMap<(u16, u16), (u16, u8)> = HashMap::new();

        for pi in 0..polygons.len() {
            let n = polygons[pi].vertex_count as usize;
            for ei in 0..n {
                let v0 = polygons[pi].vertices[ei];
                let v1 = polygons[pi].vertices[(ei + 1) % n];
                let key = if v0 < v1 { (v0, v1) } else { (v1, v0) };

                if let Some(&(other_pi, other_ei)) = edge_map.get(&key) {
                    polygons[pi].neighbours[ei] = other_pi;
                    polygons[other_pi as usize].neighbours[other_ei as usize] = pi as u16;
                } else {
                    edge_map.insert(key, (pi as u16, ei as u8));
                }
            }
        }
    }

    /// Step 6: Build detail meshes (triangulate polygons with additional samples).
    fn build_detail_meshes(
        _vertices: &[Vec3],
        polygons: &[NavPolygon],
        config: &NavMeshConfig,
    ) -> Vec<DetailMesh> {
        let _ = config; // detail_sample_distance / detail_max_error used for refinement
        let mut details = Vec::with_capacity(polygons.len());

        for poly in polygons {
            let n = poly.vertex_count as usize;
            if n < 3 {
                details.push(DetailMesh::default());
                continue;
            }

            // Simple fan triangulation for the detail mesh.
            let mut triangles = Vec::with_capacity((n - 2) * 3);
            for i in 1..n - 1 {
                triangles.push(0);
                triangles.push(i as u16);
                triangles.push((i + 1) as u16);
            }

            details.push(DetailMesh {
                detail_verts: Vec::new(), // no extra detail vertices for simple triangulation
                triangles,
                tri_count: (n - 2) as u32,
            });
        }

        details
    }
}

// ---------------------------------------------------------------------------
// OffMeshLink
// ---------------------------------------------------------------------------

/// Type of off-mesh connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkType {
    /// Jump between navmesh islands.
    Jump,
    /// Instant teleport.
    Teleport,
    /// Door that can be opened/closed.
    Door,
    /// Ladder traversal.
    Ladder,
}

/// An off-mesh link connecting two otherwise disconnected navmesh regions.
#[derive(Debug, Clone)]
pub struct OffMeshLink {
    /// Start position in world space.
    pub start: Vec3,
    /// End position in world space.
    pub end: Vec3,
    /// Type of connection.
    pub link_type: LinkType,
    /// Whether agents can traverse in both directions.
    pub bidirectional: bool,
    /// Cost multiplier for this link (default 1.0).
    pub cost: f32,
    /// Polygon at the start side (set during navmesh build).
    pub start_poly: u16,
    /// Polygon at the end side (set during navmesh build).
    pub end_poly: u16,
}

// ---------------------------------------------------------------------------
// PathQueryConfig
// ---------------------------------------------------------------------------

/// Configuration for a pathfinding query.
#[derive(Debug, Clone)]
pub struct PathQueryConfig {
    /// Area types the agent is allowed to traverse.
    pub allowed_areas: HashSet<AreaType>,
    /// Per-area cost overrides (multiplied with `NavPolygon::effective_cost`).
    pub area_costs: HashMap<AreaType, f32>,
    /// Maximum number of polygons in the path corridor.
    pub max_path_length: u32,
    /// Whether to apply funnel smoothing.
    pub smooth_path: bool,
}

impl Default for PathQueryConfig {
    fn default() -> Self {
        let mut allowed = HashSet::new();
        allowed.insert(AreaType::Walkable);
        allowed.insert(AreaType::Road);
        allowed.insert(AreaType::Grass);
        allowed.insert(AreaType::Dirt);
        allowed.insert(AreaType::Water);

        Self {
            allowed_areas: allowed,
            area_costs: HashMap::new(),
            max_path_length: 256,
            smooth_path: true,
        }
    }
}

// ---------------------------------------------------------------------------
// PathResult
// ---------------------------------------------------------------------------

/// Result of a pathfinding query.
#[derive(Debug, Clone, Default)]
pub struct PathResult {
    /// Smoothed world-space path points.
    pub points: Vec<Vec3>,
    /// Polygon corridor (indices into `CompactNavMesh::polygons`).
    pub polygons: Vec<u16>,
    /// Total path length.
    pub length: f32,
    /// `true` if the destination was unreachable and the path ends at the
    /// closest reachable polygon.
    pub partial: bool,
}

// ---------------------------------------------------------------------------
// RaycastResult
// ---------------------------------------------------------------------------

/// Result of a walkability raycast against the navmesh.
#[derive(Debug, Clone)]
pub struct RaycastResult {
    /// Distance along the ray before hitting a non-walkable area. `f32::MAX` if clear.
    pub t: f32,
    /// Hit point in world space (if `t < f32::MAX`).
    pub hit_point: Option<Vec3>,
    /// Whether the entire ray is walkable.
    pub walkable: bool,
    /// Polygons traversed by the ray.
    pub path: Vec<u16>,
}

// ---------------------------------------------------------------------------
// A* node (internal)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct AStarNode {
    poly: u16,
    g: f32,
    f: f32,
}

impl PartialEq for AStarNode {
    fn eq(&self, other: &Self) -> bool {
        self.poly == other.poly
    }
}
impl Eq for AStarNode {}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse for min-heap.
        other
            .f
            .partial_cmp(&self.f)
            .unwrap_or(Ordering::Equal)
            .then_with(|| other.poly.cmp(&self.poly))
    }
}

// ---------------------------------------------------------------------------
// Pathfinder
// ---------------------------------------------------------------------------

/// High-level pathfinding queries on a `CompactNavMesh`.
pub struct Pathfinder;

impl Pathfinder {
    /// Find a path from `start` to `end` on the navmesh.
    ///
    /// Uses A* search on the polygon graph, then optionally applies
    /// funnel smoothing (string-pulling) to produce a short path.
    pub fn find_path(
        navmesh: &CompactNavMesh,
        start: Vec3,
        end: Vec3,
        config: &PathQueryConfig,
    ) -> PathResult {
        // Find nearest polygons.
        let (start_poly, start_pt) = Self::find_nearest_polygon(navmesh, start);
        let (end_poly, end_pt) = Self::find_nearest_polygon(navmesh, end);

        // Same polygon: direct path.
        if start_poly == end_poly {
            let dist = (end_pt - start_pt).length();
            return PathResult {
                points: vec![start_pt, end_pt],
                polygons: vec![start_poly],
                length: dist,
                partial: false,
            };
        }

        // A* search.
        let corridor = Self::astar_search(navmesh, start_poly, end_poly, config);

        if corridor.is_empty() {
            return PathResult {
                points: vec![start_pt],
                polygons: vec![start_poly],
                length: 0.0,
                partial: true,
            };
        }

        // Check if path reached the destination.
        let partial = *corridor.last().unwrap() != end_poly;

        // Build portal pairs from the corridor.
        // Each portal is (left, right) = the two vertices of the shared edge
        // between adjacent polygons, ordered consistently relative to travel direction.
        let mut portal_lefts = vec![start_pt];
        let mut portal_rights = vec![start_pt];

        for i in 0..corridor.len() - 1 {
            if let Some((pa, pb)) = navmesh.shared_edge(corridor[i], corridor[i + 1]) {
                // Determine orientation: the shared edge (pa, pb) should be
                // oriented so that looking from poly[i] toward poly[i+1],
                // the right vertex is on the right and left is on the left.
                let a_center = navmesh.polygon_center(corridor[i]);
                let b_center = navmesh.polygon_center(corridor[i + 1]);
                let edge = pb - pa;
                let travel = b_center - a_center;
                // Cross product in XZ: edge.x * travel.z - edge.z * travel.x
                let cross = edge.x * travel.z - edge.z * travel.x;
                if cross > 0.0 {
                    // Edge is CW relative to travel: right=pa, left=pb
                    portal_lefts.push(pb);
                    portal_rights.push(pa);
                } else {
                    portal_lefts.push(pa);
                    portal_rights.push(pb);
                }
            } else {
                // No shared edge found (shouldn't happen for valid corridor);
                // fall back to polygon center.
                let center = navmesh.polygon_center(corridor[i + 1]);
                portal_lefts.push(center);
                portal_rights.push(center);
            }
        }
        portal_lefts.push(if partial {
            navmesh.polygon_center(*corridor.last().unwrap())
        } else {
            end_pt
        });
        portal_rights.push(if partial {
            navmesh.polygon_center(*corridor.last().unwrap())
        } else {
            end_pt
        });

        // Funnel smoothing with proper left/right portal pairs.
        let points = if config.smooth_path && portal_lefts.len() >= 2 {
            Self::funnel_smooth(&portal_lefts, &portal_rights)
        } else {
            // Without smoothing, use polygon centers as waypoints.
            let mut pts = vec![start_pt];
            for i in 1..corridor.len() {
                pts.push(navmesh.polygon_center(corridor[i]));
            }
            if !partial {
                pts.push(end_pt);
            }
            pts
        };

        // Compute length.
        let length = points
            .windows(2)
            .map(|w| (w[1] - w[0]).length())
            .sum::<f32>();

        PathResult {
            points,
            polygons: corridor,
            length,
            partial,
        }
    }

    /// A* search on the polygon graph.
    fn astar_search(
        navmesh: &CompactNavMesh,
        start: u16,
        end: u16,
        config: &PathQueryConfig,
    ) -> Vec<u16> {
        let end_center = navmesh.polygon_center(end);

        let mut open = BinaryHeap::new();
        let mut g_scores: HashMap<u16, f32> = HashMap::new();
        let mut came_from: HashMap<u16, u16> = HashMap::new();
        let mut closed = HashSet::new();

        g_scores.insert(start, 0.0);
        let h = (navmesh.polygon_center(start) - end_center).length();
        open.push(AStarNode { poly: start, g: 0.0, f: h });

        while let Some(current) = open.pop() {
            if current.poly == end {
                // Reconstruct.
                let mut path = vec![end];
                let mut cur = end;
                while let Some(&prev) = came_from.get(&cur) {
                    path.push(prev);
                    cur = prev;
                }
                path.reverse();
                return path;
            }

            if closed.contains(&current.poly) {
                continue;
            }
            closed.insert(current.poly);

            let poly = &navmesh.polygons[current.poly as usize];

            for i in 0..poly.vertex_count as usize {
                let neighbour = poly.neighbours[i];
                if neighbour == NULL_POLY || closed.contains(&neighbour) {
                    continue;
                }

                let n_poly = &navmesh.polygons[neighbour as usize];

                // Check area permission.
                if !config.allowed_areas.contains(&n_poly.area_type) {
                    continue;
                }

                let cost = n_poly.effective_cost()
                    * config
                        .area_costs
                        .get(&n_poly.area_type)
                        .copied()
                        .unwrap_or(1.0);

                if cost.is_infinite() {
                    continue;
                }

                let edge_cost =
                    (navmesh.polygon_center(current.poly) - navmesh.polygon_center(neighbour)).length()
                        * cost;
                let tentative_g = current.g + edge_cost;

                let best_g = g_scores.get(&neighbour).copied().unwrap_or(f32::INFINITY);
                if tentative_g < best_g {
                    g_scores.insert(neighbour, tentative_g);
                    came_from.insert(neighbour, current.poly);
                    let h = (navmesh.polygon_center(neighbour) - end_center).length();
                    open.push(AStarNode {
                        poly: neighbour,
                        g: tentative_g,
                        f: tentative_g + h,
                    });

                    if config.max_path_length > 0 && open.len() > config.max_path_length as usize {
                        // Give up if search space is too large.
                        break;
                    }
                }
            }
        }

        // No path found. Return the best partial path to the closest visited polygon.
        if let Some((&best_poly, _)) = g_scores
            .iter()
            .min_by(|a, b| {
                let ha = (navmesh.polygon_center(*a.0) - end_center).length();
                let hb = (navmesh.polygon_center(*b.0) - end_center).length();
                (a.1 + ha)
                    .partial_cmp(&(b.1 + hb))
                    .unwrap_or(Ordering::Equal)
            })
        {
            let mut path = vec![best_poly];
            let mut cur = best_poly;
            while let Some(&prev) = came_from.get(&cur) {
                path.push(prev);
                cur = prev;
            }
            path.reverse();
            return path;
        }

        Vec::new()
    }

    /// Funnel algorithm (string-pulling) for path smoothing.
    ///
    /// Takes left and right portal vertex arrays (each of length N, where
    /// portal_lefts[0]==portal_rights[0] is the start position and
    /// portal_lefts[N-1]==portal_rights[N-1] is the end position).
    /// Returns a smoothed path that hugs navmesh edges tightly.
    ///
    /// Uses the standard string-pulling algorithm:
    /// 1. Start with apex at the start position
    /// 2. For each portal, try to narrow the funnel from both sides
    /// 3. If the funnel crosses itself, add the current apex point and restart
    fn funnel_smooth(portal_lefts: &[Vec3], portal_rights: &[Vec3]) -> Vec<Vec3> {
        let n = portal_lefts.len();
        if n <= 2 {
            return portal_lefts.to_vec();
        }

        let mut result = Vec::new();
        result.push(portal_lefts[0]); // start point

        let mut apex_idx = 0usize;
        let mut left_idx = 0usize;
        let mut right_idx = 0usize;
        let mut apex = portal_lefts[0];
        let mut portal_left = portal_lefts[0];
        let mut portal_right = portal_rights[0];

        let mut i = 1usize;
        while i < n {
            let new_left = portal_lefts[i];
            let new_right = portal_rights[i];

            // --- Update right side of funnel ---
            // new_right should be clockwise (right side) of current right bound.
            let rc = Self::cross_2d(portal_right - apex, new_right - apex);
            if rc <= 0.0 {
                if Self::vec_eq(apex, portal_right)
                    || Self::cross_2d(portal_left - apex, new_right - apex) > 0.0
                {
                    // Narrow the funnel on the right side.
                    portal_right = new_right;
                    right_idx = i;
                } else {
                    // Right crossed over left: the left vertex becomes new apex.
                    result.push(portal_left);
                    apex = portal_left;
                    apex_idx = left_idx;
                    portal_left = apex;
                    portal_right = apex;
                    left_idx = apex_idx;
                    right_idx = apex_idx;
                    // V380 修复：`while` 手写版漏掉 `for` 的 ++i 语义——`i = apex_idx`
                    // 会重新处理同一 portal 并无限 push（实测 48GiB 分配失败）。
                    i = apex_idx + 1;
                    continue;
                }
            }

            // --- Update left side of funnel ---
            // new_left should be counter-clockwise (left side) of current left bound.
            let lc = Self::cross_2d(portal_left - apex, new_left - apex);
            if lc >= 0.0 {
                if Self::vec_eq(apex, portal_left)
                    || Self::cross_2d(portal_right - apex, new_left - apex) < 0.0
                {
                    // Narrow the funnel on the left side.
                    portal_left = new_left;
                    left_idx = i;
                } else {
                    // Left crossed over right: the right vertex becomes new apex.
                    result.push(portal_right);
                    apex = portal_right;
                    apex_idx = right_idx;
                    portal_left = apex;
                    portal_right = apex;
                    left_idx = apex_idx;
                    right_idx = apex_idx;
                    // V380 修复：`while` 手写版漏掉 `for` 的 ++i 语义——`i = apex_idx`
                    // 会重新处理同一 portal 并无限 push（实测 48GiB 分配失败）。
                    i = apex_idx + 1;
                    continue;
                }
            }

            i += 1;
        }

        // Append the end point.
        let last = *portal_lefts.last().unwrap();
        if result.last().map_or(true, |l| !Self::vec_eq(*l, last)) {
            result.push(last);
        }

        result
    }

    ///2D cross product in the XZ plane: (a.x * b.z - a.z * b.x).
    /// Positive when b is counter-clockwise from a, negative when clockwise.
    fn cross_2d(a: Vec3, b: Vec3) -> f32 {
        a.x * b.z - a.z * b.x
    }

    fn vec_eq(a: Vec3, b: Vec3) -> bool {
        (a - b).length_squared() < 1e-6
    }

    /// Find the nearest polygon and closest point on it to `point`.
    ///
    /// V380 修复：先用**点包含测试**（`find_polygon`）——BV 树只做粗筛，候选
    /// 可能不含真正包含该点的多边形，导致起点/终点被映射到同一个远处多边形
    /// （寻路结果恒 `partial` 且 corridor 只有 1 个多边形）。包含测试未命中时
    /// 再对全表做最近边界搜索（多边形数在数千级，非热路径）。
    pub fn find_nearest_polygon(navmesh: &CompactNavMesh, point: Vec3) -> (u16, Vec3) {
        if navmesh.polygons.is_empty() {
            return (0, point);
        }
        if let Some(pi) = navmesh.find_polygon(point) {
            // 包含测试只看 XZ；返回值仍是**网格上的投影点**（`nearest_point`
            // 语义），不能原样回传带高度的输入点。
            return (pi, closest_point_on_polygon(navmesh, pi, point));
        }

        let mut best_poly = 0u16;
        let mut best_point = point;
        let mut best_dist = f32::MAX;

        for (i, poly) in navmesh.polygons.iter().enumerate() {
            if !poly.is_walkable() {
                continue;
            }
            let cp = closest_point_on_polygon(navmesh, i as u16, point);
            let d = (cp - point).length_squared();
            if d < best_dist {
                best_dist = d;
                best_poly = i as u16;
                best_point = cp;
            }
        }

        (best_poly, best_point)
    }

    /// Walkability raycast: test if a straight line from `start` to `end`
    /// is fully walkable on the navmesh surface.
    pub fn raycast(
        navmesh: &CompactNavMesh,
        start: Vec3,
        end: Vec3,
    ) -> RaycastResult {
        let (start_poly, _) = Self::find_nearest_polygon(navmesh, start);
        let (end_poly, _) = Self::find_nearest_polygon(navmesh, end);

        // Simple approach: check if each polygon along the line is walkable.
        let mut path = vec![start_poly];
        let mut current = start_poly;
        let mut walked = HashSet::new();
        walked.insert(current);

        let dir = end - start;
        let total_dist = dir.length();

        if total_dist < 0.001 {
            return RaycastResult {
                t: f32::MAX,
                hit_point: None,
                walkable: true,
                path: vec![start_poly],
            };
        }

        let _dir_norm = dir / total_dist;

        // Walk through polygons by following the direction.
        let mut t = 0.0f32;
        for _ in 0..1000 {
            // safety
            if current == end_poly {
                return RaycastResult {
                    t: f32::MAX,
                    hit_point: None,
                    walkable: true,
                    path,
                };
            }

            let poly = &navmesh.polygons[current as usize];
            if !poly.is_walkable() {
                let hit = start + dir * t;
                return RaycastResult {
                    t,
                    hit_point: Some(hit),
                    walkable: false,
                    path,
                };
            }

            // Find the next polygon by checking which neighbour the ray exits through.
            let mut best_next = NULL_POLY;
            let mut best_t = f32::MAX;

            for i in 0..poly.vertex_count as usize {
                let neighbour = poly.neighbours[i];
                if neighbour == NULL_POLY || walked.contains(&neighbour) {
                    continue;
                }

                // Approximate: use polygon centers to estimate crossing.
                let center = navmesh.polygon_center(current);
                let n_center = navmesh.polygon_center(neighbour);
                let to_n = n_center - center;
                let dot = to_n.dot(dir);
                if dot > 0.0 {
                    let seg_t = t + (n_center - start).length() / total_dist;
                    if seg_t < best_t {
                        best_t = seg_t;
                        best_next = neighbour;
                    }
                }
            }

            if best_next == NULL_POLY {
                // Dead end.
                return RaycastResult {
                    t,
                    hit_point: Some(start + dir * t),
                    walkable: false,
                    path,
                };
            }

            walked.insert(best_next);
            path.push(best_next);
            t = best_t.min(1.0);
            current = best_next;
        }

        RaycastResult {
            t: f32::MAX,
            hit_point: None,
            walkable: true,
            path,
        }
    }
}

// ---------------------------------------------------------------------------
// Helper functions (module-level)
// ---------------------------------------------------------------------------

/// Find the closest point on the navmesh surface to the given point.
pub fn closest_point_on_polygon(navmesh: &CompactNavMesh, poly_index: u16, point: Vec3) -> Vec3 {
    let poly = &navmesh.polygons[poly_index as usize];
    let n = poly.vertex_count as usize;
    if n == 0 {
        return point;
    }

    let mut closest = navmesh.vertices[poly.vertices[0] as usize];
    let mut best_dist = (closest - point).length_squared();

    // Check vertices.
    for i in 1..n {
        let v = navmesh.vertices[poly.vertices[i] as usize];
        let d = (v - point).length_squared();
        if d < best_dist {
            best_dist = d;
            closest = v;
        }
    }

    // Check edges.
    for i in 0..n {
        let a = navmesh.vertices[poly.vertices[i] as usize];
        let b = navmesh.vertices[poly.vertices[(i + 1) % n] as usize];
        let ep = closest_point_on_segment(point, a, b);
        let d = (ep - point).length_squared();
        if d < best_dist {
            best_dist = d;
            closest = ep;
        }
    }

    // If the point projects inside, take its XZ projection at polygon Y.
    // (Point-in-polygon test already done elsewhere; here we return boundary.)
    closest
}

/// Test if a point is walkable on the navmesh (on a walkable polygon, within radius).
pub fn is_walkable(navmesh: &CompactNavMesh, point: Vec3, radius: f32) -> bool {
    if navmesh.polygons.is_empty() {
        return false;
    }
    let (poly_idx, closest) = Pathfinder::find_nearest_polygon(navmesh, point);
    let dist = (closest - point).length();

    if dist > radius {
        return false;
    }

    let poly = &navmesh.polygons[poly_idx as usize];
    poly.is_walkable() && poly.area_type != AreaType::Blocked
}

/// Project a point onto the navmesh surface. Returns `None` if no polygon
/// is within `max_dist`.
pub fn project_point_to_navmesh(navmesh: &CompactNavMesh, point: Vec3) -> Option<Vec3> {
    let max_dist = 5.0;
    let (_poly_idx, closest) = Pathfinder::find_nearest_polygon(navmesh, point);
    let dist = (closest - point).length();
    if dist <= max_dist {
        Some(closest)
    } else {
        // Check if the point is inside any polygon vertically.
        let found = navmesh.find_polygon(point);
        found.map(|pi| {
            // Project to polygon plane (average Y of polygon vertices).
            let poly = &navmesh.polygons[pi as usize];
            let n = poly.vertex_count as usize;
            let avg_y: f32 = (0..n)
                .map(|i| navmesh.vertices[poly.vertices[i] as usize].y)
                .sum::<f32>()
                / n.max(1) as f32;
            Vec3::new(point.x, avg_y, point.z)
        })
    }
}

/// Closest point on a line segment AB to point P.
fn closest_point_on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    let ap = p - a;
    let ab_len_sq = ab.length_squared();
    if ab_len_sq < 1e-10 {
        return a;
    }
    let t = (ap.dot(ab) / ab_len_sq).clamp(0.0, 1.0);
    a + ab * t
}

// ---------------------------------------------------------------------------
// AgentState
// ---------------------------------------------------------------------------

/// State of a crowd agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AgentState {
    /// Standing still, no target.
    #[default]
    Idle,
    /// Actively moving toward target.
    Moving,
    /// Waiting (blocked by another agent or obstacle).
    Waiting,
    /// Invalid / failed path.
    Invalid,
}

// ---------------------------------------------------------------------------
// CrowdAgent
// ---------------------------------------------------------------------------

/// An individual agent in the crowd simulation.
#[derive(Debug, Clone)]
pub struct CrowdAgent {
    /// Current position in world space.
    pub position: Vec3,
    /// Current velocity.
    pub velocity: Vec3,
    /// Movement target (world position), if any.
    pub target: Option<Vec3>,
    /// Maximum movement speed (units/second).
    pub max_speed: f32,
    /// Agent collision radius.
    pub radius: f32,
    /// Current behavioural state.
    pub state: AgentState,
    /// Current path from the pathfinder.
    pub path: PathResult,
    /// Index into `path.points` for the current waypoint.
    pub waypoint_index: usize,
    /// Request a new path next update.
    pub needs_new_path: bool,
    /// Preferred velocity (before avoidance).
    pub desired_velocity: Vec3,
}

impl Default for CrowdAgent {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            target: None,
            max_speed: 3.5,
            radius: 0.5,
            state: AgentState::Idle,
            path: PathResult::default(),
            waypoint_index: 0,
            needs_new_path: false,
            desired_velocity: Vec3::ZERO,
        }
    }
}

// ---------------------------------------------------------------------------
// CrowdManager
// ---------------------------------------------------------------------------

/// Manages a set of crowd agents, updating paths and applying avoidance.
///
/// The avoidance uses a simplified ORCA-style velocity obstacle approach:
/// for each pair of nearby agents, the preferred velocity is adjusted to
/// avoid collision.
#[derive(Debug, Default)]
pub struct CrowdManager {
    /// All managed agents.
    pub agents: Vec<CrowdAgent>,
    /// NavMesh reference is set externally; the manager operates on `CompactNavMesh`.
    /// We store the pathfinder config here.
    pub path_config: PathQueryConfig,
}

impl CrowdManager {
    /// Create a new crowd manager with the given pathfinding config.
    pub fn new(path_config: PathQueryConfig) -> Self {
        Self {
            agents: Vec::new(),
            path_config,
        }
    }

    /// Add an agent and return its index.
    pub fn add_agent(&mut self, agent: CrowdAgent) -> usize {
        let idx = self.agents.len();
        self.agents.push(agent);
        idx
    }

    /// Remove an agent by index.
    pub fn remove_agent(&mut self, idx: usize) -> Option<CrowdAgent> {
        if idx < self.agents.len() {
            Some(self.agents.remove(idx))
        } else {
            None
        }
    }

    /// Set the target for an agent (triggers a path request).
    pub fn set_target(&mut self, agent_idx: usize, target: Vec3) {
        if let Some(agent) = self.agents.get_mut(agent_idx) {
            agent.target = Some(target);
            agent.needs_new_path = true;
            agent.state = AgentState::Moving;
        }
    }

    /// Main update tick: request paths, apply avoidance, move agents.
    pub fn update(&mut self, navmesh: &CompactNavMesh, dt: f32) {
        // Step 1: Compute paths for agents that need new ones.
        for agent in &mut self.agents {
            if !agent.needs_new_path {
                continue;
            }
            let Some(target) = agent.target else {
                continue;
            };
            agent.path = Pathfinder::find_path(navmesh, agent.position, target, &self.path_config);
            agent.waypoint_index = 0;
            agent.needs_new_path = false;

            if agent.path.partial {
                agent.state = AgentState::Waiting;
            }
        }

        // Step 2: Compute desired velocities.
        for agent in &mut self.agents {
            Self::compute_desired_velocity_single(agent);
        }

        // Step 3: Apply ORCA-style avoidance between all pairs.
        Self::apply_avoidance(&mut self.agents);

        // Step 4: Move agents.
        for agent in &mut self.agents {
            if agent.state == AgentState::Idle || agent.state == AgentState::Invalid {
                continue;
            }

            // Clamp velocity to max speed.
            let speed = agent.velocity.length();
            if speed > agent.max_speed {
                agent.velocity = agent.velocity / speed * agent.max_speed;
            }

            // Move.
            agent.position += agent.velocity * dt;

            // Check waypoint advancement.
            if agent.waypoint_index < agent.path.points.len() {
                let wp = agent.path.points[agent.waypoint_index];
                if (agent.position - wp).length() < agent.radius * 2.0 {
                    agent.waypoint_index += 1;
                    if agent.waypoint_index >= agent.path.points.len() {
                        agent.state = AgentState::Idle;
                        agent.velocity = Vec3::ZERO;
                    }
                }
            }
        }
    }

    /// Compute the desired velocity for a single agent toward its next waypoint.
    fn compute_desired_velocity_single(agent: &mut CrowdAgent) {
        if agent.state != AgentState::Moving && agent.state != AgentState::Waiting {
            agent.desired_velocity = Vec3::ZERO;
            return;
        }

        if agent.waypoint_index >= agent.path.points.len() {
            agent.desired_velocity = Vec3::ZERO;
            return;
        }

        let target = agent.path.points[agent.waypoint_index];
        let dir = target - agent.position;
        let dist = dir.length();

        if dist > 0.01 {
            agent.desired_velocity = dir / dist * agent.max_speed;
        } else {
            agent.desired_velocity = Vec3::ZERO;
        }
    }

    /// RVO (Reciprocal Velocity Obstacles) avoidance.
    ///
    /// For each agent, computes velocity obstacles from nearby agents and
    /// samples candidate velocities to find the one closest to the desired
    /// velocity that avoids all velocity obstacle half-planes.
    ///
    /// The RVO approach differs from basic repulsion:
    /// - Each agent pair generates a velocity obstacle cone
    /// - The cone is offset by the average of both agents' velocities (reciprocal)
    /// - Agents cooperatively split the avoidance responsibility
    /// - The optimal velocity is found by sampling and scoring candidates
    fn apply_avoidance(agents: &mut [CrowdAgent]) {
        let n = agents.len();
        let time_horizon = 4.0f32;

        for i in 0..n {
            let desired = agents[i].desired_velocity;
            let pos_i = agents[i].position;
            let vel_i = agents[i].velocity;
            let rad_i = agents[i].radius;
            let max_speed = agents[i].max_speed;

            // Skip agents that aren't moving.
            if agents[i].state != AgentState::Moving && agents[i].state != AgentState::Waiting {
                agents[i].velocity = desired;
                continue;
            }

            // Gather nearby agents for this agent.
            let mut neighbor_positions = Vec::new();
            let mut neighbor_velocities = Vec::new();
            let mut neighbor_radii = Vec::new();
            let search_radius = max_speed * time_horizon * 1.5;

            for j in 0..n {
                if i == j {
                    continue;
                }
                let dist = (agents[j].position - pos_i).length();
                let combined_radius = rad_i + agents[j].radius;
                if dist < search_radius + combined_radius {
                    neighbor_positions.push(agents[j].position);
                    neighbor_velocities.push(agents[j].velocity);
                    neighbor_radii.push(agents[j].radius);
                }
            }

            // If no neighbors, use the desired velocity directly.
            if neighbor_positions.is_empty() {
                agents[i].velocity = desired;
                continue;
            }

            // Sample candidate velocities and pick the best.
            let search_radius_vel = max_speed * 1.1;
            let samples = 12usize;
            let mut best_velocity = desired;
            let mut best_score = f32::INFINITY;
            let mut best_is_collision_free = false;

            for s in 0..samples {
                // Sample 1: the desired velocity itself.
                let candidate = if s == 0 {
                    desired
                } else {
                    // Spread samples evenly in a circle + a ring at half speed.
                    let angle = ((s - 1) as f32) * (2.0 * std::f32::consts::PI)
                        / (samples - 1) as f32;
                    let r = if s <= samples / 2 {
                        search_radius_vel
                    } else {
                        search_radius_vel * 0.5
                    };
                    Vec3::new(angle.cos() * r, 0.0, angle.sin() * r) + desired * 0.3
                };

                // Evaluate this candidate against all neighbor velocity obstacles.
                let mut has_vo_penetration = false;
                let mut total_penalty = 0.0f32;

                for k in 0..neighbor_positions.len() {
                    let nb_pos = neighbor_positions[k];
                    let nb_vel = neighbor_velocities[k];
                    let nb_rad = neighbor_radii[k];
                    let combined_radius = rad_i + nb_rad;
                    let rel_pos = nb_pos - pos_i;
                    let dist = rel_pos.length();

                    if dist < 0.001 {
                        has_vo_penetration = true;
                        total_penalty += 100.0;
                        continue;
                    }

                    // RVO: the velocity obstacle is offset by the average of
                    // both agents' current velocities (reciprocal responsibility).
                    let rvo_offset = (vel_i + nb_vel) * 0.5;
                    let w = candidate - rvo_offset;

                    // Vector from RVO center to the candidate velocity.
                    let w_rel = w - (rel_pos / time_horizon);
                    let w_len = w_rel.length();

                    // Signed distance from the VO half-plane boundary.
                    // Negative means inside the VO (penetration).
                    let side_dot = w_rel.dot(rel_pos / dist);
                    let pen_sq = w_len * w_len - side_dot * side_dot;
                    let pen = if pen_sq > 0.0 {
                        pen_sq.sqrt() - combined_radius / time_horizon
                    } else {
                        -combined_radius / time_horizon
                    };

                    if pen < 0.0 {
                        has_vo_penetration = true;
                        total_penalty -= pen; // accumulate positive penalty
                    }
                }

                // Prefer collision-free samples; among those, prefer closeness
                // to the desired velocity.
                let dist_to_desired = (candidate - desired).length_squared();

                let is_better = if !best_is_collision_free && !has_vo_penetration {
                    true // collision-free is always better than collision
                } else if best_is_collision_free && has_vo_penetration {
                    false
                } else if has_vo_penetration {
                    total_penalty < best_score
                } else {
                    dist_to_desired < best_score
                };

                if is_better {
                    best_velocity = candidate;
                    best_score = if has_vo_penetration {
                        total_penalty
                    } else {
                        dist_to_desired
                    };
                    best_is_collision_free = !has_vo_penetration;
                }
            }

            agents[i].velocity = best_velocity;
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_area_type_costs() {
        assert_eq!(AreaType::Walkable.base_cost(), 1.0);
        assert_eq!(AreaType::Road.base_cost(), 0.8);
        assert_eq!(AreaType::Grass.base_cost(), 1.2);
        assert_eq!(AreaType::Dirt.base_cost(), 1.5);
        assert_eq!(AreaType::Water.base_cost(), 2.0);
        assert!(AreaType::Blocked.base_cost().is_infinite());
    }

    #[test]
    fn test_area_type_tags() {
        assert_eq!(AreaType::Walkable.tag(), 0);
        assert_eq!(AreaType::Blocked.tag(), 1);
        assert_eq!(AreaType::from_tag(3), AreaType::Road);
        assert_eq!(AreaType::from_tag(99), AreaType::Custom(99));
        assert_eq!(AreaType::Custom(42).tag(), 42);
    }

    #[test]
    fn test_nav_polygon_creation() {
        let poly = NavPolygon::new(&[0, 1, 2, 3], AreaType::Walkable);
        assert_eq!(poly.vertex_count, 4);
        assert_eq!(poly.vertices[0], 0);
        assert_eq!(poly.vertices[3], 3);
        assert!(poly.is_walkable());
        assert!((poly.effective_cost() - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_nav_polygon_blocked() {
        let poly = NavPolygon::new(&[0, 1, 2], AreaType::Blocked);
        assert!(!poly.is_walkable());
        assert!(poly.effective_cost().is_infinite());
    }

    #[test]
    fn test_nav_polygon_custom_cost() {
        let mut poly = NavPolygon::new(&[0, 1, 2], AreaType::Grass);
        poly.cost = 3.5;
        assert!((poly.effective_cost() - 3.5).abs() < 0.01);
    }

    #[test]
    fn test_nav_polygon_max_vertices() {
        let poly = NavPolygon::new(&[0, 1, 2, 3, 4, 5, 6, 7], AreaType::Walkable);
        assert_eq!(poly.vertex_count, 6); // clamped to MAX
    }

    #[test]
    fn test_aabb_from_points() {
        let pts = vec![
            Vec3::new(-1.0, 0.0, -2.0),
            Vec3::new(3.0, 4.0, 1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let aabb = Aabb::from_points(&pts);
        assert!((aabb.min.x + 1.0).abs() < 0.01);
        assert!((aabb.max.x - 3.0).abs() < 0.01);
        assert!((aabb.min.z + 2.0).abs() < 0.01);
        assert!((aabb.max.z - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_aabb_merge() {
        let a = Aabb {
            min: Vec3::new(0.0, 0.0, 0.0),
            max: Vec3::new(1.0, 1.0, 1.0),
        };
        let b = Aabb {
            min: Vec3::new(-1.0, 0.5, -1.0),
            max: Vec3::new(2.0, 2.0, 2.0),
        };
        let merged = a.merge(&b);
        assert!((merged.min.x + 1.0).abs() < 0.01);
        assert!((merged.max.x - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_aabb_overlaps() {
        let a = Aabb {
            min: Vec3::new(0.0, 0.0, 0.0),
            max: Vec3::new(2.0, 2.0, 2.0),
        };
        let b = Aabb {
            min: Vec3::new(1.0, 1.0, 1.0),
            max: Vec3::new(3.0, 3.0, 3.0),
        };
        assert!(a.overlaps(&b));

        let c = Aabb {
            min: Vec3::new(5.0, 5.0, 5.0),
            max: Vec3::new(6.0, 6.0, 6.0),
        };
        assert!(!a.overlaps(&c));
    }

    #[test]
    fn test_aabb_contains_point() {
        let aabb = Aabb {
            min: Vec3::new(0.0, 0.0, 0.0),
            max: Vec3::new(10.0, 10.0, 10.0),
        };
        assert!(aabb.contains_point(Vec3::new(5.0, 5.0, 5.0)));
        assert!(!aabb.contains_point(Vec3::new(-1.0, 5.0, 5.0)));
    }

    #[test]
    fn test_bv_tree_empty() {
        let tree = BvTree::build(&[]);
        assert!(tree.nodes.is_empty());
        assert!(tree.query_aabb(&Aabb::default()).is_empty());
    }

    #[test]
    fn test_bv_tree_single() {
        let aabb = Aabb {
            min: Vec3::new(0.0, 0.0, 0.0),
            max: Vec3::new(1.0, 1.0, 1.0),
        };
        let tree = BvTree::build(&[(aabb, 0)]);
        assert_eq!(tree.nodes.len(), 1);

        let results = tree.query_aabb(&aabb);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0], 0);
    }

    #[test]
    fn test_bv_tree_query() {
        let items: Vec<(Aabb, u16)> = (0..10)
            .map(|i| {
                let x = i as f32 * 2.0;
                (
                    Aabb {
                        min: Vec3::new(x, 0.0, 0.0),
                        max: Vec3::new(x + 1.0, 1.0, 1.0),
                    },
                    i,
                )
            })
            .collect();

        let tree = BvTree::build(&items);

        // Query overlapping only item 3 (x=6..7).
        let query = Aabb {
            min: Vec3::new(6.5, 0.0, 0.0),
            max: Vec3::new(6.5, 1.0, 1.0),
        };
        let results = tree.query_aabb(&query);
        assert!(results.contains(&3), "expected poly 3 in results, got {:?}", results);
    }

    #[test]
    fn test_height_field_creation() {
        let origin = Vec3::new(-10.0, 0.0, -10.0);
        let size = Vec3::new(20.0, 10.0, 20.0);
        let hf = HeightField::new(origin, size, 0.5, 0.25);
        assert_eq!(hf.width, 40);
        assert_eq!(hf.depth, 40);
    }

    #[test]
    fn test_height_field_rasterize() {
        let origin = Vec3::new(-5.0, 0.0, -5.0);
        let size = Vec3::new(10.0, 5.0, 10.0);
        let mut hf = HeightField::new(origin, size, 1.0, 0.5);

        // A single triangle on the ground plane.
        hf.rasterize_triangle(
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(0.0, 0.0, 1.0),
            AreaType::Walkable,
        );

        // At least one cell should have a span.
        let has_span = hf.spans.iter().any(|s| s.is_some());
        assert!(has_span, "at least one span should be rasterized");
    }

    #[test]
    fn test_compact_height_field_from_hf() {
        let origin = Vec3::new(-5.0, 0.0, -5.0);
        let size = Vec3::new(10.0, 5.0, 10.0);
        let mut hf = HeightField::new(origin, size, 1.0, 0.5);
        hf.rasterize_triangle(
            Vec3::new(-2.0, 0.0, -2.0),
            Vec3::new(2.0, 0.0, -2.0),
            Vec3::new(0.0, 0.0, 2.0),
            AreaType::Walkable,
        );

        let chf = CompactHeightField::from_heightfield(&hf, 2.0, 0.9);
        assert!(!chf.spans.is_empty());
    }

    #[test]
    fn test_nav_mesh_builder_from_triangles() {
        let config = NavMeshConfig {
            cell_size: 0.5,
            cell_height: 0.5,
            ..Default::default()
        };

        // A large ground quad made of two triangles.
        let triangles = vec![
            (
                Vec3::new(-5.0, 0.0, -5.0),
                Vec3::new(5.0, 0.0, -5.0),
                Vec3::new(5.0, 0.0, 5.0),
                AreaType::Walkable,
            ),
            (
                Vec3::new(-5.0, 0.0, -5.0),
                Vec3::new(5.0, 0.0, 5.0),
                Vec3::new(-5.0, 0.0, 5.0),
                AreaType::Walkable,
            ),
        ];

        let navmesh = NavMeshBuilder::build_from_triangles(&triangles, &config);
        // With a simple ground plane the builder should produce at least some geometry.
        // (Exact polygon count depends on the contour tracing algorithm.)
        // We just verify it doesn't panic and produces reasonable structures.
        let _ = navmesh.vertices.len();
        let _ = navmesh.polygons.len();
    }

    #[test]
    fn test_config_defaults() {
        let config = NavMeshConfig::default();
        assert!((config.cell_size - 0.3).abs() < 0.01);
        assert!((config.cell_height - 0.2).abs() < 0.01);
        assert!((config.agent_radius - 0.6).abs() < 0.01);
        assert!((config.agent_height - 2.0).abs() < 0.01);
        assert!((config.agent_max_slope - 45.0).abs() < 0.01);
        assert!((config.agent_max_climb - 0.9).abs() < 0.01);
    }

    #[test]
    fn test_path_query_config_defaults() {
        let config = PathQueryConfig::default();
        assert!(config.allowed_areas.contains(&AreaType::Walkable));
        assert!(config.allowed_areas.contains(&AreaType::Road));
        assert!(!config.allowed_areas.contains(&AreaType::Blocked));
        assert!(config.smooth_path);
    }

    #[test]
    fn test_point_in_polygon() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 4.0),
            Vec3::new(0.0, 0.0, 4.0),
        ];

        let mut navmesh = CompactNavMesh::default();
        navmesh.vertices = vertices;
        let poly = NavPolygon::new(&[0, 1, 2, 3], AreaType::Walkable);
        navmesh.polygons.push(poly);
        navmesh.bv_tree = BvTree::build(&[(
            Aabb {
                min: Vec3::new(0.0, -1.0, 0.0),
                max: Vec3::new(4.0, 1.0, 4.0),
            },
            0,
        )]);

        assert!(navmesh.find_polygon(Vec3::new(2.0, 0.0, 2.0)).is_some());
        assert!(navmesh.find_polygon(Vec3::new(5.0, 0.0, 5.0)).is_none());
    }

    #[test]
    fn test_polygon_center() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(0.0, 0.0, 2.0),
        ];

        let mut navmesh = CompactNavMesh::default();
        navmesh.vertices = vertices;
        navmesh.polygons.push(NavPolygon::new(&[0, 1, 2, 3], AreaType::Walkable));

        let center = navmesh.polygon_center(0);
        assert!((center.x - 1.0).abs() < 0.01);
        assert!((center.z - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_closest_point_on_segment() {
        let p = Vec3::new(5.0, 0.0, 0.5);
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(10.0, 0.0, 0.0);
        let cp = closest_point_on_segment(p, a, b);
        assert!((cp.x - 5.0).abs() < 0.01);
        assert!((cp.z - 0.0).abs() < 0.01);
    }

    #[test]
    fn test_closest_point_on_segment_clamp() {
        let p = Vec3::new(15.0, 0.0, 0.0);
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(10.0, 0.0, 0.0);
        let cp = closest_point_on_segment(p, a, b);
        assert!((cp.x - 10.0).abs() < 0.01);
    }

    #[test]
    fn test_detail_mesh_default() {
        let dm = DetailMesh::default();
        assert!(dm.detail_verts.is_empty());
        assert!(dm.triangles.is_empty());
        assert_eq!(dm.tri_count, 0);
    }

    #[test]
    fn test_off_mesh_link() {
        let link = OffMeshLink {
            start: Vec3::new(0.0, 0.0, 0.0),
            end: Vec3::new(3.0, 2.0, 0.0),
            link_type: LinkType::Jump,
            bidirectional: true,
            cost: 1.5,
            start_poly: 0,
            end_poly: 1,
        };
        assert_eq!(link.link_type, LinkType::Jump);
        assert!(link.bidirectional);
    }

    #[test]
    fn test_agent_state_default() {
        let state = AgentState::default();
        assert_eq!(state, AgentState::Idle);
    }

    #[test]
    fn test_crowd_agent_default() {
        let agent = CrowdAgent::default();
        assert_eq!(agent.position, Vec3::ZERO);
        assert_eq!(agent.state, AgentState::Idle);
        assert!((agent.max_speed - 3.5).abs() < 0.01);
    }

    #[test]
    fn test_crowd_manager_add_remove() {
        let mut manager = CrowdManager::new(PathQueryConfig::default());
        let idx = manager.add_agent(CrowdAgent::default());
        assert_eq!(idx, 0);
        assert_eq!(manager.agents.len(), 1);

        let removed = manager.remove_agent(0);
        assert!(removed.is_some());
        assert_eq!(manager.agents.len(), 0);
    }

    #[test]
    fn test_crowd_manager_set_target() {
        let mut manager = CrowdManager::new(PathQueryConfig::default());
        manager.add_agent(CrowdAgent::default());
        manager.set_target(0, Vec3::new(10.0, 0.0, 10.0));
        assert!(manager.agents[0].target.is_some());
        assert!(manager.agents[0].needs_new_path);
        assert_eq!(manager.agents[0].state, AgentState::Moving);
    }

    #[test]
    fn test_crowd_manager_update_idle_agents() {
        let mut manager = CrowdManager::new(PathQueryConfig::default());
        manager.add_agent(CrowdAgent::default());
        let navmesh = CompactNavMesh::default();
        // Should not panic even with no navmesh.
        manager.update(&navmesh, 0.016);
        assert_eq!(manager.agents[0].state, AgentState::Idle);
    }

    #[test]
    fn test_path_result_default() {
        let pr = PathResult::default();
        assert!(pr.points.is_empty());
        assert!(pr.polygons.is_empty());
        assert!((pr.length).abs() < 0.01);
        assert!(!pr.partial);
    }

    #[test]
    fn test_raycast_result_walkable() {
        let navmesh = CompactNavMesh::default();
        let result = Pathfinder::raycast(&navmesh, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0));
        // With empty navmesh, find_nearest returns (0, point), and same poly means walkable.
        // Actually it will return empty since there are no polygons.
        // The test just verifies no panic.
        let _ = result.walkable;
    }

    #[test]
    fn test_is_walkable_empty_mesh() {
        let navmesh = CompactNavMesh::default();
        // Should not panic; returns false since no polygons.
        let _ = is_walkable(&navmesh, Vec3::ZERO, 1.0);
    }

    #[test]
    fn test_project_point_empty_mesh() {
        let navmesh = CompactNavMesh::default();
        let result = project_point_to_navmesh(&navmesh, Vec3::ZERO);
        // No polygons -> None or Some depending on find_nearest_polygon behaviour.
        let _ = result;
    }

    #[test]
    fn test_link_type_variants() {
        assert_ne!(LinkType::Jump, LinkType::Teleport);
        assert_ne!(LinkType::Door, LinkType::Ladder);
    }

    #[test]
    fn test_shared_edge() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 1.0),
        ];

        let mut navmesh = CompactNavMesh::default();
        navmesh.vertices = vertices;
        let mut poly_a = NavPolygon::new(&[0, 1, 2, 3], AreaType::Walkable);
        let mut poly_b = NavPolygon::new(&[1, 4, 5, 2], AreaType::Walkable);

        // Manually set adjacency.
        poly_a.neighbours[1] = 1; // edge (1,2) has neighbour poly 1
        poly_b.neighbours[3] = 0; // edge (2,1) has neighbour poly 0

        navmesh.polygons.push(poly_a);
        navmesh.polygons.push(poly_b);

        let edge = navmesh.shared_edge(0, 1);
        assert!(edge.is_some());
        let (v0, v1) = edge.unwrap();
        // Should be edge (1,2) i.e., vertices[1] and vertices[2].
        assert!((v0.x - 1.0).abs() < 0.01);
        assert!((v1.x - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_build_adjacency() {
        let _vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 1.0),
        ];

        let mut polygons = vec![
            NavPolygon::new(&[0, 1, 2, 3], AreaType::Walkable),
            NavPolygon::new(&[1, 4, 5, 2], AreaType::Walkable),
        ];

        NavMeshBuilder::build_adjacency(&mut polygons);

        // Edge (1,2) should connect poly 0 to poly 1.
        assert_eq!(polygons[0].neighbours[1], 1);
        // Edge (2,5) reversed = (5,2) or (2,5) -- poly1's edge 3 is (2,1) which maps to poly 0.
    }

    #[test]
    fn test_crowd_avoidance_basic() {
        let mut agents = vec![
            CrowdAgent {
                position: Vec3::new(0.0, 0.0, 0.0),
                velocity: Vec3::new(1.0, 0.0, 0.0),
                desired_velocity: Vec3::new(1.0, 0.0, 0.0),
                radius: 0.5,
                max_speed: 3.5,
                state: AgentState::Moving,
                ..Default::default()
            },
            CrowdAgent {
                position: Vec3::new(1.0, 0.0, 0.0),
                velocity: Vec3::new(-1.0, 0.0, 0.0),
                desired_velocity: Vec3::new(-1.0, 0.0, 0.0),
                radius: 0.5,
                max_speed: 3.5,
                state: AgentState::Moving,
                ..Default::default()
            },
        ];

        CrowdManager::apply_avoidance(&mut agents);

        // After avoidance, agents should have adjusted velocities.
        assert!(agents[0].velocity != Vec3::new(1.0, 0.0, 0.0)
            || agents[1].velocity != Vec3::new(-1.0, 0.0, 0.0));
    }

    /// V380：简单地板的 bake 必须产出可行走多边形**且可寻路**。
    ///
    /// 此前 `test_nav_mesh_builder_from_triangles` 只断言"不 panic"，掩盖了
    /// 零多边形缺陷（水平面零高 span → 邻接恒假 → 全被 region_min_size 拒）。
    #[test]
    fn v380_floor_bake_produces_pathfindable_polygons() {
        let config = NavMeshConfig {
            cell_size: 0.5,
            cell_height: 0.5,
            ..Default::default()
        };
        let triangles = vec![
            (
                Vec3::new(-10.0, 0.0, -10.0),
                Vec3::new(10.0, 0.0, -10.0),
                Vec3::new(10.0, 0.0, 10.0),
                AreaType::Walkable,
            ),
            (
                Vec3::new(-10.0, 0.0, -10.0),
                Vec3::new(10.0, 0.0, 10.0),
                Vec3::new(-10.0, 0.0, 10.0),
                AreaType::Walkable,
            ),
        ];

        let navmesh = NavMeshBuilder::build_from_triangles(&triangles, &config);
        assert!(
            !navmesh.polygons.is_empty(),
            "地板 bake 必须产出多边形（实际 vertices={} polygons={}）",
            navmesh.vertices.len(),
            navmesh.polygons.len()
        );

        let path = Pathfinder::find_path(
            &navmesh,
            Vec3::new(-8.0, 0.0, -8.0),
            Vec3::new(8.0, 0.0, 8.0),
            &PathQueryConfig::default(),
        );
        assert!(!path.partial, "同岛对角应可达：{path:?}");
        assert!(path.length > 15.0, "对角路径长度应 > 15（实际 {}）", path.length);
        assert!(path.points.len() >= 2);
    }

    /// V705（UNI-15）：起伏缓坡地形（跨多体素高程差）bake 后必须完整覆盖且 A* 真正连通。
    ///
    /// 此前两重缺陷叠加：①轮廓追踪在起伏地形上吐出少数凹环跳过 `build_grid_polygons`；
    /// ②`build_grid_polygons` 仅靠同 `(x, y_min, z)` 顶点键连边，缓坡差 1 体素即断连。
    #[test]
    fn v705_sloped_terrain_bake_is_pathfindable() {
        let n = 25usize;
        let spacing = 1.5f32;
        let half = (n - 1) as f32 * spacing * 0.5;
        let height_at = |x: f32, z: f32| -> f32 {
            // 缓坡：最大坡度远低于 45°，整体高差 ~6m（跨 30 个默认 cell_height）。
            0.18 * (x + half) + 0.8 * (z * 0.15).sin()
        };
        let mut tris = Vec::new();
        for iz in 0..n - 1 {
            for ix in 0..n - 1 {
                let x0 = ix as f32 * spacing - half;
                let x1 = x0 + spacing;
                let z0 = iz as f32 * spacing - half;
                let z1 = z0 + spacing;
                let p00 = Vec3::new(x0, height_at(x0, z0), z0);
                let p10 = Vec3::new(x1, height_at(x1, z0), z0);
                let p11 = Vec3::new(x1, height_at(x1, z1), z1);
                let p01 = Vec3::new(x0, height_at(x0, z1), z1);
                tris.push((p00, p10, p11, AreaType::Walkable));
                tris.push((p00, p11, p01, AreaType::Walkable));
            }
        }
        let cfg = NavMeshConfig {
            cell_size: 0.6,
            cell_height: 0.2,
            ..Default::default()
        };
        let navmesh = NavMeshBuilder::build_from_triangles(&tris, &cfg);
        assert!(
            navmesh.polygons.len() >= 1000,
            "缓坡地形应完整覆盖（实际 polygons={}）",
            navmesh.polygons.len()
        );
        let start = Vec3::new(-14.0, height_at(-14.0, -10.0), -10.0);
        let end = Vec3::new(14.0, height_at(14.0, 10.0), 10.0);
        let path = Pathfinder::find_path(&navmesh, start, end, &PathQueryConfig::default());
        assert!(!path.partial, "缓坡两端必须在 NavMesh 上真连通：{path:?}");
        assert!(path.length > 28.0, "跨坡路径长度应 > 28m（实际 {}）", path.length);
        assert!(path.points.len() >= 2);
    }
}
