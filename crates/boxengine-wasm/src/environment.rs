//! Procedural HDR environments and the CPU half of the PMREM pipeline (P3-10).
//!
//! Everything here is pure Rust so it can be unit-tested without a browser.
//! The GPU half lives in [`crate::environment_gpu`]; this module owns the
//! conventions both sides must agree on:
//!
//! * **Equirectangular layout** — row 0 is `v = 0`, i.e. straight down
//!   (`-Y`), and the last row is `v = 1`, straight up (`+Y`). Column 0 is
//!   longitude `-π`, the wrap point is `+π`. This matches the `v` produced by
//!   `asin(y) / π + 0.5` in the WGSL prefilter.
//! * **Radiance** — pixels are linear RGB floats. Values above 1 are the
//!   whole point: a sun disk or studio softbox has radiance 10-60 so the
//!   prefilter has real highlights to spread over roughness levels.
//! * **Mip plan** — the specular cubemap starts at [`SPECULAR_BASE_SIZE`] and
//!   halves down to 4×4, one roughness step per level. The mapping is a pure
//!   function ([`level_roughness`]) so tests can pin it.
//!
//! The procedural presets need no external assets. P3-11 additionally accepts
//! Radiance `.hdr` and OpenEXR `.exr` bytes through
//! [`crate::BoxEngineWasm::load_environment_image`]; the demo fixtures are
//! generated deterministically by `boxengine-loader` and committed locally.

/// Side of the specular cubemap base level (P3-10).
pub const SPECULAR_BASE_SIZE: u32 = 128;

/// Number of specular roughness levels. 128 → 4 gives six levels, enough for a
/// roughness range of 0–1 without visible banding on the spheres.
pub const SPECULAR_LEVELS: u32 = 6;

/// Side of the diffuse irradiance cubemap.
pub const IRRADIANCE_SIZE: u32 = 32;

/// Side of the 2D BRDF integration LUT.
pub const BRDF_SIZE: u32 = 128;

/// Default equirectangular resolution used by the demos.
pub const DEFAULT_WIDTH: u32 = 512;
pub const DEFAULT_HEIGHT: u32 = 256;

/// Largest equirect accepted from JS: guards a bad call from allocating
/// gigabytes in linear memory.
pub const MAX_WIDTH: u32 = 4096;
pub const MAX_HEIGHT: u32 = 2048;

/// Linear RGB radiance stored row-major with row 0 at the bottom (`-Y`).
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentSource {
    pub width: u32,
    pub height: u32,
    /// `width * height * 3` linear RGB floats.
    pub pixels: Vec<f32>,
}

impl EnvironmentSource {
    /// Validate and wrap caller-provided pixels.
    ///
    /// `pixels` must be tightly packed linear RGB. Negative values are
    /// rejected because they are physically meaningless and would survive the
    /// PMREM as signed light; NaN/Inf are rejected for the same reason.
    pub fn new(width: u32, height: u32, pixels: Vec<f32>) -> Result<Self, String> {
        if width < 2 || height < 2 {
            return Err(format!(
                "environment: {width}x{height} is too small (need at least 2x2)"
            ));
        }
        if width > MAX_WIDTH || height > MAX_HEIGHT {
            return Err(format!(
                "environment: {width}x{height} exceeds the {MAX_WIDTH}x{MAX_HEIGHT} limit"
            ));
        }
        let expected = width as usize * height as usize * 3;
        if pixels.len() != expected {
            return Err(format!(
                "environment: expected {expected} floats (RGB), got {}",
                pixels.len()
            ));
        }
        if let Some(index) = pixels.iter().position(|v| !v.is_finite() || *v < 0.0) {
            return Err(format!(
                "environment: pixel {index} is not a finite non-negative radiance"
            ));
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

    /// Bilinear sample along `direction`, matching the WGSL `equirect_uv`.
    ///
    /// `u` wraps (longitude is periodic), `v` clamps at the poles. Only used
    /// by tests and diagnostics, so clarity beats speed.
    pub fn sample_direction(&self, direction: [f32; 3]) -> [f32; 3] {
        let (u, v) = direction_to_uv(direction);
        let fx = u * self.width as f32 - 0.5;
        let fy = v * self.height as f32 - 0.5;
        let x0 = fx.floor() as i64;
        let y0 = fy.floor() as i64;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;

        let mut out = [0.0f32; 3];
        for (dx, dy, weight) in [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ] {
            let x = (x0 + dx).rem_euclid(self.width as i64) as u32;
            let y = (y0 + dy).clamp(0, self.height as i64 - 1) as u32;
            let p = self.pixel(x, y);
            out[0] += p[0] * weight;
            out[1] += p[1] * weight;
            out[2] += p[2] * weight;
        }
        out
    }

    /// Brightest channel anywhere in the image (HDR sanity checks).
    pub fn max_component(&self) -> f32 {
        self.pixels.iter().copied().fold(0.0, f32::max)
    }

    /// Stable content hash (FNV-1a over quantised radiance), used to assert
    /// that a preset is deterministic and that a load round-trips.
    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for value in &self.pixels {
            // Quantise to 1/1024 so tiny libm differences cannot flip the
            // hash between runs of the same build.
            let quantised = (value.max(0.0) * 1024.0).round() as u32;
            for byte in quantised.to_le_bytes() {
                hash ^= byte as u64;
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        hash
    }

    /// Mark the brightest direction, useful for demos that want to point a
    /// "look at the sun" label somewhere truthful.
    pub fn brightest_texel(&self) -> (u32, u32) {
        let mut best = (0u32, 0u32);
        let mut best_value = -1.0f32;
        for y in 0..self.height {
            for x in 0..self.width {
                let p = self.pixel(x, y);
                let value = p[0].max(p[1]).max(p[2]);
                if value > best_value {
                    best_value = value;
                    best = (x, y);
                }
            }
        }
        best
    }

    /// RGBA half-float bits for the `RGBA16F` upload path (P3-10).
    pub fn to_half_float_rgba(&self) -> Vec<u16> {
        let mut out = Vec::with_capacity(self.width as usize * self.height as usize * 4);
        for rgb in self.pixels.chunks_exact(3) {
            out.push(f32_to_f16(rgb[0]));
            out.push(f32_to_f16(rgb[1]));
            out.push(f32_to_f16(rgb[2]));
            out.push(f32_to_f16(1.0));
        }
        out
    }

    /// Display-referred RGBA8 fallback for devices without
    /// `EXT_color_buffer_float`: Reinhard the radiance into 0–1 so the
    /// environment remains visible even though highlights are clamped.
    pub fn to_ldr_rgba8(&self) -> Vec<u8> {
        let encode = |value: f32| -> u8 {
            let mapped = value / (1.0 + value.max(0.0));
            (mapped.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        };
        let mut out = Vec::with_capacity(self.width as usize * self.height as usize * 4);
        for rgb in self.pixels.chunks_exact(3) {
            out.push(encode(rgb[0]));
            out.push(encode(rgb[1]));
            out.push(encode(rgb[2]));
            out.push(255);
        }
        out
    }

    /// Approximate memory footprint, for diagnostics.
    pub fn byte_len(&self) -> usize {
        self.pixels.len() * std::mem::size_of::<f32>()
    }
}

/// Generate one of the built-in environments (`studio` | `sunset` | `night`).
pub fn preset(name: &str, width: u32, height: u32) -> Option<EnvironmentSource> {
    match name {
        "studio" | "default" => Some(studio(width, height)),
        "sunset" | "dusk" => Some(sunset(width, height)),
        "night" | "moon" => Some(night(width, height)),
        _ => None,
    }
}

/// Azimuth + elevation of the studio key light, in radians.
pub const STUDIO_SUN: (f32, f32) = (0.85, 0.55);

/// Neutral studio: cool sky, warm key, two large softboxes, dark floor.
///
/// The two softboxes are what make metal spheres legible: a single sun disk
/// only produces one highlight, while area lights wrap across roughness
/// levels and prove the prefilter is actually averaging.
pub fn studio(width: u32, height: u32) -> EnvironmentSource {
    let (width, height) = clamp_size(width, height);
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    let sun = direction_from_angles(STUDIO_SUN.0, STUDIO_SUN.1);

    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let dir = uv_to_direction(u, v);

            // Sky/ground gradient.
            let up = smoothstep(0.0, 0.85, dir[1]);
            let horizon = 1.0 - smoothstep(0.0, 0.22, dir[1].abs());
            let mut rgb = mix(
                [0.045, 0.05, 0.065],
                [0.30, 0.40, 0.62],
                up,
            );
            rgb = mix(rgb, [0.42, 0.32, 0.25], horizon * 0.45);
            if dir[1] < 0.0 {
                let floor = (-dir[1]).min(1.0);
                rgb = mix(
                    [0.05, 0.055, 0.065],
                    [0.018, 0.02, 0.024],
                    floor.sqrt(),
                );
            }

            // Key sun: a small, very bright disk with a controlled bloom.
            let cos_angle = dot(dir, sun);
            if cos_angle > 0.0 {
                rgb = add(
                    rgb,
                    scale([1.0, 0.82, 0.55], sun_disk(cos_angle, 0.045, 42.0)),
                );
                rgb = add(
                    rgb,
                    scale([1.0, 0.86, 0.66], sun_glow(cos_angle, 40.0, 1.8)),
                );
            }

            // Warm softbox, upper left, and a cool strip on the right.
            rgb = add(
                rgb,
                softbox(dir, -1.05, 0.38, 0.46, 0.30, [9.0, 8.0, 6.6]),
            );
            rgb = add(
                rgb,
                softbox(dir, 2.15, 0.12, 0.30, 0.34, [1.6, 3.4, 6.4]),
            );
            // Small warm kicker low on the left: breaks up the floor
            // reflection so roughness levels are easy to compare visually.
            rgb = add(
                rgb,
                softbox(dir, -2.35, -0.05, 0.18, 0.10, [4.2, 1.5, 0.55]),
            );

            pixels.extend_from_slice(&rgb);
        }
    }
    EnvironmentSource {
        width,
        height,
        pixels,
    }
}

/// Low sun over a warm horizon: the classic "is the reflection orange?" test.
pub fn sunset(width: u32, height: u32) -> EnvironmentSource {
    let (width, height) = clamp_size(width, height);
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    let sun = direction_from_angles(0.35, 0.07);

    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let dir = uv_to_direction(u, v);

            let up = smoothstep(-0.05, 0.75, dir[1]);
            let mut rgb = mix(
                [0.10, 0.045, 0.03],
                [0.12, 0.07, 0.20],
                up,
            );
            // Warm band hugging the horizon.
            let band = (1.0 - smoothstep(0.0, 0.16, dir[1].abs())).powi(2);
            rgb = add(rgb, scale([1.6, 0.45, 0.12], band * 1.4));
            if dir[1] < 0.0 {
                rgb = scale(rgb, 0.35);
            }

            let cos_angle = dot(dir, sun);
            if cos_angle > 0.0 {
                rgb = add(
                    rgb,
                    scale([1.0, 0.42, 0.12], sun_disk(cos_angle, 0.055, 70.0)),
                );
                rgb = add(
                    rgb,
                    scale([1.0, 0.50, 0.20], sun_glow(cos_angle, 12.0, 1.2)),
                );
            }
            pixels.extend_from_slice(&rgb);
        }
    }
    EnvironmentSource {
        width,
        height,
        pixels,
    }
}

/// Deep blue night with a compact moon and a faint milky band.
pub fn night(width: u32, height: u32) -> EnvironmentSource {
    let (width, height) = clamp_size(width, height);
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    let moon = direction_from_angles(-0.75, 0.42);

    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let dir = uv_to_direction(u, v);

            let up = smoothstep(-0.1, 0.9, dir[1]);
            let mut rgb = mix([0.008, 0.012, 0.03], [0.02, 0.05, 0.14], up);
            if dir[1] < 0.0 {
                rgb = scale(rgb, 0.55);
            }
            // Faint galactic band: a smooth sine in longitude, no noise, so
            // the preset stays deterministic across platforms.
            let band = (0.5 + 0.5 * (u * std::f32::consts::TAU * 2.0).sin()).powi(3);
            rgb = add(rgb, scale([0.05, 0.06, 0.09], band * up * 0.35));

            let cos_angle = dot(dir, moon);
            if cos_angle > 0.0 {
                rgb = add(
                    rgb,
                    scale([0.9, 0.95, 1.0], sun_disk(cos_angle, 0.04, 9.0)),
                );
                rgb = add(
                    rgb,
                    scale([0.5, 0.6, 0.9], sun_glow(cos_angle, 60.0, 0.35)),
                );
            }
            pixels.extend_from_slice(&rgb);
        }
    }
    EnvironmentSource {
        width,
        height,
        pixels,
    }
}

/// Side of the specular cubemap at `level` (0 = base). The smallest level is
/// 4×4 so the roughest reflection still has coherent solid-angle coverage.
pub fn specular_size(base: u32, level: u32) -> u32 {
    (base >> level).max(4)
}

/// Roughness represented by a specular mip level.
pub fn level_roughness(level: u32, levels: u32) -> f32 {
    if levels <= 1 {
        return 0.0;
    }
    level as f32 / (levels - 1) as f32
}

/// Constant used by the WGSL `equirect_uv`: longitude → `u`.
pub const INV_TWO_PI: f32 = 0.159_154_94;
/// Constant used by the WGSL `equirect_uv`: latitude → `v`.
pub const INV_PI: f32 = 0.318_309_9;

/// Longitude/latitude of a unit direction, matching the WGSL prefilter.
pub fn direction_to_uv(direction: [f32; 3]) -> (f32, f32) {
    let length = (direction[0] * direction[0]
        + direction[1] * direction[1]
        + direction[2] * direction[2])
        .sqrt()
        .max(1e-8);
    let x = direction[0] / length;
    let y = (direction[1] / length).clamp(-1.0, 1.0);
    let z = direction[2] / length;
    let u = z.atan2(x) * INV_TWO_PI + 0.5;
    let v = y.asin() * INV_PI + 0.5;
    (u, v.clamp(0.0, 1.0))
}

/// Inverse of [`direction_to_uv`].
pub fn uv_to_direction(u: f32, v: f32) -> [f32; 3] {
    let longitude = (u - 0.5) * std::f32::consts::TAU;
    let latitude = (v - 0.5) * std::f32::consts::PI;
    let cos_latitude = latitude.cos();
    [
        cos_latitude * longitude.cos(),
        latitude.sin(),
        cos_latitude * longitude.sin(),
    ]
}

/// Convert an IEEE-754 `f32` to half-float bits, round-to-nearest-even.
///
/// Implemented here instead of pulling a crate in: the conversion is 30
/// lines, covered by tests, and keeps the WASM binary small.
pub fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x7f_ffff;

    if exponent == 0xff {
        // Inf stays Inf; any NaN payload collapses to a quiet NaN.
        return sign | 0x7c00 | u16::from(mantissa != 0) * 0x0200;
    }

    let half_exponent = exponent - 127 + 15;
    if half_exponent >= 0x1f {
        return sign | 0x7c00;
    }

    if half_exponent <= 0 {
        if half_exponent < -10 {
            return sign;
        }
        let mantissa = mantissa | 0x80_0000;
        let shift = (14 - half_exponent) as u32;
        let mut half = (mantissa >> shift) as u16;
        let remainder = mantissa & ((1 << shift) - 1);
        let halfway = 1 << (shift - 1);
        if remainder > halfway || (remainder == halfway && half & 1 == 1) {
            half += 1;
        }
        return sign | half;
    }

    let mut half = ((half_exponent as u32) << 10) as u16 | (mantissa >> 13) as u16;
    let remainder = mantissa & 0x1fff;
    if remainder > 0x1000 || (remainder == 0x1000 && half & 1 == 1) {
        // Carry into the exponent is the correct next-binade rounding.
        half = half.wrapping_add(1);
    }
    sign | half
}

// ---------------------------------------------------------------------------
// Preset helpers
// ---------------------------------------------------------------------------

fn clamp_size(width: u32, height: u32) -> (u32, u32) {
    (width.clamp(2, MAX_WIDTH), height.clamp(2, MAX_HEIGHT))
}

fn direction_from_angles(azimuth: f32, elevation: f32) -> [f32; 3] {
    let cos = elevation.cos();
    [cos * azimuth.cos(), elevation.sin(), cos * azimuth.sin()]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f32; 3], factor: f32) -> [f32; 3] {
    [a[0] * factor, a[1] * factor, a[2] * factor]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-8)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Bright core of a sun: `1` inside `radius`, soft edge, multiplied by
/// `intensity`.
fn sun_disk(cos_angle: f32, radius: f32, intensity: f32) -> f32 {
    let inner = (radius * 0.85).cos();
    let outer = (radius * 1.35).cos();
    smoothstep(outer, inner, cos_angle) * intensity
}

/// Wide bloom around a sun; falls off with a high power of the cosine.
fn sun_glow(cos_angle: f32, falloff: f32, intensity: f32) -> f32 {
    cos_angle.max(0.0).powf(falloff) * intensity
}

/// An axis-aligned rectangular light in equirectangular angle space.
fn softbox(
    direction: [f32; 3],
    center_azimuth: f32,
    center_elevation: f32,
    half_azimuth: f32,
    half_elevation: f32,
    color: [f32; 3],
) -> [f32; 3] {
    let azimuth = direction[2].atan2(direction[0]);
    let elevation = direction[1].clamp(-1.0, 1.0).asin();
    let mut delta_azimuth = azimuth - center_azimuth;
    while delta_azimuth > std::f32::consts::PI {
        delta_azimuth -= std::f32::consts::TAU;
    }
    while delta_azimuth < -std::f32::consts::PI {
        delta_azimuth += std::f32::consts::TAU;
    }

    let feather_azimuth = half_azimuth * 0.35;
    let feather_elevation = half_elevation * 0.35;
    let mask_azimuth =
        1.0 - smoothstep(half_azimuth - feather_azimuth, half_azimuth, delta_azimuth.abs());
    let mask_elevation = 1.0
        - smoothstep(
            half_elevation - feather_elevation,
            half_elevation,
            (elevation - center_elevation).abs(),
        );
    scale(color, mask_azimuth * mask_elevation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_finite_and_actually_hdr() {
        for name in ["studio", "sunset", "night"] {
            let source = preset(name, 96, 48).expect("known preset");
            assert_eq!(source.width, 96);
            assert_eq!(source.height, 48);
            assert_eq!(source.pixels.len(), 96 * 48 * 3);
            assert!(
                source.pixels.iter().all(|v| v.is_finite() && *v >= 0.0),
                "{name}: preset must be finite and non-negative"
            );
            assert!(
                source.max_component() > 4.0,
                "{name}: an HDR preset needs highlights above 1, got {}",
                source.max_component()
            );
            assert!(
                source.pixels.iter().any(|v| *v > 0.05),
                "{name}: preset must not be black"
            );
            // Deterministic: the same call twice hashes the same.
            let again = preset(name, 96, 48).expect("known preset");
            assert_eq!(source.hash(), again.hash(), "{name}: not deterministic");
        }
    }

    #[test]
    fn unknown_presets_are_rejected() {
        assert!(preset("no-such-environment", 64, 32).is_none());
    }

    #[test]
    fn equirect_round_trip_matches_the_wgsl_convention() {
        let directions: [[f32; 3]; 6] = [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [0.3, 0.5, -0.8],
        ];
        for direction in directions {
            // `uv_to_direction` always returns a unit vector, so normalise the
            // input before comparing.
            let length = (direction[0] * direction[0]
                + direction[1] * direction[1]
                + direction[2] * direction[2])
                .sqrt();
            let expected = [
                direction[0] / length,
                direction[1] / length,
                direction[2] / length,
            ];
            let (u, v) = direction_to_uv(direction);
            let round = uv_to_direction(u, v);
            for axis in 0..3 {
                assert!(
                    (round[axis] - expected[axis]).abs() < 1e-5,
                    "{direction:?} -> ({u}, {v}) -> {round:?}"
                );
            }
        }
    }

    #[test]
    fn bilinear_sampling_hits_the_studio_sun() {
        let source = studio(256, 128);
        let sun = direction_from_angles(STUDIO_SUN.0, STUDIO_SUN.1);
        let direct = source.sample_direction(sun);
        assert!(
            direct[0] > 5.0,
            "the sun direction must land on the disk, got {direct:?}"
        );

        // The opposite direction is sky, orders of magnitude dimmer.
        let away = source.sample_direction([-sun[0], -sun[1], -sun[2]]);
        assert!(
            direct[0] > away[0] * 20.0,
            "sun {direct:?} must dominate anti-sun {away:?}"
        );
    }

    #[test]
    fn brightest_texel_agrees_with_the_sample() {
        let source = studio(128, 64);
        let (x, y) = source.brightest_texel();
        let u = (x as f32 + 0.5) / source.width as f32;
        let v = (y as f32 + 0.5) / source.height as f32;
        let sampled = source.sample_direction(uv_to_direction(u, v));
        assert!((sampled[0] - source.max_component()).abs() < 1e-3);
    }

    #[test]
    fn source_validation_rejects_bad_radiance_and_sizes() {
        assert!(EnvironmentSource::new(0, 2, vec![]).is_err());
        assert!(EnvironmentSource::new(2, 2, vec![0.0; 11]).is_err());
        assert!(EnvironmentSource::new(2, 2, vec![0.0; 12]).is_ok());
        assert!(EnvironmentSource::new(2, 2, vec![f32::NAN; 12]).is_err());
        assert!(EnvironmentSource::new(2, 2, vec![-1.0; 12]).is_err());
        assert!(EnvironmentSource::new(MAX_WIDTH + 1, 2, vec![0.0; 12]).is_err());
    }

    #[test]
    fn half_float_conversion_rounds_to_nearest_even() {
        assert_eq!(f32_to_f16(0.0), 0x0000);
        assert_eq!(f32_to_f16(-0.0), 0x8000);
        assert_eq!(f32_to_f16(1.0), 0x3c00);
        assert_eq!(f32_to_f16(-1.0), 0xbc00);
        assert_eq!(f32_to_f16(0.5), 0x3800);
        assert_eq!(f32_to_f16(2.0), 0x4000);
        assert_eq!(f32_to_f16(65504.0), 0x7bff);
        assert_eq!(f32_to_f16(65520.0), 0x7c00, "rounds up to infinity");
        assert_eq!(f32_to_f16(1e-8), 0x0000, "underflows to zero");
        assert_eq!(f32_to_f16(f32::INFINITY), 0x7c00);
        assert_eq!(f32_to_f16(f32::NEG_INFINITY), 0xfc00);
        assert_eq!(f32_to_f16(f32::NAN) & 0x7c00, 0x7c00);
    }

    #[test]
    fn half_float_upload_has_one_alpha_per_pixel() {
        let source = preset("studio", 8, 4).unwrap();
        let half = source.to_half_float_rgba();
        assert_eq!(half.len(), 8 * 4 * 4);
        for pixel in half.chunks_exact(4) {
            assert_eq!(pixel[3], f32_to_f16(1.0));
        }
    }

    #[test]
    fn ldr_fallback_reinhards_the_hdr_highlights() {
        let source = preset("studio", 16, 8).unwrap();
        let ldr = source.to_ldr_rgba8();
        assert_eq!(ldr.len(), 16 * 8 * 4);
        assert!(ldr.chunks_exact(4).all(|p| p[3] == 255));
        assert!(
            ldr.iter().any(|v| *v > 200),
            "a bright softbox must survive the fallback"
        );
    }

    #[test]
    fn specular_plan_halves_down_and_maps_roughness_monotonically() {
        let sizes: Vec<u32> = (0..SPECULAR_LEVELS)
            .map(|level| specular_size(SPECULAR_BASE_SIZE, level))
            .collect();
        assert_eq!(sizes, vec![128, 64, 32, 16, 8, 4]);
        assert_eq!(level_roughness(0, SPECULAR_LEVELS), 0.0);
        assert_eq!(
            level_roughness(SPECULAR_LEVELS - 1, SPECULAR_LEVELS),
            1.0
        );
        for level in 1..SPECULAR_LEVELS {
            assert!(
                level_roughness(level - 1, SPECULAR_LEVELS)
                    < level_roughness(level, SPECULAR_LEVELS),
                "roughness must increase with the mip level"
            );
        }
    }
}

