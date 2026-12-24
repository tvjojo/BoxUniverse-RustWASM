//! Additional primitive generators (P1-C2).
//!
//! Every generator here shares the scene renderer's vertex layout
//! `pos(3) + normal(3) + uv(2)` (stride 8), so a mesh can be swapped for
//! another without touching the shader. Sizes follow the engine's unit-cube
//! convention: shapes fit inside a 1×1×1 box centred on the origin unless the
//! doc comment says otherwise.
//!
//! All winding is counter-clockwise seen from outside, matching the renderer's
//! `FRONT_FACE_CCW` + `CULL_FACE_BACK` state.

use crate::webgl2::{Aabb, MeshData};

/// Push one vertex and return its index.
fn push_vertex(
    vertices: &mut Vec<f32>,
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
) -> u32 {
    let index = (vertices.len() / 8) as u32;
    vertices.extend_from_slice(&[
        position[0], position[1], position[2], normal[0], normal[1], normal[2], uv[0], uv[1],
    ]);
    index
}

/// XZ-plane (normal +Y), 1×1, centred on the origin.
///
/// `segments` subdivides the plane into a grid so it can be displaced later.
pub fn plane_mesh(segments: usize) -> MeshData {
    let segments = segments.max(1);
    let mut vertices = Vec::with_capacity((segments + 1) * (segments + 1) * 8);
    let mut indices = Vec::with_capacity(segments * segments * 6);

    for z in 0..=segments {
        for x in 0..=segments {
            let u = x as f32 / segments as f32;
            let v = z as f32 / segments as f32;
            push_vertex(
                &mut vertices,
                [u - 0.5, 0.0, v - 0.5],
                [0.0, 1.0, 0.0],
                [u, v],
            );
        }
    }

    let stride = segments + 1;
    for z in 0..segments {
        for x in 0..segments {
            let i = (z * stride + x) as u32;
            let right = i + 1;
            let down = i + stride as u32;
            let down_right = down + 1;
            // CCW when viewed from +Y.
            indices.extend_from_slice(&[i, down, down_right, i, down_right, right]);
        }
    }

    MeshData {
        vertices,
        indices,
        stride: 8,
    }
}

/// Cylinder along Y: radius 0.5, height 1, with caps.
pub fn cylinder_mesh(segments: usize) -> MeshData {
    let segments = segments.max(3);
    let radius = 0.5f32;
    let half = 0.5f32;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // Side: two vertices per segment (bottom / top), normals point outward.
    let side_start = 0u32;
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = t * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        let x = cos * radius;
        let z = sin * radius;
        push_vertex(&mut vertices, [x, -half, z], [cos, 0.0, sin], [t, 0.0]);
        push_vertex(&mut vertices, [x, half, z], [cos, 0.0, sin], [t, 1.0]);
    }
    for i in 0..segments as u32 {
        let bottom = side_start + i * 2;
        let top = bottom + 1;
        let next_bottom = bottom + 2;
        let next_top = bottom + 3;
        // CCW seen from outside (+X at angle 0).
        indices.extend_from_slice(&[bottom, next_top, next_bottom, bottom, top, next_top]);
    }

    // Caps: centre vertex + rim ring.
    let top_centre = push_vertex(&mut vertices, [0.0, half, 0.0], [0.0, 1.0, 0.0], [0.5, 0.5]);
    let top_rim_start = (vertices.len() / 8) as u32;
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = t * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        push_vertex(
            &mut vertices,
            [cos * radius, half, sin * radius],
            [0.0, 1.0, 0.0],
            [0.5 + cos * 0.5, 0.5 + sin * 0.5],
        );
    }
    for i in 0..segments as u32 {
        let a = top_rim_start + i;
        let b = top_rim_start + i + 1;
        // Winding flipped so the cap faces +Y.
        indices.extend_from_slice(&[top_centre, b, a]);
    }

    let bottom_centre = push_vertex(&mut vertices, [0.0, -half, 0.0], [0.0, -1.0, 0.0], [0.5, 0.5]);
    let bottom_rim_start = (vertices.len() / 8) as u32;
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = t * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        push_vertex(
            &mut vertices,
            [cos * radius, -half, sin * radius],
            [0.0, -1.0, 0.0],
            [0.5 + cos * 0.5, 0.5 + sin * 0.5],
        );
    }
    for i in 0..segments as u32 {
        let a = bottom_rim_start + i;
        let b = bottom_rim_start + i + 1;
        // Winding flipped so the cap faces -Y.
        indices.extend_from_slice(&[bottom_centre, a, b]);
    }

    MeshData {
        vertices,
        indices,
        stride: 8,
    }
}

/// Cone along Y: base radius 0.5 at y=-0.5, apex at y=+0.5, with a base cap.
pub fn cone_mesh(segments: usize) -> MeshData {
    let segments = segments.max(3);
    let radius = 0.5f32;
    let half = 0.5f32;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // The slope normal has no Y component beyond the rise over run:
    // n = normalize(radial * height, radius) for a unit cone.
    let slope = radius / (2.0 * half); // dr/dy
    let normal_len = (1.0 + slope * slope).sqrt();
    let ny = slope / normal_len;
    let nr = 1.0 / normal_len;

    let apex = push_vertex(&mut vertices, [0.0, half, 0.0], [0.0, 1.0, 0.0], [0.5, 1.0]);
    let rim_start = (vertices.len() / 8) as u32;
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = t * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        push_vertex(
            &mut vertices,
            [cos * radius, -half, sin * radius],
            [cos * nr, ny, sin * nr],
            [t, 0.0],
        );
    }
    for i in 0..segments as u32 {
        let a = rim_start + i;
        let b = rim_start + i + 1;
        indices.extend_from_slice(&[apex, b, a]);
    }

    let centre = push_vertex(&mut vertices, [0.0, -half, 0.0], [0.0, -1.0, 0.0], [0.5, 0.5]);
    let base_start = (vertices.len() / 8) as u32;
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = t * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        push_vertex(
            &mut vertices,
            [cos * radius, -half, sin * radius],
            [0.0, -1.0, 0.0],
            [0.5 + cos * 0.5, 0.5 + sin * 0.5],
        );
    }
    for i in 0..segments as u32 {
        let a = base_start + i;
        let b = base_start + i + 1;
        indices.extend_from_slice(&[centre, a, b]);
    }

    MeshData {
        vertices,
        indices,
        stride: 8,
    }
}

/// Torus in the XZ plane: main radius 0.35, tube radius 0.15 (outer radius 0.5).
pub fn torus_mesh(segments: usize, rings: usize) -> MeshData {
    let segments = segments.max(3);
    let rings = rings.max(3);
    let main = 0.35f32;
    let tube = 0.15f32;

    let mut vertices = Vec::with_capacity((segments + 1) * (rings + 1) * 8);
    let mut indices = Vec::with_capacity(segments * rings * 6);

    for i in 0..=segments {
        let u = i as f32 / segments as f32;
        let around = u * std::f32::consts::TAU;
        let (su, cu) = around.sin_cos();
        for j in 0..=rings {
            let v = j as f32 / rings as f32;
            let tube_angle = v * std::f32::consts::TAU;
            let (sv, cv) = tube_angle.sin_cos();

            // Centre of the tube ring, then offset along the tube normal.
            let centre = [cu * main, 0.0, su * main];
            let normal = [cu * cv, sv, su * cv];
            let position = [
                centre[0] + normal[0] * tube,
                centre[1] + normal[1] * tube,
                centre[2] + normal[2] * tube,
            ];
            push_vertex(&mut vertices, position, normal, [u, v]);
        }
    }

    let stride = rings + 1;
    for i in 0..segments {
        for j in 0..rings {
            let a = (i * stride + j) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            // CCW seen from outside the tube.
            indices.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }

    MeshData {
        vertices,
        indices,
        stride: 8,
    }
}

/// Capsule along Y: radius 0.25, total height 1 (hemispherical caps).
///
/// Built as a lower hemisphere shifted down by 0.25, an upper hemisphere
/// shifted up by 0.25, and the vertical wall formed by the band between the
/// two equator rings. Normals stay radial at the joins, so shading is
/// continuous across the seams.
pub fn capsule_mesh(segments: usize, rings: usize) -> MeshData {
    let segments = segments.max(3);
    let rings = rings.max(2);
    let radius = 0.25f32;
    let cylinder_half = 0.25f32; // straight section spans y in [-0.25, 0.25]

    // (sin_phi, cos_phi, y) rings, bottom pole -> top pole.
    let mut ring_data: Vec<(f32, f32, f32)> = Vec::with_capacity(rings * 2 + 2);
    for k in 0..=rings {
        let phi = -std::f32::consts::FRAC_PI_2
            + (k as f32 / rings as f32) * std::f32::consts::FRAC_PI_2;
        let (sin_p, cos_p) = phi.sin_cos();
        ring_data.push((sin_p, cos_p, sin_p * radius - cylinder_half));
    }
    for k in 0..=rings {
        let phi = (k as f32 / rings as f32) * std::f32::consts::FRAC_PI_2;
        let (sin_p, cos_p) = phi.sin_cos();
        ring_data.push((sin_p, cos_p, sin_p * radius + cylinder_half));
    }

    let band_count = ring_data.len() - 1;
    let mut vertices = Vec::with_capacity((segments + 1) * ring_data.len() * 8);
    let mut indices = Vec::with_capacity(segments * band_count * 6);

    for (band, (sin_p, cos_p, ring_y)) in ring_data.iter().copied().enumerate() {
        for i in 0..=segments {
            let u = i as f32 / segments as f32;
            let theta = u * std::f32::consts::TAU;
            let (sin_t, cos_t) = theta.sin_cos();
            let normal = [cos_p * cos_t, sin_p, cos_p * sin_t];
            push_vertex(
                &mut vertices,
                [normal[0] * radius, ring_y, normal[2] * radius],
                normal,
                [u, band as f32 / band_count as f32],
            );
        }
    }

    let stride = segments + 1;
    for band in 0..band_count {
        for i in 0..segments {
            let a = (band * stride + i) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            // Rings run bottom -> top, so this is the sphere's winding with
            // the roles of `a`/`c` swapped (verified by the unit tests).
            indices.extend_from_slice(&[a, c, d, a, d, b]);
        }
    }

    MeshData {
        vertices,
        indices,
        stride: 8,
    }
}

// ---------------------------------------------------------------------------
// Geometry utilities (P1-C3): bounds, normal regeneration, tangents
// ---------------------------------------------------------------------------

/// Axis-aligned bounds of the mesh in local space.
///
/// Degenerate meshes (no vertices) report a zero box rather than infinities,
/// so callers never propagate `NaN`.
pub fn local_bounds(mesh: &MeshData) -> Aabb {
    if mesh.vertex_count() == 0 {
        return Aabb {
            min: glam::Vec3::ZERO,
            max: glam::Vec3::ZERO,
        };
    }

    let mut min = glam::Vec3::splat(f32::INFINITY);
    let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
    for chunk in mesh.vertices.chunks_exact(mesh.stride) {
        let p = glam::Vec3::new(chunk[0], chunk[1], chunk[2]);
        min = min.min(p);
        max = max.max(p);
    }
    Aabb { min, max }
}

/// Recompute smooth vertex normals from the triangle winding.
///
/// Uses **area-weighted** face normals (the unnormalised cross product), the
/// standard choice for organic meshes: large triangles contribute more than
/// slivers. Degenerate triangles contribute nothing; a vertex that ends up
/// with a zero-length normal keeps its previous value instead of collapsing
/// to `NaN`.
///
/// Returns the number of vertices whose normal actually changed.
pub fn recompute_normals(mesh: &mut MeshData) -> usize {
    assert!(
        mesh.stride >= 8,
        "normals assume the pos+normal+uv prefix layout"
    );

    let vertex_count = mesh.vertex_count();
    if vertex_count == 0 {
        return 0;
    }

    let mut accum = vec![[0.0f32; 3]; vertex_count];

    // Degeneracy threshold is relative to the mesh size: a UV sphere's pole
    // slivers have ~1e-8 cross-product length but a numerically non-zero
    // direction, and accumulating that noise flips the pole normal.
    let bounds = local_bounds(mesh);
    let scale = (bounds.max - bounds.min).length().max(1e-6);
    let min_face_normal_length = 2.0 * (scale * 1e-3) * (scale * 1e-3);

    for triangle in mesh.indices.chunks_exact(3) {
        let p0 = read_position(mesh, triangle[0]);
        let p1 = read_position(mesh, triangle[1]);
        let p2 = read_position(mesh, triangle[2]);
        let e1 = p1 - p0;
        let e2 = p2 - p0;
        // Unnormalised cross product == 2 * area * unit normal.
        let face = glam::Vec3::new(
            e1.y * e2.z - e1.z * e2.y,
            e1.z * e2.x - e1.x * e2.z,
            e1.x * e2.y - e1.y * e2.x,
        );
        if face.length() < min_face_normal_length {
            continue;
        }
        for &index in triangle.iter() {
            let slot = &mut accum[index as usize];
            slot[0] += face.x;
            slot[1] += face.y;
            slot[2] += face.z;
        }
    }

    let mut changed = 0usize;
    for (index, normal) in accum.iter().enumerate() {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if length < 1e-12 {
            continue; // isolated / degenerate vertex: keep what we had
        }
        let unit = [normal[0] / length, normal[1] / length, normal[2] / length];
        let base = index * mesh.stride + 3;
        let current = [
            mesh.vertices[base],
            mesh.vertices[base + 1],
            mesh.vertices[base + 2],
        ];
        let dot = current[0] * unit[0] + current[1] * unit[1] + current[2] * unit[2];
        if (dot - 1.0).abs() > 1e-6 {
            changed += 1;
        }
        mesh.vertices[base] = unit[0];
        mesh.vertices[base + 1] = unit[1];
        mesh.vertices[base + 2] = unit[2];
    }
    changed
}

// ---------------------------------------------------------------------------
// Morph targets (P2-A5)
// ---------------------------------------------------------------------------

/// One morph target's per-vertex deltas.
///
/// glTF stores morph attributes as offsets against the base primitive, so
/// `positions` is always parallel to the vertex stream while `normals` may be
/// empty when the target only displaces geometry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MorphTarget {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
}

/// Blend `base + Σ(target delta × weight)` into `mesh` (P2-A5).
///
/// `base` is the interleaved rest-pose vertex buffer (same layout as
/// `mesh.vertices`); `weights` is indexed like `targets` and missing weights
/// count as zero. Returns `false` when the vertex counts disagree, in which
/// case `mesh` is left untouched.
pub fn apply_morph(
    mesh: &mut MeshData,
    base: &[f32],
    targets: &[MorphTarget],
    weights: &[f32],
) -> bool {
    assert!(
        mesh.stride >= 8,
        "morph targets assume the pos+normal+uv prefix layout"
    );
    let vertex_count = mesh.vertex_count();
    if base.len() != mesh.vertices.len() {
        return false;
    }
    if targets
        .iter()
        .any(|target| target.positions.len() != vertex_count)
    {
        return false;
    }

    mesh.vertices.copy_from_slice(base);

    for (target, weight) in targets.iter().zip(weights.iter().copied()) {
        if weight == 0.0 {
            continue;
        }
        let has_normals = target.normals.len() == vertex_count;
        for vertex in 0..vertex_count {
            let offset = vertex * mesh.stride;
            let delta = target.positions[vertex];
            mesh.vertices[offset] += delta[0] * weight;
            mesh.vertices[offset + 1] += delta[1] * weight;
            mesh.vertices[offset + 2] += delta[2] * weight;
            if has_normals {
                let normal = target.normals[vertex];
                mesh.vertices[offset + 3] += normal[0] * weight;
                mesh.vertices[offset + 4] += normal[1] * weight;
                mesh.vertices[offset + 5] += normal[2] * weight;
            }
        }
    }

    // Summed normals drift away from unit length; renormalise without ever
    // producing NaN for a degenerate target.
    for vertex in 0..vertex_count {
        let offset = vertex * mesh.stride + 3;
        let normal = glam::Vec3::new(
            mesh.vertices[offset],
            mesh.vertices[offset + 1],
            mesh.vertices[offset + 2],
        );
        if normal.length_squared() > 1.0e-12 {
            let unit = normal.normalize();
            mesh.vertices[offset] = unit.x;
            mesh.vertices[offset + 1] = unit.y;
            mesh.vertices[offset + 2] = unit.z;
        } else {
            mesh.vertices[offset] = base[offset];
            mesh.vertices[offset + 1] = base[offset + 1];
            mesh.vertices[offset + 2] = base[offset + 2];
        }
    }
    true
}

/// Apply linear-blend skinning to `mesh` in place (P2-A4).
///
/// `rest` is the interleaved rest-pose vertex buffer (same layout as
/// `mesh.vertices`), `joints`/`weights` hold four influences per vertex and
/// `matrices` are `jointWorld × inverseBind` matrices. Positions and normals
/// are deformed; UVs are copied from the rest pose. Returns `false` when the
/// inputs disagree on vertex count.
///
/// A vertex whose weights sum to zero keeps its rest position and normal, so a
/// malformed asset cannot collapse geometry to the origin.
pub fn skin_vertices(
    mesh: &mut MeshData,
    rest: &[f32],
    joints: &[[u16; 4]],
    weights: &[[f32; 4]],
    matrices: &[glam::Mat4],
) -> bool {
    let vertex_count = mesh.vertex_count();
    if rest.len() != mesh.vertices.len()
        || joints.len() != vertex_count
        || weights.len() != vertex_count
        || matrices.is_empty()
    {
        return false;
    }

    // Normals transform with the inverse transpose of each joint's linear
    // part, so non-uniform joint scale does not skew lighting.
    let normal_matrices: Vec<glam::Mat3> = matrices
        .iter()
        .map(|matrix| {
            let linear = glam::Mat3::from_mat4(*matrix);
            if linear.determinant().abs() > 1.0e-12 {
                linear.inverse().transpose()
            } else {
                linear
            }
        })
        .collect();

    for vertex in 0..vertex_count {
        let base = vertex * mesh.stride;
        let rest_position = glam::Vec3::new(rest[base], rest[base + 1], rest[base + 2]);
        let rest_normal = glam::Vec3::new(rest[base + 3], rest[base + 4], rest[base + 5]);

        let mut position = glam::Vec3::ZERO;
        let mut normal = glam::Vec3::ZERO;
        let mut total_weight = 0.0;
        for influence in 0..4 {
            let weight = weights[vertex][influence];
            if weight <= 0.0 {
                continue;
            }
            let Some(matrix) = matrices.get(joints[vertex][influence] as usize) else {
                continue;
            };
            position += matrix.transform_point3(rest_position) * weight;
            normal += normal_matrices[joints[vertex][influence] as usize]
                .mul_vec3(rest_normal)
                * weight;
            total_weight += weight;
        }

        if total_weight > 1.0e-6 {
            position /= total_weight;
            normal = if normal.length_squared() > 1.0e-12 {
                normal.normalize()
            } else {
                rest_normal
            };
        } else {
            position = rest_position;
            normal = rest_normal;
        }

        mesh.vertices[base] = position.x;
        mesh.vertices[base + 1] = position.y;
        mesh.vertices[base + 2] = position.z;
        mesh.vertices[base + 3] = normal.x;
        mesh.vertices[base + 4] = normal.y;
        mesh.vertices[base + 5] = normal.z;
        // UVs / COLOR_0 / TANGENT / TEXCOORD_1 tail stays unchanged.
        mesh.vertices[base + 6..base + mesh.stride]
            .copy_from_slice(&rest[base + 6..base + mesh.stride]);
    }
    true
}

/// Per-vertex tangents for normal mapping: `[tx, ty, tz, handedness]`.
///
/// Follows the Lengyel construction: accumulate `duv`-weighted edge tangents,
/// then Gram-Schmidt orthogonalise each against its normal. `w` is `±1` so the
/// bitangent can be rebuilt as `cross(n, t.xyz) * t.w`. Vertices with no usable
/// UV gradient get a perpendicular fallback, so the result is always finite and
/// unit-length.
pub fn compute_tangents(mesh: &MeshData) -> Vec<[f32; 4]> {
    assert!(
        mesh.stride >= 8,
        "tangents assume the pos+normal+uv prefix layout"
    );

    let vertex_count = mesh.vertex_count();
    let mut tangent = vec![[0.0f32; 3]; vertex_count];
    let mut bitangent = vec![[0.0f32; 3]; vertex_count];

    for triangle in mesh.indices.chunks_exact(3) {
        let p0 = read_position(mesh, triangle[0]);
        let p1 = read_position(mesh, triangle[1]);
        let p2 = read_position(mesh, triangle[2]);
        let uv0 = read_uv(mesh, triangle[0]);
        let uv1 = read_uv(mesh, triangle[1]);
        let uv2 = read_uv(mesh, triangle[2]);

        let e1 = p1 - p0;
        let e2 = p2 - p0;
        let du1 = uv1[0] - uv0[0];
        let dv1 = uv1[1] - uv0[1];
        let du2 = uv2[0] - uv0[0];
        let dv2 = uv2[1] - uv0[1];
        let determinant = du1 * dv2 - du2 * dv1;
        if determinant.abs() < 1e-12 {
            continue;
        }
        let reciprocal = 1.0 / determinant;
        let s = (e1 * dv2 - e2 * dv1) * reciprocal;
        let t = (e2 * du1 - e1 * du2) * reciprocal;

        for &index in triangle.iter() {
            let slot = &mut tangent[index as usize];
            slot[0] += s.x;
            slot[1] += s.y;
            slot[2] += s.z;
            let slot = &mut bitangent[index as usize];
            slot[0] += t.x;
            slot[1] += t.y;
            slot[2] += t.z;
        }
    }

    (0..vertex_count)
        .map(|index| {
            let n = read_normal(mesh, index as u32);
            let t = glam::Vec3::from(tangent[index]);
            let b = glam::Vec3::from(bitangent[index]);

            let mut orthogonal = t - n * n.dot(t);
            if orthogonal.length_squared() < 1e-12 {
                orthogonal = fallback_tangent(n);
            }
            orthogonal = orthogonal.normalize();

            let handedness = if n.cross(orthogonal).dot(b) < 0.0 {
                -1.0
            } else {
                1.0
            };
            [orthogonal.x, orthogonal.y, orthogonal.z, handedness]
        })
        .collect()
}

/// Pick any unit vector perpendicular to `n` (used when UVs give no gradient).
fn fallback_tangent(n: glam::Vec3) -> glam::Vec3 {
    let axis = if n.x.abs() < 0.9 {
        glam::Vec3::X
    } else {
        glam::Vec3::Y
    };
    n.cross(axis)
}

fn read_position(mesh: &MeshData, index: u32) -> glam::Vec3 {
    let base = index as usize * mesh.stride;
    glam::Vec3::new(
        mesh.vertices[base],
        mesh.vertices[base + 1],
        mesh.vertices[base + 2],
    )
}

fn read_normal(mesh: &MeshData, index: u32) -> glam::Vec3 {
    let base = index as usize * mesh.stride + 3;
    glam::Vec3::new(
        mesh.vertices[base],
        mesh.vertices[base + 1],
        mesh.vertices[base + 2],
    )
}

fn read_uv(mesh: &MeshData, index: u32) -> [f32; 2] {
    let base = index as usize * mesh.stride + 6;
    [mesh.vertices[base], mesh.vertices[base + 1]]
}
