//! P3-11 fixture round-trips: the committed `.hdr` and `.exr` files describe
//! the same radiance field, so decoding both must agree pixel-for-pixel within
//! the two formats' quantization error.

use boxengine_loader::{decode_environment_image, decode_exr, decode_radiance};

const STUDIO_HDR: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/rust/assets/studio.hdr"));
const STUDIO_EXR: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/rust/assets/studio.exr"));
const SUNSET_HDR: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/rust/assets/sunset.hdr"));
const SUNSET_EXR: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/rust/assets/sunset.exr"));

#[test]
fn committed_radiance_and_exr_fixtures_cross_decode() {
    for (hdr_bytes, exr_bytes, name) in [
        (STUDIO_HDR, STUDIO_EXR, "studio"),
        (SUNSET_HDR, SUNSET_EXR, "sunset"),
    ] {
        let hdr = decode_environment_image(hdr_bytes, &format!("{name}.hdr")).unwrap();
        let exr = decode_environment_image(exr_bytes, &format!("{name}.exr")).unwrap();
        assert_eq!((hdr.width, hdr.height), (256, 128));
        assert_eq!((exr.width, exr.height), (256, 128));

        let mut worst = 0.0f32;
        let mut worst_at = (0usize, 0usize);
        for y in 0..hdr.height as usize {
            for x in 0..hdr.width as usize {
                let a = hdr.pixel(x as u32, y as u32);
                let b = exr.pixel(x as u32, y as u32);
                let pixel_scale = a
                    .iter()
                    .chain(b.iter())
                    .fold(0.0f32, |max, value| max.max(value.abs()))
                    .max(0.05);
                for channel in 0..3 {
                    let relative = (a[channel] - b[channel]).abs() / pixel_scale;
                    if relative > worst {
                        worst = relative;
                        worst_at = (x, y);
                    }
                }
            }
        }
        assert!(
            worst < 0.02,
            "{name}: HDR and EXR differ by {worst} (pixel-relative) at {worst_at:?}"
        );
    }
}

#[test]
fn fixture_row_zero_is_the_top_sky_row() {
    let image = decode_radiance(STUDIO_HDR).unwrap();
    // Top of the equirect is the zenith: blue dominates.
    let top = image.pixel(128, 0);
    assert!(top[2] > top[0] && top[2] > 0.4, "top row {top:?}");
    // Bottom is the dark ground.
    let bottom = image.pixel(128, 127);
    assert!(bottom.iter().all(|value| *value < 0.12), "bottom row {bottom:?}");

    // The engine convention is bottom-up; flipping moves the dark row first.
    let (width, height, pixels) = image.into_bottom_up_rgb();
    assert_eq!((width, height), (256, 128));
    assert!(pixels[..3].iter().all(|value| *value < 0.12));
}

#[test]
fn format_dispatch_uses_magic_when_the_extension_is_unknown() {
    let by_magic = decode_environment_image(STUDIO_EXR, "download.bin").unwrap();
    let by_name = decode_exr(STUDIO_EXR).unwrap();
    assert_eq!(by_magic, by_name);

    let hdr_magic = decode_environment_image(STUDIO_HDR, "download.bin").unwrap();
    let hdr_name = decode_radiance(STUDIO_HDR).unwrap();
    assert_eq!(hdr_magic, hdr_name);

    let error = decode_environment_image(b"definitely not an hdr", "file.bin")
        .unwrap_err()
        .to_string();
    assert!(error.contains("Radiance"), "{error}");
}

#[test]
fn corrupted_fixture_prefixes_are_rejected_without_panicking() {
    for length in [0, 1, 4, 8, 16, 32, 64, 128, 256, 512, 1024] {
        assert!(decode_environment_image(&STUDIO_HDR[..length], "studio.hdr").is_err());
        assert!(decode_environment_image(&STUDIO_EXR[..length], "studio.exr").is_err());
    }
}
