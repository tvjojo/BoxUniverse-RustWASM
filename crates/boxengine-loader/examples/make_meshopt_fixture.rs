//! Generate the repository's own `EXT_meshopt_compression` fixture (P2-A8).
//!
//! `MeshoptSphere.glb` stores a UV sphere with three compressed attribute
//! bufferViews (position, octahedral-filtered normals, UVs) and one compressed
//! index buffer. The uncompressed fallback data is omitted, which the spec
//! allows when the extension is required; this keeps the GLB small and proves
//! the loader really decoded the compressed ranges.
//!
//! Run from the repository root:
//!   cargo run -p boxengine-loader --example make_meshopt_fixture

use std::path::Path;

use meshoptimizer::{
    encode_index_buffer, encode_index_buffer_bound, encode_vertex_buffer,
    encode_vertex_buffer_bound,
};
use serde_json::json;

const SEGMENTS: usize = 16;
const RINGS: usize = 8;
const RADIUS: f32 = 0.5;

fn pad4(length: usize) -> usize {
    (length + 3) & !3
}

fn main() {
    let vertex_count = (SEGMENTS + 1) * (RINGS + 1);
    let mut positions = Vec::with_capacity(vertex_count * 3);
    let mut normals4 = Vec::with_capacity(vertex_count * 4);
    let mut uvs = Vec::with_capacity(vertex_count * 2);
    for ring in 0..=RINGS {
        let v = ring as f32 / RINGS as f32;
        let theta = std::f32::consts::PI * v;
        let (sin_theta, cos_theta) = theta.sin_cos();
        for segment in 0..=SEGMENTS {
            let u = segment as f32 / SEGMENTS as f32;
            let phi = std::f32::consts::TAU * u;
            let (sin_phi, cos_phi) = phi.sin_cos();
            let normal = [sin_theta * cos_phi, cos_theta, sin_theta * sin_phi];
            positions.extend_from_slice(&[
                normal[0] * RADIUS,
                normal[1] * RADIUS,
                normal[2] * RADIUS,
            ]);
            normals4.extend_from_slice(&[normal[0], normal[1], normal[2], 0.0]);
            uvs.extend_from_slice(&[u, v]);
        }
    }

    let row = SEGMENTS + 1;
    let mut indices = Vec::with_capacity(SEGMENTS * RINGS * 6);
    for ring in 0..RINGS {
        for segment in 0..SEGMENTS {
            let a = (ring * row + segment) as u32;
            let b = a + 1;
            let c = a + row as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }

    let position_bytes: Vec<u8> = positions.iter().flat_map(|v| v.to_le_bytes()).collect();
    let uv_bytes: Vec<u8> = uvs.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut normal_bytes = vec![0u8; vertex_count * 4];
    meshoptimizer::encode_filter_oct(&mut normal_bytes, vertex_count, 4, 8, &normals4)
        .expect("oct encode");

    let position_encoded = encode_vertices(&position_bytes, vertex_count, 12);
    let normal_encoded = encode_vertices(&normal_bytes, vertex_count, 4);
    let uv_encoded = encode_vertices(&uv_bytes, vertex_count, 8);
    let index_encoded = encode_indices(&indices);

    let glb = build_glb(
        vertex_count,
        indices.len(),
        &positions,
        &[
            (&position_encoded, 12, "NONE"),
            (&normal_encoded, 4, "OCTAHEDRAL"),
            (&uv_encoded, 8, "NONE"),
        ],
        &index_encoded,
    );

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let outputs = [
        manifest.join("tests/fixtures/gltf/MeshoptSphere.glb"),
        manifest.join("../../examples/rust/assets/MeshoptSphere.glb"),
    ];
    for output in &outputs {
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent).expect("create output directory");
        }
        std::fs::write(output, &glb).expect("write MeshoptSphere.glb");
        println!("wrote {} ({} bytes)", output.display(), glb.len());
    }

    let raw = vertex_count * (12 + 4 + 8) + indices.len() * 4;
    let compressed =
        position_encoded.len() + normal_encoded.len() + uv_encoded.len() + index_encoded.len();
    println!(
        "vertices={vertex_count} indices={} compressed={compressed} raw={raw} ratio={:.2}x",
        indices.len(),
        raw as f32 / compressed as f32
    );

    // Round-trip through the real loader so a broken fixture fails here.
    let document =
        boxengine_loader::parse_gltf_file(&outputs[0]).expect("generated GLB must parse");
    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.positions.len(), vertex_count);
    assert_eq!(primitive.normals.len(), vertex_count);
    assert_eq!(primitive.uvs.len(), vertex_count);
    assert_eq!(
        primitive.indices.as_ref().expect("indices").len(),
        indices.len()
    );
    println!("loader round-trip OK");
}

fn encode_vertices(vertices: &[u8], count: usize, stride: usize) -> Vec<u8> {
    let bound = encode_vertex_buffer_bound(count, stride).expect("bound");
    let mut buffer = vec![0u8; bound];
    let size = buffer.len();
    let written =
        encode_vertex_buffer(&mut buffer, size, vertices, count, stride).expect("encode vertices");
    buffer.truncate(written);
    buffer
}

fn encode_indices(indices: &[u32]) -> Vec<u8> {
    let bound = encode_index_buffer_bound(indices.len(), indices.len()).expect("bound");
    let mut buffer = vec![0u8; bound];
    let size = buffer.len();
    let written =
        encode_index_buffer(&mut buffer, size, indices, indices.len()).expect("encode indices");
    buffer.truncate(written);
    buffer
}

/// `attributes` are `(encoded bytes, byteStride, filter)` in view order.
fn build_glb(
    vertex_count: usize,
    index_count: usize,
    positions: &[f32],
    attributes: &[(&[u8], usize, &str)],
    index_data: &[u8],
) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut offsets = Vec::new();

    let mut push = |bytes: &[u8]| {
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        let padding = pad4(bin.len()) - bin.len();
        bin.resize(bin.len() + padding, 0);
        offsets.push((offset, bytes.len()));
    };
    for (bytes, _, _) in attributes {
        push(bytes);
    }
    push(index_data);

    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in positions.chunks_exact(3) {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }

    for (index, (_, stride, filter)) in attributes.iter().enumerate() {
        let (offset, length) = offsets[index];
        let target = 34962;
        let mode = "ATTRIBUTES";
        views.push(json!({
            "byteStride": stride,
            "target": target,
            "extensions": {
                "EXT_meshopt_compression": {
                    "buffer": 0,
                    "byteOffset": offset,
                    "byteLength": length,
                    "byteStride": stride,
                    "count": vertex_count,
                    "mode": mode,
                    "filter": filter
                }
            }
        }));
    }
    let (index_offset, index_length) = offsets[attributes.len()];
    views.push(json!({
        "byteStride": 4,
        "target": 34963,
        "extensions": {
            "EXT_meshopt_compression": {
                "buffer": 0,
                "byteOffset": index_offset,
                "byteLength": index_length,
                "byteStride": 4,
                "count": index_count,
                "mode": "TRIANGLES",
                "filter": "NONE"
            }
        }
    }));

    let accessors = [
        json!({
            "bufferView": 0, "byteOffset": 0, "componentType": 5126,
            "count": vertex_count, "type": "VEC3", "min": min, "max": max
        }),
        json!({
            "bufferView": 1, "byteOffset": 0, "componentType": 5120,
            "normalized": true, "count": vertex_count, "type": "VEC3"
        }),
        json!({
            "bufferView": 2, "byteOffset": 0, "componentType": 5126,
            "count": vertex_count, "type": "VEC2"
        }),
        json!({
            "bufferView": 3, "byteOffset": 0, "componentType": 5125,
            "count": index_count, "type": "SCALAR"
        }),
    ];

    let gltf = json!({
        "asset": { "version": "2.0", "generator": "BoxEngine meshopt fixture generator" },
        "extensionsUsed": ["EXT_meshopt_compression"],
        "extensionsRequired": ["EXT_meshopt_compression"],
        "scene": 0,
        "scenes": [{ "name": "MeshoptSphere", "nodes": [0] }],
        "nodes": [{ "name": "MeshoptSphere", "mesh": 0 }],
        "meshes": [{
            "name": "MeshoptSphereMesh",
            "primitives": [{
                "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
                "indices": 3,
                "material": 0,
                "mode": 4
            }]
        }],
        "materials": [{
            "name": "MeshoptOrange",
            "pbrMetallicRoughness": {
                "baseColorFactor": [0.93, 0.48, 0.14, 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 0.5
            }
        }],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "byteLength": bin.len() }]
    });

    let json_bytes = serde_json::to_vec(&gltf).expect("serialize glTF JSON");
    let json_padded = pad4(json_bytes.len());
    let bin_padded = pad4(bin.len());
    let total = 12 + 8 + json_padded + 8 + bin_padded;

    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_padded as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    glb.extend_from_slice(&json_bytes);
    glb.resize(glb.len() + (json_padded - json_bytes.len()), b' ');
    glb.extend_from_slice(&(bin_padded as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    glb.extend_from_slice(&bin);
    glb.resize(glb.len() + (bin_padded - bin.len()), 0);
    glb
}
