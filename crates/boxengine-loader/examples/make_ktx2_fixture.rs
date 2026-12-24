//! Generate the repository's own KTX2/Basis texture fixture (P2-A7).
//!
//! `Ktx2Cube.glb` is a unit cube whose base-colour texture is a 128×128
//! checker/gradient encoded as Basis Universal ETC1S inside KTX2, with a full
//! mip chain. The glTF side uses `KHR_texture_basisu` (the standard way to put
//! a KTX2 image in glTF), so the test exercises the complete path:
//! KHR_texture_basisu → KTX2 container → Basis transcode → RGBA8 mips.
//!
//! Run from the repository root:
//!   cargo run -p boxengine-loader --example make_ktx2_fixture
//!
//! The output is copied to the loader fixtures and to the demo assets folder.

use std::path::Path;

use imgio::basis::{BasisCodec, BasisEncodeOptions};
use imgio::ktx2::{encode_basis, BasisKtx2Options};
use imgio::{Format, Surface};
use serde_json::json;

const SIZE: u32 = 128;

fn pad4(length: usize) -> usize {
    (length + 3) & !3
}

fn main() {
    let rgba = checker_gradient(SIZE);
    let surface = Surface::new(Format::Rgba8Srgb, SIZE, SIZE, &rgba).expect("surface");
    let options = BasisEncodeOptions {
        codec: BasisCodec::Etc1s,
        etc1s_quality: 160,
        mipmaps: true,
        srgb: true,
        ..Default::default()
    };
    let ktx = BasisKtx2Options {
        zstd: None,
        key_values: &[],
    };
    let ktx2 = encode_basis(&[surface], &options, &ktx).expect("encode KTX2");

    // Sanity-check the stream with the runtime decoder before committing it.
    let transcoder = basisu::Transcoder::new(&ktx2).expect("parse KTX2");
    let levels = transcoder.level_count();
    let (width, height) = transcoder.base_dimensions();
    let base = transcoder
        .transcode(0, basisu::TargetFormat::Rgba32, basisu::DecodeFlags::NONE)
        .expect("transcode level 0");
    assert_eq!(base.len(), (width * height * 4) as usize);

    let glb = build_glb(&ktx2);
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let outputs = [
        manifest.join("tests/fixtures/gltf/Ktx2Cube.glb"),
        manifest.join("../../examples/rust/assets/Ktx2Cube.glb"),
    ];
    for output in &outputs {
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent).expect("create output directory");
        }
        std::fs::write(output, &glb).expect("write Ktx2Cube.glb");
        println!("wrote {} ({} bytes)", output.display(), glb.len());
    }
    println!(
        "texture={width}x{height} levels={levels} ktx2={} bytes raw_rgba={} bytes",
        ktx2.len(),
        width as usize * height as usize * 4
    );
}

/// Checkerboard with a colour gradient; both ETC1S and mip filtering show up.
fn checker_gradient(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let checker = ((x / 16) + (y / 16)) % 2 == 0;
            let u = x as f32 / (size - 1) as f32;
            let v = y as f32 / (size - 1) as f32;
            let (r, g, b) = if checker {
                (235, 90, 40)
            } else {
                (30, 170, 190)
            };
            // Blend towards white along the diagonal so the texture is not
            // two flat colours (ETC1S quality becomes visible).
            let lift = 0.35 * (u + v) * 0.5;
            pixels.push((r as f32 * (1.0 - lift) + 255.0 * lift) as u8);
            pixels.push((g as f32 * (1.0 - lift) + 255.0 * lift) as u8);
            pixels.push((b as f32 * (1.0 - lift) + 255.0 * lift) as u8);
            pixels.push(255);
        }
    }
    pixels
}

fn cube() -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<u32>) {
    // face: normal, four corners (CCW from outside)
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        (
            [0.0, 0.0, 1.0],
            [
                [-0.5, -0.5, 0.5],
                [0.5, -0.5, 0.5],
                [0.5, 0.5, 0.5],
                [-0.5, 0.5, 0.5],
            ],
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [0.5, -0.5, -0.5],
                [-0.5, -0.5, -0.5],
                [-0.5, 0.5, -0.5],
                [0.5, 0.5, -0.5],
            ],
        ),
        (
            [1.0, 0.0, 0.0],
            [
                [0.5, -0.5, 0.5],
                [0.5, -0.5, -0.5],
                [0.5, 0.5, -0.5],
                [0.5, 0.5, 0.5],
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [-0.5, -0.5, -0.5],
                [-0.5, -0.5, 0.5],
                [-0.5, 0.5, 0.5],
                [-0.5, 0.5, -0.5],
            ],
        ),
        (
            [0.0, 1.0, 0.0],
            [
                [-0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5],
                [0.5, 0.5, -0.5],
                [-0.5, 0.5, -0.5],
            ],
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [-0.5, -0.5, -0.5],
                [0.5, -0.5, -0.5],
                [0.5, -0.5, 0.5],
                [-0.5, -0.5, 0.5],
            ],
        ),
    ];

    let mut positions = Vec::with_capacity(24 * 3);
    let mut normals = Vec::with_capacity(24 * 3);
    let mut uvs = Vec::with_capacity(24 * 2);
    let mut indices = Vec::with_capacity(36);
    for (face_index, (normal, corners)) in faces.iter().enumerate() {
        let base = (face_index * 4) as u32;
        for corner in corners {
            positions.extend_from_slice(corner);
            normals.extend_from_slice(normal);
        }
        uvs.extend_from_slice(&[0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (positions, normals, uvs, indices)
}

fn build_glb(ktx2: &[u8]) -> Vec<u8> {
    let (positions, normals, uvs, indices) = cube();
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();

    let mut push_view = |bin: &mut Vec<u8>, bytes: &[u8], target: Option<u32>| {
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        let padding = pad4(bin.len()) - bin.len();
        bin.resize(bin.len() + padding, 0);
        let mut view = json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        views.push(view);
        views.len() - 1
    };

    let position_bytes: Vec<u8> = positions.iter().flat_map(|v| v.to_le_bytes()).collect();
    let normal_bytes: Vec<u8> = normals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let uv_bytes: Vec<u8> = uvs.iter().flat_map(|v| v.to_le_bytes()).collect();
    let index_bytes: Vec<u8> = indices.iter().flat_map(|v| v.to_le_bytes()).collect();

    let position_view = push_view(&mut bin, &position_bytes, Some(34962));
    let normal_view = push_view(&mut bin, &normal_bytes, Some(34962));
    let uv_view = push_view(&mut bin, &uv_bytes, Some(34962));
    let index_view = push_view(&mut bin, &index_bytes, Some(34963));
    let image_view = push_view(&mut bin, ktx2, None);

    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in positions.chunks_exact(3) {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    accessors.push(json!({
        "bufferView": position_view, "componentType": 5126, "count": 24,
        "type": "VEC3", "min": min, "max": max
    }));
    accessors.push(json!({
        "bufferView": normal_view, "componentType": 5126, "count": 24, "type": "VEC3"
    }));
    accessors.push(json!({
        "bufferView": uv_view, "componentType": 5126, "count": 24, "type": "VEC2"
    }));
    accessors.push(json!({
        "bufferView": index_view, "componentType": 5125, "count": 36, "type": "SCALAR"
    }));

    let gltf = json!({
        "asset": { "version": "2.0", "generator": "BoxEngine KTX2 fixture generator" },
        "extensionsUsed": ["KHR_texture_basisu"],
        "extensionsRequired": ["KHR_texture_basisu"],
        "scene": 0,
        "scenes": [{ "name": "Ktx2Cube", "nodes": [0] }],
        "nodes": [{ "name": "Ktx2Cube", "mesh": 0 }],
        "meshes": [{
            "name": "Ktx2CubeMesh",
            "primitives": [{
                "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
                "indices": 3,
                "material": 0,
                "mode": 4
            }]
        }],
        "materials": [{
            "name": "Ktx2Checker",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 0.55,
                "baseColorTexture": { "index": 0 }
            }
        }],
        "textures": [{
            "sampler": 0,
            "source": 0,
            "extensions": { "KHR_texture_basisu": { "source": 0 } }
        }],
        "samplers": [{
            "magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497
        }],
        "images": [{
            "name": "Ktx2Checker",
            "bufferView": image_view,
            "mimeType": "image/ktx2"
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
