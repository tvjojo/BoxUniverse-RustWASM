//! Primitive generator tests (P1-C2): topology, bounds, normals, winding.

use boxengine_wasm::{
    capsule_mesh, cone_mesh, cube_mesh, cylinder_mesh, plane_mesh, sphere_mesh, torus_mesh,
    MeshData,
};

/// Read `(position, normal)` of vertex `i`.
fn vertex(mesh: &MeshData, i: u32) -> ([f32; 3], [f32; 3]) {
    let base = i as usize * mesh.stride;
    let v = &mesh.vertices[base..base + 8];
    (
        [v[0], v[1], v[2]],
        [v[3], v[4], v[5]],
    )
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Shared structural checks: stride, index range, non-degenerate triangles.
fn assert_well_formed(name: &str, mesh: &MeshData) {
    assert_eq!(mesh.stride, 8, "{name}: scene layout is pos+normal+uv");
    assert_eq!(mesh.vertex_count(), mesh.vertices.len() / 8, "{name}: stride divides");
    assert!(!mesh.indices.is_empty(), "{name}: has indices");
    assert_eq!(mesh.indices.len() % 3, 0, "{name}: complete triangles");

    let max = *mesh.indices.iter().max().unwrap();
    assert!(
        max < mesh.vertex_count() as u32,
        "{name}: index {max} out of range ({})",
        mesh.vertex_count()
    );

    let mut non_degenerate = 0usize;
    for triangle in mesh.indices.chunks_exact(3) {
        let (p0, _) = vertex(mesh, triangle[0]);
        let (p1, _) = vertex(mesh, triangle[1]);
        let (p2, _) = vertex(mesh, triangle[2]);
        let face = cross(sub(p1, p0), sub(p2, p0));
        if dot(face, face) > 1e-12 {
            non_degenerate += 1;
        }
    }
    // UV-style poles duplicate one position per column, so a ring of
    // zero-area triangles is expected there.
    assert!(
        non_degenerate > mesh.indices.len() / 3 * 8 / 10,
        "{name}: only {non_degenerate}/{} triangles are non-degenerate",
        mesh.indices.len() / 3
    );
}

/// Every triangle must be wound so its geometric normal agrees with the
/// shading normals of its vertices (CCW from outside).
fn assert_outward_winding(name: &str, mesh: &MeshData) {
    let mut checked = 0usize;
    for triangle in mesh.indices.chunks_exact(3) {
        let (p0, n0) = vertex(mesh, triangle[0]);
        let (p1, n1) = vertex(mesh, triangle[1]);
        let (p2, n2) = vertex(mesh, triangle[2]);

        let face = cross(sub(p1, p0), sub(p2, p0));
        let face_len = dot(face, face).sqrt();
        if face_len < 1e-6 {
            continue; // pole sliver
        }
        let avg = [
            (n0[0] + n1[0] + n2[0]) / 3.0,
            (n0[1] + n1[1] + n2[1]) / 3.0,
            (n0[2] + n1[2] + n2[2]) / 3.0,
        ];
        assert!(
            dot(face, avg) > 0.0,
            "{name}: triangle {triangle:?} is wound clockwise \
             (face {face:?} vs normals {avg:?})"
        );
        checked += 1;
    }
    assert!(checked > 0, "{name}: no triangles were checked");
}

fn assert_unit_normals(name: &str, mesh: &MeshData) {
    for i in 0..mesh.vertex_count() as u32 {
        let (_, normal) = vertex(mesh, i);
        let length = dot(normal, normal).sqrt();
        assert!((length - 1.0).abs() < 1e-4, "{name}: vertex {i} normal {normal:?} len {length}");
    }
}

fn bounds(mesh: &MeshData) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for i in 0..mesh.vertex_count() as u32 {
        let (p, _) = vertex(mesh, i);
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    (min, max)
}

fn assert_fits_unit_box(name: &str, mesh: &MeshData, tolerance: f32) {
    let (min, max) = bounds(mesh);
    for axis in 0..3 {
        assert!(
            min[axis] >= -0.5 - tolerance,
            "{name}: min[{axis}] = {} below unit box",
            min[axis]
        );
        assert!(
            max[axis] <= 0.5 + tolerance,
            "{name}: max[{axis}] = {} above unit box",
            max[axis]
        );
    }
}

#[test]
fn plane_is_flat_on_xz_with_up_normals() {
    let plane = plane_mesh(4);
    assert_well_formed("plane", &plane);
    assert_eq!(plane.vertex_count(), 25, "5×5 grid vertices");
    assert_eq!(plane.indices.len(), 4 * 4 * 6, "4×4 quads");
    assert_unit_normals("plane", &plane);
    assert_outward_winding("plane", &plane);

    let (min, max) = bounds(&plane);
    assert!((min[1]).abs() < 1e-6 && (max[1]).abs() < 1e-6, "plane is flat on y");
    assert!((min[0] + 0.5).abs() < 1e-6 && (max[0] - 0.5).abs() < 1e-6);
    for i in 0..plane.vertex_count() as u32 {
        let (_, n) = vertex(&plane, i);
        assert!((n[1] - 1.0).abs() < 1e-6, "plane normal must be +Y");
    }
}

#[test]
fn plane_segments_clamp_to_at_least_one() {
    let plane = plane_mesh(0);
    assert_eq!(plane.vertex_count(), 4, "0 segments clamp to 1×1");
    assert_eq!(plane.indices.len(), 6);
    assert_well_formed("plane(0)", &plane);
}

#[test]
fn cylinder_topology_bounds_and_winding() {
    let cylinder = cylinder_mesh(16);
    assert_well_formed("cylinder", &cylinder);
    assert_unit_normals("cylinder", &cylinder);
    assert_outward_winding("cylinder", &cylinder);

    // Side (17×2) + top cap (17+1) + bottom cap (17+1).
    assert_eq!(cylinder.vertex_count(), 34 + 18 + 18);
    assert_fits_unit_box("cylinder", &cylinder, 1e-5);

    let (min, max) = bounds(&cylinder);
    assert!((max[1] - 0.5).abs() < 1e-5, "top at +0.5");
    assert!((min[1] + 0.5).abs() < 1e-5, "bottom at -0.5");

    // Cap normals point straight up/down; side normals are horizontal.
    let (_, top_centre) = vertex(&cylinder, 34);
    assert!((top_centre[1] - 1.0).abs() < 1e-6, "top cap normal +Y");
}

#[test]
fn cone_topology_bounds_and_winding() {
    let cone = cone_mesh(16);
    assert_well_formed("cone", &cone);
    assert_unit_normals("cone", &cone);
    assert_outward_winding("cone", &cone);
    assert_fits_unit_box("cone", &cone, 1e-5);

    let (min, max) = bounds(&cone);
    assert!((max[1] - 0.5).abs() < 1e-5, "apex at +0.5");
    assert!((min[1] + 0.5).abs() < 1e-5, "base at -0.5");

    // The apex vertex is the first one and points up.
    let (apex, apex_normal) = vertex(&cone, 0);
    assert!((apex[1] - 0.5).abs() < 1e-6, "apex position");
    assert!((apex_normal[1] - 1.0).abs() < 1e-6, "apex normal +Y");
}

#[test]
fn torus_topology_bounds_and_winding() {
    let torus = torus_mesh(24, 12);
    assert_well_formed("torus", &torus);
    assert_eq!(torus.vertex_count(), 25 * 13, "(segments+1)×(rings+1)");
    assert_eq!(torus.indices.len(), 24 * 12 * 6);
    assert_unit_normals("torus", &torus);
    assert_outward_winding("torus", &torus);
    assert_fits_unit_box("torus", &torus, 1e-5);

    // Tube normals must be radial around the tube: |normal| == 1 and the
    // normal is perpendicular to the main-circle tangent.
    let (p, n) = vertex(&torus, 0);
    let main_radius = 0.35f32;
    let centre = {
        let len = (p[0] * p[0] + p[2] * p[2]).sqrt();
        [p[0] / len * main_radius, 0.0, p[2] / len * main_radius]
    };
    let from_centre = sub(p, centre);
    let from_centre_len = dot(from_centre, from_centre).sqrt();
    assert!(
        (dot(from_centre, n) / from_centre_len - 1.0).abs() < 1e-4,
        "torus normal must point away from the tube centre"
    );
}

#[test]
fn capsule_topology_bounds_and_winding() {
    let capsule = capsule_mesh(16, 8);
    assert_well_formed("capsule", &capsule);
    assert_unit_normals("capsule", &capsule);
    assert_outward_winding("capsule", &capsule);

    // 2*(rings+1) rings of (segments+1) vertices.
    assert_eq!(capsule.vertex_count(), 18 * 17);
    assert_fits_unit_box("capsule", &capsule, 1e-5);

    let (min, max) = bounds(&capsule);
    assert!((max[1] - 0.5).abs() < 1e-5, "top pole at +0.5");
    assert!((min[1] + 0.5).abs() < 1e-5, "bottom pole at -0.5");

    // The straight section: a vertex on the wall has |x| ≈ 0.25 and a
    // horizontal normal.
    let wall = capsule
        .vertices
        .chunks_exact(8)
        .find(|v| {
            let y = v[1];
            (y - 0.25).abs() < 1e-5 && (v[0].abs() + v[2].abs()) > 0.2
        })
        .expect("capsule must have a wall ring at y = +0.25");
    let radial = (wall[0] * wall[0] + wall[2] * wall[2]).sqrt();
    assert!((radial - 0.25).abs() < 1e-5, "wall radius {radial}");
    assert!(wall[4].abs() < 1e-5, "wall normal is horizontal, got {}", wall[4]);
}

#[test]
fn all_primitives_share_the_scene_layout() {
    let meshes: [(&str, MeshData); 7] = [
        ("cube", cube_mesh()),
        ("sphere", sphere_mesh(16, 12)),
        ("plane", plane_mesh(2)),
        ("cylinder", cylinder_mesh(8)),
        ("cone", cone_mesh(8)),
        ("torus", torus_mesh(8, 6)),
        ("capsule", capsule_mesh(8, 4)),
    ];
    for (name, mesh) in &meshes {
        assert_eq!(mesh.stride, 8, "{name} must share the scene vertex layout");
        assert_well_formed(name, mesh);
    }
}

#[test]
fn tiny_segment_counts_still_produce_valid_meshes() {
    for mesh in [
        cylinder_mesh(1),
        cone_mesh(2),
        torus_mesh(1, 1),
        capsule_mesh(1, 1),
    ] {
        assert!(mesh.vertex_count() > 0);
        assert_eq!(mesh.stride, 8);
        let max = *mesh.indices.iter().max().unwrap();
        assert!(max < mesh.vertex_count() as u32, "index in range");
    }
}
