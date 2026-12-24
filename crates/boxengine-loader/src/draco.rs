//! Draco mesh decoding for `KHR_draco_mesh_compression` (P2-A6).
//!
//! The decoder is `draco-core`, a pure-Rust implementation of the Draco
//! bitstream. It is linked for both native and `wasm32` builds, so compressed
//! glTF assets never need a JavaScript decoder or an extra `.wasm` file.
//!
//! Scope: triangle meshes and the glTF core attribute semantics. Morph targets
//! are not part of the Draco extension and are rejected by the caller; point
//! clouds are not consumed by the engine and are decoded as a mesh failure.

use std::collections::BTreeMap;

use draco_core::{DataType, DecodeLimits, DecoderBuffer, Mesh, MeshDecoder};

use crate::LoadError;

/// Cap on a single decoded primitive. The engine is a browser engine, so an
/// absurd header should fail quickly instead of exhausting the page's memory.
const MAX_POINTS: u64 = 4_000_000;
const MAX_FACES: u64 = 8_000_000;
const MAX_DECODED_BYTES: u64 = 256 << 20;

/// Vertex streams recovered from one Draco-compressed primitive.
#[derive(Debug, Default)]
pub(crate) struct DecodedDraco {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub tangents: Vec<[f32; 4]>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

/// Decode one Draco stream.
///
/// `attribute_ids` is the extension's `attributes` map: glTF semantic name →
/// Draco attribute unique id. `POSITION` is mandatory; every other core
/// attribute is optional. Unknown semantics are ignored.
pub(crate) fn decode(
    bytes: &[u8],
    attribute_ids: &BTreeMap<String, u32>,
) -> Result<DecodedDraco, LoadError> {
    if bytes.is_empty() {
        return Err(LoadError::InvalidFormat(
            "KHR_draco_mesh_compression: empty bufferView".into(),
        ));
    }

    let limits = DecodeLimits::default()
        .with_max_points(MAX_POINTS)
        .with_max_faces(MAX_FACES)
        .with_max_decoded_bytes(MAX_DECODED_BYTES);
    let mut buffer = DecoderBuffer::new(bytes).with_limits(limits);
    let mut mesh = Mesh::new();
    MeshDecoder::new()
        .decode(&mut buffer, &mut mesh)
        .map_err(|error| LoadError::ParseError(format!("draco: {error}")))?;

    let point_count = mesh.num_points();
    if point_count == 0 {
        return Err(LoadError::InvalidFormat(
            "KHR_draco_mesh_compression: decoded 0 points".into(),
        ));
    }
    if mesh.num_faces() == 0 {
        return Err(LoadError::InvalidFormat(
            "KHR_draco_mesh_compression: decoded 0 faces (point clouds are not drawable)".into(),
        ));
    }

    let position_id = *attribute_ids.get("POSITION").ok_or_else(|| {
        LoadError::InvalidFormat(
            "KHR_draco_mesh_compression: attributes map has no POSITION".into(),
        )
    })?;
    let positions = read_vec3(&mesh, position_id, point_count, "POSITION")?;

    let normals = match attribute_ids.get("NORMAL") {
        Some(&id) => read_vec3(&mesh, id, point_count, "NORMAL")?,
        None => Vec::new(),
    };
    let uvs = match attribute_ids.get("TEXCOORD_0") {
        Some(&id) => read_vec2(&mesh, id, point_count, "TEXCOORD_0")?,
        None => Vec::new(),
    };
    let colors = match attribute_ids.get("COLOR_0") {
        Some(&id) => read_colors(&mesh, id, point_count)?,
        None => Vec::new(),
    };
    let tangents = match attribute_ids.get("TANGENT") {
        Some(&id) => read_tangents(&mesh, id, point_count)?,
        None => Vec::new(),
    };
    let joints = match attribute_ids.get("JOINTS_0") {
        Some(&id) => read_joints(&mesh, id, point_count)?,
        None => Vec::new(),
    };
    let weights = match attribute_ids.get("WEIGHTS_0") {
        Some(&id) => read_weights(&mesh, id, point_count)?,
        None => Vec::new(),
    };

    let mut indices = Vec::with_capacity(mesh.num_faces() * 3);
    for face in mesh.faces() {
        for point in face {
            let index = point.0;
            if index as usize >= point_count {
                return Err(LoadError::InvalidFormat(format!(
                    "draco: face references point {index} (decoded {point_count})"
                )));
            }
            indices.push(index);
        }
    }

    Ok(DecodedDraco {
        positions,
        normals,
        uvs,
        colors,
        tangents,
        joints,
        weights,
        indices,
    })
}

/// Look up one decoded attribute by its Draco unique id.
fn attribute<'a>(
    mesh: &'a Mesh,
    unique_id: u32,
    semantic: &str,
) -> Result<&'a draco_core::PointAttribute, LoadError> {
    let id = mesh.attribute_id_by_unique_id(unique_id);
    if id < 0 {
        return Err(LoadError::InvalidFormat(format!(
            "KHR_draco_mesh_compression: {semantic} references missing Draco attribute {unique_id}"
        )));
    }
    mesh.try_attribute(id).map_err(|error| {
        LoadError::InvalidFormat(format!(
            "KHR_draco_mesh_compression: {semantic} attribute {unique_id}: {error}"
        ))
    })
}

/// Component count of a decoded attribute, validated against `expected`.
fn components(
    attribute: &draco_core::PointAttribute,
    semantic: &str,
    expected: &[usize],
) -> Result<usize, LoadError> {
    let components = attribute.num_components() as usize;
    if !expected.contains(&components) {
        return Err(LoadError::InvalidFormat(format!(
            "draco: {semantic} has {components} components, expected {expected:?}"
        )));
    }
    Ok(components)
}

/// `read_f32s` widens integer attributes without applying the glTF
/// `normalized` scaling, so integer-encoded weights/colours are rescaled here.
fn read_raw(
    mesh: &Mesh,
    unique_id: u32,
    semantic: &str,
    components: usize,
    point_count: usize,
) -> Result<Vec<f32>, LoadError> {
    let attribute = attribute(mesh, unique_id, semantic)?;
    let mut values = attribute.read_f32s(point_count, components);
    if attribute.normalized() {
        let scale = match attribute.data_type() {
            DataType::Int8 => 1.0 / 127.0,
            DataType::Uint8 => 1.0 / 255.0,
            DataType::Int16 => 1.0 / 32767.0,
            DataType::Uint16 => 1.0 / 65535.0,
            _ => 1.0,
        };
        if scale != 1.0 {
            for value in &mut values {
                *value *= scale;
            }
        }
    }
    Ok(values)
}

fn read_vec3(
    mesh: &Mesh,
    unique_id: u32,
    point_count: usize,
    semantic: &str,
) -> Result<Vec<[f32; 3]>, LoadError> {
    let attribute = attribute(mesh, unique_id, semantic)?;
    components(attribute, semantic, &[3])?;
    let values = read_raw(mesh, unique_id, semantic, 3, point_count)?;
    Ok(values
        .chunks_exact(3)
        .map(|chunk| [chunk[0], chunk[1], chunk[2]])
        .collect())
}

fn read_vec2(
    mesh: &Mesh,
    unique_id: u32,
    point_count: usize,
    semantic: &str,
) -> Result<Vec<[f32; 2]>, LoadError> {
    let attribute = attribute(mesh, unique_id, semantic)?;
    components(attribute, semantic, &[2])?;
    let values = read_raw(mesh, unique_id, semantic, 2, point_count)?;
    Ok(values
        .chunks_exact(2)
        .map(|chunk| [chunk[0], chunk[1]])
        .collect())
}

fn read_colors(
    mesh: &Mesh,
    unique_id: u32,
    point_count: usize,
) -> Result<Vec<[f32; 4]>, LoadError> {
    let attribute = attribute(mesh, unique_id, "COLOR_0")?;
    let count = components(attribute, "COLOR_0", &[3, 4])?;
    let values = read_raw(mesh, unique_id, "COLOR_0", count, point_count)?;
    Ok(values
        .chunks_exact(count)
        .map(|chunk| {
            if count == 4 {
                [chunk[0], chunk[1], chunk[2], chunk[3]]
            } else {
                [chunk[0], chunk[1], chunk[2], 1.0]
            }
        })
        .collect())
}

fn read_tangents(
    mesh: &Mesh,
    unique_id: u32,
    point_count: usize,
) -> Result<Vec<[f32; 4]>, LoadError> {
    let attribute = attribute(mesh, unique_id, "TANGENT")?;
    let count = components(attribute, "TANGENT", &[3, 4])?;
    let values = read_raw(mesh, unique_id, "TANGENT", count, point_count)?;
    Ok(values
        .chunks_exact(count)
        .map(|chunk| {
            if count == 4 {
                [chunk[0], chunk[1], chunk[2], chunk[3]]
            } else {
                [chunk[0], chunk[1], chunk[2], 1.0]
            }
        })
        .collect())
}

fn read_joints(
    mesh: &Mesh,
    unique_id: u32,
    point_count: usize,
) -> Result<Vec<[u16; 4]>, LoadError> {
    let attribute = attribute(mesh, unique_id, "JOINTS_0")?;
    components(attribute, "JOINTS_0", &[4])?;
    // Joint indices are integers; never apply normalized scaling to them.
    let values = attribute.read_f32s(point_count, 4);
    Ok(values
        .chunks_exact(4)
        .map(|chunk| {
            [
                chunk[0].max(0.0) as u16,
                chunk[1].max(0.0) as u16,
                chunk[2].max(0.0) as u16,
                chunk[3].max(0.0) as u16,
            ]
        })
        .collect())
}

fn read_weights(
    mesh: &Mesh,
    unique_id: u32,
    point_count: usize,
) -> Result<Vec<[f32; 4]>, LoadError> {
    let attribute = attribute(mesh, unique_id, "WEIGHTS_0")?;
    components(attribute, "WEIGHTS_0", &[4])?;
    let values = read_raw(mesh, unique_id, "WEIGHTS_0", 4, point_count)?;
    Ok(values
        .chunks_exact(4)
        .map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3]])
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use draco_core::{
        EncoderBuffer, EncoderOptions, FaceIndex, GeometryAttributeType, MeshEncoder,
        PointAttribute,
    };

    fn attribute(
        attribute_type: GeometryAttributeType,
        components: u8,
        data_type: DataType,
        normalized: bool,
        count: usize,
        bytes: &[u8],
    ) -> PointAttribute {
        let mut attribute = PointAttribute::new();
        attribute.init(attribute_type, components, data_type, normalized, count);
        attribute.buffer_mut().write(0, bytes);
        attribute
    }

    fn f32_bytes(values: &[f32]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    /// Encode a 3×3 grid carrying every core attribute the decoder consumes.
    fn encoded_grid() -> Vec<u8> {
        let mut mesh = Mesh::new();
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut uvs = Vec::new();
        let mut joints = Vec::new();
        let mut weights = Vec::new();
        let mut colors = Vec::new();
        let mut tangents = Vec::new();
        for row in 0..3 {
            for column in 0..3 {
                let u = column as f32 / 2.0;
                let v = row as f32 / 2.0;
                positions.extend_from_slice(&[u, v, 0.0]);
                normals.extend_from_slice(&[0.0, 0.0, 1.0]);
                uvs.extend_from_slice(&[u, v]);
                joints.extend_from_slice(&[0, 1, 2, 3]);
                weights.extend_from_slice(&[255, 0, 0, 0]); // Uint8 normalized -> 1.0
                colors.extend_from_slice(&[255, 0, 0, 255]); // Uint8 normalized
                tangents.extend_from_slice(&[1.0, 0.0, 0.0, 1.0]);
            }
        }
        mesh.add_attribute(attribute(
            GeometryAttributeType::Position,
            3,
            DataType::Float32,
            false,
            9,
            &f32_bytes(&positions),
        ));
        mesh.add_attribute(attribute(
            GeometryAttributeType::Normal,
            3,
            DataType::Float32,
            false,
            9,
            &f32_bytes(&normals),
        ));
        mesh.add_attribute(attribute(
            GeometryAttributeType::TexCoord,
            2,
            DataType::Float32,
            false,
            9,
            &f32_bytes(&uvs),
        ));
        mesh.add_attribute(attribute(
            GeometryAttributeType::Generic,
            4,
            DataType::Uint16,
            false,
            9,
            &joints
                .iter()
                .flat_map(|value| (*value as u16).to_le_bytes())
                .collect::<Vec<_>>(),
        ));
        mesh.add_attribute(attribute(
            GeometryAttributeType::Generic,
            4,
            DataType::Uint8,
            true,
            9,
            &weights,
        ));
        mesh.add_attribute(attribute(
            GeometryAttributeType::Color,
            4,
            DataType::Uint8,
            true,
            9,
            &colors,
        ));
        mesh.add_attribute(attribute(
            GeometryAttributeType::Generic,
            4,
            DataType::Float32,
            false,
            9,
            &f32_bytes(&tangents),
        ));

        mesh.set_num_faces(8);
        let mut face = 0;
        for row in 0..2u32 {
            for column in 0..2u32 {
                let a = row * 3 + column;
                let b = a + 1;
                let c = a + 3;
                let d = c + 1;
                mesh.set_face(FaceIndex(face), [a.into(), b.into(), d.into()]);
                mesh.set_face(FaceIndex(face + 1), [a.into(), d.into(), c.into()]);
                face += 2;
            }
        }

        let mut encoder = MeshEncoder::new();
        encoder.set_mesh(mesh);
        let options = EncoderOptions::new();
        let mut buffer = EncoderBuffer::new();
        encoder.encode(&options, &mut buffer).expect("encode");
        buffer.data().to_vec()
    }

    fn ids() -> BTreeMap<String, u32> {
        BTreeMap::from([
            ("POSITION".to_string(), 0),
            ("NORMAL".to_string(), 1),
            ("TEXCOORD_0".to_string(), 2),
            ("JOINTS_0".to_string(), 3),
            ("WEIGHTS_0".to_string(), 4),
            ("COLOR_0".to_string(), 5),
            ("TANGENT".to_string(), 6),
        ])
    }

    #[test]
    fn decodes_joint_weight_colour_and_tangent_attributes() {
        let stream = encoded_grid();
        let decoded = decode(&stream, &ids()).expect("decode");

        assert_eq!(decoded.positions.len(), 9);
        assert_eq!(decoded.normals.len(), 9);
        assert_eq!(decoded.uvs.len(), 9);
        assert_eq!(decoded.indices.len(), 8 * 3);

        for position in &decoded.positions {
            assert!((0.0..=1.0).contains(&position[0]), "{position:?}");
            assert!((0.0..=1.0).contains(&position[1]), "{position:?}");
            assert!(position[2].abs() < 0.05, "{position:?}");
        }
        assert_eq!(decoded.joints[0], [0, 1, 2, 3]);
        assert_eq!(decoded.weights[0], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(decoded.colors[0], [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(decoded.tangents[0], [1.0, 0.0, 0.0, 1.0]);
        assert!(decoded
            .indices
            .iter()
            .all(|index| (*index as usize) < decoded.positions.len()));
    }

    #[test]
    fn missing_position_mapping_is_rejected() {
        let stream = encoded_grid();
        let mut ids = ids();
        ids.remove("POSITION");
        let error = decode(&stream, &ids).unwrap_err();
        assert!(
            matches!(error, LoadError::InvalidFormat(ref message) if message.contains("POSITION")),
            "{error:?}"
        );
    }

    #[test]
    fn truncated_stream_is_reported() {
        let mut stream = encoded_grid();
        stream.truncate(stream.len() / 2);
        let error = decode(&stream, &ids()).unwrap_err();
        assert!(
            matches!(error, LoadError::ParseError(_)),
            "unexpected error: {error:?}"
        );
    }
}
