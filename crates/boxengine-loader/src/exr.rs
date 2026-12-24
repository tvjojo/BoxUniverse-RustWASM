//! OpenEXR scanline decoding for HDR environment maps (P3-11).
//!
//! ## Supported subset
//!
//! * Single-part scanline files (`version 2`).
//! * `NO_COMPRESSION`, `RLE`, `ZIPS` (one scanline per block) and `ZIP`
//!   (16 scanlines per block). The ZIP/RLE byte predictor and the two-half
//!   byte interleaving are implemented here, not delegated to a second image
//!   crate.
//! * `HALF`, `FLOAT` and `UINT` channels; `R`/`G`/`B` required, optional `A`
//!   is ignored, and a single `Y` luminance channel is replicated to RGB.
//! * Arbitrary `lineOrder` (chunks are placed by their `y` coordinate) and
//!   non-zero `dataWindow` origins.
//!
//! Deliberately rejected with a descriptive error: tiled images, deep/multipart
//! files, subsampled channels, PIZ/PXR24/B44/DWA compression, and XYZ/layered
//! channel names. That covers every HDR environment map a DCC exports for
//! image-based lighting while keeping the decoder small and auditable.
//!
//! ## Safety
//!
//! Browser-supplied bytes are untrusted. Every offset/length is bounds checked,
//! dimensions are capped by [`crate::hdr::check_dimensions`], zlib output is
//! capped at the expected block size, and RLE runs cannot write past a
//! scanline. Malformed files return [`LoadError`] and never panic.

use crate::hdr::{check_dimensions, HdrImage};
use crate::LoadError;

/// OpenEXR magic number (`20000630` little-endian).
pub(crate) const MAGIC: [u8; 4] = [0x76, 0x2f, 0x31, 0x01];

const FLAG_TILED: u32 = 0x0200;
const FLAG_LONG_NAMES: u32 = 0x0400;
const FLAG_NON_IMAGE: u32 = 0x0800;
const FLAG_MULTI_PART: u32 = 0x1000;

/// Header attributes are small in practice; this stops a malicious file from
/// asking for a gigabyte of attribute data before the first pixel.
const MAX_HEADER_BYTES: usize = 1 << 20;
const MAX_ATTRIBUTE_BYTES: usize = 16 << 20;
const MAX_CHANNELS: usize = 64;
const MAX_ATTRIBUTES: usize = 256;

fn parse_error(message: impl Into<String>) -> LoadError {
    LoadError::ParseError(format!("exr: {}", message.into()))
}

fn unsupported(message: impl Into<String>) -> LoadError {
    LoadError::InvalidFormat(format!("exr: {}", message.into()))
}

/// Decode a single-part scanline OpenEXR file.
pub fn decode_exr(bytes: &[u8]) -> Result<HdrImage, LoadError> {
    let mut reader = Reader::new(bytes);

    if reader.take(4)? != MAGIC {
        return Err(LoadError::InvalidFormat(
            "exr: missing OpenEXR magic number".into(),
        ));
    }
    let version = reader.u32()?;
    if version & 0xff != 2 {
        return Err(unsupported(format!(
            "version {} is not supported (expected 2)",
            version & 0xff
        )));
    }
    let flags = version & !0xff;
    if flags & FLAG_TILED != 0 {
        return Err(unsupported("tiled images are not supported"));
    }
    if flags & FLAG_NON_IMAGE != 0 {
        return Err(unsupported("deep/non-image files are not supported"));
    }
    if flags & FLAG_MULTI_PART != 0 {
        return Err(unsupported("multipart files are not supported"));
    }
    if flags & !(FLAG_LONG_NAMES | FLAG_TILED | FLAG_NON_IMAGE | FLAG_MULTI_PART) != 0 {
        return Err(unsupported(format!("unknown version flags 0x{flags:08x}")));
    }
    let max_name = if flags & FLAG_LONG_NAMES != 0 {
        65535
    } else {
        255
    };

    let mut channels: Option<Vec<Channel>> = None;
    let mut compression: Option<u8> = None;
    let mut data_window: Option<[i32; 4]> = None;
    let mut line_order = 0u8;
    let mut attributes = 0usize;

    loop {
        if reader.pos > MAX_HEADER_BYTES {
            return Err(parse_error("header exceeds 1 MiB"));
        }
        let name = reader.cstring(max_name)?;
        if name.is_empty() {
            break;
        }
        attributes += 1;
        if attributes > MAX_ATTRIBUTES {
            return Err(parse_error("too many header attributes"));
        }
        let type_name = reader.cstring(max_name)?;
        let size = reader.i32()?;
        if size < 0 {
            return Err(parse_error(format!(
                "attribute '{}' has a negative size",
                String::from_utf8_lossy(name)
            )));
        }
        let size = size as usize;
        if size > MAX_ATTRIBUTE_BYTES {
            return Err(parse_error(format!(
                "attribute '{}' is larger than 16 MiB",
                String::from_utf8_lossy(name)
            )));
        }
        let value = reader.take(size)?;

        match name {
            b"channels" => {
                expect_type(name, type_name, b"chlist")?;
                channels = Some(parse_channels(value, max_name)?);
            }
            b"compression" => {
                expect_type(name, type_name, b"compression")?;
                if value.len() != 1 {
                    return Err(parse_error("compression attribute must be one byte"));
                }
                compression = Some(value[0]);
            }
            b"dataWindow" => {
                expect_type(name, type_name, b"box2i")?;
                if value.len() != 16 {
                    return Err(parse_error("dataWindow attribute must be 16 bytes"));
                }
                let mut window = Reader::new(value);
                data_window = Some([
                    window.i32()?,
                    window.i32()?,
                    window.i32()?,
                    window.i32()?,
                ]);
            }
            b"lineOrder" => {
                expect_type(name, type_name, b"lineOrder")?;
                if value.len() != 1 {
                    return Err(parse_error("lineOrder attribute must be one byte"));
                }
                line_order = value[0];
            }
            _ => {
                // displayWindow, pixelAspectRatio, chromaticities, custom
                // metadata: not needed to place pixels.
            }
        }
    }

    if reader.pos > MAX_HEADER_BYTES {
        return Err(parse_error("header exceeds 1 MiB"));
    }
    if line_order > 2 {
        return Err(parse_error(format!("invalid lineOrder {line_order}")));
    }

    let channels = channels.ok_or_else(|| parse_error("missing channels attribute"))?;
    let compression = compression.ok_or_else(|| parse_error("missing compression attribute"))?;
    let window = data_window.ok_or_else(|| parse_error("missing dataWindow attribute"))?;

    let [x_min, y_min, x_max, y_max] = window;
    if x_max < x_min || y_max < y_min {
        return Err(parse_error(format!(
            "dataWindow [{x_min},{y_min}]..[{x_max},{y_max}] is empty"
        )));
    }
    let width = x_max as i64 - x_min as i64 + 1;
    let height = y_max as i64 - y_min as i64 + 1;
    if width > u32::MAX as i64 || height > u32::MAX as i64 {
        return Err(unsupported("dataWindow is larger than 32-bit dimensions"));
    }
    let width = width as u32;
    let height = height as u32;
    check_dimensions(width, height)?;

    let lines_per_block = match compression {
        0 => 1,          // NO_COMPRESSION
        1 => 1,          // RLE
        2 => 1,          // ZIPS
        3 => 16,         // ZIP
        4 => return Err(unsupported("PIZ compression is not supported")),
        5 => return Err(unsupported("PXR24 compression is not supported")),
        6 => return Err(unsupported("B44 compression is not supported")),
        7 => return Err(unsupported("B44A compression is not supported")),
        8 => return Err(unsupported("DWAA compression is not supported")),
        9 => return Err(unsupported("DWAB compression is not supported")),
        other => return Err(unsupported(format!("unknown compression {other}"))),
    };

    // Block data follows the channel-list order verbatim (the spec stores the
    // list alphabetically, but re-sorting a non-conforming file here would
    // mis-map its bytes). Only reject duplicate names.
    for (index, channel) in channels.iter().enumerate() {
        if channels[..index].iter().any(|other| other.name == channel.name) {
            return Err(parse_error(format!(
                "duplicate channel '{}'",
                String::from_utf8_lossy(&channel.name)
            )));
        }
    }

    let red = channels.iter().position(|c| c.role == Role::Red);
    let green = channels.iter().position(|c| c.role == Role::Green);
    let blue = channels.iter().position(|c| c.role == Role::Blue);
    let luminance = channels.iter().position(|c| c.role == Role::Luminance);
    let has_rgb = red.is_some() && green.is_some() && blue.is_some();
    if !has_rgb && luminance.is_none() {
        return Err(unsupported(
            "missing R/G/B channels (layered channel names are not supported)",
        ));
    }

    let bytes_per_pixel: usize = channels.iter().map(|c| c.bytes_per_sample).sum();
    let line_bytes = (width as usize)
        .checked_mul(bytes_per_pixel)
        .ok_or_else(|| unsupported("scanline byte size overflow"))?;
    let channel_offsets = {
        let mut offsets = Vec::with_capacity(channels.len());
        let mut offset = 0usize;
        for channel in &channels {
            offsets.push(offset);
            offset += (width as usize) * channel.bytes_per_sample;
        }
        offsets
    };

    // Offset table: one u64 per block.
    let chunk_count = (height as usize).div_ceil(lines_per_block);
    let table_bytes = chunk_count
        .checked_mul(8)
        .ok_or_else(|| parse_error("offset table size overflow"))?;
    let table = reader.take(table_bytes)?;
    let mut table_reader = Reader::new(table);
    let mut offsets = Vec::with_capacity(chunk_count);
    let file_len = bytes.len() as u64;
    for _ in 0..chunk_count {
        let offset = table_reader.u64()?;
        // Check in u64 so a value above u32::MAX cannot wrap on wasm32.
        if offset
            .checked_add(8)
            .is_none_or(|end| end > file_len)
        {
            return Err(parse_error(format!(
                "chunk offset {offset} is outside the {file_len}-byte file"
            )));
        }
        offsets.push(offset as usize);
    }
    let table_end = reader.pos;

    let mut pixels = vec![0.0f32; width as usize * height as usize * 3];
    let mut seen = vec![false; chunk_count];
    let mut scratch = Vec::new();

    for offset in offsets {
        if offset < table_end || offset + 8 > bytes.len() {
            return Err(parse_error(format!(
                "chunk offset {offset} is outside the pixel data"
            )));
        }
        reader.seek(offset)?;
        let y = reader.i32()?;
        let data_size = reader.i32()?;
        if data_size < 0 {
            return Err(parse_error("chunk has a negative data size"));
        }
        let data_size = data_size as usize;

        let relative = y as i64 - y_min as i64;
        if relative < 0 || y > y_max {
            return Err(parse_error(format!(
                "chunk y={y} is outside the dataWindow"
            )));
        }
        if relative % lines_per_block as i64 != 0 {
            return Err(parse_error(format!(
                "chunk y={y} is not aligned to {lines_per_block} scanlines"
            )));
        }
        let block_index = (relative / lines_per_block as i64) as usize;
        if block_index >= chunk_count {
            return Err(parse_error(format!("chunk y={y} exceeds the image")));
        }
        if seen[block_index] {
            return Err(parse_error(format!("duplicate chunk at y={y}")));
        }
        seen[block_index] = true;

        let lines_in_block = (y_max as i64 - y as i64 + 1).min(lines_per_block as i64) as usize;
        let expected = line_bytes
            .checked_mul(lines_in_block)
            .ok_or_else(|| unsupported("block byte size overflow"))?;
        if data_size > expected {
            return Err(parse_error(format!(
                "chunk at y={y} has {data_size} bytes, more than the {expected}-byte scanline block"
            )));
        }
        let compressed = reader.take(data_size)?;

        // OpenEXR writers store the block raw when compression does not make
        // it smaller. The official readers use the size to detect that.
        let raw = if data_size == expected {
            compressed.to_vec()
        } else {
            match compression {
                0 => {
                    return Err(parse_error(format!(
                        "uncompressed chunk at y={y} is {data_size} bytes, expected {expected}"
                    )))
                }
                1 => {
                    let mut raw = unpack_rle(compressed, expected)?;
                    differences_to_samples(&mut raw);
                    interleave_byte_blocks(&mut raw, &mut scratch);
                    raw
                }
                2 | 3 => {
                    let mut raw = inflate_zip(compressed, expected)?;
                    differences_to_samples(&mut raw);
                    interleave_byte_blocks(&mut raw, &mut scratch);
                    raw
                }
                _ => unreachable!("compression validated above"),
            }
        };
        if raw.len() != expected {
            return Err(parse_error(format!(
                "chunk at y={y} decoded to {} bytes, expected {expected}",
                raw.len()
            )));
        }

        let base_row = (y - y_min) as usize;
        for line in 0..lines_in_block {
            let line_start = line * line_bytes;
            let out_y = base_row + line;
            for (channel_index, channel) in channels.iter().enumerate() {
                let start = line_start + channel_offsets[channel_index];
                let end = start + (width as usize) * channel.bytes_per_sample;
                let row = &raw[start..end];
                match channel.role {
                    Role::Red | Role::Green | Role::Blue | Role::Luminance => {
                        let target_channel = match channel.role {
                            Role::Red => 0,
                            Role::Green => 1,
                            Role::Blue => 2,
                            _ => usize::MAX, // luminance writes all three
                        };
                        for x in 0..width as usize {
                            let value = read_sample(row, x, channel.kind)?;
                            let base = (out_y * width as usize + x) * 3;
                            if target_channel == usize::MAX {
                                pixels[base] = value;
                                pixels[base + 1] = value;
                                pixels[base + 2] = value;
                            } else {
                                pixels[base + target_channel] = value;
                            }
                        }
                    }
                    Role::Alpha | Role::Other => {}
                }
            }
        }
    }

    if let Some(missing) = seen.iter().position(|filled| !filled) {
        return Err(parse_error(format!(
            "offset table is missing chunk {missing}"
        )));
    }

    HdrImage::new(width, height, pixels)
}

fn expect_type(name: &[u8], actual: &[u8], expected: &[u8]) -> Result<(), LoadError> {
    if actual != expected {
        return Err(parse_error(format!(
            "attribute '{}' has type '{}', expected '{}'",
            String::from_utf8_lossy(name),
            String::from_utf8_lossy(actual),
            String::from_utf8_lossy(expected)
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Red,
    Green,
    Blue,
    Alpha,
    Luminance,
    Other,
}

fn channel_role(name: &[u8]) -> Role {
    if name.eq_ignore_ascii_case(b"R") {
        Role::Red
    } else if name.eq_ignore_ascii_case(b"G") {
        Role::Green
    } else if name.eq_ignore_ascii_case(b"B") {
        Role::Blue
    } else if name.eq_ignore_ascii_case(b"A") {
        Role::Alpha
    } else if name.eq_ignore_ascii_case(b"Y") {
        Role::Luminance
    } else {
        Role::Other
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PixelType {
    Uint,
    Half,
    Float,
}

#[derive(Debug, Clone)]
struct Channel {
    name: Vec<u8>,
    role: Role,
    kind: PixelType,
    bytes_per_sample: usize,
}

fn parse_channels(value: &[u8], max_name: usize) -> Result<Vec<Channel>, LoadError> {
    let mut reader = Reader::new(value);
    let mut channels = Vec::new();
    loop {
        let name = reader.cstring(max_name)?;
        if name.is_empty() {
            break;
        }
        if channels.len() >= MAX_CHANNELS {
            return Err(parse_error("too many channels"));
        }
        let pixel_type = reader.i32()?;
        let kind = match pixel_type {
            0 => PixelType::Uint,
            1 => PixelType::Half,
            2 => PixelType::Float,
            other => {
                return Err(unsupported(format!(
                    "pixel type {other} for channel '{}'",
                    String::from_utf8_lossy(name)
                )))
            }
        };
        reader.u8()?; // pLinear
        reader.take(3)?; // reserved
        let x_sampling = reader.i32()?;
        let y_sampling = reader.i32()?;
        if x_sampling != 1 || y_sampling != 1 {
            return Err(unsupported(format!(
                "subsampled channel '{}' ({x_sampling}x{y_sampling})",
                String::from_utf8_lossy(name)
            )));
        }
        channels.push(Channel {
            name: name.to_vec(),
            role: channel_role(name),
            kind,
            bytes_per_sample: match kind {
                PixelType::Half => 2,
                PixelType::Uint | PixelType::Float => 4,
            },
        });
    }
    if reader.remaining() != 0 {
        return Err(parse_error("trailing bytes in the channel list"));
    }
    Ok(channels)
}

fn read_sample(row: &[u8], x: usize, kind: PixelType) -> Result<f32, LoadError> {
    match kind {
        PixelType::Half => {
            let offset = x * 2;
            let bits = u16::from_le_bytes([row[offset], row[offset + 1]]);
            Ok(half_to_f32(bits))
        }
        PixelType::Float => {
            let offset = x * 4;
            let bits = u32::from_le_bytes([
                row[offset],
                row[offset + 1],
                row[offset + 2],
                row[offset + 3],
            ]);
            Ok(f32::from_bits(bits))
        }
        PixelType::Uint => {
            let offset = x * 4;
            let value = u32::from_le_bytes([
                row[offset],
                row[offset + 1],
                row[offset + 2],
                row[offset + 3],
            ]);
            Ok(value as f32)
        }
    }
}

/// IEEE 754 binary16 → binary32, including subnormals.
fn half_to_f32(bits: u16) -> f32 {
    let sign = ((bits as u32) & 0x8000) << 16;
    let exponent = ((bits >> 10) & 0x1f) as u32;
    let mantissa = (bits & 0x03ff) as u32;

    if exponent == 0 {
        if mantissa == 0 {
            return f32::from_bits(sign);
        }
        // Subnormal half: find the highest set mantissa bit (0..=9), then
        // normalise it to a binary32 significand.
        let msb = 31 - mantissa.leading_zeros();
        let shifts = 10 - msb;
        let fraction = ((mantissa << shifts) & 0x03ff) << 13;
        let exponent32 = 103 + msb;
        f32::from_bits(sign | (exponent32 << 23) | fraction)
    } else if exponent == 0x1f {
        // Infinity or NaN.
        f32::from_bits(sign | 0x7f80_0000 | (mantissa << 13))
    } else {
        f32::from_bits(sign | ((exponent + 112) << 23) | (mantissa << 13))
    }
}

fn inflate_zip(data: &[u8], expected: usize) -> Result<Vec<u8>, LoadError> {
    use miniz_oxide::inflate::{decompress_to_vec_zlib_with_limit, DecompressError};

    match decompress_to_vec_zlib_with_limit(data, expected) {
        Ok(raw) if raw.len() == expected => Ok(raw),
        Ok(raw) => Err(parse_error(format!(
            "zlib block decoded to {} bytes, expected {expected}",
            raw.len()
        ))),
        Err(DecompressError { status, .. }) => Err(parse_error(format!(
            "zlib block could not be decompressed ({status:?})"
        ))),
    }
}

fn unpack_rle(data: &[u8], expected: usize) -> Result<Vec<u8>, LoadError> {
    let mut reader = Reader::new(data);
    let mut raw = Vec::with_capacity(expected);
    while raw.len() < expected {
        let count = reader.u8()? as i8;
        if count < 0 {
            let literals = -i32::from(count) as usize;
            raw.extend_from_slice(reader.take(literals)?);
        } else {
            let run = count as usize + 1;
            let value = reader.u8()?;
            if raw.len() + run > expected {
                return Err(parse_error("RLE run overruns the scanline block"));
            }
            raw.resize(raw.len() + run, value);
        }
        if raw.len() > expected {
            return Err(parse_error("RLE literal overruns the scanline block"));
        }
    }
    Ok(raw)
}

/// Undo the ZIP/RLE delta predictor: `sample = previous + difference - 128`.
fn differences_to_samples(buffer: &mut [u8]) {
    let Some(first) = buffer.first().copied() else {
        return;
    };
    let mut previous = first;
    for value in &mut buffer[1..] {
        previous = previous.wrapping_add(*value).wrapping_sub(128);
        *value = previous;
    }
}

/// Undo the two-half byte shuffle. Even output bytes come from the first half,
/// odd bytes from the second; an odd length keeps its last byte at the end.
fn interleave_byte_blocks(buffer: &mut [u8], scratch: &mut Vec<u8>) {
    let length = buffer.len();
    if length < 2 {
        return;
    }
    scratch.clear();
    scratch.resize(length, 0);
    let first_half = length.div_ceil(2);
    let pairs = length / 2;
    for index in 0..pairs {
        scratch[index * 2] = buffer[index];
        scratch[index * 2 + 1] = buffer[first_half + index];
    }
    if length % 2 == 1 {
        scratch[length - 1] = buffer[first_half - 1];
    }
    buffer.copy_from_slice(scratch);
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], LoadError> {
        let end = self
            .pos
            .checked_add(count)
            .filter(|end| *end <= self.data.len())
            .ok_or_else(|| parse_error("unexpected end of file"))?;
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn seek(&mut self, offset: usize) -> Result<(), LoadError> {
        if offset > self.data.len() {
            return Err(parse_error(format!("seek to {offset} is past the file")));
        }
        self.pos = offset;
        Ok(())
    }

    fn u8(&mut self) -> Result<u8, LoadError> {
        Ok(self.take(1)?[0])
    }

    fn i32(&mut self) -> Result<i32, LoadError> {
        let bytes = self.take(4)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn u32(&mut self) -> Result<u32, LoadError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn u64(&mut self) -> Result<u64, LoadError> {
        let bytes = self.take(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    fn cstring(&mut self, max_length: usize) -> Result<&'a [u8], LoadError> {
        let start = self.pos;
        while self.pos < self.data.len() {
            if self.data[self.pos] == 0 {
                let text = &self.data[start..self.pos];
                self.pos += 1;
                return Ok(text);
            }
            self.pos += 1;
            if self.pos - start > max_length {
                return Err(parse_error("unterminated or oversized name"));
            }
        }
        Err(parse_error("unterminated name"))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use exr::image::pixel_vec::PixelVec;
    use exr::prelude::*;

    const WIDTH: usize = 16;
    const HEIGHT: usize = 20;

    fn pattern(x: usize, y: usize) -> (f32, f32, f32) {
        let u = x as f32 / (WIDTH - 1) as f32;
        let v = y as f32 / (HEIGHT - 1) as f32;
        (0.25 + 4.0 * u, 0.5 + 2.0 * v, 1.0 + 8.0 * u * v)
    }

    fn encode(compression: Compression, half: bool, line_order: LineOrder) -> Vec<u8> {
        let encoding = Encoding {
            compression,
            blocks: Blocks::ScanLines,
            line_order,
        };
        let mut cursor = std::io::Cursor::new(Vec::new());
        if half {
            let channels = SpecificChannels::rgb(|Vec2(x, y)| {
                let (r, g, b) = pattern(x, y);
                (
                    f16::from_f32(r),
                    f16::from_f32(g),
                    f16::from_f32(b),
                )
            });
            Image::from_encoded_channels((WIDTH, HEIGHT), encoding, channels)
                .write()
                .to_buffered(&mut cursor)
                .unwrap();
        } else {
            let channels = SpecificChannels::rgb(|Vec2(x, y)| pattern(x, y));
            Image::from_encoded_channels((WIDTH, HEIGHT), encoding, channels)
                .write()
                .to_buffered(&mut cursor)
                .unwrap();
        }
        cursor.into_inner()
    }

    fn assert_matches(image: &HdrImage, half: bool) {
        assert_eq!((image.width as usize, image.height as usize), (WIDTH, HEIGHT));
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (r, g, b) = pattern(x, y);
                let expected = [r, g, b];
                let actual = image.pixel(x as u32, y as u32);
                for channel in 0..3 {
                    let tolerance = if half {
                        0.01 * expected[channel].abs() + 0.01
                    } else {
                        1e-6
                    };
                    assert!(
                        (actual[channel] - expected[channel]).abs() <= tolerance,
                        "pixel ({x},{y}) channel {channel}: {} vs {}",
                        actual[channel],
                        expected[channel]
                    );
                }
            }
        }
    }

    #[test]
    fn decodes_uncompressed_float_scanlines() {
        let bytes = encode(Compression::Uncompressed, false, LineOrder::Increasing);
        assert_matches(&decode_exr(&bytes).unwrap(), false);
    }

    #[test]
    fn decodes_half_zip16_scanlines() {
        let bytes = encode(Compression::ZIP16, true, LineOrder::Increasing);
        assert_matches(&decode_exr(&bytes).unwrap(), true);
    }

    #[test]
    fn decodes_half_zips_and_rle() {
        for compression in [Compression::ZIP1, Compression::RLE] {
            let bytes = encode(compression, true, LineOrder::Increasing);
            assert_matches(&decode_exr(&bytes).unwrap(), true);
        }
    }

    #[test]
    fn decodes_decreasing_line_order() {
        let bytes = encode(Compression::ZIP16, true, LineOrder::Decreasing);
        assert_matches(&decode_exr(&bytes).unwrap(), true);
    }

    #[test]
    fn half_to_f32_matches_reference_values() {
        assert_eq!(half_to_f32(0x0000), 0.0);
        assert_eq!(half_to_f32(0x8000), -0.0);
        assert_eq!(half_to_f32(0x3c00), 1.0);
        assert_eq!(half_to_f32(0x3800), 0.5);
        assert_eq!(half_to_f32(0x7bff), 65504.0);
        assert_eq!(half_to_f32(0x0001), 2f32.powi(-24));
        assert_eq!(half_to_f32(0x03ff), 1023.0 * 2f32.powi(-24));
        assert!(half_to_f32(0x7c00).is_infinite());
        assert!(half_to_f32(0xfc00).is_infinite() && half_to_f32(0xfc00) < 0.0);
        assert!(half_to_f32(0x7e00).is_nan());
    }

    #[test]
    fn decodes_luminance_channels_as_rgb() {
        let values: Vec<f32> = (0..WIDTH * HEIGHT).map(|index| index as f32 * 0.125).collect();
        let pixels: Vec<(f32,)> = values.iter().map(|&value| (value,)).collect();
        let channels = SpecificChannels::build()
            .with_channel::<f32>("Y")
            .with_pixels(PixelVec::new((WIDTH, HEIGHT), pixels));
        let encoding = Encoding {
            compression: Compression::ZIP16,
            blocks: Blocks::ScanLines,
            line_order: LineOrder::Increasing,
        };
        let mut cursor = std::io::Cursor::new(Vec::new());
        Image::from_encoded_channels((WIDTH, HEIGHT), encoding, channels)
            .write()
            .to_buffered(&mut cursor)
            .unwrap();
        let image = decode_exr(&cursor.into_inner()).unwrap();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let expected = values[y * WIDTH + x];
                assert_eq!(image.pixel(x as u32, y as u32), [expected; 3]);
            }
        }
    }

    #[test]
    fn decodes_uint_samples_and_ignores_alpha() {
        let encoding = Encoding {
            compression: Compression::Uncompressed,
            blocks: Blocks::ScanLines,
            line_order: LineOrder::Increasing,
        };
        let values: Vec<u32> = (0..WIDTH * HEIGHT).map(|index| index as u32).collect();
        let pixels: Vec<(u32,)> = values.iter().map(|&value| (value,)).collect();
        let channels = SpecificChannels::build()
            .with_channel::<u32>("Y")
            .with_pixels(PixelVec::new((WIDTH, HEIGHT), pixels));
        let mut cursor = std::io::Cursor::new(Vec::new());
        Image::from_encoded_channels((WIDTH, HEIGHT), encoding, channels)
            .write()
            .to_buffered(&mut cursor)
            .unwrap();
        let image = decode_exr(&cursor.into_inner()).unwrap();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let expected = values[y * WIDTH + x] as f32;
                assert_eq!(image.pixel(x as u32, y as u32), [expected; 3]);
            }
        }

        // RGBA input: RGB must survive and the alpha channel is ignored.
        let rgba = SpecificChannels::rgba(|Vec2(x, y)| {
            let (r, g, b) = pattern(x, y);
            (
                f16::from_f32(r),
                f16::from_f32(g),
                f16::from_f32(b),
                f16::from_f32(0.5),
            )
        });
        let mut cursor = std::io::Cursor::new(Vec::new());
        Image::from_encoded_channels((WIDTH, HEIGHT), encoding, rgba)
            .write()
            .to_buffered(&mut cursor)
            .unwrap();
        assert_matches(&decode_exr(&cursor.into_inner()).unwrap(), true);
    }

    #[test]
    fn rejects_files_without_colour_or_luminance() {
        let encoding = Encoding {
            compression: Compression::Uncompressed,
            blocks: Blocks::ScanLines,
            line_order: LineOrder::Increasing,
        };
        let channels = SpecificChannels::build()
            .with_channel::<f16>("Z")
            .with_pixels(PixelVec::new(
                (WIDTH, HEIGHT),
                vec![(f16::ZERO,); WIDTH * HEIGHT],
            ));
        let mut cursor = std::io::Cursor::new(Vec::new());
        Image::from_encoded_channels((WIDTH, HEIGHT), encoding, channels)
            .write()
            .to_buffered(&mut cursor)
            .unwrap();
        let error = decode_exr(&cursor.into_inner()).unwrap_err().to_string();
        assert!(error.contains("R/G/B"), "{error}");
    }

    #[test]
    fn rejects_tiled_files() {
        let encoding = Encoding::FAST_LOSSLESS; // tiled 64x64
        let channels = SpecificChannels::rgb(|Vec2(x, y)| pattern(x, y));
        let mut cursor = std::io::Cursor::new(Vec::new());
        Image::from_encoded_channels((WIDTH, HEIGHT), encoding, channels)
            .write()
            .to_buffered(&mut cursor)
            .unwrap();
        let error = decode_exr(&cursor.into_inner()).unwrap_err().to_string();
        assert!(error.contains("tiled"), "{error}");
    }

    #[test]
    fn rejects_unsupported_compression_with_its_name() {
        let bytes = encode(Compression::PIZ, true, LineOrder::Increasing);
        let error = decode_exr(&bytes).unwrap_err().to_string();
        assert!(error.contains("PIZ"), "{error}");
    }

    #[test]
    fn rejects_bad_magic_and_truncated_headers() {
        let error = decode_exr(b"not an exr").unwrap_err().to_string();
        assert!(error.contains("magic"), "{error}");

        let bytes = encode(Compression::ZIP16, true, LineOrder::Increasing);
        for length in 0..64.min(bytes.len()) {
            assert!(decode_exr(&bytes[..length]).is_err());
        }
    }

    #[test]
    fn truncated_and_corrupted_files_never_panic() {
        let bytes = encode(Compression::ZIP16, true, LineOrder::Increasing);
        for length in 0..bytes.len() {
            let _ = decode_exr(&bytes[..length]);
        }
        // Flip bytes in the offset table and chunk headers; every case must be
        // an error or a complete image, never a panic.
        for index in 0..bytes.len().min(512) {
            let mut corrupt = bytes.clone();
            corrupt[index] ^= 0xff;
            let _ = decode_exr(&corrupt);
        }
    }
}
