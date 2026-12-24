//! Geometry utility tests (P1-C3): bounds, normal regeneration, tangents.

use boxengine_wasm::{
    compute_tangents, cube_mesh, local_bounds, plane_mesh, recompute_normals, skin_vertices,
    sphere_mesh, triangle_mesh, MeshData, SceneInstance,
};

fn vertex(mesh: &MeshData, i: u32) -> ([f32; 3], [f32; 3], [f32; 2]) {
    let base = i as usize * mesh.stride;
    let v = &mesh.vertices[base..base + mesh.stride];
    (
        [v[0], v[1], v[2]],
        [v[3], v[4], v[5]],
        [v[6], v[7]],
    )
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
fn bounds_match_reference_extents() {
    let cube = local_bounds(&cube_mesh());
    assert!((cube.min + glam::Vec3::splat(0.5)).length() < 1e-6, "cube min {:?}", cube.min);
    assert!((cube.max - glam::Vec3::splat(0.5)).length() < 1e-6, "cube max {:?}", cube.max);
    assert!((cube.size() - glam::Vec3::ONE).length() < 1e-6);

    let sphere = local_bounds(&sphere_mesh(32, 16));
    // Radius 0.5: the poles land exactly on ±0.5 in Y, and the equator
    // approximates the circle in X/Z (within one segment's chord error).
    assert!((sphere.max.y - 0.5).abs() < 1e-5);
    assert!((sphere.min.y + 0.5).abs() < 1e-5);
    assert!(sphere.max.x <= 0.5 && sphere.min.x >= -0.5);
    assert!(sphere.max.x > 0.49, "equator must reach the radius");

    let plane = local_bounds(&plane_mesh(4));
    assert!(plane.min.y.abs() < 1e-6 && plane.max.y.abs() < 1e-6, "plane is flat");
    assert!((plane.max.x - 0.5).abs() < 1e-6 && (plane.max.z - 0.5).abs() < 1e-6);

    // A mesh with no vertices must not report infinities.
    let empty = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
        stride: 8,
    };
    let bounds = local_bounds(&empty);
    assert!(bounds.min.is_finite() && bounds.max.is_finite(), "empty mesh bounds finite");
    assert_eq!(bounds.min, glam::Vec3::ZERO);
}

#[test]
fn recompute_normals_reproduces_cube_face_normals() {
    let mut cube = cube_mesh();
    // Wipe the authored normals so the function has to derive them.
    for chunk in cube.vertices.chunks_exact_mut(8) {
        chunk[3..6].copy_from_slice(&[0.0, 0.0, 0.0]);
    }

    let changed = recompute_normals(&mut cube);
    assert_eq!(changed, 24, "every cube vertex must get a fresh normal");

    for i in 0..cube.vertex_count() as u32 {
        let (position, normal, _) = vertex(&cube, i);
        let length_now = length(normal);
        assert!((length_now - 1.0).abs() < 1e-5, "vertex {i} normal {normal:?}");

        // The recomputed normal must be axis-aligned (a cube face normal) and
        // point away from the centre. Corners tie on all three axes, so we
        // cannot pick a single "dominant" component there.
        let axis_aligned = [normal[0].abs(), normal[1].abs(), normal[2].abs()]
            .iter()
            .filter(|&&v| v > 0.99)
            .count();
        assert_eq!(axis_aligned, 1, "vertex {i} normal {normal:?} is not axis-aligned");
        assert!(
            dot(position, normal) > 0.0,
            "vertex {i} normal {normal:?} points inward at {position:?}"
        );
        // The normal's axis must be one of the face's maximal extents.
        let max_extent = position
            .iter()
            .map(|v| v.abs())
            .fold(0.0f32, f32::max);
        let normal_axis = normal
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        assert!(
            (position[normal_axis].abs() - max_extent).abs() < 1e-6,
            "vertex {i}: normal axis {normal_axis} is not on the face plane"
        );
    }
}

#[test]
fn recompute_normals_keeps_sphere_normals_outward() {
    let mut sphere = sphere_mesh(24, 16);
    let before: Vec<[f32; 3]> = (0..sphere.vertex_count() as u32)
        .map(|i| vertex(&sphere, i).1)
        .collect();

    recompute_normals(&mut sphere);

    // Area weighting over a UV sphere's non-uniform triangles does not
    // reproduce the exact radial normals bit-for-bit, but it must stay close
    // and never flip or collapse.
    let mut worst = 1.0f32;
    for (i, expected) in before.iter().enumerate() {
        let (position, normal, _) = vertex(&sphere, i as u32);
        assert!((length(normal) - 1.0).abs() < 1e-5, "vertex {i} normal not unit");
        let alignment = dot(normal, *expected);
        worst = worst.min(alignment);
        assert!(alignment > 0.99, "vertex {i} normal flipped: {normal:?} vs {expected:?}");

        // Poles sit at the origin-ish axis, so only check radial vertices.
        let radial = (position[0] * position[0] + position[2] * position[2]).sqrt();
        if radial > 1e-3 {
            assert!(
                dot(position, normal) > 0.0,
                "vertex {i} normal {normal:?} points inward"
            );
        }
    }
    assert!(worst > 0.99, "worst normal alignment {worst}");
}

#[test]
fn recompute_normals_handles_zero_area_faces() {
    // A valid XY-plane triangle plus two degenerate ones (a duplicated
    // vertex pair and a fully collapsed triangle).
    let mut mesh = MeshData {
        vertices: vec![
            // v0        v1        v2        v3
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, //
            1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, //
            1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, //
            0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
        indices: vec![0, 1, 2, 0, 2, 2, 3, 3, 3],
        stride: 8,
    };

    let changed = recompute_normals(&mut mesh);
    assert!(changed > 0, "the real triangle must still contribute");

    // The valid face lies in the XY plane, so its vertices normal to ±Z.
    for index in [0u32, 1, 2] {
        let (_, normal, _) = vertex(&mesh, index);
        assert!((length(normal) - 1.0).abs() < 1e-5, "vertex {index} normal {normal:?}");
        assert!(normal[2].abs() > 0.99, "XY-plane face must normal to ±Z: {normal:?}");
    }

    // v3 only appears in a collapsed triangle: it keeps a finite normal.
    let (_, v3_normal, _) = vertex(&mesh, 3);
    assert!(
        v3_normal.iter().all(|v| v.is_finite()),
        "isolated vertex must keep a finite normal"
    );

    for value in &mesh.vertices {
        assert!(value.is_finite(), "non-finite vertex component {value}");
    }
}

#[test]
fn tangents_are_unit_and_orthogonal_to_normals() {
    for mesh in [cube_mesh(), sphere_mesh(20, 12), plane_mesh(3)] {
        let tangents = compute_tangents(&mesh);
        assert_eq!(tangents.len(), mesh.vertex_count());

        for (i, tangent) in tangents.iter().enumerate() {
            let (_, normal, _) = vertex(&mesh, i as u32);
            let t = [tangent[0], tangent[1], tangent[2]];
            let t_len = length(t);
            assert!((t_len - 1.0).abs() < 1e-4, "vertex {i} tangent {t:?} len {t_len}");
            let alignment = dot(t, normal).abs();
            assert!(
                alignment < 1e-4,
                "vertex {i} tangent not orthogonal to normal: dot={alignment}"
            );
            assert!(
                tangent[3] == 1.0 || tangent[3] == -1.0,
                "handedness must be ±1, got {}",
                tangent[3]
            );
        }
    }
}

#[test]
fn plane_tangents_follow_the_uv_gradient() {
    let plane = plane_mesh(2);
    let tangents = compute_tangents(&plane);

    for (i, tangent) in tangents.iter().enumerate() {
        let t = [tangent[0], tangent[1], tangent[2]];
        // Plane UVs run u along +X and v along +Z, so the tangent is +X and
        // the handedness makes cross(n, t) * w == +Z.
        assert!(
            (t[0] - 1.0).abs() < 1e-4 && t[1].abs() < 1e-4 && t[2].abs() < 1e-4,
            "vertex {i} tangent {t:?} should be +X"
        );
        let n = [0.0, 1.0, 0.0];
        let bitangent = [
            n[1] * t[2] - n[2] * t[1],
            n[2] * t[0] - n[0] * t[2],
            n[0] * t[1] - n[1] * t[0],
        ];
        let reconstructed = [
            bitangent[0] * tangent[3],
            bitangent[1] * tangent[3],
            bitangent[2] * tangent[3],
        ];
        assert!(
            (reconstructed[2] - 1.0).abs() < 1e-4,
            "vertex {i} reconstructed bitangent {reconstructed:?} should be +Z"
        );
    }
}

#[test]
fn tangents_stay_finite_when_uvs_collapse() {
    // All vertices share one UV, so every determinant is zero.
    let mut mesh = cube_mesh();
    for chunk in mesh.vertices.chunks_exact_mut(8) {
        chunk[6] = 0.5;
        chunk[7] = 0.5;
    }

    let tangents = compute_tangents(&mesh);
    assert_eq!(tangents.len(), mesh.vertex_count());
    for (i, tangent) in tangents.iter().enumerate() {
        let t = [tangent[0], tangent[1], tangent[2]];
        assert!(
            t.iter().all(|v| v.is_finite()),
            "vertex {i} tangent {tangent:?} must be finite"
        );
        assert!((length(t) - 1.0).abs() < 1e-4, "vertex {i} tangent must be unit");
    }
}

#[test]
fn normal_matrix_is_identity_for_uniform_scale_and_translation() {
    let model = glam::Mat4::from_scale_rotation_translation(
        glam::Vec3::splat(2.0),
        glam::Quat::from_rotation_y(0.7),
        glam::Vec3::new(10.0, -3.0, 5.0),
    );
    let values = boxengine_wasm::normal_matrix(&model);
    // Uniform scale s: inverse transpose of (s·R) is (1/s)·R.
    let expected = glam::Mat3::from_mat4(model).inverse().transpose();
    for (i, value) in values.iter().enumerate() {
        assert!(
            (value - expected.to_cols_array()[i]).abs() < 1e-5,
            "element {i}: {value} vs {}",
            expected.to_cols_array()[i]
        );
    }
}

#[test]
fn normal_matrix_corrects_non_uniform_scale() {
    // A box stretched 4× on X: the naive `mat3(model)` would scale the normal
    // by 4 too, so a face normal stops being perpendicular to the surface.
    let model = glam::Mat4::from_scale(glam::Vec3::new(4.0, 1.0, 1.0));
    let values = boxengine_wasm::normal_matrix(&model);
    let matrix = glam::Mat3::from_cols_array(&values);

    // Surface tangent along Z (stretched box keeps Z tangents as Z).
    let tangent = glam::Vec3::Z;
    let normal = matrix * glam::Vec3::X;
    assert!(
        normal.dot(tangent).abs() < 1e-5,
        "normal must stay perpendicular to the surface tangent"
    );
    // And it must still point along +X, just rescaled to unit-ish length.
    assert!(normal.x > 0.0, "normal {normal:?} flipped");

    // Compare against the reference: inverse transpose of diag(4,1,1).
    let expected = glam::Vec3::new(0.25, 0.0, 0.0);
    assert!(
        (normal - expected).length() < 1e-5,
        "normal {normal:?} != {expected:?}"
    );
}

#[test]
fn normal_matrix_of_a_degenerate_scale_falls_back_to_identity() {
    let model = glam::Mat4::from_scale(glam::Vec3::new(1.0, 0.0, 1.0));
    let values = boxengine_wasm::normal_matrix(&model);
    let identity = glam::Mat3::IDENTITY.to_cols_array();
    for (i, value) in values.iter().enumerate() {
        assert!(
            value.is_finite(),
            "degenerate scale must not produce NaN at element {i}"
        );
        assert_eq!(*value, identity[i], "expected identity fallback");
    }
}

#[test]
fn normal_matrix_does_not_depend_on_translation() {
    let base = glam::Mat4::from_scale_rotation_translation(
        glam::Vec3::new(2.0, 3.0, 4.0),
        glam::Quat::from_euler(glam::EulerRot::XYZ, 0.3, -0.6, 1.1),
        glam::Vec3::ZERO,
    );
    let moved = base * glam::Mat4::from_translation(glam::Vec3::new(100.0, -50.0, 7.0));
    let a = boxengine_wasm::normal_matrix(&base);
    let b = boxengine_wasm::normal_matrix(&moved);
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        assert!(
            (x - y).abs() < 1e-5,
            "translation changed normal matrix element {i}: {x} vs {y}"
        );
    }
}

#[test]
fn shadow_view_projection_covers_the_bounds_sphere() {
    use boxengine_wasm::shadow_view_projection;

    let centre = glam::Vec3::new(0.0, 2.0, 0.0);
    let radius = 5.0;
    // Light travelling straight down (like the sun overhead).
    let (view, proj) = shadow_view_projection(centre, radius, glam::Vec3::new(0.0, -1.0, 0.0));
    let view_proj = proj * view;

    // Every point on the bounds sphere must project inside the clip cube.
    for i in 0..64u32 {
        let theta = i as f32 * std::f32::consts::TAU / 64.0;
        let phi = (i % 16) as f32 * std::f32::consts::PI / 16.0;
        let dir = glam::Vec3::new(
            phi.sin() * theta.cos(),
            phi.cos(),
            phi.sin() * theta.sin(),
        );
        let point = centre + dir * radius;
        let clip = view_proj * glam::Vec4::new(point.x, point.y, point.z, 1.0);
        assert!(clip.w > 0.0, "point {point:?} is behind the light");
        let ndc = clip.truncate() / clip.w;
        assert!(
            ndc.x.abs() <= 1.01 && ndc.y.abs() <= 1.01 && ndc.z.abs() <= 1.01,
            "point {point:?} escaped the ortho box: {ndc:?}"
        );
    }

    // A point far outside the sphere must be rejected. With the light
    // pointing down -Y, world X lands on the light view's Y axis, so check
    // either lateral axis rather than assuming a particular mapping.
    let outside = view_proj * glam::Vec4::new(500.0, 2.0, 0.0, 1.0);
    let ndc = outside.truncate() / outside.w;
    assert!(
        ndc.x.abs() > 1.5 || ndc.y.abs() > 1.5,
        "far-away point should be outside: {ndc:?}"
    );
}

#[test]
fn shadow_view_projection_handles_degenerate_directions() {
    use boxengine_wasm::shadow_view_projection;

    // Zero direction must not produce NaN (the light would have no "from").
    let (view, proj) = shadow_view_projection(glam::Vec3::ZERO, 1.0, glam::Vec3::ZERO);
    let combined = proj * view;
    assert!(
        combined.to_cols_array().iter().all(|v| v.is_finite()),
        "degenerate direction produced non-finite matrix"
    );

    // Nearly-vertical light must still pick a valid up vector.
    let (view, proj) = shadow_view_projection(
        glam::Vec3::ZERO,
        2.0,
        glam::Vec3::new(0.0, -0.9999, 0.0).normalize(),
    );
    let combined = proj * view;
    assert!(
        combined.to_cols_array().iter().all(|v| v.is_finite()),
        "near-vertical light produced non-finite matrix"
    );
}

#[test]
fn scene_bounds_unions_instances_and_handles_empty() {
    use boxengine_wasm::scene_bounds;

    assert!(scene_bounds(&[]).is_none(), "empty scene must not project");

    let a = SceneInstance::cube([0.0, 0.0, 0.0], [2.0, 2.0, 2.0], [1.0; 3]);
    let b = SceneInstance::cube([10.0, 0.0, 0.0], [2.0, 2.0, 2.0], [1.0; 3]);
    let (centre, radius) = scene_bounds(&[a, b]).unwrap();

    // Union spans x in [-1, 11] => centre x = 5.
    assert!((centre.x - 5.0).abs() < 1e-5, "centre {centre:?}");
    // Corner distance from centre: sqrt(6^2 + 1^2 + 1^2) = sqrt(38).
    let expected = 38.0f32.sqrt();
    assert!((radius - expected).abs() < 1e-4, "radius {radius} != {expected}");

    // A single unit cube has radius sqrt(3)/2.
    let single = scene_bounds(&[SceneInstance::cube(
        [0.0, 0.0, 0.0],
        [1.0, 1.0, 1.0],
        [1.0; 3],
    )])
    .unwrap();
    assert!((single.1 - 0.5 * 3.0f32.sqrt()).abs() < 1e-5);
}

#[test]
fn capability_defaults_are_usable_on_a_weak_device() {
    let caps = boxengine_wasm::GlCapabilities::default();
    // The floor must still be able to run the scene renderer: it needs three
    // vertex attributes and a shadow map big enough to be useful.
    assert!(caps.max_vertex_attribs >= 3, "scene shader uses 3 attributes");
    assert!(caps.max_texture_size >= 512, "shadow map would be useless below 512");
    assert!(caps.max_texture_units >= 2, "shadow sampler needs a free unit");
    assert!(caps.max_samples >= 0);
    assert!(!caps.supports_depth_texture, "unknown device gets no shadow promise");
}

#[test]
fn tone_mapping_and_colour_space_round_trip() {    use boxengine_wasm::{OutputColorSpace, ToneMapping};

    for name in ["none", "reinhard", "aces"] {
        let tone = ToneMapping::parse(name).expect(name);
        assert_eq!(ToneMapping::parse(tone.as_str()), Some(tone), "{name}");
    }
    assert_eq!(ToneMapping::parse("filmic"), Some(ToneMapping::Aces));
    assert_eq!(ToneMapping::parse("bloom"), None);
    assert_eq!(ToneMapping::default(), ToneMapping::None);

    for name in ["linear", "srgb"] {
        let space = OutputColorSpace::parse(name).expect(name);
        assert_eq!(OutputColorSpace::parse(space.as_str()), Some(space), "{name}");
    }
    assert_eq!(OutputColorSpace::parse("display-p3"), None);
    assert_eq!(OutputColorSpace::default(), OutputColorSpace::Linear);
}

#[test]
fn skin_vertices_uses_inverse_transpose_for_normals() {
    // Non-uniform joint scale: the normal (1, 1, 0) must become
    // normalize(1, 0.5, 0), not (1, 2, 0) as a direct linear transform would.
    let mut mesh = MeshData {
        vertices: vec![2.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
        indices: vec![0],
        stride: 8,
    };
    let rest = mesh.vertices.clone();
    let joints = [[0u16, 0, 0, 0]];
    let weights = [[1.0f32, 0.0, 0.0, 0.0]];
    let matrices = [glam::Mat4::from_scale(glam::Vec3::new(1.0, 2.0, 1.0))];

    assert!(skin_vertices(&mut mesh, &rest, &joints, &weights, &matrices));
    let expected = glam::Vec3::new(1.0, 0.5, 0.0).normalize();
    assert!((mesh.vertices[3] - expected.x).abs() < 1.0e-6);
    assert!((mesh.vertices[4] - expected.y).abs() < 1.0e-6);
    assert!(mesh.vertices[5].abs() < 1.0e-6);
}

#[test]
fn skin_vertices_rejects_joint_index_overflow_without_collapsing() {
    let mut mesh = MeshData {
        vertices: vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        indices: vec![0],
        stride: 8,
    };
    let rest = mesh.vertices.clone();
    // Joint 7 is out of range for a single-matrix palette; the vertex keeps
    // its rest pose instead of becoming NaN/zero.
    let joints = [[7u16, 0, 0, 0]];
    let weights = [[1.0f32, 0.0, 0.0, 0.0]];
    let matrices = [glam::Mat4::IDENTITY];
    assert!(skin_vertices(&mut mesh, &rest, &joints, &weights, &matrices));
    assert_eq!(&mesh.vertices[0..3], &[0.0, 0.0, 0.0]);
    assert_eq!(&mesh.vertices[3..6], &[0.0, 0.0, 1.0]);
}

#[test]
fn triangle_mesh_reports_zero_bounds_without_panicking() {
    // stride-6 smoke mesh: the utilities assert stride 8, so bounds must be
    // the only one of them that tolerates it.
    let triangle = triangle_mesh();
    let bounds = local_bounds(&triangle);
    assert!(bounds.min.is_finite() && bounds.max.is_finite());
    assert!(bounds.max.x > 0.5);
}

#[test]
fn skin_vertices_deforms_positions_and_follows_weights() {
    // Two vertices: the first is fully driven by joint 0, the second is an
    // even blend of joint 0 and joint 1. Both joints only translate, so the
    // normals must stay (0, 0, 1).
    let mut mesh = MeshData {
        vertices: vec![
            0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0,
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0,
        ],
        indices: vec![0, 1, 0],
        stride: 8,
    };
    let rest = mesh.vertices.clone();
    let joints = [[0u16, 0, 0, 0], [0, 1, 0, 0]];
    let weights = [[1.0f32, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]];
    let matrices = [
        glam::Mat4::from_translation(glam::Vec3::new(0.0, 1.0, 0.0)),
        glam::Mat4::from_translation(glam::Vec3::new(0.0, 2.0, 0.0)),
    ];

    assert!(skin_vertices(&mut mesh, &rest, &joints, &weights, &matrices));
    assert_eq!(&mesh.vertices[0..3], &[0.0, 1.0, 0.0]);
    assert_eq!(&mesh.vertices[3..6], &[0.0, 0.0, 1.0], "translation keeps normals");
    assert_eq!(&mesh.vertices[6..8], &[0.0, 0.0], "UV copied from rest");
    assert!((mesh.vertices[8] - 1.0).abs() < 1.0e-6);
    assert!((mesh.vertices[9] - 1.5).abs() < 1.0e-6);

    let bounds = local_bounds(&mesh);
    assert!((bounds.min.y - 1.0).abs() < 1.0e-6);
    assert!((bounds.max.y - 1.5).abs() < 1.0e-6);

    // A zero-weight vertex stays in the rest pose instead of collapsing.
    let zero_weights = [[0.0f32, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]];
    assert!(skin_vertices(&mut mesh, &rest, &joints, &zero_weights, &matrices));
    assert_eq!(&mesh.vertices[0..3], &[0.0, 0.0, 0.0]);

    // Shape mismatches are rejected without touching the mesh.
    let before = mesh.vertices.clone();
    assert!(!skin_vertices(&mut mesh, &rest[..8], &joints, &weights, &matrices));
    assert!(!skin_vertices(&mut mesh, &rest, &joints, &weights, &[]));
    assert_eq!(mesh.vertices, before);
}

#[test]
fn apply_morph_blends_position_and_normal_deltas() {
    use boxengine_wasm::{apply_morph, MorphTarget};

    let mut mesh = plane_mesh(1);
    let base = mesh.vertices.clone();
    let vertex_count = mesh.vertex_count();

    let targets = vec![
        MorphTarget {
            positions: vec![[0.0, 1.0, 0.0]; vertex_count],
            normals: Vec::new(),
        },
        MorphTarget {
            positions: vec![[1.0, 0.0, 0.0]; vertex_count],
            normals: vec![[0.0, -0.5, 0.8660254]; vertex_count],
        },
    ];

    // Zero weights reproduce the rest pose exactly.
    assert!(apply_morph(&mut mesh, &base, &targets, &[0.0, 0.0]));
    assert_eq!(mesh.vertices, base);

    // Both targets at half weight: 0.5 in X and Y, normals stay unit length.
    assert!(apply_morph(&mut mesh, &base, &targets, &[0.5, 0.5]));
    let first = vertex(&mesh, 0);
    assert!(first.0[0].abs() < 1.0e-6, "{:?}", first.0);
    assert!((first.0[1] - 0.5).abs() < 1.0e-6, "{:?}", first.0);
    assert!((length(first.1) - 1.0).abs() < 1.0e-5, "{:?}", first.1);

    // Missing weights count as zero, so a single target wins.
    assert!(apply_morph(&mut mesh, &base, &targets, &[1.0]));
    let first = vertex(&mesh, 0);
    assert!((first.0[1] - 1.0).abs() < 1.0e-6, "{:?}", first.0);
    assert!((first.0[0] + 0.5).abs() < 1.0e-6, "{:?}", first.0);

    // A target with the wrong vertex count is rejected atomically.
    let before = mesh.vertices.clone();
    let broken = vec![MorphTarget {
        positions: vec![[1.0, 0.0, 0.0]],
        normals: Vec::new(),
    }];
    assert!(!apply_morph(&mut mesh, &base, &broken, &[1.0]));
    assert_eq!(mesh.vertices, before);
}
