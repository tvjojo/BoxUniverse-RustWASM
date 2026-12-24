//! HDR environment decoding: Radiance RGBE (`.hdr`) and a shared image type.
//!
//! P3-11 accepts two offline formats so a demo can load a real HDR equirect
//! instead of the procedural presets from P3-10:
//!
//! * **Radiance RGBE** (`.hdr`, `.rgbe`, `.pic`) — the format Blender, HDRI
//!   Haven and most DCC tools export. This module implements both the flat
//!   and the "new" adaptive RLE encodings, all four resolution-axis
//!   orientations, and validates the header (`FORMAT`, `EXPOSURE`).
//! * **OpenEXR** — see [`crate::exr`]. Supports scanline files with
//!   `NO_COMPRESSION`, `RLE`, `ZIPS` and `ZIP` blocks, HALF/FLOAT/UINT
//!   channels, and rejects tiled/deep/multipart files with a clear error.
//!
//! Both decoders return [`HdrImage`]: linear RGB floats, row-major, **row 0 is
//! the top scanline** (the natural file order). The engine's environment
//! convention is bottom-up, so the WASM binding flips rows when it converts.
//!
//! ## Limits and safety
//!
//! A browser fetches untrusted bytes, so every read is bounds checked and all
//! size arithmetic is checked before allocating. Dimensions are capped at
//! [`MAX_WIDTH`] × [`MAX_HEIGHT`], which is also the environment texture cap.
//! Unsupported features (XYZ colours, old Radiance RLE, PIZ/B44/DWA EXR,
//! tiled or deep data, subsampled channels) fail with a descriptive error
//! instead of silently decoding wrong pixels.
//!
//! No external assets are needed: tests build files in memory and the demo
//! fixtures are generated from a deterministic function by
//! `examples/make_hdr_env_fixtures.rs`.

use crate::LoadError;

/// Largest HDR width accepted by the engine (mirrors the WASM environment cap).
pub const MAX_WIDTH: u32 = 4096;
/// Largest HDR height accepted by the engine.
pub const MAX_HEIGHT: u32 = 2048;

/// Header comments/lines are small; keep a malicious file from scanning a
/// whole gigabyte for a newline.
const MAX_HEADER_BYTES: usize = 1 << 20;
const MAX_HEADER_LINE: usize = 4096;

/// A decoded HDR image in linear RGB.
///
/// Row 0 is the **top** scanline and columns run left to right, matching the
/// file storage order. Values may exceed 1 (that is the point of HDR); they
/// must be finite and non-negative.
#[derive(Debug, Clone, PartialEq)]
pub struct HdrImage {
    pub width: u32,
    pub height: u32,
    /// `width * height * 3` floats, tightly packed.
    pub pixels: Vec<f32>,
}

impl HdrImage {
    /// Validate dimensions/pixels and wrap them.
    pub fn new(width: u32, height: u32, pixels: Vec<f32>) -> Result<Self, LoadError> {
        check_dimensions(width, height)?;
        let expected = width as usize * height as usize * 3;
        if pixels.len() != expected {
            return Err(LoadError::ParseError(format!(
                "hdr: expected {expected} RGB floats, got {}",
                pixels.len()
            )));
        }
        if let Some(index) = pixels.iter().position(|v| !v.is_finite() || *v < 0.0) {
            return Err(LoadError::ParseError(format!(
                "hdr: pixel {index} is not a finite non-negative radiance"
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> [f32; 3] {
        let index = (y as usize * self.width as usize + x as usize) * 3;
        [
            self.pixels[index],
            self.pixels[index + 1],
            self.pixels[index + 2],
        ]
    }

    /// Convert from top-down file rows to the engine's bottom-up convention.
    ///
    /// The environment PMREM and the sky shader both sample `v = 0` at `-Y`,
    /// while HDR files store the top row first.
    pub fn into_bottom_up_rgb(self) -> (u32, u32, Vec<f32>) {
        let width = self.width;
        let height = self.height;
        let stride = width as usize * 3;
        let mut pixels = Vec::with_capacity(self.pixels.len());
        for row in self.pixels.chunks_exact(stride).rev() {
            pixels.extend_from_slice(row);
        }
        (width, height, pixels)
    }
}

/// Validate HDR dimensions before allocating anything proportional to them.
pub(crate) fn check_dimensions(width: u32, height: u32) -> Result<(), LoadError> {
    if width == 0 || height == 0 {
        return Err(LoadError::InvalidFormat(
            "hdr: image dimensions must be non-zero".into(),
        ));
    }
    if width > MAX_WIDTH || height > MAX_HEIGHT {
        return Err(LoadError::InvalidFormat(format!(
            "hdr: {width}x{height} exceeds the {MAX_WIDTH}x{MAX_HEIGHT} limit"
        )));
    }
    Ok(())
}

/// Bounds-checked cursor over the byte slice that follows the header.
struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Bytes<'a> {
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
            .ok_or_else(|| LoadError::ParseError("hdr: truncated pixel data".into()))?;
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, LoadError> {
        Ok(self.take(1)?[0])
    }
}

/// Decode a Radiance RGBE image.
pub fn decode_radiance(bytes: &[u8]) -> Result<HdrImage, LoadError> {
    let mut reader = HeaderLines::new(bytes);

    let signature = reader.line()?;
    if !(signature.starts_with(b"#?RADIANCE") || signature.starts_with(b"#?RGBE")) {
        return Err(LoadError::InvalidFormat(
            "hdr: missing #?RADIANCE / #?RGBE signature".into(),
        ));
    }

    let mut format: Option<String> = None;
    loop {
        let line = reader.line()?;
        if line.is_empty() {
            break;
        }
        let text = std::str::from_utf8(line)
            .map_err(|_| LoadError::ParseError("hdr: header is not valid UTF-8".into()))?;
        let text = text.trim();
        if text.starts_with('#') {
            continue;
        }
        let Some((key, value)) = text.split_once('=') else {
            // Radiance headers sometimes contain non key=value metadata; the
            // spec says readers should ignore what they do not understand.
            continue;
        };
        match key.trim().to_ascii_uppercase().as_str() {
            "FORMAT" => format = Some(value.trim().to_string()),
            "EXPOSURE" => {
                // Validate, but do not apply: matching stb_image/Blender
                // importers keeps a file's brightness predictable.
                let exposure: f32 = value.trim().parse().map_err(|_| {
                    LoadError::ParseError(format!("hdr: invalid EXPOSURE '{}'", value.trim()))
                })?;
                if !exposure.is_finite() || exposure <= 0.0 {
                    return Err(LoadError::ParseError(format!(
                        "hdr: EXPOSURE must be finite and positive, got {}",
                        value.trim()
                    )));
                }
            }
            _ => {}
        }
    }

    match format.as_deref() {
        Some("32-bit_rle_rgbe") => {}
        Some("32-bit_rle_xyze") => {
            return Err(LoadError::InvalidFormat(
                "hdr: XYZE colour space is not supported (expected RGBE)".into(),
            ))
        }
        Some(other) => {
            return Err(LoadError::InvalidFormat(format!(
                "hdr: unsupported FORMAT '{other}' (expected 32-bit_rle_rgbe)"
            )))
        }
        None => {
            return Err(LoadError::InvalidFormat(
                "hdr: missing FORMAT=32-bit_rle_rgbe header".into(),
            ))
        }
    }

    let resolution = reader.line()?;
    let (width, height, rows_top_down, left_to_right) = parse_resolution(resolution)?;
    check_dimensions(width, height)?;

    let data = &bytes[reader.pos..];
    let pixel_count = width as usize * height as usize;
    let mut pixels = vec![0.0f32; pixel_count * 3];
    let stride = width as usize * 3;
    let scale = rgbe_scale_table();

    let mut bytes = Bytes::new(data);

    // New-style RLE is identified by the 2,2,width marker of the first
    // scanline. Old-style RLE starts with 1,2,2 and is deliberately rejected.
    let new_rle = (8..=0x7fff).contains(&width)
        && data.len() >= 4
        && data[0] == 2
        && data[1] == 2
        && (((data[2] as u32) << 8) | data[3] as u32) == width
        && (data[2] & 0x80) == 0;

    if new_rle {
        let mut scanline = vec![0u8; width as usize * 4];
        for file_row in 0..height {
            decode_rle_scanline(&mut bytes, width, &mut scanline)?;
            let dest_row = destination_row(file_row, height, rows_top_down);
            for file_x in 0..width {
                let dest_x = destination_column(file_x, width, left_to_right);
                let offset = file_x as usize;
                let rgb = rgbe_to_rgb(
                    [
                        scanline[offset],
                        scanline[width as usize + offset],
                        scanline[width as usize * 2 + offset],
                        scanline[width as usize * 3 + offset],
                    ],
                    &scale,
                );
                let dest = dest_row * stride + dest_x as usize * 3;
                pixels[dest..dest + 3].copy_from_slice(&rgb);
            }
        }
    } else if data.len() >= 3 && data[0] == 1 && data[1] == 2 && data[2] == 2 {
        // Checked before the flat branch: old RLE is longer than a flat scan
        // line would be, but the first pixels would otherwise decode as noise.
        return Err(LoadError::InvalidFormat(
            "hdr: old-style (pre-1991) Radiance RLE is not supported".into(),
        ));
    } else if bytes.remaining() >= pixel_count * 4 {
        // Flat 4-bytes-per-pixel RGBE. Extra trailing bytes are tolerated.
        let expected = pixel_count * 4;
        let flat = bytes.take(expected)?;
        for file_row in 0..height {
            let dest_row = destination_row(file_row, height, rows_top_down);
            for file_x in 0..width {
                let source = (file_row as usize * width as usize + file_x as usize) * 4;
                let dest_x = destination_column(file_x, width, left_to_right);
                let rgb = rgbe_to_rgb(
                    [
                        flat[source],
                        flat[source + 1],
                        flat[source + 2],
                        flat[source + 3],
                    ],
                    &scale,
                );
                let dest = dest_row * stride + dest_x as usize * 3;
                pixels[dest..dest + 3].copy_from_slice(&rgb);
            }
        }
    } else {
        return Err(LoadError::ParseError(format!(
            "hdr: expected {} bytes of flat RGBE or RLE scanlines, got {}",
            pixel_count * 4,
            data.len()
        )));
    }

    HdrImage::new(width, height, pixels)
}

/// Decode an HDR environment image, choosing the format from the filename
/// extension (or the file magic when the name has no known extension).
///
/// The returned image is in file order: row 0 is the top scanline. Use
/// [`HdrImage::into_bottom_up_rgb`] before handing it to the environment.
pub fn decode_environment_image(bytes: &[u8], filename: &str) -> Result<HdrImage, LoadError> {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".hdr") || lower.ends_with(".rgbe") || lower.ends_with(".pic") {
        return decode_radiance(bytes);
    }
    if lower.ends_with(".exr") {
        return crate::exr::decode_exr(bytes);
    }
    if bytes.starts_with(&crate::exr::MAGIC) {
        return crate::exr::decode_exr(bytes);
    }
    if bytes.starts_with(b"#?") {
        return decode_radiance(bytes);
    }
    Err(LoadError::InvalidFormat(
        "environment image: expected a Radiance .hdr/.rgbe/.pic or OpenEXR .exr file".into(),
    ))
}

/// Read header lines with a global and per-line size cap.
struct HeaderLines<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> HeaderLines<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn line(&mut self) -> Result<&'a [u8], LoadError> {
        if self.pos >= MAX_HEADER_BYTES || self.pos >= self.bytes.len() {
            return Err(LoadError::ParseError(
                "hdr: truncated or oversized header".into(),
            ));
        }
        let start = self.pos;
        let mut end = start;
        while end < self.bytes.len() && self.bytes[end] != b'\n' {
            end += 1;
            if end - start > MAX_HEADER_LINE {
                return Err(LoadError::ParseError(
                    "hdr: header line is too long".into(),
                ));
            }
        }
        if end == self.bytes.len() {
            return Err(LoadError::ParseError(
                "hdr: header line is not newline-terminated".into(),
            ));
        }
        let mut text_end = end;
        if text_end > start && self.bytes[text_end - 1] == b'\r' {
            text_end -= 1;
        }
        self.pos = end + 1;
        Ok(&self.bytes[start..text_end])
    }
}

/// Parse `-Y height +X width` (and the other three sign combinations).
///
/// Returns `(width, height, rows_top_down, left_to_right)`.
fn parse_resolution(line: &[u8]) -> Result<(u32, u32, bool, bool), LoadError> {
    let text = std::str::from_utf8(line)
        .map_err(|_| LoadError::ParseError("hdr: resolution line is not ASCII".into()))?;
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.len() != 4 {
        return Err(LoadError::ParseError(format!(
            "hdr: expected a 4-token resolution line, got '{text}'"
        )));
    }

    let mut width = None;
    let mut height = None;
    let mut x_positive = true;
    let mut y_negative = true;

    for pair in tokens.chunks_exact(2) {
        let axis = pair[0].as_bytes();
        if axis.len() != 2 || !pair[0].is_ascii() {
            return Err(LoadError::ParseError(format!(
                "hdr: malformed resolution axis '{}'",
                pair[0]
            )));
        }
        let negative = match axis[0] {
            b'-' => true,
            b'+' => false,
            _ => {
                return Err(LoadError::ParseError(format!(
                    "hdr: resolution axis '{}' must start with + or -",
                    pair[0]
                )))
            }
        };
        let count: u32 = pair[1].parse().map_err(|_| {
            LoadError::ParseError(format!("hdr: invalid resolution count '{}'", pair[1]))
        })?;
        if count == 0 {
            return Err(LoadError::ParseError(
                "hdr: resolution axes must be non-zero".into(),
            ));
        }
        match axis[1].to_ascii_uppercase() {
            b'X' => {
                if width.replace(count).is_some() {
                    return Err(LoadError::ParseError(
                        "hdr: resolution line repeats the X axis".into(),
                    ));
                }
                x_positive = !negative;
            }
            b'Y' => {
                if height.replace(count).is_some() {
                    return Err(LoadError::ParseError(
                        "hdr: resolution line repeats the Y axis".into(),
                    ));
                }
                y_negative = negative;
            }
            other => {
                return Err(LoadError::ParseError(format!(
                    "hdr: unknown resolution axis '{}'",
                    other as char
                )))
            }
        }
    }

    Ok((
        width.expect("both axes validated"),
        height.expect("both axes validated"),
        y_negative,
        x_positive,
    ))
}

#[inline]
fn destination_row(file_row: u32, height: u32, rows_top_down: bool) -> usize {
    if rows_top_down {
        file_row as usize
    } else {
        (height - 1 - file_row) as usize
    }
}

#[inline]
fn destination_column(file_column: u32, width: u32, left_to_right: bool) -> u32 {
    if left_to_right {
        file_column
    } else {
        width - 1 - file_column
    }
}

/// Decode one new-style RLE scanline into `scanline` (`4 * width` bytes,
/// channel-major: R, G, B, E).
fn decode_rle_scanline(
    bytes: &mut Bytes<'_>,
    width: u32,
    scanline: &mut [u8],
) -> Result<(), LoadError> {
    let header = bytes.take(4)?;
    if header[0] != 2
        || header[1] != 2
        || (header[2] & 0x80) != 0
        || (((header[2] as u32) << 8) | header[3] as u32) != width
    {
        return Err(LoadError::ParseError(
            "hdr: malformed RLE scanline header".into(),
        ));
    }

    let width = width as usize;
    for channel in 0..4 {
        let row = &mut scanline[channel * width..(channel + 1) * width];
        let mut x = 0usize;
        while x < width {
            let code = bytes.u8()? as usize;
            if code > 128 {
                let run = code - 128;
                if x + run > width {
                    return Err(LoadError::ParseError(
                        "hdr: RLE run overruns the scanline".into(),
                    ));
                }
                let value = bytes.u8()?;
                row[x..x + run].fill(value);
                x += run;
            } else {
                if code == 0 {
                    return Err(LoadError::ParseError("hdr: zero-length RLE run".into()));
                }
                if x + code > width {
                    return Err(LoadError::ParseError(
                        "hdr: RLE literal overruns the scanline".into(),
                    ));
                }
                row[x..x + code].copy_from_slice(bytes.take(code)?);
                x += code;
            }
        }
    }
    Ok(())
}

/// `2^(e - 136)` for every exponent byte. One table per image avoids a
/// `powi` in the inner pixel loop and handles the subnormal range exactly.
fn rgbe_scale_table() -> [f32; 256] {
    let mut table = [0.0f32; 256];
    for (exponent, entry) in table.iter_mut().enumerate().skip(1) {
        *entry = 2f32.powi(exponent as i32 - 136);
    }
    table
}

#[inline]
fn rgbe_to_rgb(rgbe: [u8; 4], scale: &[f32; 256]) -> [f32; 3] {
    let exponent = rgbe[3] as usize;
    if exponent == 0 {
        return [0.0; 3];
    }
    let factor = scale[exponent];
    [
        rgbe[0] as f32 * factor,
        rgbe[1] as f32 * factor,
        rgbe[2] as f32 * factor,
    ]
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Encode an RGB float into 8-bit mantissas + shared exponent.
    fn rgb_to_rgbe(rgb: [f32; 3]) -> [u8; 4] {
        let max = rgb[0].max(rgb[1]).max(rgb[2]);
        if max <= 1e-32 {
            return [0, 0, 0, 0];
        }
        let exponent = max.log2().floor() as i32 + 1;
        let scale = 2f32.powi(-exponent + 8);
        [
            (rgb[0] * scale) as u8,
            (rgb[1] * scale) as u8,
            (rgb[2] * scale) as u8,
            (exponent + 128) as u8,
        ]
    }

    fn flat_file(width: u32, height: u32, pixels: &[[f32; 3]]) -> Vec<u8> {
        let mut file = format!(
            "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n"
        )
        .into_bytes();
        for pixel in pixels {
            file.extend_from_slice(&rgb_to_rgbe(*pixel));
        }
        file
    }

    /// Minimal new-style RLE encoder (literal runs only, max 127 bytes).
    fn rle_file(width: u32, height: u32, pixels: &[[f32; 3]]) -> Vec<u8> {
        assert!((8..=0x7fff).contains(&width));
        let mut file =
            format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n")
                .into_bytes();
        for row in 0..height as usize {
            file.push(2);
            file.push(2);
            file.push((width >> 8) as u8);
            file.push(width as u8);
            let rgbe: Vec<[u8; 4]> = (0..width as usize)
                .map(|x| rgb_to_rgbe(pixels[row * width as usize + x]))
                .collect();
            for channel in 0..4 {
                let values: Vec<u8> = rgbe.iter().map(|pixel| pixel[channel]).collect();
                for chunk in values.chunks(127) {
                    file.push(chunk.len() as u8);
                    file.extend_from_slice(chunk);
                }
            }
        }
        file
    }

    #[test]
    fn flat_radiance_decodes_known_pixels() {
        let pixels = [
            [3.5, 0.25, 1.0],
            [0.0, 0.0, 0.0],
            [123.0, 64.0, 8.0],
            [0.125, 0.5, 2.0],
        ];
        let image = decode_radiance(&flat_file(2, 2, &pixels)).unwrap();
        assert_eq!((image.width, image.height), (2, 2));
        // RGBE truncates the mantissa; allow one 8-bit quantum.
        for (index, expected) in pixels.iter().enumerate() {
            let actual = image.pixel(index as u32 % 2, index as u32 / 2);
            for channel in 0..3 {
                let tolerance = expected[channel].abs() * 0.01 + 0.002;
                assert!(
                    (actual[channel] - expected[channel]).abs() <= tolerance,
                    "pixel {index} channel {channel}: {} vs {}",
                    actual[channel],
                    expected[channel]
                );
            }
        }
    }

    #[test]
    fn rle_and_flat_agree() {
        let mut pixels = Vec::new();
        for y in 0..4u32 {
            for x in 0..32u32 {
                pixels.push([x as f32 * 0.5, y as f32 * 2.0, (x + y) as f32 * 0.25]);
            }
        }
        let flat = decode_radiance(&flat_file(32, 4, &pixels)).unwrap();
        let rle = decode_radiance(&rle_file(32, 4, &pixels)).unwrap();
        assert_eq!(flat, rle);
    }

    #[test]
    fn bottom_up_resolution_flips_rows_and_horizontal_sign_flips_columns() {
        let pixels = [
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
        ];
        let mut file = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n+Y 2 -X 2\n".to_vec();
        for pixel in pixels {
            file.extend_from_slice(&rgb_to_rgbe(pixel));
        }
        let image = decode_radiance(&file).unwrap();
        // File row 0 is the bottom row, file column 0 is the right column.
        assert!((image.pixel(1, 1)[0] - 1.0).abs() < 0.01);
        assert!((image.pixel(0, 1)[0] - 2.0).abs() < 0.01);
        assert!((image.pixel(1, 0)[0] - 3.0).abs() < 0.01);
        assert!((image.pixel(0, 0)[0] - 4.0).abs() < 0.01);
    }

    #[test]
    fn into_bottom_up_reverses_row_order() {
        let image = HdrImage::new(
            1,
            2,
            vec![
                1.0, 0.0, 0.0, // top
                2.0, 0.0, 0.0, // bottom
            ],
        )
        .unwrap();
        let (width, height, pixels) = image.into_bottom_up_rgb();
        assert_eq!((width, height), (1, 2));
        assert_eq!(pixels, vec![2.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn headers_allow_comments_and_unknown_metadata() {
        let file = b"#?RGBE\n# a comment\nEXPOSURE=2.0\nSOFTWARE=boxengine\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n\x80\x00\x00\x81\x80\x00\x00\x00";
        let image = decode_radiance(file).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.pixel(0, 0), [1.0, 0.0, 0.0]);
        assert_eq!(image.pixel(1, 0), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn rejects_xyze_and_missing_format() {
        let xyze = b"#?RADIANCE\nFORMAT=32-bit_rle_xyze\n\n-Y 2 +X 2\n\x80\x80\x80\x81";
        let error = decode_radiance(xyze).unwrap_err().to_string();
        assert!(error.contains("XYZE"), "{error}");

        let missing = b"#?RADIANCE\n\n-Y 2 +X 2\n\x80\x80\x80\x81";
        let error = decode_radiance(missing).unwrap_err().to_string();
        assert!(error.contains("FORMAT"), "{error}");
    }

    #[test]
    fn rejects_old_style_rle_with_a_clear_message() {
        let file = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 8\n\x01\x02\x02\x08";
        let error = decode_radiance(file).unwrap_err().to_string();
        assert!(error.contains("old-style"), "{error}");
    }

    #[test]
    fn rejects_oversized_and_zero_dimensions_before_allocating() {
        let oversized = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 4096 +X 4097\n";
        let error = decode_radiance(oversized).unwrap_err().to_string();
        assert!(error.contains("exceeds"), "{error}");

        let zero = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 0 +X 2\n";
        let error = decode_radiance(zero).unwrap_err().to_string();
        assert!(error.contains("non-zero"), "{error}");
    }

    #[test]
    fn truncated_files_never_panic() {
        let pixels: Vec<[f32; 3]> = (0..32 * 4)
            .map(|index| [index as f32 * 0.1, 0.5, 2.0])
            .collect();
        let flat = flat_file(32, 4, &pixels);
        let rle = rle_file(32, 4, &pixels);
        for file in [flat, rle] {
            for length in 0..file.len() {
                // A prefix cannot describe a complete image; errors are fine,
                // panics are not.
                let _ = decode_radiance(&file[..length]);
            }
        }
    }

    #[test]
    fn half_exponent_values_stay_finite() {
        let file = flat_file(2, 1, &[[1e30, 1e-30, 65504.0], [0.0; 3]]);
        let image = decode_radiance(&file).unwrap();
        for value in &image.pixels {
            assert!(value.is_finite());
        }
    }
}
