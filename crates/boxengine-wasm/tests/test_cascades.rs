//! P3-13 cascaded shadow map math: splits, coverage and stability.

use boxengine_wasm::{
    cascade_shadow_matrices, SceneCamera, MAX_SHADOW_CASCADES, SHADOW_DISTANCE_DEFAULT,
};

fn camera() -> SceneCamera {
    SceneCamera {
        position: [0.0, 8.0, 30.0],
        target: [0.0, 2.0, -60.0],
        up: [0.0, 1.0, 0.0],
        fov_degrees: 45.0,
        near: 0.1,
        far: 500.0,
    }
}

/// Camera basis used by the cascade fitter, duplicated so the test can build
/// the same frustum-slice corners the renderer uses.
fn basis(camera: &SceneCamera) -> (glam::Vec3, glam::Vec3, glam::Vec3) {
    let eye = glam::Vec3::from(camera.position);
    let forward = (glam::Vec3::from(camera.target) - eye).normalize();
    let right = forward.cross(glam::Vec3::from(camera.up)).normalize();
    let up = right.cross(forward);
    (forward, right, up)
}

/// World units covered by one texel on the light-space X axis.
///
/// The matrix is `projection * view`, so its first column mixes the ortho scale
/// with the light rotation. Measuring two points one world unit apart along
/// the light's right axis recovers the true texel footprint.
fn world_per_texel(
    camera: &SceneCamera,
    matrix: glam::Mat4,
    light_direction: glam::Vec3,
    slice_near: f32,
    slice_far: f32,
    tile: f32,
) -> f32 {
    let eye = glam::Vec3::from(camera.position);
    let (forward, _, _) = basis(camera);
    let centre = eye + forward * ((slice_near + slice_far) * 0.5);
    let to_light = (-light_direction).normalize();
    let light_up = if to_light.y.abs() > 0.99 {
        glam::Vec3::Z
    } else {
        glam::Vec3::Y
    };
    let light_right = glam::Mat4::look_at_rh(glam::Vec3::ZERO, to_light, light_up)
        .x_axis
        .truncate()
        .normalize();
    let project = |point: glam::Vec3| -> glam::Vec2 {
        let clip = matrix * glam::Vec4::new(point.x, point.y, point.z, 1.0);
        (glam::Vec2::new(clip.x, clip.y) / clip.w) * 0.5 + glam::Vec2::splat(0.5)
    };
    let uv0 = project(centre);
    let uv1 = project(centre + light_right);
    let texels = (uv1.x - uv0.x).abs() * tile;
    if texels <= 1e-6 {
        f32::INFINITY
    } else {
        1.0 / texels
    }
}

fn slice_corners(
    camera: &SceneCamera,
    aspect: f32,
    near: f32,
    far: f32,
) -> [glam::Vec3; 8] {
    let eye = glam::Vec3::from(camera.position);
    let (forward, right, up) = basis(camera);
    let tan_half = (camera.fov_degrees.to_radians() * 0.5).tan();
    let mut corners = [glam::Vec3::ZERO; 8];
    let mut index = 0;
    for distance in [near, far] {
        let half_height = distance * tan_half;
        let half_width = half_height * aspect;
        let centre = eye + forward * distance;
        for sx in [-1.0f32, 1.0] {
            for sy in [-1.0f32, 1.0] {
                corners[index] = centre + right * (sx * half_width) + up * (sy * half_height);
                index += 1;
            }
        }
    }
    corners
}

#[test]
fn splits_are_monotonic_and_end_at_the_configured_distance() {
    let camera = camera();
    for count in 1..=MAX_SHADOW_CASCADES as u32 {
        let cascades =
            cascade_shadow_matrices(&camera, 16.0 / 9.0, glam::Vec3::new(-0.4, -1.0, -0.3), count, 180.0, 1024);
        assert_eq!(cascades.count, count);
        for index in 1..count as usize {
            assert!(
                cascades.splits[index] > cascades.splits[index - 1],
                "cascade {index} split is not increasing: {:?}",
                cascades.splits
            );
        }
        let last = cascades.splits[count as usize - 1];
        assert!(
            (last - 180.0).abs() < 1e-3,
            "count {count}: last split {last} != 180"
        );
        // Unused slots mirror the last active split so uploads never contain
        // zeroes that could select a stale cascade.
        for index in count as usize..MAX_SHADOW_CASCADES {
            assert_eq!(cascades.splits[index], last);
        }
    }
}

#[test]
fn every_cascade_covers_its_own_frustum_slice() {
    let camera = camera();
    let aspect = 16.0 / 9.0;
    let cascades = cascade_shadow_matrices(
        &camera,
        aspect,
        glam::Vec3::new(-0.35, -1.0, -0.25),
        4,
        SHADOW_DISTANCE_DEFAULT,
        1024,
    );

    for (index, matrix) in cascades.matrices.iter().take(4).enumerate() {
        let near = if index == 0 {
            camera.near
        } else {
            cascades.splits[index - 1]
        };
        let far = cascades.splits[index];
        for corner in slice_corners(&camera, aspect, near, far) {
            let clip = *matrix * glam::Vec4::new(corner.x, corner.y, corner.z, 1.0);
            assert!(clip.w > 0.0, "cascade {index}: corner behind the light");
            let ndc = clip.truncate() / clip.w;
            assert!(
                ndc.x.abs() <= 1.02 && ndc.y.abs() <= 1.02,
                "cascade {index}: corner escaped the map at {ndc:?}"
            );
            assert!(
                (-1.0..=1.0).contains(&ndc.z),
                "cascade {index}: depth {} escaped the clip cube",
                ndc.z
            );
        }
    }
}

#[test]
fn near_cascades_have_higher_texel_density_than_far_ones() {
    let camera = camera();
    let light = glam::Vec3::new(-0.4, -1.0, -0.2);
    let cascades = cascade_shadow_matrices(&camera, 16.0 / 9.0, light, 4, 200.0, 1024);
    let near = world_per_texel(
        &camera,
        cascades.matrices[0],
        light,
        camera.near,
        cascades.splits[0],
        1024.0,
    );
    let far = world_per_texel(
        &camera,
        cascades.matrices[3],
        light,
        cascades.splits[2],
        cascades.splits[3],
        1024.0,
    );
    assert!(
        near < far * 0.5,
        "near cascade {near} is not significantly tighter than far {far}"
    );
}

#[test]
fn one_cascade_covers_the_whole_distance_with_lower_density() {
    let camera = camera();
    let light = glam::Vec3::new(-0.4, -1.0, -0.2);
    let single = cascade_shadow_matrices(&camera, 16.0 / 9.0, light, 1, 200.0, 1024);
    let four = cascade_shadow_matrices(&camera, 16.0 / 9.0, light, 4, 200.0, 1024);
    let single_texel = world_per_texel(
        &camera,
        single.matrices[0],
        light,
        camera.near,
        single.splits[0],
        1024.0,
    );
    let four_texel = world_per_texel(
        &camera,
        four.matrices[0],
        light,
        camera.near,
        four.splits[0],
        1024.0,
    );
    assert!(
        four_texel < single_texel,
        "the first of four cascades ({four_texel}) must be sharper than a single cascade ({single_texel})"
    );
    assert!(single.splits.iter().all(|split| (*split - 200.0).abs() < 1e-3));
}

#[test]
fn cascades_are_stable_under_sub_texel_camera_motion() {
    let mut camera = camera();
    let light = glam::Vec3::new(-0.4, -1.0, -0.2);
    let before = cascade_shadow_matrices(&camera, 16.0 / 9.0, light, 4, 200.0, 1024);

    let (forward, right, _) = basis(&camera);
    let texel = world_per_texel(
        &camera,
        before.matrices[0],
        light,
        camera.near,
        before.splits[0],
        1024.0,
    );
    let delta = texel * 0.1;
    let shift = right * delta;
    camera.position[0] += shift.x;
    camera.position[1] += shift.y;
    camera.position[2] += shift.z;
    camera.target[0] += shift.x;
    camera.target[1] += shift.y;
    camera.target[2] += shift.z;

    let after = cascade_shadow_matrices(&camera, 16.0 / 9.0, light, 4, 200.0, 1024);

    // A sub-texel camera move must shift the shadow by at most one texel:
    // snapping is allowed to jump to the next whole texel, nothing more.
    let eye = glam::Vec3::from(camera.position);
    let probe = eye + forward * ((camera.near + before.splits[0]) * 0.5);
    let project = |matrix: glam::Mat4| -> glam::Vec2 {
        let clip = matrix * glam::Vec4::new(probe.x, probe.y, probe.z, 1.0);
        (glam::Vec2::new(clip.x, clip.y) / clip.w) * 0.5 + glam::Vec2::splat(0.5)
    };
    let uv_before = project(before.matrices[0]);
    let uv_after = project(after.matrices[0]);
    let moved_texels = (uv_after - uv_before).abs() * 1024.0;
    assert!(
        moved_texels.x <= 1.05 && moved_texels.y <= 1.05,
        "texel snapping moved {moved_texels:?} texels for a {delta} world-unit camera move"
    );

    // The same camera must produce exactly the same matrices.
    let again = cascade_shadow_matrices(&camera, 16.0 / 9.0, light, 4, 200.0, 1024);
    assert_eq!(
        after.matrices[0].to_cols_array(),
        again.matrices[0].to_cols_array()
    );
}

#[test]
fn degenerate_camera_and_light_do_not_produce_non_finite_matrices() {
    let camera = SceneCamera {
        position: [1.0, 2.0, 3.0],
        target: [1.0, 2.0, 3.0],
        up: [0.0, 1.0, 0.0],
        fov_degrees: 45.0,
        near: 0.1,
        far: 100.0,
    };
    let cascades = cascade_shadow_matrices(&camera, 1.5, glam::Vec3::ZERO, 4, 80.0, 512);
    for matrix in cascades.matrices {
        assert!(
            matrix.to_cols_array().iter().all(|value| value.is_finite()),
            "degenerate camera produced a non-finite matrix"
        );
    }
    assert!(cascades.forward.is_finite());
}

#[test]
fn cascade_count_is_clamped_and_distance_respects_the_camera_far_plane() {
    let mut camera = camera();
    camera.far = 120.0;
    let over = cascade_shadow_matrices(&camera, 1.6, glam::Vec3::new(0.0, -1.0, 0.0), 99, 500.0, 1024);
    assert_eq!(over.count, MAX_SHADOW_CASCADES as u32);
    assert!(
        (over.splits[3] - 120.0).abs() < 1e-3,
        "splits must stop at the camera far plane, got {}",
        over.splits[3]
    );

    let under = cascade_shadow_matrices(&camera, 1.6, glam::Vec3::new(0.0, -1.0, 0.0), 0, 100.0, 1024);
    assert_eq!(under.count, 1);
}