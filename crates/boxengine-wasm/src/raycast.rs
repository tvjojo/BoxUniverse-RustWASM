//! Scene ray picking for the compatibility layer (P1-E4).
//!
//! The JS `Raycaster` sends a world-space ray and gets back the nearest mesh
//! hit. Picking runs entirely in Rust: a bounding-volume hierarchy is built
//! over the current scene objects, and only leaves whose AABB the ray crosses
//! are tested triangle-by-triangle. Keeping this here means the JS side never
//! needs geometry access or a second copy of the scene.
//!
//! The BVH is rebuilt per query. Clicks are rare compared to frames, and this
//! keeps stale transforms out of the acceleration structure without extra
//! invalidation bookkeeping. A 1k-object scene builds in well under a
//! millisecond.

use std::sync::OnceLock;

use glam::{Mat4, Vec3};

use crate::geometry::local_bounds;
use crate::webgl2::{Aabb, MeshData, SceneMesh};

/// Maximum objects in a BVH leaf.
const LEAF_SIZE: usize = 4;
/// Safety stop for pathological hierarchies.
const MAX_DEPTH: u32 = 48;

/// A world-space ray. `direction` must be normalised.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
    pub min_distance: f32,
    pub max_distance: f32,
}

/// One drawable object considered by the picker.
///
/// The lifetime carries the CPU copy of uploaded geometry (P2-A3); built-in
/// primitives use the static per-mesh data instead.
#[derive(Debug, Clone)]
pub(crate) struct PickObject<'a> {
    pub name: String,
    pub mesh: SceneMesh,
    /// CPU geometry for custom slots; `None` for the seven primitives.
    pub data: Option<&'a MeshData>,
    pub model: Mat4,
    pub aabb: Aabb,
}

/// Nearest hit returned by [`SceneBvh::raycast`].
#[derive(Debug, Clone)]
pub(crate) struct PickHit {
    pub name: String,
    pub distance: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub face: u32,
}

#[derive(Debug, Clone, Copy)]
struct BvhNode {
    min: Vec3,
    max: Vec3,
    /// `u32::MAX` for a leaf.
    left: u32,
    right: u32,
    /// Range in `SceneBvh::order` for leaves.
    start: u32,
    count: u32,
}

/// Bounding-volume hierarchy over scene objects.
pub(crate) struct SceneBvh<'a> {
    objects: Vec<PickObject<'a>>,
    order: Vec<usize>,
    nodes: Vec<BvhNode>,
}

impl<'a> SceneBvh<'a> {
    /// Build a hierarchy over `objects`. Empty input yields an empty tree.
    pub(crate) fn build(objects: Vec<PickObject<'a>>) -> Self {
        let len = objects.len();
        // A stable slot order makes the tree deterministic for equal centroids.
        let mut bvh = Self {
            objects,
            order: (0..len).collect(),
            nodes: Vec::new(),
        };
        if len > 0 {
            let mut order = std::mem::take(&mut bvh.order);
            let total = order.len();
            bvh.build_node(&mut order, 0, total, 0);
            bvh.order = order;
        }
        bvh
    }

    fn build_node(&mut self, order: &mut [usize], start: usize, len: usize, depth: u32) -> u32 {
        let node_index = self.nodes.len() as u32;
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for &object in &order[start..start + len] {
            let bounds = &self.objects[object].aabb;
            min = min.min(bounds.min);
            max = max.max(bounds.max);
        }
        self.nodes.push(BvhNode {
            min,
            max,
            left: u32::MAX,
            right: u32::MAX,
            start: start as u32,
            count: len as u32,
        });

        if len <= LEAF_SIZE || depth >= MAX_DEPTH {
            return node_index;
        }

        // Split along the longest centroid axis, median by sort. This is the
        // classic cheap BVH build; it beats a fixed axis on long scenes and
        // does not need SAH for click-frequency queries.
        let mut centroid_min = Vec3::splat(f32::INFINITY);
        let mut centroid_max = Vec3::splat(f32::NEG_INFINITY);
        for &object in &order[start..start + len] {
            let centroid = self.objects[object].aabb.center();
            centroid_min = centroid_min.min(centroid);
            centroid_max = centroid_max.max(centroid);
        }
        let extent = centroid_max - centroid_min;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };

        let slice = &mut order[start..start + len];
        slice.sort_by(|a, b| {
            let ca = self.objects[*a].aabb.center()[axis];
            let cb = self.objects[*b].aabb.center()[axis];
            ca.total_cmp(&cb)
        });

        let mid = len / 2;
        let left = self.build_node(order, start, mid, depth + 1);
        let right = self.build_node(order, start + mid, len - mid, depth + 1);
        let node = &mut self.nodes[node_index as usize];
        node.left = left;
        node.right = right;
        node.count = 0;
        node_index
    }

    /// Nearest hit along `ray`, or `None`.
    pub(crate) fn raycast(&self, ray: &Ray) -> Option<PickHit> {
        if self.nodes.is_empty() {
            return None;
        }

        let mut best: Option<PickHit> = None;
        let mut stack: Vec<u32> = Vec::with_capacity(32);
        stack.push(0);

        while let Some(index) = stack.pop() {
            let node = &self.nodes[index as usize];
            let bounds = Aabb {
                min: node.min,
                max: node.max,
            };
            let limit = best.as_ref().map_or(ray.max_distance, |hit| hit.distance);
            let Some((t_min, _)) = bounds.ray_intersection(ray.origin, ray.direction) else {
                continue;
            };
            if t_min > limit {
                continue;
            }

            if node.left == u32::MAX {
                let begin = node.start as usize;
                let end = begin + node.count as usize;
                for &object_index in &self.order[begin..end] {
                    let object = &self.objects[object_index];
                    if let Some(mut hit) = intersect_object(object, ray) {
                        if best.as_ref().map_or(true, |current| hit.distance < current.distance) {
                            hit.name = object.name.clone();
                            best = Some(hit);
                        }
                    }
                }
            } else {
                stack.push(node.right);
                stack.push(node.left);
            }
        }

        best
    }
}

/// Static mesh data cache: scene primitives never change, so the triangles and
/// local bounds are shared by every instance.
fn mesh_data(mesh: SceneMesh) -> &'static MeshData {
    static DATA: OnceLock<[MeshData; 7]> = OnceLock::new();
    &DATA.get_or_init(|| SceneMesh::ALL.map(SceneMesh::mesh_data))[mesh.slot()]
}

fn mesh_bounds(mesh: SceneMesh) -> Aabb {
    static BOUNDS: OnceLock<[Aabb; 7]> = OnceLock::new();
    BOUNDS.get_or_init(|| SceneMesh::ALL.map(|mesh| local_bounds(mesh_data(mesh))))[mesh.slot()]
}

/// Ray-triangle test against one instance (Möller–Trumbore).
fn intersect_object<'a>(object: &PickObject<'a>, ray: &Ray) -> Option<PickHit> {
    let inverse = object.model.inverse();
    if !inverse.is_finite() {
        return None;
    }

    let origin = inverse.transform_point3(ray.origin);
    // Do **not** normalise: leaving the direction in the same parameter space
    // means the `t` returned by the triangle test is already a world distance.
    let direction = inverse.transform_vector3(ray.direction);
    if direction.length_squared() < 1e-20 {
        return None;
    }

    // Uploaded geometry brings its own CPU copy; primitives share the static
    // per-mesh data.
    let mesh: &'a MeshData = object.data.unwrap_or_else(|| mesh_data(object.mesh));
    let normal_matrix = object.model.inverse().transpose();
    let mut nearest: Option<(f32, Vec3, u32)> = None;

    for (face, triangle) in mesh.indices.chunks_exact(3).enumerate() {
        let vertex = |index: u32| -> Vec3 {
            let offset = index as usize * mesh.stride;
            Vec3::new(
                mesh.vertices[offset],
                mesh.vertices[offset + 1],
                mesh.vertices[offset + 2],
            )
        };
        let v0 = vertex(triangle[0]);
        let v1 = vertex(triangle[1]);
        let v2 = vertex(triangle[2]);

        let edge1 = v1 - v0;
        let edge2 = v2 - v0;
        let pvec = direction.cross(edge2);
        let determinant = edge1.dot(pvec);
        // Double-sided picking: a material may render both faces, and clicking
        // the back of a plane is useful in editors.
        if determinant.abs() < 1e-9 {
            continue;
        }
        let inv_det = 1.0 / determinant;
        let tvec = origin - v0;
        let u = tvec.dot(pvec) * inv_det;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let qvec = tvec.cross(edge1);
        let v = direction.dot(qvec) * inv_det;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let distance = edge2.dot(qvec) * inv_det;
        if distance < ray.min_distance || distance > ray.max_distance {
            continue;
        }
        if nearest.map_or(true, |(current, _, _)| distance < current) {
            let normal = edge1.cross(edge2);
            if normal.length_squared() < 1e-20 {
                continue;
            }
            nearest = Some((
                distance,
                normal_matrix.transform_vector3(normal).normalize(),
                face as u32,
            ));
        }
    }

    let (distance, normal, face) = nearest?;
    Some(PickHit {
        name: String::new(),
        distance,
        point: ray.origin + ray.direction * distance,
        normal,
        face,
    })
}

/// World AABB of one instance, used when the picker builds its BVH.
pub(crate) fn instance_bounds(mesh: SceneMesh, model: &Mat4) -> Aabb {
    debug_assert!(!mesh.is_custom(), "use data_bounds for uploaded geometry");
    mesh_bounds(mesh).transformed(model)
}

/// World AABB for uploaded geometry (its own local bounds, P2-A3).
pub(crate) fn data_bounds(data: &MeshData, model: &Mat4) -> Aabb {
    local_bounds(data).transformed(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    fn cube(name: &str, position: Vec3, scale: Vec3, rotation: Quat) -> PickObject<'static> {
        let model = Mat4::from_scale_rotation_translation(scale, rotation, position);
        PickObject {
            name: name.to_string(),
            mesh: SceneMesh::Cube,
            data: None,
            model,
            aabb: instance_bounds(SceneMesh::Cube, &model),
        }
    }

    fn ray_towards_z(distance: f32) -> Ray {
        Ray {
            origin: Vec3::new(0.0, 0.0, 5.0),
            direction: Vec3::NEG_Z,
            min_distance: 0.0,
            max_distance: distance,
        }
    }

    #[test]
    fn ray_hits_a_cube_at_the_expected_distance() {
        let bvh = SceneBvh::build(vec![cube("box", Vec3::ZERO, Vec3::ONE, Quat::IDENTITY)]);
        let hit = bvh.raycast(&ray_towards_z(100.0)).expect("hit");
        assert_eq!(hit.name, "box");
        assert!((hit.distance - 4.5).abs() < 1e-4, "distance {}", hit.distance);
        assert!((hit.point.z - 0.5).abs() < 1e-4, "point {:?}", hit.point);
        assert!((hit.normal.z - 1.0).abs() < 1e-4, "normal {:?}", hit.normal);
    }

    #[test]
    fn aabb_intersection_and_misses() {
        let bounds = Aabb {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(1.0, 1.0, 1.0),
        };
        let hit = bounds
            .ray_intersection(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z)
            .expect("hit");
        assert!((hit.0 - 4.0).abs() < 1e-5);

        // Parallel to the slab and outside it.
        assert!(bounds
            .ray_intersection(Vec3::new(5.0, 5.0, 5.0), Vec3::NEG_Z)
            .is_none());
        // Pointing away.
        assert!(bounds
            .ray_intersection(Vec3::new(0.0, 0.0, 5.0), Vec3::Z)
            .is_none());
    }

    #[test]
    fn transformed_cubes_are_picked_in_world_space() {
        let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let bvh = SceneBvh::build(vec![cube(
            "moved",
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::splat(2.0),
            rotation,
        )]);
        let ray = Ray {
            origin: Vec3::new(2.0, 0.0, 5.0),
            direction: Vec3::NEG_Z,
            min_distance: 0.0,
            max_distance: 100.0,
        };
        let hit = bvh.raycast(&ray).expect("hit");
        assert_eq!(hit.name, "moved");
        // Rotated 45° about Y, half-extent along Z is sqrt(2).
        assert!(
            (hit.distance - (5.0 - 2f32.sqrt())).abs() < 1e-3,
            "distance {}",
            hit.distance
        );
    }

    #[test]
    fn nearest_of_several_objects_wins() {
        let bvh = SceneBvh::build(vec![
            cube("far", Vec3::new(0.0, 0.0, -2.0), Vec3::ONE, Quat::IDENTITY),
            cube("near", Vec3::new(0.0, 0.0, 1.0), Vec3::ONE, Quat::IDENTITY),
            cube("off_axis", Vec3::new(4.0, 0.0, 1.0), Vec3::ONE, Quat::IDENTITY),
        ]);
        let hit = bvh.raycast(&ray_towards_z(100.0)).expect("hit");
        assert_eq!(hit.name, "near");
        assert!(hit.distance < 4.5, "distance {}", hit.distance);
    }

    #[test]
    fn min_and_max_distance_clip_hits() {
        let bvh = SceneBvh::build(vec![cube("box", Vec3::ZERO, Vec3::ONE, Quat::IDENTITY)]);

        let mut ray = ray_towards_z(100.0);
        ray.max_distance = 4.0;
        assert!(bvh.raycast(&ray).is_none(), "hit beyond max_distance");

        let mut ray = ray_towards_z(100.0);
        ray.min_distance = 4.6;
        ray.max_distance = 5.0;
        assert!(bvh.raycast(&ray).is_none(), "front face is before min_distance");

        // Double-sided picking: the back face (5.5) is still inside the window.
        let mut ray = ray_towards_z(100.0);
        ray.min_distance = 4.6;
        ray.max_distance = 6.0;
        assert!(bvh.raycast(&ray).is_some(), "back face inside the window");
    }

    #[test]
    fn bvh_matches_brute_force_for_a_grid() {
        let mut objects = Vec::new();
        for x in -4..=4 {
            for z in -4..=4 {
                objects.push(cube(
                    &format!("c_{x}_{z}"),
                    Vec3::new(x as f32 * 1.4, 0.0, z as f32 * 1.4),
                    Vec3::splat(0.9),
                    Quat::IDENTITY,
                ));
            }
        }
        let bvh = SceneBvh::build(objects.clone());

        // Deterministic pseudo-random rays aimed at the grid.
        let mut state = 0x1234_5678u32;
        let mut next = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 8) as f32 / 16_777_216.0
        };

        for _ in 0..64 {
            let origin = Vec3::new((next() - 0.5) * 12.0, 8.0, (next() - 0.5) * 12.0);
            let target = Vec3::new((next() - 0.5) * 12.0, 0.0, (next() - 0.5) * 12.0);
            let direction = (target - origin).normalize();
            let ray = Ray {
                origin,
                direction,
                min_distance: 0.0,
                max_distance: 100.0,
            };

            let fast = bvh.raycast(&ray);
            let slow = objects
                .iter()
                .filter_map(|object| intersect_object(object, &ray))
                .min_by(|a, b| a.distance.total_cmp(&b.distance));

            match (fast, slow) {
                (None, None) => {}
                (Some(fast), Some(slow)) => {
                    assert!(
                        (fast.distance - slow.distance).abs() < 1e-3,
                        "BVH {} vs brute force {}",
                        fast.distance,
                        slow.distance
                    );
                }
                (fast, slow) => panic!("BVH/brute-force mismatch: {fast:?} vs {slow:?}"),
            }
        }
    }

    #[test]
    fn empty_scene_returns_no_hit() {
        let bvh = SceneBvh::build(Vec::new());
        assert!(bvh.raycast(&ray_towards_z(100.0)).is_none());
    }
}
