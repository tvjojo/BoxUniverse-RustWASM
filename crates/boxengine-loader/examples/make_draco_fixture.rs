//! Generate the repository's own Draco-compressed glTF fixture (P2-A6).
//!
//! `DracoSphere.glb` is a 24×12 UV sphere whose POSITION/NORMAL/TEXCOORD_0
//! streams and index buffer are compressed with `KHR_draco_mesh_compression`.
//! The placeholder accessors intentionally have no `bufferView`, matching what
//! glTF exporters write for Draco: the decoder alone supplies the data.
//!
//! Run from the repository root:
//!   cargo run -p boxengine-loader --example make_draco_fixture
//!
//! The output is copied to the loader fixtures and to the demo assets folder.

use std::path::Path;

use draco_core::{
    DataType, EncoderBuffer, EncoderOptions, FaceIndex, GeometryAttributeType, Mesh, MeshEncoder,
    PointAttribute,
};
use serde_json::json;

const SEGMENTS: usize = 24;
const RINGS: usize = 12;
const RADIUS: f32 = 0.5;

fn pad4(length: usize) -> usize {
    (length + 3) & !3
}

fn main() {
    let (positions, normals, uvs, indices) = sphere();
    let vertex_count = positions.len() / 3;

    let mut mesh = Mesh::new();
    mesh.add_attribute(float_attribute(
        GeometryAttributeType::Position,
        3,
        &positions,
    ));
    mesh.add_attribute(float_attribute(GeometryAttributeType::Normal, 3, &normals));
    mesh.add_attribute(float_attribute(GeometryAttributeType::TexCoord, 2, &uvs));
    mesh.set_num_faces(indices.len() / 3);
    for (face, triangle) in indices.chunks_exact(3).enumerate() {
        mesh.set_face(
            FaceIndex(face as u32),
            [triangle[0].into(), triangle[1].into(), triangle[2].into()],
        );
    }

    let mut options = EncoderOptions::new();
    options.set_global_int("encoding_speed", 5);
    options.set_global_int("decoding_speed", 5);
    options.set_attribute_int(0, "quantization_bits", 14);
    options.set_attribute_int(1, "quantization_bits", 10);
    options.set_attribute_int(2, "quantization_bits", 12);

    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);
    let mut buffer = EncoderBuffer::new();
    encoder.encode(&options, &mut buffer).expect("draco encode");
    let draco = buffer.data();

    let raw_bytes = vertex_count * (3 + 3 + 2) * 4 + indices.len() * 4;
    let glb = wrap_glb(draco, vertex_count, &positions, indices.len());

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let outputs = [
        manifest.join("tests/fixtures/gltf/DracoSphere.glb"),
        manifest.join("../../examples/rust/assets/DracoSphere.glb"),
    ];
    for output in &outputs {
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent).expect("create output directory");
        }
        std::fs::write(output, &glb).expect("write DracoSphere.glb");
        println!("wrote {} ({} bytes)", output.display(), glb.len());
    }
    println!(
        "vertices={vertex_count} indices={} draco={} raw={raw_bytes} ratio={:.2}x",
        indices.len(),
        draco.len(),
        raw_bytes as f32 / draco.len() as f32
    );
}

fn sphere() -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<u32>) {
    let mut positions = Vec::with_capacity((RINGS + 1) * (SEGMENTS + 1) * 3);
    let mut normals = Vec::with_capacity(positions.capacity());
    let mut uvs = Vec::with_capacity((RINGS + 1) * (SEGMENTS + 1) * 2);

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
            normals.extend_from_slice(&normal);
            uvs.extend_from_slice(&[u, v]);
        }
    }

    let stride = SEGMENTS + 1;
    let mut indices = Vec::with_capacity(RINGS * SEGMENTS * 6);
    for ring in 0..RINGS {
        for segment in 0..SEGMENTS {
            let a = (ring * stride + segment) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            // Outward-facing CCW; rings run north to south.
            indices.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }
    (positions, normals, uvs, indices)
}

/// Build a `PointAttribute` from tightly packed little-endian f32 values.
fn float_attribute(
    attribute_type: GeometryAttributeType,
    components: u8,
    values: &[f32],
) -> PointAttribute {
    let count = values.len() / components as usize;
    let mut attribute = PointAttribute::new();
    attribute.init(attribute_type, components, DataType::Float32, false, count);
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    attribute.buffer_mut().write(0, &bytes);
    attribute
}

/// Wrap the Draco stream in a minimal GLB with placeholder accessors.
fn wrap_glb(draco: &[u8], vertex_count: usize, positions: &[f32], index_count: usize) -> Vec<u8> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for position in positions.chunks_exact(3) {
        for axis in 0..3 {
            min[axis] = min[axis].min(position[axis]);
            max[axis] = max[axis].max(position[axis]);
        }
    }

    let json = json!({
        "asset": { "version": "2.0", "generator": "BoxEngine Draco fixture generator" },
        "extensionsUsed": ["KHR_draco_mesh_compression"],
        "extensionsRequired": ["KHR_draco_mesh_compression"],
        "scene": 0,
        "scenes": [{ "name": "DracoSphere", "nodes": [0] }],
        "nodes": [{ "name": "DracoSphere", "mesh": 0 }],
        "meshes": [{
            "name": "DracoSphereMesh",
            "primitives": [{
                "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
                "indices": 3,
                "material": 0,
                "mode": 4,
                "extensions": {
                    "KHR_draco_mesh_compression": {
                        "bufferView": 0,
                        "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 }
                    }
                }
            }]
        }],
        "materials": [{
            "name": "DracoTeal",
            "pbrMetallicRoughness": {
                "baseColorFactor": [0.12, 0.68, 0.72, 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 0.4
            }
        }],
        "accessors": [
            { "componentType": 5126, "count": vertex_count, "type": "VEC3", "min": min, "max": max },
            { "componentType": 5126, "count": vertex_count, "type": "VEC3" },
            { "componentType": 5126, "count": vertex_count, "type": "VEC2" },
            { "componentType": 5125, "count": index_count, "type": "SCALAR" }
        ],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": draco.len() }],
        "buffers": [{ "byteLength": pad4(draco.len()) }]
    });

    let json_bytes = serde_json::to_vec(&json).expect("serialize glTF JSON");
    let json_padded = pad4(json_bytes.len());
    let bin_padded = pad4(draco.len());
    let total = 12 + 8 + json_padded + 8 + bin_padded;

    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(&0x4654_6C67u32.to_le_bytes()); // "glTF"
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_padded as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // "JSON"
    glb.extend_from_slice(&json_bytes);
    glb.resize(glb.len() + (json_padded - json_bytes.len()), b' ');
    glb.extend_from_slice(&(bin_padded as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // "BIN"
    glb.extend_from_slice(draco);
    glb.resize(glb.len() + (bin_padded - draco.len()), 0);
    glb
}
