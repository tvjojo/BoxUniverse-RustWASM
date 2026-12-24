//! Generate the P3-11 demo fixtures without downloading external assets.
//!
//! Run from the repository root:
//!
//! ```text
//! cargo run -p boxengine-loader --example make_hdr_env_fixtures
//! ```
//!
//! Writes `examples/rust/assets/studio.hdr` (Radiance new-style RLE) and
//! `examples/rust/assets/studio.exr` (OpenEXR ZIP scanlines, HALF channels).
//! Both contain the same deterministic radiance function, so the demo can
//! switch formats and keep the lighting direction.

use std::f32::consts::{PI, TAU};
use std::path::PathBuf;

/// Warm sunset variant: same geometry as `studio_radiance`, different palette
/// and a much lower sun so the two fixtures are visibly distinct.
fn sunset_radiance(x: u32, y: u32, width: u32, height: u32) -> [f32; 3] {
    let u = (x as f32 + 0.5) / width as f32;
    let v = (y as f32 + 0.5) / height as f32;
    let latitude = (0.5 - v) * PI;
    let longitude = (u - 0.5) * TAU;
    let cos_lat = latitude.cos();
    let direction = [
        cos_lat * longitude.cos(),
        latitude.sin(),
        cos_lat * longitude.sin(),
    ];

    let up = latitude.max(0.0).sin().clamp(0.0, 1.0);
    let horizon = (-latitude.abs() * 7.0).exp();
    let mut color = if latitude >= 0.0 {
        [
            0.06 + 0.10 * (1.0 - up) + 1.15 * horizon,
            0.05 + 0.16 * (1.0 - up) + 0.42 * horizon,
            0.10 + 0.38 * up + 0.10 * horizon,
        ]
    } else {
        let ground = (1.0 + latitude * 3.0).clamp(0.2, 1.0);
        [0.070 * ground, 0.038 * ground, 0.030 * ground]
    };

    let sun = normalize([0.92, 0.16, 0.22]);
    let sun_dot = dot(direction, sun);
    if sun_dot > 0.9985 {
        let edge = ((sun_dot - 0.9985) / 0.0015).clamp(0.0, 1.0);
        color[0] += 34.0 * edge;
        color[1] += 14.0 * edge;
        color[2] += 5.0 * edge;
    }

    color = add_box(color, u, v, 0.58, 0.74, 0.20, 0.38, [7.0, 2.8, 1.2]);
    color = add_box(color, u, v, 0.18, 0.30, 0.42, 0.58, [1.0, 2.6, 5.2]);

    [
        color[0].max(0.0),
        color[1].max(0.0),
        color[2].max(0.0),
    ]
}

fn studio_radiance(x: u32, y: u32, width: u32, height: u32) -> [f32; 3] {
    let u = (x as f32 + 0.5) / width as f32;
    let v = (y as f32 + 0.5) / height as f32;
    let latitude = (0.5 - v) * PI;
    let longitude = (u - 0.5) * TAU;
    let cos_lat = latitude.cos();
    let direction = [
        cos_lat * longitude.cos(),
        latitude.sin(),
        cos_lat * longitude.sin(),
    ];

    // Sky gradient: cool zenith, warm horizon, dark diffuse ground.
    let up = latitude.max(0.0).sin().clamp(0.0, 1.0);
    let horizon = (-latitude.abs() * 9.0).exp();
    let mut color = if latitude >= 0.0 {
        [
            0.05 + 0.42 * up + 0.55 * horizon,
            0.09 + 0.62 * up + 0.34 * horizon,
            0.16 + 1.05 * up + 0.18 * horizon,
        ]
    } else {
        let ground = (1.0 + latitude * 3.0).clamp(0.25, 1.0);
        [
            0.045 * ground,
            0.052 * ground,
            0.060 * ground,
        ]
    };

    // Sun disk (~3.4° across), bright enough to be a real HDR highlight.
    let sun = normalize([0.80, 0.58, 0.32]);
    let sun_dot = dot(direction, sun);
    if sun_dot > 0.9994 {
        let edge = ((sun_dot - 0.9994) / 0.0006).clamp(0.0, 1.0);
        color[0] += 48.0 * edge;
        color[1] += 40.0 * edge;
        color[2] += 28.0 * edge;
    }

    // Two softboxes in the upper hemisphere: a large warm key and a narrow
    // cool rim. They make roughness changes readable on metal spheres.
    color = add_box(color, u, v, 0.13, 0.30, 0.18, 0.46, [9.0, 7.5, 5.5]);
    color = add_box(color, u, v, 0.70, 0.84, 0.24, 0.52, [1.2, 3.4, 7.0]);

    // A subtle magenta bounce opposite the sun.
    color = add_box(color, u, v, 0.40, 0.46, 0.62, 0.72, [1.8, 0.6, 1.6]);

    [
        color[0].max(0.0),
        color[1].max(0.0),
        color[2].max(0.0),
    ]
}

fn add_box(
    color: [f32; 3],
    u: f32,
    v: f32,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    light: [f32; 3],
) -> [f32; 3] {
    if u < u0 || u > u1 || v < v0 || v > v1 {
        return color;
    }
    let edge = ((u - u0).min(u1 - u) * 30.0).clamp(0.0, 1.0)
        * ((v - v0).min(v1 - v) * 30.0).clamp(0.0, 1.0);
    [
        color[0] + light[0] * edge,
        color[1] + light[1] * edge,
        color[2] + light[2] * edge,
    ]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / length, v[1] / length, v[2] / length]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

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

/// Encode a Radiance `.hdr` with new-style adaptive RLE.
fn encode_radiance(width: u32, height: u32, pixels: &[[f32; 3]]) -> Vec<u8> {
    let mut out = format!(
        "#?RADIANCE\n# BoxEngine P3-11 generated fixture\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n"
    )
    .into_bytes();

    for row in 0..height as usize {
        out.push(2);
        out.push(2);
        out.push((width >> 8) as u8);
        out.push(width as u8);
        let rgbe: Vec<[u8; 4]> = (0..width as usize)
            .map(|x| rgb_to_rgbe(pixels[row * width as usize + x]))
            .collect();
        for channel in 0..4 {
            let values: Vec<u8> = rgbe.iter().map(|pixel| pixel[channel]).collect();
            encode_channel(&values, &mut out);
        }
    }
    out
}

/// Run-length packer used by Radiance's new RLE (runs need 3+ equal bytes).
fn encode_channel(values: &[u8], out: &mut Vec<u8>) {
    let mut index = 0;
    while index < values.len() {
        let mut run = 1;
        while index + run < values.len() && values[index + run] == values[index] && run < 127 {
            run += 1;
        }
        if run >= 3 {
            out.push(128 + run as u8);
            out.push(values[index]);
            index += run;
        } else {
            let start = index;
            index += 1;
            while index < values.len() && index - start < 127 {
                let mut next_run = 1;
                while index + next_run < values.len()
                    && values[index + next_run] == values[index]
                    && next_run < 3
                {
                    next_run += 1;
                }
                if next_run >= 3 {
                    break;
                }
                index += 1;
            }
            out.push((index - start) as u8);
            out.extend_from_slice(&values[start..index]);
        }
    }
}

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/rust/assets")
}

/// Encode the same pixels as OpenEXR ZIP scanlines with HALF channels.
fn encode_exr(width: u32, height: u32, pixels: &[[f32; 3]]) -> Vec<u8> {
    use exr::prelude::*;

    let encoding = Encoding {
        compression: Compression::ZIP16,
        blocks: Blocks::ScanLines,
        line_order: LineOrder::Increasing,
    };
    let channels = SpecificChannels::rgb(|Vec2(x, y)| {
        let pixel: [f32; 3] = pixels[y * width as usize + x];
        (
            f16::from_f32(pixel[0]),
            f16::from_f32(pixel[1]),
            f16::from_f32(pixel[2]),
        )
    });
    let mut cursor = std::io::Cursor::new(Vec::new());
    Image::from_encoded_channels((width as usize, height as usize), encoding, channels)
        .write()
        .to_buffered(&mut cursor)
        .expect("encode exr fixture");
    cursor.into_inner()
}

fn write_pair(dir: &std::path::Path, stem: &str, width: u32, height: u32, pixels: &[[f32; 3]]) {
    let hdr = encode_radiance(width, height, pixels);
    let hdr_path = dir.join(format!("{stem}.hdr"));
    std::fs::write(&hdr_path, &hdr).expect("write hdr fixture");

    let exr = encode_exr(width, height, pixels);
    let exr_path = dir.join(format!("{stem}.exr"));
    std::fs::write(&exr_path, &exr).expect("write exr fixture");

    println!(
        "wrote {} ({} bytes) and {} ({} bytes)",
        hdr_path.display(),
        hdr.len(),
        exr_path.display(),
        exr.len()
    );
}

fn main() {
    let width = 256u32;
    let height = 128u32;

    let dir = fixture_dir();
    std::fs::create_dir_all(&dir).expect("create examples/rust/assets");

    let studio: Vec<[f32; 3]> = (0..height)
        .flat_map(|y| (0..width).map(move |x| studio_radiance(x, y, width, height)))
        .collect();
    write_pair(&dir, "studio", width, height, &studio);

    let sunset: Vec<[f32; 3]> = (0..height)
        .flat_map(|y| (0..width).map(move |x| sunset_radiance(x, y, width, height)))
        .collect();
    write_pair(&dir, "sunset", width, height, &sunset);
}
