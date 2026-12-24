//! Distance-based level of detail (P3-5).
//!
//! An object may own up to [`MAX_LEVELS`] levels; the renderer picks the last
//! level whose threshold is at or below the camera distance. Levels reference
//! an engine mesh by name (a built-in primitive or an uploaded mesh), so the
//! swap is a single `SceneMesh` assignment per frame — no buffer churn.
//!
//! Everything here is pure Rust so the selection rule is unit-testable
//! without a browser.

use crate::webgl2::SceneMesh;

/// One LOD level: from `distance` onwards the object draws `mesh`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LodLevel {
    /// Camera distance (metres) at which this level takes over.
    pub distance: u32,
    /// Mesh name the level was registered with (diagnostics / HUD).
    pub mesh_name: String,
    /// Resolved mesh slot; unchanged for the lifetime of the level.
    pub mesh: SceneMesh,
}

/// Hard ceiling: eight levels is far more than any real asset ladder.
pub(crate) const MAX_LEVELS: usize = 8;

/// Insert a level, keeping the list sorted by ascending distance.
///
/// Returns the index the new level landed at.
pub(crate) fn add(
    levels: &mut Vec<LodLevel>,
    distance: u32,
    mesh_name: &str,
    mesh: SceneMesh,
) -> Result<usize, String> {
    if levels.len() >= MAX_LEVELS {
        return Err(format!(
            "LOD already has {MAX_LEVELS} levels (the maximum)"
        ));
    }
    if levels.iter().any(|level| level.distance == distance) {
        return Err(format!(
            "a LOD level for distance {distance}m already exists"
        ));
    }
    let index = levels.partition_point(|level| level.distance < distance);
    levels.insert(
        index,
        LodLevel {
            distance,
            mesh_name: mesh_name.to_string(),
            mesh,
        },
    );
    Ok(index)
}

/// Index of the level to draw at `distance` (0 when the camera is closer than
/// every threshold).
pub(crate) fn active(levels: &[LodLevel], distance: f32) -> usize {
    let mut chosen = 0;
    for (index, level) in levels.iter().enumerate() {
        if distance >= level.distance as f32 {
            chosen = index;
        } else {
            break;
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(distance: u32, name: &str) -> LodLevel {
        LodLevel {
            distance,
            mesh_name: name.to_string(),
            mesh: SceneMesh::from_name(name),
        }
    }

    #[test]
    fn levels_stay_sorted_across_insertions() {
        let mut levels = Vec::new();
        assert_eq!(add(&mut levels, 40, "lo", SceneMesh::Cube).unwrap(), 0);
        assert_eq!(add(&mut levels, 0, "hi", SceneMesh::Sphere).unwrap(), 0);
        assert_eq!(add(&mut levels, 20, "mid", SceneMesh::Capsule).unwrap(), 1);

        let distances: Vec<u32> = levels.iter().map(|l| l.distance).collect();
        assert_eq!(distances, vec![0, 20, 40]);
        assert_eq!(levels[0].mesh_name, "hi");
        assert_eq!(levels[2].mesh_name, "lo");
    }

    #[test]
    fn thresholds_are_inclusive() {
        let levels = vec![level(0, "hi"), level(25, "mid"), level(60, "lo")];

        assert_eq!(active(&levels, 0.0), 0, "the first level covers distance 0");
        assert_eq!(active(&levels, 24.9), 0);
        assert_eq!(active(&levels, 25.0), 1, "the threshold switches the level");
        assert_eq!(active(&levels, 59.9), 1);
        assert_eq!(active(&levels, 60.0), 2);
        assert_eq!(active(&levels, 10_000.0), 2);
    }

    #[test]
    fn a_single_level_always_wins() {
        let levels = vec![level(0, "only")];
        for distance in [0.0, 5.0, 500.0] {
            assert_eq!(active(&levels, distance), 0);
        }
        assert_eq!(active(&[], 10.0), 0, "no levels degrades to index 0");
    }

    #[test]
    fn duplicate_thresholds_are_rejected() {
        let mut levels = Vec::new();
        add(&mut levels, 10, "a", SceneMesh::Cube).unwrap();
        let error = add(&mut levels, 10, "b", SceneMesh::Sphere).unwrap_err();
        assert!(error.contains("10m"), "{error}");
        assert_eq!(levels.len(), 1, "the failed insert must not mutate the list");
    }

    #[test]
    fn level_count_is_capped() {
        let mut levels = Vec::new();
        for distance in 0..MAX_LEVELS as u32 {
            add(&mut levels, distance * 5, "mesh", SceneMesh::Cube).unwrap();
        }
        let error = add(&mut levels, 999, "mesh", SceneMesh::Cube).unwrap_err();
        assert!(error.contains("maximum"), "{error}");
        assert_eq!(levels.len(), MAX_LEVELS);
    }

    #[test]
    fn levels_describe_their_mesh_for_diagnostics() {
        let mut levels = Vec::new();
        add(&mut levels, 0, "rock_hi", SceneMesh::Sphere).unwrap();
        add(&mut levels, 30, "rock_lo", SceneMesh::Cube).unwrap();
        let names: Vec<&str> = levels.iter().map(|l| l.mesh_name.as_str()).collect();
        assert_eq!(names, vec!["rock_hi", "rock_lo"]);
    }
}