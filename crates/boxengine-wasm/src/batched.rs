//! CPU-side bookkeeping and geometry merging for `BatchedMesh` (P3-3).
//!
//! A batch collects multiple source geometries (built-in primitives or
//! uploaded meshes) plus one transform per instance. [`merge_visible`]
//! bakes every visible instance into a single interleaved
//! `pos(3) + normal(3) + uv(2)` mesh, so the whole batch is drawn by the
//! regular scene path as **one** draw call. Like three.js `BatchedMesh` this
//! trades static transforms for draw-call count: changing an instance marks
//! the batch dirty and the next [`merge_visible`] re-bakes the merged buffer.
//!
//! Invariants:
//!
//! * every instance references an existing geometry id
//! * instance matrices are finite column-major `mat4` values
//! * `instances.len() <= MAX_BATCH_INSTANCES`
//! * `built` is only set after the merged mesh was uploaded successfully

use glam::{Mat3, Mat4, Vec3};

use crate::webgl2::{Aabb, MeshData};

/// Hard ceiling for instances in one batch (bounds the re-bake cost).
pub(crate) const MAX_BATCH_INSTANCES: usize = 100_000;

/// One source geometry registered in a batch.
pub(crate) struct BatchedGeometry {
    /// Primitive or uploaded mesh name, kept for diagnostics.
    #[allow(dead_code)]
    pub(crate) source: String,
    pub(crate) data: MeshData,
}

/// One baked instance inside a batch.
pub(crate) struct BatchInstance {
    pub(crate) geometry: usize,
    /// Local transform relative to the batch object.
    pub(crate) matrix: Mat4,
    pub(crate) visible: bool,
}

/// CPU state of one `BatchedMesh`; the GPU mesh slot lives in `lib.rs`.
pub(crate) struct BatchedMesh {
    pub(crate) name: String,
    pub(crate) geometries: Vec<BatchedGeometry>,
    pub(crate) instances: Vec<BatchInstance>,
    /// Set by every mutation; cleared once a rebuild uploads (or empties).
    pub(crate) dirty: bool,
    /// Whether at least one build ran (see [`BatchedMesh::build_count`]).
    pub(crate) built: bool,
    /// Number of successful GPU uploads (static frames do not bump it).
    pub(crate) build_count: u32,
    /// Stats of the last build.
    pub(crate) vertices: u32,
    pub(crate) triangles: u32,
    pub(crate) visible_instances: u32,
    pub(crate) bounds: Option<Aabb>,
}

impl BatchedMesh {
    pub(crate) fn new(name: &str, capacity: usize) -> Self {
        let capacity = capacity.clamp(1, MAX_BATCH_INSTANCES);
        Self {
            name: name.to_string(),
            geometries: Vec::new(),
            instances: Vec::with_capacity(capacity),
            dirty: true,
            built: false,
            build_count: 0,
            vertices: 0,
            triangles: 0,
            visible_instances: 0,
            bounds: None,
        }
    }
}

/// Output of [`merge_visible`]: the single interleaved mesh for one upload.
pub(crate) struct MergedBatch {
    pub(crate) data: MeshData,
    pub(crate) vertices: u32,
    pub(crate) triangles: u32,
    pub(crate) visible_instances: u32,
    pub(crate) bounds: Aabb,
}

/// Parse the 16-float column-major transform used by the WASM boundary.
///
/// An empty slice means the identity transform; any other length or a
/// non-finite value is rejected so NaN never reaches the merged vertices.
pub(crate) fn parse_matrix(label: &str, data: &[f32]) -> Result<Mat4, String> {
    if data.is_empty() {
        return Ok(Mat4::IDENTITY);
    }
    if data.len() != 16 {
        return Err(format!(
            "{label}: matrix must contain 16 column-major floats, got {}",
            data.len()
        ));
    }
    if let Some(index) = data.iter().position(|value| !value.is_finite()) {
        return Err(format!("{label}: matrix element {index} is not finite"));
    }
    let array: [f32; 16] = data
        .try_into()
        .map_err(|_| format!("{label}: matrix must contain 16 floats"))?;
    Ok(Mat4::from_cols_array(&array))
}

/// Register a source geometry and return its geometry id.
pub(crate) fn add_geometry(batch: &mut BatchedMesh, source: &str, data: MeshData) -> u32 {
    debug_assert_eq!(data.stride, 8, "batched geometry uses pos+normal+uv");
    let id = batch.geometries.len() as u32;
    batch.geometries.push(BatchedGeometry {
        source: source.to_string(),
        data,
    });
    batch.dirty = true;
    id
}

/// Append an instance referencing `geometry_id`.
pub(crate) fn add_instance(
    batch: &mut BatchedMesh,
    geometry_id: u32,
    matrix: Mat4,
) -> Result<usize, String> {
    let geometry = geometry_id as usize;
    if geometry >= batch.geometries.len() {
        return Err(format!(
            "batch `{}`: geometry id {geometry_id} does not exist ({} registered)",
            batch.name,
            batch.geometries.len()
        ));
    }
    if batch.instances.len() >= MAX_BATCH_INSTANCES {
        return Err(format!(
            "batch `{}`: {} instances exceeds the {MAX_BATCH_INSTANCES} cap",
            batch.name,
            batch.instances.len() + 1
        ));
    }
    let index = batch.instances.len();
    batch.instances.push(BatchInstance {
        geometry,
        matrix,
        visible: true,
    });
    batch.dirty = true;
    Ok(index)
}

/// Replace one instance transform.
pub(crate) fn set_instance_matrix(
    batch: &mut BatchedMesh,
    instance: usize,
    matrix: Mat4,
) -> Result<(), String> {
    let Some(entry) = batch.instances.get_mut(instance) else {
        return Err(format!(
            "batch `{}`: instance {instance} does not exist ({} instances)",
            batch.name,
            batch.instances.len()
        ));
    };
    entry.matrix = matrix;
    batch.dirty = true;
    Ok(())
}

/// Show or hide one instance.
pub(crate) fn set_instance_visible(
    batch: &mut BatchedMesh,
    instance: usize,
    visible: bool,
) -> Result<(), String> {
    let Some(entry) = batch.instances.get_mut(instance) else {
        return Err(format!(
            "batch `{}`: instance {instance} does not exist ({} instances)",
            batch.name,
            batch.instances.len()
        ));
    };
    if entry.visible != visible {
        entry.visible = visible;
        batch.dirty = true;
    }
    Ok(())
}

/// Number of instances currently flagged visible.
pub(crate) fn visible_count(batch: &BatchedMesh) -> usize {
    batch.instances.iter().filter(|instance| instance.visible).count()
}

/// Bake every visible instance into one interleaved mesh.
///
/// Returns `Ok(None)` when no instance is visible (the caller clears the
/// batch's GPU mesh instead of uploading an empty buffer). Positions are
/// transformed by the instance matrix, normals by its inverse-transpose
/// (falling back to the linear part for singular matrices) and re-normalised.
pub(crate) fn merge_visible(batch: &BatchedMesh) -> Result<Option<MergedBatch>, String> {
    let visible: Vec<&BatchInstance> = batch
        .instances
        .iter()
        .filter(|instance| instance.visible)
        .collect();
    if visible.is_empty() {
        return Ok(None);
    }

    let mut total_vertices = 0usize;
    let mut total_indices = 0usize;
    for instance in &visible {
        let geometry = batch.geometries.get(instance.geometry).ok_or_else(|| {
            format!(
                "batch `{}`: instance references missing geometry {}",
                batch.name, instance.geometry
            )
        })?;
        total_vertices = total_vertices
            .checked_add(geometry.data.vertex_count())
            .ok_or_else(|| format!("batch `{}`: vertex count overflow", batch.name))?;
        total_indices = total_indices
            .checked_add(geometry.data.indices.len())
            .ok_or_else(|| format!("batch `{}`: index count overflow", batch.name))?;
    }
    if total_vertices > u32::MAX as usize {
        return Err(format!(
            "batch `{}`: {total_vertices} merged vertices exceed the u32 index range",
            batch.name
        ));
    }

    let mut vertices = Vec::with_capacity(total_vertices * 8);
    let mut indices = Vec::with_capacity(total_indices);
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);

    for instance in &visible {
        let geometry = &batch.geometries[instance.geometry].data;
        let base_vertex = (vertices.len() / 8) as u32;
        let linear = Mat3::from_mat4(instance.matrix);
        let normal_matrix = if linear.determinant().abs() > 1.0e-12 {
            linear.inverse().transpose()
        } else {
            linear
        };

        for chunk in geometry.vertices.chunks_exact(8) {
            let position = instance
                .matrix
                .transform_point3(Vec3::new(chunk[0], chunk[1], chunk[2]));
            min = min.min(position);
            max = max.max(position);

            let normal = normal_matrix * Vec3::new(chunk[3], chunk[4], chunk[5]);
            let normal = if normal.length_squared() > 1.0e-12 {
                normal.normalize()
            } else {
                Vec3::Y
            };

            vertices.extend_from_slice(&[
                position.x, position.y, position.z, normal.x, normal.y, normal.z, chunk[6],
                chunk[7],
            ]);
        }

        for &index in &geometry.indices {
            indices.push(base_vertex + index);
        }
    }

    let data = MeshData {
        vertices,
        indices,
        stride: 8,
    };
    let bounds = Aabb { min, max };

    Ok(Some(MergedBatch {
        vertices: total_vertices as u32,
        triangles: (total_indices / 3) as u32,
        visible_instances: visible.len() as u32,
        bounds,
        data,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webgl2::cube_mesh;

    fn batch_with_cube() -> BatchedMesh {
        let mut batch = BatchedMesh::new("test", 4);
        add_geometry(&mut batch, "box", cube_mesh());
        batch
    }

    #[test]
    fn add_geometry_and_instances_track_bookkeeping() {
        let mut batch = batch_with_cube();
        assert_eq!(batch.geometries.len(), 1);
        assert_eq!(add_instance(&mut batch, 0, Mat4::IDENTITY).unwrap(), 0);
        assert_eq!(
            add_instance(&mut batch, 0, Mat4::from_translation(Vec3::X)).unwrap(),
            1
        );
        assert_eq!(batch.instances.len(), 2);
        assert!(batch.dirty);

        batch.dirty = false;
        set_instance_visible(&mut batch, 0, false).unwrap();
        assert!(batch.dirty);
        batch.dirty = false;
        // Setting the same visibility does not dirty the batch.
        set_instance_visible(&mut batch, 0, false).unwrap();
        assert!(!batch.dirty);

        let geometry_id = add_geometry(&mut batch, "sphere", cube_mesh());
        assert_eq!(geometry_id, 1);
    }

    #[test]
    fn merge_applies_translation_rotation_and_scale() {
        let mut batch = batch_with_cube();
        let transform = Mat4::from_scale_rotation_translation(
            Vec3::new(2.0, 1.0, 0.5),
            glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::new(3.0, 0.0, 0.0),
        );
        add_instance(&mut batch, 0, transform).unwrap();
        let merged = merge_visible(&batch).unwrap().expect("visible instance");
        assert_eq!(merged.vertices, 24);
        assert_eq!(merged.triangles, 12);
        assert_eq!(merged.visible_instances, 1);

        // Unit cube half-extent 0.5: sx=2 -> 1.0, sy=1 -> 0.5, sz=0.5 -> 0.25,
        // then rotated 90° around Y (x/z swap) and translated to x=3.
        let bounds = merged.bounds;
        assert!((bounds.min.x - 2.75).abs() < 1e-5, "{bounds:?}");
        assert!((bounds.max.x - 3.25).abs() < 1e-5, "{bounds:?}");
        assert!((bounds.min.y + 0.5).abs() < 1e-5, "{bounds:?}");
        assert!((bounds.max.y - 0.5).abs() < 1e-5, "{bounds:?}");
        assert!((bounds.min.z + 1.0).abs() < 1e-5, "{bounds:?}");
        assert!((bounds.max.z - 1.0).abs() < 1e-5, "{bounds:?}");

        // Normals stay unit length after the non-uniform scale.
        for chunk in merged.data.vertices.chunks_exact(8) {
            let length = (chunk[3] * chunk[3] + chunk[4] * chunk[4] + chunk[5] * chunk[5]).sqrt();
            assert!((length - 1.0).abs() < 1e-4, "normal length {length}");
        }
        // The +X face normal (1,0,0) rotates to -Z under +90° around Y.
        let has_neg_z_normal = merged
            .data
            .vertices
            .chunks_exact(8)
            .any(|chunk| chunk[5] < -0.999);
        assert!(has_neg_z_normal);
    }

    #[test]
    fn merge_offsets_indices_and_skips_hidden_instances() {
        let mut batch = batch_with_cube();
        add_instance(&mut batch, 0, Mat4::from_translation(Vec3::new(-1.0, 0.0, 0.0))).unwrap();
        add_instance(&mut batch, 0, Mat4::from_translation(Vec3::new(1.0, 0.0, 0.0))).unwrap();
        add_instance(&mut batch, 0, Mat4::IDENTITY).unwrap();
        set_instance_visible(&mut batch, 2, false).unwrap();

        let merged = merge_visible(&batch).unwrap().expect("two visible");
        assert_eq!(merged.vertices, 48);
        assert_eq!(merged.triangles, 24);
        assert_eq!(merged.data.indices.len(), 72);
        assert_eq!(merged.visible_instances, 2);
        assert_eq!(merged.bounds.min.x, -1.5);
        assert_eq!(merged.bounds.max.x, 1.5);

        // The second instance's indices are offset by the first cube's 24 vertices.
        assert!(merged.data.indices[..36].iter().all(|&i| i < 24));
        assert!(merged.data.indices[36..].iter().all(|&i| (24..48).contains(&i)));

        for instance in &batch.instances {
            assert!(batch.geometries[instance.geometry].data.indices.iter().all(|&i| i < 24));
        }
    }

    #[test]
    fn merge_returns_none_when_nothing_is_visible() {
        let mut batch = batch_with_cube();
        assert!(merge_visible(&batch).unwrap().is_none());
        add_instance(&mut batch, 0, Mat4::IDENTITY).unwrap();
        set_instance_visible(&mut batch, 0, false).unwrap();
        assert!(merge_visible(&batch).unwrap().is_none());
        assert_eq!(visible_count(&batch), 0);
    }

    #[test]
    fn instance_updates_validate_ids_and_matrices() {
        let mut batch = batch_with_cube();
        assert!(add_instance(&mut batch, 7, Mat4::IDENTITY).is_err());
        assert!(set_instance_matrix(&mut batch, 0, Mat4::IDENTITY).is_err());
        assert!(set_instance_visible(&mut batch, 0, false).is_err());
        add_instance(&mut batch, 0, Mat4::IDENTITY).unwrap();
        assert!(set_instance_matrix(&mut batch, 0, Mat4::from_translation(Vec3::Y)).is_ok());

        assert_eq!(parse_matrix("m", &[]).unwrap(), Mat4::IDENTITY);
        assert!(parse_matrix("m", &[1.0; 3]).is_err());
        let mut bad = [0.0f32; 16];
        bad[5] = f32::NAN;
        assert!(parse_matrix("m", &bad).is_err());
        let mut good = [0.0f32; 16];
        for (i, value) in good.iter_mut().enumerate() {
            *value = if i % 5 == 0 { 1.0 } else { 0.0 };
        }
        assert_eq!(parse_matrix("m", &good).unwrap(), Mat4::IDENTITY);
    }

    #[test]
    fn visible_count_tracks_flags_without_building() {
        let mut batch = batch_with_cube();
        add_instance(&mut batch, 0, Mat4::IDENTITY).unwrap();
        add_instance(&mut batch, 0, Mat4::IDENTITY).unwrap();
        set_instance_visible(&mut batch, 1, false).unwrap();
        assert_eq!(visible_count(&batch), 1);
    }
}
