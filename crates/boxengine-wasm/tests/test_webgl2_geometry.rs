//! Geometry invariants for the P0 Rust WebGL2 renderer.
//!
//! These tests run on the host (no browser, no GL), and exist to catch the
//! two bugs that would make the smoke demos render nothing:
//!   1. wrong triangle winding (everything gets back-face culled)
//!   2. attribute stride / layout drift between CPU and GPU

use boxengine_wasm::{
    checkerboard_pixels, cube_mesh, sphere_mesh, triangle_mesh, Aabb, Frustum, MeshData,
    SceneCamera, SceneInstance, SceneMesh,
};

/// Geometric normal of a triangle (right-hand rule).
fn face_normal(v0: [f32; 3], v1: [f32; 3], v2: [f32; 3]) -> [f32; 3] {
    let a = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
    let b = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vertex(mesh: &MeshData, index: u32) -> ([f32; 3], [f32; 3], [f32; 2]) {
    let stride = mesh.stride;
    let base = index as usize * stride;
    let v = &mesh.vertices[base..base + stride];
    let at = |i: usize| v.get(i).copied().unwrap_or(0.0);
    // Position is always the first 3 floats. The remaining slots depend on the
    // layout: cube = normal(3) + uv(2), triangle = colour(3).
    let secondary = [at(3), at(4), at(5)];
    let uv = [at(6), at(7)];
    ([v[0], v[1], v[2]], secondary, uv)
}

#[test]
fn vertex_layout_is_self_consistent() {
    let tri = triangle_mesh();
    assert_eq!(tri.stride, 6, "triangle is pos(3) + colour(3)");
    assert_eq!(tri.vertices.len() % tri.stride, 0, "vertex data must fill whole vertices");

    let cube = cube_mesh();
    assert_eq!(cube.stride, 8, "cube is pos(3) + normal(3) + uv(2)");
    assert_eq!(cube.vertices.len() % cube.stride, 0, "vertex data must fill whole vertices");
}

#[test]
fn cube_has_expected_topology() {
    let cube = cube_mesh();
    assert_eq!(cube.vertex_count(), 24, "6 faces x 4 vertices");
    assert_eq!(cube.indices.len(), 36, "6 faces x 2 triangles x 3 indices");
    assert_eq!(cube.vertices.len(), 24 * 8, "interleaved pos3+normal3+uv2");

    let max_index = *cube.indices.iter().max().unwrap();
    assert!(max_index < 24, "index {max_index} out of range");
}

#[test]
fn cube_winding_is_counter_clockwise_outside() {
    let cube = cube_mesh();
    for triangle in cube.indices.chunks_exact(3) {
        let (p0, n0, _) = vertex(&cube, triangle[0]);
        let (p1, _, _) = vertex(&cube, triangle[1]);
        let (p2, _, _) = vertex(&cube, triangle[2]);

        let geometric = face_normal(p0, p1, p2);
        // If winding were flipped the geometric normal opposes the shading
        // normal, and back-face culling would remove the face entirely.
        assert!(
            dot(geometric, n0) > 0.0,
            "triangle {triangle:?} is wound clockwise (dot = {})",
            dot(geometric, n0)
        );
    }
}

#[test]
fn cube_normals_are_unit_and_axis_aligned() {
    let cube = cube_mesh();
    for i in 0..cube.vertex_count() {
        let (_, normal, _) = vertex(&cube, i as u32);
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        assert!(
            (length - 1.0).abs() < 1e-5,
            "normal {normal:?} length {length} != 1"
        );
        // Axis-aligned: exactly one non-zero component
        let nonzero = normal.iter().filter(|c| c.abs() > 1e-5).count();
        assert_eq!(nonzero, 1, "normal {normal:?} is not axis-aligned");
    }
}

#[test]
fn cube_uvs_are_in_unit_range() {
    let cube = cube_mesh();
    for i in 0..cube.vertex_count() {
        let (_, _, uv) = vertex(&cube, i as u32);
        assert!((0.0..=1.0).contains(&uv[0]), "u out of range: {uv:?}");
        assert!((0.0..=1.0).contains(&uv[1]), "v out of range: {uv:?}");
    }
}

#[test]
fn cube_is_centered_on_origin() {
    let cube = cube_mesh();
    let mut min = [f32::MAX; 3];
    let mut max = [f32::MIN; 3];
    for i in 0..cube.vertex_count() {
        let (p, _, _) = vertex(&cube, i as u32);
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    for axis in 0..3 {
        let centre = (min[axis] + max[axis]) / 2.0;
        assert!(centre.abs() < 1e-6, "axis {axis} centre {centre} != 0");
        let size = max[axis] - min[axis];
        assert!((size - 1.0).abs() < 1e-6, "axis {axis} size {size} != 1");
    }
}

#[test]
fn triangle_mesh_is_wound_counter_clockwise() {
    let tri = triangle_mesh();
    assert_eq!(tri.vertex_count(), 3);
    assert_eq!(tri.indices, vec![0, 1, 2]);

    let (p0, _, _) = vertex(&tri, 0);
    let (p1, _, _) = vertex(&tri, 1);
    let (p2, _, _) = vertex(&tri, 2);
    let geometric = face_normal(p0, p1, p2);
    // Front face must point towards +Z (the camera), otherwise back-face
    // culling would remove the triangle entirely.
    assert!(
        geometric[2] > 0.0,
        "triangle faces away from the camera (normal {geometric:?})"
    );
}

#[test]
fn triangle_colours_are_distinct_per_vertex() {
    // If all three vertices shared a colour the demo would render a flat
    // polygon, which would make the pixel-level e2e test vacuous.
    let tri = triangle_mesh();
    let (_, c0, _) = vertex(&tri, 0);
    let (_, c1, _) = vertex(&tri, 1);
    let (_, c2, _) = vertex(&tri, 2);
    assert_ne!(c0, c1, "vertices 0 and 1 must differ");
    assert_ne!(c1, c2, "vertices 1 and 2 must differ");
    assert_ne!(c0, c2, "vertices 0 and 2 must differ");
}

#[test]
fn checkerboard_alternates_cells() {
    let pixels = checkerboard_pixels(4, 2, [255, 0, 0, 255], [0, 0, 255, 255]);
    assert_eq!(pixels.len(), 4 * 4 * 4, "one RGBA byte per channel");

    let at = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * 4 + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };

    assert_eq!(at(0, 0), [255, 0, 0, 255], "cell (0,0) is colour a");
    assert_eq!(at(2, 0), [0, 0, 255, 255], "cell (1,0) is colour b");
    assert_eq!(at(0, 2), [0, 0, 255, 255], "cell (0,1) is colour b");
    assert_eq!(at(2, 2), [255, 0, 0, 255], "cell (1,1) is colour a again");
    // Same cell -> same colour
    assert_eq!(at(0, 0), at(1, 1), "pixels inside a cell match");
}

#[test]
fn checkerboard_never_panics_on_tiny_or_zero_cells() {
    let tiny = checkerboard_pixels(1, 0, [0, 0, 0, 255], [255, 255, 255, 255]);
    assert_eq!(tiny.len(), 4, "cell size 0 clamps to 1");
    let one = checkerboard_pixels(1, 1, [0, 0, 0, 255], [255, 255, 255, 255]);
    assert_eq!(one.len(), 4);
}

#[test]
fn sphere_has_expected_topology_and_layout() {
    let sphere = sphere_mesh(24, 16);
    assert_eq!(sphere.stride, 8, "sphere shares the cube vertex layout");
    assert_eq!(sphere.vertices.len(), 25 * 17 * 8, "(segments+1)×(rings+1) vertices");
    assert_eq!(sphere.indices.len(), 24 * 16 * 6, "two triangles per quad");
    let max_index = *sphere.indices.iter().max().unwrap();
    assert!(max_index < sphere.vertex_count() as u32, "index out of range");
}

#[test]
fn sphere_normals_are_unit_and_point_outwards() {
    let sphere = sphere_mesh(16, 12);
    for i in 0..sphere.vertex_count() {
        let (position, normal, _) = vertex(&sphere, i as u32);
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        assert!((length - 1.0).abs() < 1e-5, "normal {normal:?} is not unit");
        assert!(
            dot(position, normal) > 0.0,
            "normal {normal:?} points inward at {position:?}"
        );
    }

    // Every non-degenerate triangle must be wound CCW when seen from outside.
    for triangle in sphere.indices.chunks_exact(3) {
        let (p0, n0, _) = vertex(&sphere, triangle[0]);
        let (p1, _, _) = vertex(&sphere, triangle[1]);
        let (p2, _, _) = vertex(&sphere, triangle[2]);
        let geometric = face_normal(p0, p1, p2);
        let geometric_length = dot(geometric, geometric).sqrt();
        if geometric_length < 1e-6 {
            continue; // pole sliver
        }
        assert!(
            dot(geometric, n0) > 0.0,
            "triangle {triangle:?} is wound clockwise"
        );
    }
}

#[test]
fn sphere_is_centered_and_radius_half() {
    let sphere = sphere_mesh(12, 8);
    let mut max_radius: f32 = 0.0;
    for i in 0..sphere.vertex_count() {
        let (position, _, _) = vertex(&sphere, i as u32);
        let radius = (position[0] * position[0]
            + position[1] * position[1]
            + position[2] * position[2])
            .sqrt();
        max_radius = max_radius.max(radius);
        assert!(radius <= 0.5 + 1e-5, "vertex outside radius 0.5: {position:?}");
    }
    assert!((max_radius - 0.5).abs() < 1e-5, "radius {max_radius} != 0.5");
}

#[test]
fn scene_instance_model_matrix_is_translation_rotation_scale() {
    let instance = SceneInstance {
        mesh: SceneMesh::Cube,
        position: [2.0, 3.0, 4.0],
        rotation: [0.0, std::f32::consts::FRAC_PI_2, 0.0],
        scale: [1.0, 2.0, 3.0],
        color: [1.0, 0.0, 0.0],
        emissive: [0.0; 3],
        frustum_culled: true,
        cast_shadows: true,
        material: boxengine_wasm::ProgramKey::default(),
        material_params: [0.0, 0.5, 32.0, 1.0],
        alpha_cutoff: 0.0,
        uv_transform: [1.0, 1.0, 0.0, 0.0],
        uv_rotation: [1.0, 0.0, 0.0, 0.0],
        texture: None,
        maps: Default::default(),
        double_sided: false,
        local_bounds: None,
        triangle_sort: false,
        world_matrix: None,
        world_bounds: None,
    };
    let matrix = instance.model_matrix();

    let origin = matrix.transform_point3(glam::Vec3::ZERO);
    assert!((origin - glam::Vec3::new(2.0, 3.0, 4.0)).length() < 1e-5);

    // +90° around Y maps +X to -Z (right-handed), then scale x by 1.
    let x_axis = matrix.transform_vector3(glam::Vec3::X);
    assert!((x_axis - glam::Vec3::new(0.0, 0.0, -1.0)).length() < 1e-5);

    let y_axis = matrix.transform_vector3(glam::Vec3::Y);
    assert!((y_axis - glam::Vec3::new(0.0, 2.0, 0.0)).length() < 1e-5);

    let z_axis = matrix.transform_vector3(glam::Vec3::Z);
    assert!((z_axis - glam::Vec3::new(3.0, 0.0, 0.0)).length() < 1e-5);
}

#[test]
fn cached_world_matrix_and_bounds_match_uncached_instance() {
    let base = SceneInstance {
        mesh: SceneMesh::Cube,
        position: [1.5, -0.5, 2.0],
        rotation: [0.2, 0.7, -0.3],
        scale: [2.0, 0.5, 1.25],
        color: [1.0, 1.0, 1.0],
        emissive: [0.0; 3],
        frustum_culled: true,
        cast_shadows: true,
        material: boxengine_wasm::ProgramKey::default(),
        material_params: [0.0, 0.5, 32.0, 1.0],
        alpha_cutoff: 0.0,
        uv_transform: [1.0, 1.0, 0.0, 0.0],
        uv_rotation: [1.0, 0.0, 0.0, 0.0],
        texture: None,
        maps: Default::default(),
        double_sided: false,
        local_bounds: None,
        triangle_sort: false,
        world_matrix: None,
        world_bounds: None,
    };
    let cached = base.with_cached_world();
    assert!(cached.world_matrix.is_some());
    assert!(cached.world_bounds.is_some());
    assert_eq!(cached.model_matrix(), base.model_matrix());
    assert_eq!(cached.bounds(), base.bounds());
}

#[test]
fn scene_camera_projects_target_to_viewport_center() {
    let camera = SceneCamera {
        position: [0.0, 0.0, 10.0],
        target: [0.0, 0.0, 0.0],
        ..SceneCamera::default()
    };
    let (view, proj) = camera.view_projection(800, 600);
    let clip = proj * view * glam::Vec4::new(0.0, 0.0, 0.0, 1.0);
    assert!(clip.w > 0.0, "target must be in front of the camera");
    let ndc = clip.truncate() / clip.w;
    assert!(ndc.x.abs() < 1e-5, "x off-centre: {}", ndc.x);
    assert!(ndc.y.abs() < 1e-5, "y off-centre: {}", ndc.y);
    assert!((-1.0..=1.0).contains(&ndc.z), "z outside clip range: {}", ndc.z);
}

#[test]
fn scene_camera_handles_degenerate_target() {
    let camera = SceneCamera {
        position: [1.0, 2.0, 3.0],
        target: [1.0, 2.0, 3.0],
        ..SceneCamera::default()
    };
    let (view, proj) = camera.view_projection(640, 480);
    let clip = proj * view * glam::Vec4::new(0.0, 0.0, 0.0, 1.0);
    assert!(clip.is_finite(), "degenerate camera produced non-finite clip");
}

#[test]
fn scene_instance_bounds_cover_scaled_and_rotated_cube() {
    let instance = SceneInstance {
        mesh: SceneMesh::Cube,
        position: [2.0, 0.0, 0.0],
        rotation: [0.0, std::f32::consts::FRAC_PI_4, 0.0],
        scale: [2.0, 2.0, 2.0],
        color: [1.0, 1.0, 1.0],
        emissive: [0.0; 3],
        frustum_culled: true,
        cast_shadows: true,
        material: boxengine_wasm::ProgramKey::default(),
        material_params: [0.0, 0.5, 32.0, 1.0],
        alpha_cutoff: 0.0,
        uv_transform: [1.0, 1.0, 0.0, 0.0],
        uv_rotation: [1.0, 0.0, 0.0, 0.0],
        texture: None,
        maps: Default::default(),
        double_sided: false,
        local_bounds: None,
        triangle_sort: false,
        world_matrix: None,
        world_bounds: None,
    };
    let bounds = instance.bounds();

    assert!(
        (bounds.center() - glam::Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5,
        "bounds centre {:?}",
        bounds.center()
    );
    // A 2×2×2 cube rotated 45° around Y has half-extents √2 on X and Z.
    let expected = 2.0 * 2f32.sqrt();
    assert!((bounds.size().x - expected).abs() < 1e-4, "x size {}", bounds.size().x);
    assert!((bounds.size().z - expected).abs() < 1e-4, "z size {}", bounds.size().z);
    assert!((bounds.size().y - 2.0).abs() < 1e-5, "y size {}", bounds.size().y);
}

#[test]
fn frustum_rejects_boxes_behind_and_outside() {
    let camera = SceneCamera {
        position: [0.0, 0.0, 5.0],
        target: [0.0, 0.0, 0.0],
        ..SceneCamera::default()
    };
    let (view, proj) = camera.view_projection(800, 600);
    let frustum = Frustum::from_view_projection(proj * view);

    let inside = Aabb {
        min: glam::Vec3::new(-0.5, -0.5, -0.5),
        max: glam::Vec3::new(0.5, 0.5, 0.5),
    };
    assert!(frustum.intersects_aabb(&inside), "origin box must be visible");

    // Camera looks down -Z, so z = +20 is behind it.
    let behind = Aabb {
        min: glam::Vec3::new(-0.5, -0.5, 20.0),
        max: glam::Vec3::new(0.5, 0.5, 21.0),
    };
    assert!(!frustum.intersects_aabb(&behind), "box behind camera must be culled");

    // Far to the right of the 45° FOV at z = 0.
    let outside = Aabb {
        min: glam::Vec3::new(100.0, -0.5, -0.5),
        max: glam::Vec3::new(101.0, 0.5, 0.5),
    };
    assert!(!frustum.intersects_aabb(&outside), "far-right box must be culled");

    // Beyond the far plane (default 500).
    let far_away = Aabb {
        min: glam::Vec3::new(-0.5, -0.5, -600.0),
        max: glam::Vec3::new(0.5, 0.5, -599.0),
    };
    assert!(!frustum.intersects_aabb(&far_away), "box beyond far plane must be culled");
}


#[test]
fn transparent_instances_sort_back_to_front() {
    // (distance_squared, index); ties keep index order for determinism.
    let mut items = [(1.0, 0u32), (9.0, 1), (4.0, 2), (9.0, 3)];
    boxengine_wasm::sort_transparent_instances(&mut items);
    assert_eq!(items, [(9.0, 1), (9.0, 3), (4.0, 2), (1.0, 0)]);
}

#[test]
fn alpha_classification_uses_material_params() {
    let mut instance = SceneInstance::cube([0.0; 3], [1.0; 3], [1.0; 3]);
    assert_eq!(instance.alpha(), 1.0);
    assert!(!instance.is_transparent(), "default material is opaque");

    instance.material_params[3] = 0.5;
    assert_eq!(instance.alpha(), 0.5);
    assert!(instance.is_transparent());

    instance.material_params[3] = 1.5;
    assert_eq!(instance.alpha(), 1.0, "alpha is clamped");
    assert!(!instance.is_transparent());

    instance.material_params[3] = -0.25;
    assert_eq!(instance.alpha(), 0.0);
    assert!(instance.is_transparent());
}
