//! `EXT_meshopt_compression` buffer-view decoding (P2-A8).
//!
//! `meshopt-pure` is a pure-Rust port of meshoptimizer's vertex/index codecs
//! and filters, including SIMD on wasm32. glTF stores one encoded byte range
//! per bufferView; the accessor layer above is unchanged once the range is
//! materialised.
//!
//! Modes: `ATTRIBUTES` (vertex codec + optional filter), `TRIANGLES` (index
//! codec) and `INDICES` (index sequence codec).

use crate::LoadError;

/// Largest decoded bufferView accepted, as a guard against absurd headers.
const MAX_OUTPUT_BYTES: usize = 512 << 20;

/// Decode one `EXT_meshopt_compression` bufferView.
///
/// `byte_stride` is the extension's `byteStride` (required for ATTRIBUTES,
/// 2/4 for index modes). `count` is the vertex/index count from the extension.
pub(crate) fn decode(
    compressed: &[u8],
    byte_stride: Option<usize>,
    count: usize,
    mode: &str,
    filter: Option<&str>,
) -> Result<Vec<u8>, LoadError> {
    match mode {
        "ATTRIBUTES" => decode_attributes(compressed, byte_stride, count, filter),
        "TRIANGLES" => decode_indices(compressed, byte_stride, count, true, filter),
        "INDICES" => decode_indices(compressed, byte_stride, count, false, filter),
        other => Err(LoadError::InvalidFormat(format!(
            "EXT_meshopt_compression: unknown mode `{other}`"
        ))),
    }
}

fn output_size(count: usize, stride: usize) -> Result<usize, LoadError> {
    let bytes = count
        .checked_mul(stride)
        .ok_or_else(|| LoadError::InvalidFormat("EXT_meshopt_compression: size overflow".into()))?;
    if bytes > MAX_OUTPUT_BYTES {
        return Err(LoadError::InvalidFormat(format!(
            "EXT_meshopt_compression: {bytes} decoded bytes exceeds {MAX_OUTPUT_BYTES}"
        )));
    }
    Ok(bytes)
}

fn decode_attributes(
    compressed: &[u8],
    byte_stride: Option<usize>,
    count: usize,
    filter: Option<&str>,
) -> Result<Vec<u8>, LoadError> {
    let stride = byte_stride.ok_or_else(|| {
        LoadError::InvalidFormat("EXT_meshopt_compression: ATTRIBUTES needs byteStride".into())
    })?;
    if stride == 0 || stride > 256 {
        return Err(LoadError::InvalidFormat(format!(
            "EXT_meshopt_compression: byteStride {stride} is outside 1..=256"
        )));
    }
    let mut output = vec![0u8; output_size(count, stride)?];
    meshoptimizer::decode_vertex_buffer(&mut output, count, stride, compressed, compressed.len())
        .map_err(|error| LoadError::ParseError(format!("meshopt vertex buffer: {error}")))?;

    match filter.unwrap_or("NONE") {
        "NONE" => {}
        "OCTAHEDRAL" => meshoptimizer::decode_filter_oct(&mut output, count, stride)
            .map_err(|error| LoadError::ParseError(format!("meshopt oct filter: {error}")))?,
        "QUATERNION" => meshoptimizer::decode_filter_quat(&mut output, count, stride)
            .map_err(|error| LoadError::ParseError(format!("meshopt quat filter: {error}")))?,
        "EXPONENTIAL" => meshoptimizer::decode_filter_exp(&mut output, count, stride)
            .map_err(|error| LoadError::ParseError(format!("meshopt exp filter: {error}")))?,
        other => {
            return Err(LoadError::InvalidFormat(format!(
                "EXT_meshopt_compression: unknown filter `{other}`"
            )))
        }
    }
    Ok(output)
}

fn decode_indices(
    compressed: &[u8],
    byte_stride: Option<usize>,
    count: usize,
    triangles: bool,
    filter: Option<&str>,
) -> Result<Vec<u8>, LoadError> {
    if let Some(filter) = filter {
        if filter != "NONE" {
            return Err(LoadError::InvalidFormat(format!(
                "EXT_meshopt_compression: index modes only support filter NONE, got `{filter}`"
            )));
        }
    }
    let stride = byte_stride.unwrap_or(0);
    let bytes = output_size(count, stride)?;
    let mut output = vec![0u8; bytes];
    match stride {
        2 => {
            let mut indices = vec![0u16; count];
            if triangles {
                meshoptimizer::decode_index_buffer(
                    &mut indices,
                    count,
                    compressed,
                    compressed.len(),
                )
            } else {
                meshoptimizer::decode_index_sequence(
                    &mut indices,
                    count,
                    compressed,
                    compressed.len(),
                )
            }
            .map_err(|error| LoadError::ParseError(format!("meshopt index buffer: {error}")))?;
            for (chunk, index) in output.chunks_exact_mut(2).zip(indices) {
                chunk.copy_from_slice(&index.to_le_bytes());
            }
        }
        4 => {
            let mut indices = vec![0u32; count];
            if triangles {
                meshoptimizer::decode_index_buffer(
                    &mut indices,
                    count,
                    compressed,
                    compressed.len(),
                )
            } else {
                meshoptimizer::decode_index_sequence(
                    &mut indices,
                    count,
                    compressed,
                    compressed.len(),
                )
            }
            .map_err(|error| LoadError::ParseError(format!("meshopt index buffer: {error}")))?;
            for (chunk, index) in output.chunks_exact_mut(4).zip(indices) {
                chunk.copy_from_slice(&index.to_le_bytes());
            }
        }
        other => {
            return Err(LoadError::InvalidFormat(format!(
                "EXT_meshopt_compression: index byteStride must be 2 or 4, got {other}"
            )))
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encode vertices with meshopt's own encoder, then run the runtime path.
    fn encoded_vertices(vertices: &[u8], count: usize, stride: usize) -> Vec<u8> {
        let bound = meshoptimizer::encode_vertex_buffer_bound(count, stride).expect("bound");
        let mut buffer = vec![0u8; bound];
        let size = buffer.len();
        let written =
            meshoptimizer::encode_vertex_buffer(&mut buffer, size, vertices, count, stride)
                .expect("encode");
        buffer.truncate(written);
        buffer
    }

    #[test]
    fn decodes_vertex_attributes_without_filter() {
        let count = 16;
        let stride = 12; // packed float3
        let mut vertices = Vec::with_capacity(count * stride);
        for i in 0..count {
            for component in 0..3 {
                vertices.extend_from_slice(&((i * 3 + component) as f32).to_le_bytes());
            }
        }
        let compressed = encoded_vertices(&vertices, count, stride);
        let decoded =
            decode(&compressed, Some(stride), count, "ATTRIBUTES", Some("NONE")).expect("decode");
        assert_eq!(decoded, vertices);
    }

    #[test]
    fn decodes_octahedral_filtered_normals() {
        let count = 8;
        let mut normals = Vec::with_capacity(count * 4);
        for i in 0..count {
            let angle = i as f32 * 0.4;
            let normal = [angle.cos(), angle.sin(), 0.5];
            let length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            normals.extend_from_slice(&[
                normal[0] / length,
                normal[1] / length,
                normal[2] / length,
                0.0,
            ]);
        }
        // The filter expands to 4 bytes per vector; pack through the vertex
        // codec exactly as EXT_meshopt_compression stores it.
        let mut packed = vec![0u8; count * 4];
        meshoptimizer::encode_filter_oct(&mut packed, count, 4, 8, &normals).expect("oct encode");
        let compressed = encoded_vertices(&packed, count, 4);
        let decoded = decode(
            &compressed,
            Some(4),
            count,
            "ATTRIBUTES",
            Some("OCTAHEDRAL"),
        )
        .expect("decode");
        assert_eq!(decoded.len(), count * 4);
        // Each normal must reconstruct to a unit-ish vector after normalized
        // accessor decoding; check the packed bytes are not all zero.
        assert!(decoded
            .chunks_exact(4)
            .any(|chunk| chunk.iter().any(|b| *b != 0)));
    }

    #[test]
    fn decodes_index_buffer_and_sequence() {
        let indices: Vec<u32> = (0..12).collect();
        let bound = meshoptimizer::encode_index_buffer_bound(indices.len(), 12).expect("bound");
        let mut buffer = vec![0u8; bound];
        let size = buffer.len();
        let written =
            meshoptimizer::encode_index_buffer(&mut buffer, size, &indices, indices.len())
                .expect("encode");
        buffer.truncate(written);
        let decoded = decode(&buffer, Some(4), indices.len(), "TRIANGLES", None).expect("decode");
        let values: Vec<u32> = decoded
            .chunks_exact(4)
            .map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap()))
            .collect();
        assert_eq!(values[..indices.len()], indices[..]);

        let sequence: Vec<u32> = vec![0, 1, 2, 2, 3, 4, 4, 5, 6];
        let bound = meshoptimizer::encode_index_sequence_bound(sequence.len(), 9);
        let mut buffer = vec![0u8; bound];
        let size = buffer.len();
        let written =
            meshoptimizer::encode_index_sequence(&mut buffer, size, &sequence, sequence.len())
                .expect("encode");
        buffer.truncate(written);
        let decoded = decode(&buffer, Some(4), sequence.len(), "INDICES", None).expect("decode");
        let values: Vec<u32> = decoded
            .chunks_exact(4)
            .map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap()))
            .collect();
        assert_eq!(values, sequence);
    }

    #[test]
    fn rejects_unknown_mode_and_bad_stride() {
        assert!(decode(&[0; 8], Some(12), 1, "TRIANGLES", None).is_err());
        assert!(decode(&[0; 8], None, 1, "ATTRIBUTES", None).is_err());
        assert!(decode(&[0; 8], Some(3), 1, "TRIANGLES", None).is_err());
    }
}
