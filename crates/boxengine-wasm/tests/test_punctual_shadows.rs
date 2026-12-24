//! P3-12 punctual shadow math: cube faces, spot projection and slot picks.

use boxengine_wasm::{
    point_shadow_view_projections, punctual_shadow_indices, select_scene_lights,
    spot_shadow_view_projection, SceneCamera, SceneLight, SceneLightKind,
};

/// Project a world point through a matrix and return `(uv, ndc_z)`.
fn project(matrix: glam::Mat4, point: glam::Vec3) -> (glam::Vec2, f32, f32) {
    let clip = matrix * glam::Vec4::new(point.x, point.y, point.z, 1.0);
    assert!(clip.w > 0.0, "point {point:?} is behind the light");
    let ndc = clip.truncate() / clip.w;
    (glam::Vec2::new(ndc.x, ndc.y) * 0.5 + glam::Vec2::splat(0.5), ndc.z, clip.w)
}

#[test]
fn point_cube_faces_centre_their_own_axis() {
    let position = glam::Vec3::new(2.0, 6.0, -3.0);
    let faces = point_shadow_view_projections(position, 0.05, 50.0);
    assert_eq!(faces.len(), 6);

    // Face order is +X, -X, +Y, -Y, +Z, -Z. A point 10 units along each
    // face's forward axis must land at the centre of that tile with a
    // window-space depth inside [0, 1].
    let forwards = [
        glam::Vec3::X,
        glam::Vec3::NEG_X,
        glam::Vec3::Y,
        glam::Vec3::NEG_Y,
        glam::Vec3::Z,
        glam::Vec3::NEG_Z,
    ];
    for (face, forward) in forwards.iter().enumerate() {
        let point = position + *forward * 10.0;
        let (uv, ndc_z, _) = project(faces[face], point);
        assert!(
            (uv - glam::Vec2::splat(0.5)).length() < 1e-4,
            "face {face}: axis point landed at {uv:?}"
        );
        assert!(
            (-1.0..=1.0).contains(&ndc_z),
            "face {face}: depth {ndc_z} escaped the clip cube"
        );
    }
}

#[test]
fn point_face_selection_matches_the_dominant_axis() {
    // Mirror the shader's branch so the renderer and shader agree on which
    // tile a fragment samples.
    fn face_for(delta: glam::Vec3) -> usize {
        let ad = delta.abs();
        if ad.x >= ad.y && ad.x >= ad.z {
            if delta.x >= 0.0 { 0 } else { 1 }
        } else if ad.y >= ad.z {
            if delta.y >= 0.0 { 2 } else { 3 }
        } else if delta.z >= 0.0 {
            4
        } else {
            5
        }
    }

    let position = glam::Vec3::ZERO;
    let faces = point_shadow_view_projections(position, 0.05, 50.0);
    let probes = [
        glam::Vec3::new(10.0, 1.0, -2.0),
        glam::Vec3::new(-9.0, 2.0, 1.0),
        glam::Vec3::new(1.0, 8.0, -2.0),
        glam::Vec3::new(-2.0, -7.0, 1.0),
        glam::Vec3::new(1.0, -2.0, 9.0),
        glam::Vec3::new(-1.0, 2.0, -8.0),
    ];
    for (expected, delta) in probes.iter().enumerate() {
        let face = face_for(*delta);
        assert_eq!(face, expected, "probe {delta:?} selected the wrong face");
        let (uv, _, _) = project(faces[face], *delta);
        assert!(
            (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y),
            "face {face}: {delta:?} projected outside the tile at {uv:?}"
        );
    }
}

#[test]
fn point_faces_follow_the_cube_map_orientation() {
    // The shader projects with the same face matrix it rendered with, so any
    // consistent orientation works — but pin the conventional cube-map one:
    // on +Z, +X is right and +Y points down; -Z mirrors X.
    let faces = point_shadow_view_projections(glam::Vec3::ZERO, 0.05, 50.0);
    let plus_z = faces[4];
    let (right, _, _) = project(plus_z, glam::Vec3::new(1.0, 0.0, 5.0));
    let (down, _, _) = project(plus_z, glam::Vec3::new(0.0, 1.0, 5.0));
    assert!(right.x > 0.5, "+X should be on the right: {right:?}");
    assert!(down.y < 0.5, "cube-map +Z has +Y pointing down: {down:?}");

    let minus_z = faces[5];
    let (right, _, _) = project(minus_z, glam::Vec3::new(1.0, 0.0, -5.0));
    assert!(right.x < 0.5, "-Z face should mirror X: {right:?}");
}

#[test]
fn spot_map_centres_the_cone_and_rejects_its_back() {
    let position = glam::Vec3::new(0.0, 6.0, 0.0);
    let direction = glam::Vec3::NEG_Y;
    let outer = 30.0f32.to_radians();
    let matrix = spot_shadow_view_projection(position, direction, outer, 0.05, 40.0);

    let on_axis = position + direction * 12.0;
    let (uv, ndc_z, _) = project(matrix, on_axis);
    assert!(
        (uv - glam::Vec2::splat(0.5)).length() < 1e-4,
        "axis point landed at {uv:?}"
    );
    assert!((-1.0..=1.0).contains(&ndc_z));

    // A point exactly on the 30° cone edge lands on the map border.
    let edge = position
        + (direction * outer.cos() + glam::Vec3::X * outer.sin()) * 12.0;
    let (uv, _, _) = project(matrix, edge);
    assert!(
        (uv.x - 1.0).abs() < 2e-3 || uv.x.abs() < 2e-3,
        "cone edge should hit the map border: {uv:?}"
    );

    // Anything behind the light has no projection at all.
    let behind = matrix * glam::Vec4::new(position.x, position.y + 10.0, position.z, 1.0);
    assert!(behind.w <= 0.0, "behind-light point must be clipped");
}

#[test]
fn spot_map_caps_degenerate_wide_cones() {
    // outer_cos can reach 0 (90°), which would be a 180° projection. The
    // matrix must stay finite rather than emitting infinities.
    let matrix = spot_shadow_view_projection(
        glam::Vec3::new(0.0, 2.0, 0.0),
        glam::Vec3::NEG_Y,
        std::f32::consts::FRAC_PI_2,
        0.05,
        20.0,
    );
    assert!(matrix.to_cols_array().iter().all(|v| v.is_finite()));
}

#[test]
fn slot_selection_prefers_near_positional_lights() {
    let camera = SceneCamera::default();
    let lights = [
        SceneLight::directional([-0.3, -1.0, -0.2], [1.0; 3]),
        SceneLight::point([0.0, 0.0, 40.0], [1.0, 0.0, 0.0], 10.0),
        SceneLight::point([1.0, 0.0, 2.0], [0.0, 1.0, 0.0], 10.0),
        SceneLight::spot([0.0, 0.0, 1.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], 10.0, 0.2, 0.5),
        SceneLight::hemisphere([0.2; 3], [0.1; 3]),
    ];
    let (selected, hemisphere) = select_scene_lights(&lights, &camera);
    assert_eq!(selected.len(), 4, "every light fits in the eight slots");
    assert!(hemisphere.is_some());
    // Positional lights come first, nearest to the camera at (7, 6, 12):
    // the point at (1, 0, 2) is closer than the spot at (0, 0, 1).
    assert_eq!(selected[0].kind, SceneLightKind::Point);
    assert_eq!(selected[0].position, [1.0, 0.0, 2.0]);
    assert_eq!(selected[1].kind, SceneLightKind::Spot);
    assert_eq!(selected[2].position, [0.0, 0.0, 40.0]);
    assert_eq!(selected[3].kind, SceneLightKind::Directional);
}

#[test]
fn slot_selection_caps_at_eight_and_keeps_the_nearest() {
    let camera = SceneCamera::default();
    let lights: Vec<SceneLight> = (0..12)
        .map(|i| SceneLight::point([0.0, 0.0, i as f32], [1.0; 3], 8.0))
        .collect();
    let (selected, hemisphere) = select_scene_lights(&lights, &camera);
    assert!(hemisphere.is_none());
    assert_eq!(selected.len(), 8);
    // Camera z = 12: the twelve lights span z = 0..11, so the nearest eight
    // are z = 11 down to 4.
    assert_eq!(selected[0].position, [0.0, 0.0, 11.0]);
    assert_eq!(selected[7].position, [0.0, 0.0, 4.0]);
}

#[test]
fn punctual_shadow_indices_pick_one_point_and_one_spot() {
    let lights = [
        SceneLight::directional([0.0, -1.0, 0.0], [1.0; 3]),
        SceneLight::point([0.0, 4.0, 0.0], [1.0; 3], 12.0),
        SceneLight::point([0.0, 4.0, 5.0], [1.0; 3], 12.0),
        SceneLight::spot([0.0, 4.0, 1.0], [0.0, -1.0, 0.0], [1.0; 3], 12.0, 0.2, 0.4),
    ];
    let (point, spot) = punctual_shadow_indices(&lights);
    assert_eq!(point, Some(1), "the first (nearest) point wins");
    assert_eq!(spot, Some(3));
    assert_eq!(punctual_shadow_indices(&[]), (None, None));
}