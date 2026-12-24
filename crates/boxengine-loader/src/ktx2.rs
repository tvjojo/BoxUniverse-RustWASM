//! KTX2 / Basis Universal texture transcoding (P2-A7).
//!
//! `basisu` is a pure-Rust port of the Basis Universal transcoder: it accepts
//! ETC1S and UASTC KTX2 payloads (plus Zstandard-supercompressed levels) and
//! emits the RGBA8 data the WebGL2 texture path consumes. No JavaScript
//! transcoder or C/C++ object is involved.
//!
//! Scope: plain 2D textures (one layer, one face). Cubemaps, arrays and video
//! frames are rejected instead of silently sampling the wrong slice.

use basisu::{DecodeFlags, TargetFormat, Transcoder};

use crate::LoadError;

/// KTX2 identifier, including the trailing `\r\n\x1A\n`.
pub(crate) const MAGIC: [u8; 12] = [
    0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
];

/// Largest base dimension accepted from a compressed texture.
const MAX_DIMENSION: u32 = 16_384;
/// Largest sum of decoded mip bytes accepted.
const MAX_DECODED_BYTES: usize = 256 << 20;

/// A transcoded 2D texture.
#[derive(Debug, Clone)]
pub(crate) struct DecodedKtx2 {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8, base level first; each subsequent level is half
    /// the size (clamped to 1).
    pub levels: Vec<Vec<u8>>,
}

pub(crate) fn is_ktx2(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC)
}

/// Transcode every mip level of a KTX2 / `.basis` payload to RGBA8.
pub(crate) fn decode(bytes: &[u8]) -> Result<DecodedKtx2, LoadError> {
    if !is_ktx2(bytes) {
        return Err(LoadError::InvalidFormat(
            "KTX2: missing KTX 2.0 identifier".into(),
        ));
    }

    let texture = Transcoder::new(bytes)
        .map_err(|error| LoadError::ParseError(format!("ktx2: {error:?}")))?;

    if texture.face_count() > 1 {
        return Err(LoadError::InvalidFormat(format!(
            "KTX2 cubemaps are not supported ({} faces)",
            texture.face_count()
        )));
    }
    if texture.layer_count() > 1 {
        return Err(LoadError::InvalidFormat(format!(
            "KTX2 texture arrays are not supported ({} layers)",
            texture.layer_count()
        )));
    }
    if texture.is_video() {
        return Err(LoadError::InvalidFormat(
            "KTX2 video textures are not supported".into(),
        ));
    }

    let (width, height) = texture.base_dimensions();
    if width == 0 || height == 0 {
        return Err(LoadError::InvalidFormat(format!(
            "KTX2: zero-sized base level ({width}x{height})"
        )));
    }
    if width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(LoadError::InvalidFormat(format!(
            "KTX2: {width}x{height} exceeds {MAX_DIMENSION}"
        )));
    }

    let level_count = texture.level_count();
    let mut levels = Vec::with_capacity(level_count as usize);
    let mut total = 0usize;
    for level in 0..level_count {
        let info = texture
            .image_level_info(level)
            .map_err(|error| LoadError::ParseError(format!("ktx2 level {level}: {error:?}")))?;
        let expected = (info.width as usize)
            .checked_mul(info.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| LoadError::InvalidFormat("KTX2: level size overflow".into()))?;
        let data = texture
            .transcode(level, TargetFormat::Rgba32, DecodeFlags::NONE)
            .map_err(|error| LoadError::ParseError(format!("ktx2 level {level}: {error:?}")))?;
        if data.len() != expected {
            return Err(LoadError::InvalidFormat(format!(
                "KTX2 level {level}: expected {expected} RGBA bytes, got {}",
                data.len()
            )));
        }
        total += data.len();
        if total > MAX_DECODED_BYTES {
            return Err(LoadError::InvalidFormat(format!(
                "KTX2: decoded mip chain exceeds {MAX_DECODED_BYTES} bytes"
            )));
        }
        levels.push(data);
    }

    Ok(DecodedKtx2 {
        width,
        height,
        levels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use imgio::basis::{BasisCodec, BasisEncodeOptions};
    use imgio::ktx2::{encode_basis, BasisKtx2Options};
    use imgio::{Format, Surface};

    fn checker(size: u32) -> Vec<u8> {
        let mut pixels = Vec::with_capacity((size * size * 4) as usize);
        for y in 0..size {
            for x in 0..size {
                let warm = ((x / 4) + (y / 4)) % 2 == 0;
                pixels.extend_from_slice(if warm {
                    &[230, 90, 40, 255]
                } else {
                    &[30, 160, 190, 255]
                });
            }
        }
        pixels
    }

    fn encode(codec: BasisCodec, zstd: Option<i32>) -> Vec<u8> {
        let rgba = checker(16);
        let surface = Surface::new(Format::Rgba8Srgb, 16, 16, &rgba).expect("surface");
        let options = BasisEncodeOptions {
            codec,
            mipmaps: true,
            ..Default::default()
        };
        let ktx = BasisKtx2Options {
            zstd,
            key_values: &[],
        };
        encode_basis(&[surface], &options, &ktx)
            .expect("encode")
            .to_vec()
    }

    #[test]
    fn decodes_uastc_with_zstd_supercompression() {
        let bytes = encode(BasisCodec::UastcLdr4x4, Some(5));
        assert!(is_ktx2(&bytes));
        let decoded = decode(&bytes).expect("decode UASTC");

        assert_eq!((decoded.width, decoded.height), (16, 16));
        assert_eq!(decoded.levels.len(), 5, "16 -> 8 -> 4 -> 2 -> 1");
        assert_eq!(decoded.levels[0].len(), 16 * 16 * 4);
        assert_eq!(decoded.levels[4].len(), 4);
        assert!(decoded.levels[0]
            .chunks_exact(4)
            .any(|p| p[0] > 180 && p[1] < 140));
        assert!(decoded.levels[0]
            .chunks_exact(4)
            .any(|p| p[2] > 120 && p[0] < 100));
    }

    #[test]
    fn decodes_etc1s_without_zstd() {
        let bytes = encode(BasisCodec::Etc1s, None);
        let decoded = decode(&bytes).expect("decode ETC1S");
        assert_eq!(decoded.levels.len(), 5);
        assert_eq!(decoded.levels[0].len(), 16 * 16 * 4);
    }

    #[test]
    fn rejects_unknown_container() {
        let error = decode(&[0u8; 32]).unwrap_err();
        assert!(
            matches!(error, LoadError::InvalidFormat(ref message) if message.contains("KTX")),
            "{error:?}"
        );
    }
}
