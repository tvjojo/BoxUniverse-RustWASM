//! CPU-side bookkeeping for GPU-instanced groups (P3-1 / P3-2).
//!
//! The renderer only ever sees an immutable [`SceneInstanceGroup`]; everything
//! that mutates instance matrices, tints, visibility or the group bounds lives
//! here so it can be unit-tested without a browser.
//!
//! Invariants maintained for every group:
//!
//! * `matrices.len() == capacity * 16` (column-major `mat4`)
//! * `colors.len() == capacity * 4` (`rgb` + visibility in `a`)
//! * `cutoffs.len() == capacity` (per-instance alpha cutoff, `-1` = group value)
//! * `count <= capacity` — how many instances the draw call will issue
//! * `local_bounds` is the union of the `count` instance bounds in group space

use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::webgl2::{Aabb, SceneInstanceGroup};

/// Matrix floats per instance.
pub(crate) const MATRIX_FLOATS: usize = 16;
/// Tint floats per instance (`rgb` + visibility).
pub(crate) const TINT_FLOATS: usize = 4;
/// Float per instance for the alpha-cutoff override; negative = no override.
pub(crate) const CUTOFF_FLOATS: usize = 1;
/// Sentinel stored in [`SceneInstanceGroup::cutoffs`] when the group value wins.
pub(crate) const CUTOFF_DEFAULT: f32 = -1.0;
/// Hard ceiling: 500k instances ≈ 40 MB of interleaved buffers.
pub(crate) const MAX_INSTANCES: usize = 500_000;

/// The mesh's own bounds when the caller has none: the built-in primitives are
/// unit-sized (`cube`, `sphere` radius 0.5, `capsule` 0.5 tall, `plane` 1×1).
pub(crate) fn unit_bounds() -> Aabb {
    Aabb {
        min: Vec3::splat(-0.5),
        max: Vec3::splat(0.5),
    }
}

fn grow(group: &mut SceneInstanceGroup, capacity: usize) {
    if capacity <= group.matrices.len() / MATRIX_FLOATS {
        return;
    }
    let old = group.matrices.len() / MATRIX_FLOATS;
    group.matrices.resize(capacity * MATRIX_FLOATS, 0.0);
    group.colors.resize(capacity * TINT_FLOATS, 1.0);
    group.cutoffs.resize(capacity * CUTOFF_FLOATS, CUTOFF_DEFAULT);
    // New slots start as an identity transform so a partially filled buffer
    // can never draw a collapsed (zero) matrix.
    for index in old..capacity {
        let offset = index * MATRIX_FLOATS;
        group.matrices[offset..offset + MATRIX_FLOATS]
            .copy_from_slice(&Mat4::IDENTITY.to_cols_array());
        // `resize` filled the tint with 1.0, which is white + visible.
        let tint = index * TINT_FLOATS;
        group.colors[tint..tint + TINT_FLOATS].copy_from_slice(&[1.0, 1.0, 1.0, 1.0]);
    }
}

fn bump_version(group: &mut SceneInstanceGroup) {
    group.version = group.version.wrapping_add(1);
}

fn mark_span(cell: &std::cell::Cell<Option<(usize, usize)>>, start: usize, end: usize) {
    if end <= start {
        return;
    }
    cell.set(Some(match cell.get() {
        Some((existing_start, existing_end)) => {
            (existing_start.min(start), existing_end.max(end))
        }
        None => (start, end),
    }));
}

fn mark_index(cell: &std::cell::Cell<Option<(usize, usize)>>, index: usize) {
    mark_span(cell, index, index + 1);
}

fn bump_matrices(group: &mut SceneInstanceGroup) {
    group.version = group.version.wrapping_add(1);
    group.matrix_version = group.matrix_version.wrapping_add(1);
}

fn bump_tints(group: &mut SceneInstanceGroup) {
    group.version = group.version.wrapping_add(1);
    group.tint_version = group.tint_version.wrapping_add(1);
}

fn bump_cutoffs(group: &mut SceneInstanceGroup) {
    group.version = group.version.wrapping_add(1);
    group.cutoff_version = group.cutoff_version.wrapping_add(1);
}

fn bump_all(group: &mut SceneInstanceGroup) {
    group.version = group.version.wrapping_add(1);
    group.matrix_version = group.matrix_version.wrapping_add(1);
    group.tint_version = group.tint_version.wrapping_add(1);
    group.cutoff_version = group.cutoff_version.wrapping_add(1);
}

/// Recompute the cached maximum over the currently drawn instances.
fn refresh_cutoff_max(group: &mut SceneInstanceGroup) {
    let end = group.count.min(group.cutoffs.len());
    group.max_cutoff = group.cutoffs[..end]
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .fold(CUTOFF_DEFAULT, f32::max);
}

/// Replace the instance matrices and set `count` to their instance count.
///
/// `data` must be a multiple of 16 floats; the tint buffer is grown (white,
/// visible) when the group has not been given colours yet.
pub(crate) fn set_matrices(
    group: &mut SceneInstanceGroup,
    data: &[f32],
    local: Aabb,
) -> Result<(), String> {
    if data.len() % MATRIX_FLOATS != 0 {
        return Err(format!(
            "instance matrices must be a multiple of {MATRIX_FLOATS} floats, got {}",
            data.len()
        ));
    }
    let instances = data.len() / MATRIX_FLOATS;
    if instances > MAX_INSTANCES {
        return Err(format!(
            "{instances} instances exceeds the {MAX_INSTANCES} cap"
        ));
    }

    grow(group, instances.max(1));
    group.matrices[..instances * MATRIX_FLOATS].copy_from_slice(data);
    group.count = instances;
    refresh_cutoff_max(group);
    recompute_bounds(group, local);
    mark_span(&group.matrix_dirty, 0, instances);
    bump_matrices(group);
    Ok(())
}

/// Replace the per-instance tint + visibility. `count` follows the colour
/// buffer when no matrices have been set yet (identity transforms).
pub(crate) fn set_colors(
    group: &mut SceneInstanceGroup,
    data: &[f32],
    local: Aabb,
) -> Result<(), String> {
    if data.len() % TINT_FLOATS != 0 {
        return Err(format!(
            "instance colours must be a multiple of {TINT_FLOATS} floats, got {}",
            data.len()
        ));
    }
    let instances = data.len() / TINT_FLOATS;
    if instances > MAX_INSTANCES {
        return Err(format!(
            "{instances} instances exceeds the {MAX_INSTANCES} cap"
        ));
    }

    grow(group, instances.max(1));
    group.colors[..instances * TINT_FLOATS].copy_from_slice(data);
    let grew_count = group.count == 0;
    if grew_count {
        group.count = instances;
        refresh_cutoff_max(group);
    }
    recompute_bounds(group, local);
    mark_span(&group.tint_dirty, 0, instances.min(group.count));
    if grew_count {
        bump_all(group);
    } else {
        bump_tints(group);
    }
    Ok(())
}

/// Set how many instances are drawn (`<= capacity`, grown on demand).
pub(crate) fn set_count(
    group: &mut SceneInstanceGroup,
    count: usize,
    local: Aabb,
) -> Result<(), String> {
    if count > MAX_INSTANCES {
        return Err(format!(
            "{count} instances exceeds the {MAX_INSTANCES} cap"
        ));
    }
    grow(group, count.max(1));
    group.count = count;
    refresh_cutoff_max(group);
    recompute_bounds(group, local);
    bump_version(group);
    Ok(())
}

/// Compose one instance's transform (`T * R * S`, radians) in place.
pub(crate) fn set_transform(
    group: &mut SceneInstanceGroup,
    index: usize,
    position: [f32; 3],
    rotation: [f32; 3],
    scale: [f32; 3],
    local: Aabb,
) -> Result<(), String> {
    check_index(group, index)?;
    let matrix = Mat4::from_scale_rotation_translation(
        Vec3::from(scale),
        Quat::from_euler(
            EulerRot::XYZ,
            rotation[0],
            rotation[1],
            rotation[2],
        ),
        Vec3::from(position),
    );
    let offset = index * MATRIX_FLOATS;
    group.matrices[offset..offset + MATRIX_FLOATS].copy_from_slice(&matrix.to_cols_array());
    recompute_bounds(group, local);
    mark_index(&group.matrix_dirty, index);
    bump_matrices(group);
    Ok(())
}

/// One instance's tint (`rgb`, alpha stays whatever visibility already was).
pub(crate) fn set_color(
    group: &mut SceneInstanceGroup,
    index: usize,
    color: [f32; 3],
) -> Result<(), String> {
    check_index(group, index)?;
    let offset = index * TINT_FLOATS;
    group.colors[offset] = color[0];
    group.colors[offset + 1] = color[1];
    group.colors[offset + 2] = color[2];
    mark_index(&group.tint_dirty, index);
    bump_tints(group);
    Ok(())
}

/// Show / hide one instance. Hidden instances are discarded in the fragment
/// shader (P3-1), so this never touches the transform buffer.
pub(crate) fn set_visible(
    group: &mut SceneInstanceGroup,
    index: usize,
    visible: bool,
) -> Result<(), String> {
    check_index(group, index)?;
    let offset = index * TINT_FLOATS;
    group.colors[offset + 3] = if visible { 1.0 } else { 0.0 };
    mark_index(&group.tint_dirty, index);
    bump_tints(group);
    Ok(())
}

/// Normalise one per-instance cutoff: finite `>= 0` is clamped to 1, anything
/// else (negative, NaN, ±inf) clears the override.
pub(crate) fn normalise_cutoff(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value.min(1.0)
    } else {
        CUTOFF_DEFAULT
    }
}

/// Replace every per-instance alpha cutoff. `data.len()` must equal the drawn
/// instance count; a negative entry keeps the group-level threshold.
pub(crate) fn set_cutoffs(group: &mut SceneInstanceGroup, data: &[f32]) -> Result<(), String> {
    if data.len() != group.count {
        return Err(format!(
            "instance cutoffs must have one value per instance ({}, got {})",
            group.count,
            data.len()
        ));
    }
    grow(group, group.count.max(1));
    for (index, value) in data.iter().enumerate() {
        group.cutoffs[index] = normalise_cutoff(*value);
    }
    refresh_cutoff_max(group);
    mark_span(&group.cutoff_dirty, 0, group.count);
    bump_cutoffs(group);
    Ok(())
}

/// Set one instance's alpha cutoff override (negative clears it).
pub(crate) fn set_cutoff(
    group: &mut SceneInstanceGroup,
    index: usize,
    cutoff: f32,
) -> Result<(), String> {
    check_index(group, index)?;
    let value = normalise_cutoff(cutoff);
    let previous = group.cutoffs[index * CUTOFF_FLOATS];
    if previous == value {
        return Ok(());
    }
    group.cutoffs[index * CUTOFF_FLOATS] = value;
    if value > group.max_cutoff {
        group.max_cutoff = value;
    } else if previous >= group.max_cutoff {
        // The old value was the maximum and went down: rescan the live range.
        refresh_cutoff_max(group);
    }
    mark_index(&group.cutoff_dirty, index);
    bump_cutoffs(group);
    Ok(())
}

/// Read one instance's cutoff override (`-1` when it inherits the group value).
pub(crate) fn cutoff(group: &SceneInstanceGroup, index: usize) -> Option<f32> {
    check_index(group, index).ok()?;
    group.cutoffs.get(index).copied()
}

/// Read one instance's matrix back (e2e / debugging).
pub(crate) fn instance_matrix(group: &SceneInstanceGroup, index: usize) -> Option<[f32; 16]> {
    check_index(group, index).ok()?;
    let offset = index * MATRIX_FLOATS;
    let mut out = [0.0f32; 16];
    out.copy_from_slice(&group.matrices[offset..offset + MATRIX_FLOATS]);
    Some(out)
}

fn check_index(group: &SceneInstanceGroup, index: usize) -> Result<(), String> {
    if index >= group.count {
        return Err(format!(
            "instance index {index} is out of range (count {})",
            group.count
        ));
    }
    Ok(())
}

/// Recompute `local_bounds` as the union of every instance's transformed mesh
/// bounds (P3-2). The result feeds the frustum test in `draw_scene`.
pub(crate) fn recompute_bounds(group: &mut SceneInstanceGroup, local: Aabb) {
    if group.count == 0 {
        group.local_bounds = Aabb::empty();
        return;
    }
    let mut union = Aabb::empty();
    let mut columns = [0.0f32; 16];
    for index in 0..group.count {
        let offset = index * MATRIX_FLOATS;
        columns.copy_from_slice(&group.matrices[offset..offset + MATRIX_FLOATS]);
        let matrix = Mat4::from_cols_array(&columns);
        union = union.union(&local.transformed(&matrix));
    }
    group.local_bounds = union;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(capacity: usize) -> SceneInstanceGroup {
        let mut matrices = Vec::new();
        let mut colors = Vec::new();
        let mut cutoffs = Vec::new();
        matrices.resize(capacity * MATRIX_FLOATS, 0.0);
        colors.resize(capacity * TINT_FLOATS, 1.0);
        cutoffs.resize(capacity * CUTOFF_FLOATS, CUTOFF_DEFAULT);
        for index in 0..capacity {
            let offset = index * MATRIX_FLOATS;
            matrices[offset..offset + MATRIX_FLOATS]
                .copy_from_slice(&Mat4::IDENTITY.to_cols_array());
        }
        SceneInstanceGroup {
            id: 1,
            name: "test".to_string(),
            mesh: crate::webgl2::SceneMesh::Cube,
            model: Mat4::IDENTITY,
            color: [1.0, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0],
            material: Default::default(),
            material_params: [0.0, 0.5, 32.0, 1.0],
            alpha_cutoff: 0.0,
            uv_transform: [1.0, 1.0, 0.0, 0.0],
            uv_rotation: [1.0, 0.0, 0.0, 0.0],
            texture: None,
            maps: crate::object_store::MaterialMapSlots::default(),
            double_sided: false,
            frustum_culled: true,
            visible: true,
            cast_shadows: false,
            local_bounds: Aabb::empty(),
            count: 0,
            matrices,
            colors,
            cutoffs,
            max_cutoff: CUTOFF_DEFAULT,
            version: 0,
            matrix_version: 0,
            tint_version: 0,
            cutoff_version: 0,
            matrix_dirty: std::cell::Cell::new(None),
            tint_dirty: std::cell::Cell::new(None),
            cutoff_dirty: std::cell::Cell::new(None),
        }
    }

    fn translation(x: f32, y: f32, z: f32) -> [f32; 16] {
        Mat4::from_translation(Vec3::new(x, y, z)).to_cols_array()
    }

    #[test]
    fn matrices_set_count_and_bounds() {
        let local = unit_bounds();
        let mut group = group(0);
        let data = [
            translation(0.0, 0.0, 0.0).as_slice(),
            translation(10.0, 0.0, 0.0).as_slice(),
        ]
        .concat();

        set_matrices(&mut group, &data, local).unwrap();
        assert_eq!(group.count, 2);
        assert_eq!(group.matrices.len() / MATRIX_FLOATS, 2);
        assert_eq!(group.colors.len() / TINT_FLOATS, 2);

        // Union of two unit cubes at x=0 and x=10.
        assert!((group.local_bounds.min.x - -0.5).abs() < 1e-5);
        assert!((group.local_bounds.max.x - 10.5).abs() < 1e-5);
        assert!((group.local_bounds.max.y - 0.5).abs() < 1e-5);
    }

    #[test]
    fn bounds_follow_group_transform() {
        let local = unit_bounds();
        let mut group = group(0);
        set_matrices(&mut group, &translation(0.0, 0.0, 0.0), local).unwrap();
        group.model = Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0));

        let world = group.bounds();
        assert!((world.min.x - 4.5).abs() < 1e-5, "{world:?}");
        assert!((world.max.x - 5.5).abs() < 1e-5, "{world:?}");
    }

    #[test]
    fn group_alpha_defaults_opaque_and_classifies_blended() {
        let mut group = group(0);
        assert_eq!(group.alpha(), 1.0);
        assert!(!group.is_transparent(), "default group material is opaque");

        group.material_params[3] = 0.25;
        assert_eq!(group.alpha(), 0.25);
        assert!(group.is_transparent());

        group.material_params[3] = 4.0;
        assert_eq!(group.alpha(), 1.0);
        assert!(!group.is_transparent());
    }

    #[test]
    fn colours_and_visibility_round_trip() {
        let local = unit_bounds();
        let mut group = group(0);
        set_matrices(&mut group, &translation(1.0, 2.0, 3.0), local).unwrap();

        set_colors(&mut group, &[0.25, 0.5, 0.75, 1.0], local).unwrap();
        assert_eq!(&group.colors[0..4], &[0.25, 0.5, 0.75, 1.0]);

        set_color(&mut group, 0, [1.0, 0.0, 0.0]).unwrap();
        assert_eq!(&group.colors[0..3], &[1.0, 0.0, 0.0]);
        assert_eq!(group.colors[3], 1.0, "colour must not touch visibility");

        set_visible(&mut group, 0, false).unwrap();
        assert_eq!(group.colors[3], 0.0, "hidden instance");
        set_visible(&mut group, 0, true).unwrap();
        assert_eq!(group.colors[3], 1.0);
    }

    #[test]
    fn visibility_and_colour_updates_bump_the_upload_version() {
        let local = unit_bounds();
        let mut group = group(0);
        set_matrices(&mut group, &translation(0.0, 0.0, 0.0), local).unwrap();
        let version = group.version;

        set_visible(&mut group, 0, false).unwrap();
        assert_ne!(group.version, version, "visibility must re-upload the tint");

        let after_visibility = group.version;
        set_color(&mut group, 0, [1.0, 1.0, 0.0]).unwrap();
        assert_ne!(group.version, after_visibility, "colour must re-upload");

        let after_colour = group.version;
        set_transform(&mut group, 0, [9.0, 0.0, 0.0], [0.0; 3], [1.0; 3], local).unwrap();
        assert_ne!(group.version, after_colour, "transform must re-upload");
    }

    #[test]
    fn count_can_shrink_without_touching_buffers() {
        let local = unit_bounds();
        let mut group = group(0);
        let mut data = Vec::new();
        for i in 0..4 {
            data.extend_from_slice(&translation(i as f32, 0.0, 0.0));
        }
        set_matrices(&mut group, &data, local).unwrap();
        assert_eq!(group.count, 4);

        let version = group.version;
        set_count(&mut group, 2, local).unwrap();
        assert_eq!(group.count, 2);
        assert_ne!(group.version, version, "a smaller count still re-uploads");
        assert_eq!(group.matrices.len() / MATRIX_FLOATS, 4, "capacity is kept");
    }

    #[test]
    fn cutoffs_default_to_inherit_and_override_per_instance() {
        let local = unit_bounds();
        let mut group = group(0);
        set_matrices(&mut group, &translation(0.0, 0.0, 0.0), local).unwrap();

        // Fresh instances inherit the group threshold.
        assert_eq!(cutoff(&group, 0), Some(CUTOFF_DEFAULT));
        assert_eq!(group.max_instance_cutoff(), CUTOFF_DEFAULT);

        let version = group.version;
        set_cutoff(&mut group, 0, 0.7).unwrap();
        assert_eq!(cutoff(&group, 0), Some(0.7));
        assert_ne!(group.version, version, "a cutoff change must re-upload");
        assert_eq!(group.max_instance_cutoff(), 0.7);
        assert!(group.has_instance_cutoff());

        // Out-of-range values clamp; non-finite and negative clear the override.
        set_cutoff(&mut group, 0, 3.5).unwrap();
        assert_eq!(cutoff(&group, 0), Some(1.0));
        set_cutoff(&mut group, 0, f32::NAN).unwrap();
        assert_eq!(cutoff(&group, 0), Some(CUTOFF_DEFAULT));
        set_cutoff(&mut group, 0, -0.2).unwrap();
        assert_eq!(cutoff(&group, 0), Some(CUTOFF_DEFAULT));

        // No-op writes do not bump the version.
        let version = group.version;
        set_cutoff(&mut group, 0, CUTOFF_DEFAULT).unwrap();
        assert_eq!(group.version, version);

        assert!(set_cutoff(&mut group, 2, 0.5).is_err());
        assert!(cutoff(&group, 2).is_none());
    }

    #[test]
    fn batch_cutoffs_require_one_value_per_instance() {
        let local = unit_bounds();
        let mut group = group(0);
        let data = [
            translation(0.0, 0.0, 0.0).as_slice(),
            translation(1.0, 0.0, 0.0).as_slice(),
            translation(2.0, 0.0, 0.0).as_slice(),
        ]
        .concat();
        set_matrices(&mut group, &data, local).unwrap();

        set_cutoffs(&mut group, &[0.2, -1.0, 0.9]).unwrap();
        assert_eq!(&group.cutoffs[..3], &[0.2, CUTOFF_DEFAULT, 0.9]);
        assert_eq!(group.max_instance_cutoff(), 0.9);

        assert!(set_cutoffs(&mut group, &[0.5]).is_err());
        assert!(set_cutoffs(&mut group, &[0.5, 0.5, 0.5, 0.5]).is_err());
    }

    #[test]
    fn per_buffer_versions_isolate_uploads() {
        let local = unit_bounds();
        let mut group = group(0);
        set_matrices(&mut group, &translation(0.0, 0.0, 0.0), local).unwrap();
        let base = (
            group.matrix_version,
            group.tint_version,
            group.cutoff_version,
        );

        set_color(&mut group, 0, [1.0, 0.0, 0.0]).unwrap();
        assert_eq!(
            (group.matrix_version, group.cutoff_version),
            (base.0, base.2),
            "a colour change must not dirty matrices/cutoffs"
        );
        assert_ne!(group.tint_version, base.1);

        let after_tint = (group.matrix_version, group.tint_version, group.cutoff_version);
        set_transform(&mut group, 0, [1.0, 0.0, 0.0], [0.0; 3], [1.0; 3], local).unwrap();
        assert_eq!(
            (group.tint_version, group.cutoff_version),
            (after_tint.1, after_tint.2),
            "a transform change only dirties matrices"
        );
        assert_ne!(group.matrix_version, after_tint.0);

        let after_matrix = (group.matrix_version, group.tint_version, group.cutoff_version);
        set_cutoff(&mut group, 0, 0.5).unwrap();
        assert_eq!(
            (group.matrix_version, group.tint_version),
            (after_matrix.0, after_matrix.1),
            "a cutoff change only dirties the cutoff buffer"
        );
        assert_ne!(group.cutoff_version, after_matrix.2);

        let after_cutoff = (group.matrix_version, group.tint_version, group.cutoff_version);
        set_visible(&mut group, 0, false).unwrap();
        assert_eq!(group.cutoff_version, after_cutoff.2);
        assert_ne!(group.tint_version, after_cutoff.1);

        let before_count = group.version;
        let before_buffers = (group.matrix_version, group.tint_version, group.cutoff_version);
        set_count(&mut group, 1, local).unwrap();
        assert!(group.version > before_count, "count changes invalidate the draw cache");
        assert_eq!(
            (group.matrix_version, group.tint_version, group.cutoff_version),
            before_buffers,
            "a count change is handled by the full-upload path, not per-buffer versions"
        );
    }

    #[test]
    fn dirty_ranges_coalesce_per_buffer() {
        let local = unit_bounds();
        let mut group = group(0);
        let mut data = Vec::new();
        for i in 0..8 {
            data.extend_from_slice(&translation(i as f32, 0.0, 0.0));
        }
        set_matrices(&mut group, &data, local).unwrap();
        // A fresh batch marks the whole matrix range.
        assert_eq!(group.matrix_dirty.get(), Some((0, 8)));

        // The renderer clears ranges after uploading; emulate that here.
        group.matrix_dirty.set(None);
        group.tint_dirty.set(None);
        group.cutoff_dirty.set(None);

        set_transform(&mut group, 3, [1.0, 0.0, 0.0], [0.0; 3], [1.0; 3], local).unwrap();
        assert_eq!(group.matrix_dirty.get(), Some((3, 4)));
        assert_eq!(group.tint_dirty.get(), None);
        assert_eq!(group.cutoff_dirty.get(), None);

        set_color(&mut group, 2, [1.0, 0.0, 0.0]).unwrap();
        set_color(&mut group, 5, [0.0, 1.0, 0.0]).unwrap();
        assert_eq!(group.tint_dirty.get(), Some((2, 6)), "ranges coalesce");
        assert_eq!(group.matrix_dirty.get(), Some((3, 4)));

        set_visible(&mut group, 0, false).unwrap();
        assert_eq!(group.tint_dirty.get(), Some((0, 6)));

        set_cutoff(&mut group, 4, 0.5).unwrap();
        assert_eq!(group.cutoff_dirty.get(), Some((4, 5)));
        set_cutoffs(&mut group, &[0.1; 8]).unwrap();
        assert_eq!(group.cutoff_dirty.get(), Some((0, 8)));
    }

    #[test]
    fn transform_and_index_checks_reject_bad_input() {
        let local = unit_bounds();
        let mut group = group(0);
        set_matrices(&mut group, &translation(0.0, 0.0, 0.0), local).unwrap();

        assert!(set_transform(&mut group, 1, [0.0; 3], [0.0; 3], [1.0; 3], local).is_err());
        assert!(set_color(&mut group, 7, [1.0; 3]).is_err());
        assert!(set_visible(&mut group, 7, false).is_err());
        assert!(instance_matrix(&group, 1).is_none());

        assert!(set_matrices(&mut group, &[0.0; 15], local).is_err());
        assert!(set_colors(&mut group, &[0.0; 3], local).is_err());
        assert!(set_count(&mut group, MAX_INSTANCES + 1, local).is_err());
    }

    #[test]
    fn instance_matrix_reads_back_the_composed_transform() {
        let local = unit_bounds();
        let mut group = group(0);
        set_matrices(&mut group, &translation(0.0, 0.0, 0.0), local).unwrap();
        set_transform(
            &mut group,
            0,
            [1.0, 2.0, 3.0],
            [0.0, std::f32::consts::FRAC_PI_2, 0.0],
            [2.0, 2.0, 2.0],
            local,
        )
        .unwrap();

        let matrix = instance_matrix(&group, 0).unwrap();
        let point = Mat4::from_cols_array(&matrix).transform_point3(Vec3::ZERO);
        assert!((point - Vec3::new(1.0, 2.0, 3.0)).length() < 1e-5);
        // A point on +X rotates onto +Z with a 90° Y rotation.
        let rotated = Mat4::from_cols_array(&matrix).transform_point3(Vec3::new(1.0, 0.0, 0.0));
        assert!((rotated - Vec3::new(1.0, 2.0, 1.0)).length() < 1e-4, "{rotated:?}");
    }

    #[test]
    fn empty_group_has_empty_bounds() {
        let local = unit_bounds();
        let mut group = group(0);
        recompute_bounds(&mut group, local);
        assert!(group.local_bounds.min.x.is_infinite());
        assert_eq!(group.count, 0);
    }
}