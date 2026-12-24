//! glTF 2.0 acceptance tests (P2-A1).
//!
//! Fixtures are the official Khronos `glTF-Sample-Assets` models, downloaded
//! into `tests/fixtures/gltf/` (see the README there). They cover the whole
//! accessor surface: external / data-URI / GLB-BIN buffers, interleaved
//! `byteStride`, non-indexed primitives, sparse accessors, vertex colours,
//! negative node scales, textures, animations, punctual lights and every
//! primitive mode.

use std::path::{Path, PathBuf};

use boxengine_loader::{
    decode_image_bytes, parse_gltf, parse_gltf_file, AssetLoader, GltfDocument, GltfLoader,
    LoadError, LoadOptions,
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("gltf")
        .join(name)
}

fn load(name: &str) -> GltfDocument {
    parse_gltf_file(&fixture(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for position in positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(position[axis]);
            max[axis] = max[axis].max(position[axis]);
        }
    }
    (min, max)
}

// --- buffers --------------------------------------------------------------

#[test]
fn box_glb_decodes_cube_geometry() {
    let document = load("Box.glb");

    assert_eq!(document.nodes.len(), 2, "root transform node + mesh node");
    assert!(document.nodes[0].matrix.is_some(), "Box.gltf uses a matrix");
    assert_eq!(document.nodes[0].children, vec![1]);
    assert!(document.nodes[1].mesh.is_some());

    let primitive = &document.meshes[0].primitives[0];
    assert!(primitive.is_triangles());
    assert_eq!(primitive.positions.len(), 24, "cube: 6 faces x 4 corners");
    assert_eq!(primitive.normals.len(), 24);
    assert_eq!(primitive.indices.as_ref().unwrap().len(), 36, "12 triangles");

    let (min, max) = bounds(&primitive.positions);
    for axis in 0..3 {
        assert!((min[axis] + 0.5).abs() < 1e-6, "min {min:?}");
        assert!((max[axis] - 0.5).abs() < 1e-6, "max {max:?}");
    }

    let material = &document.materials[0];
    assert_eq!(material.name, "Red");
    assert_eq!(material.base_color, [0.8, 0.0, 0.0, 1.0]);
    assert_eq!(material.metallic, 0.0);
    assert_eq!(material.roughness, 1.0);
}

#[test]
fn box_external_gltf_resolves_relative_bin() {
    let document = load("Box.gltf");
    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.positions.len(), 24);
    assert_eq!(primitive.indices.as_ref().unwrap().len(), 36);
    assert!(primitive.uvs.is_empty(), "Box.gltf has no TEXCOORD");
}

#[test]
fn box_embedded_data_uri_buffer() {
    // `glTF-Embedded` stores the whole buffer as base64 in the JSON.
    let document = load("BoxEmbedded.gltf");
    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.positions.len(), 24);
    assert_eq!(primitive.indices.as_ref().unwrap().len(), 36);
}

#[test]
fn interleaved_buffer_view_stride_is_honoured() {
    let document = load("BoxInterleaved.glb");
    let primitive = &document.meshes[0].primitives[0];

    assert_eq!(primitive.positions.len(), 24);
    assert_eq!(primitive.normals.len(), 24);
    assert_eq!(primitive.indices.as_ref().unwrap().len(), 36);
    assert!(
        primitive.uvs.is_empty(),
        "BoxInterleaved has no TEXCOORD_0 (stride 24 = position + normal)"
    );

    // Wrong stride handling would smear positions across the interleaved
    // attributes; the cube must still span exactly -0.5..0.5 and keep
    // axis-aligned unit normals.
    let (min, max) = bounds(&primitive.positions);
    for axis in 0..3 {
        assert!((min[axis] + 0.5).abs() < 1e-6, "min {min:?}");
        assert!((max[axis] - 0.5).abs() < 1e-6, "max {max:?}");
    }
    for normal in &primitive.normals {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        assert!((length - 1.0).abs() < 1e-5, "normal {normal:?} len {length}");
        let aligned = normal
            .iter()
            .filter(|component| component.abs() > 0.5)
            .count();
        assert_eq!(aligned, 1, "axis-aligned normal {normal:?}");
    }
}

#[test]
fn triangle_external_buffers_decode() {
    let document = load("Triangle.gltf");
    let primitive = &document.meshes[0].primitives[0];

    assert_eq!(primitive.positions.len(), 3);
    let indices = primitive.indices.as_ref().expect("indexed triangle");
    assert_eq!(indices, &vec![0, 1, 2]);
    let (min, max) = bounds(&primitive.positions);
    assert_eq!(min, [0.0, 0.0, 0.0]);
    assert_eq!(max, [1.0, 1.0, 0.0]);
}

#[test]
fn triangle_without_indices_stays_non_indexed() {
    let document = load("TriangleWithoutIndices.gltf");
    let primitive = &document.meshes[0].primitives[0];

    assert!(primitive.indices.is_none());
    assert_eq!(primitive.positions.len(), 3);
    assert!(primitive.is_triangles());
    let generated = primitive.generated_indices().expect("sequential indices");
    assert_eq!(generated, vec![0, 1, 2]);
    assert_eq!(primitive.index_count(), 3);
}

#[test]
fn simple_meshes_shares_one_mesh_between_nodes() {
    let document = load("SimpleMeshes.gltf");

    assert_eq!(document.meshes.len(), 1);
    assert_eq!(document.nodes.len(), 2);
    assert_eq!(document.default_scene_roots(), &[0, 1]);
    assert_eq!(document.nodes[1].translation, [1.0, 0.0, 0.0]);

    // The shared bufferView carries POSITION (byteOffset 0) and NORMAL
    // (byteOffset 36) with byteStride 12.
    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.positions.len(), 3);
    assert_eq!(primitive.normals.len(), 3);
    assert!(primitive
        .normals
        .iter()
        .all(|normal| (normal[2] - 1.0).abs() < 1e-6));
}

// --- sparse accessors -----------------------------------------------------

#[test]
fn sparse_accessor_overrides_only_its_targets() {
    let document = load("SimpleSparseAccessor.gltf");
    let primitive = &document.meshes[0].primitives[0];

    assert_eq!(primitive.positions.len(), 14, "base accessor count");
    assert_eq!(primitive.indices.as_ref().unwrap().len(), 36);

    // Sparse indices 8, 10, 12 are replaced; everything else is untouched.
    assert_eq!(primitive.positions[1], [1.0, 0.0, 0.0]);
    assert_eq!(primitive.positions[8], [1.0, 2.0, 0.0]);
    assert_eq!(primitive.positions[10], [3.0, 3.0, 0.0]);
    assert_eq!(primitive.positions[12], [5.0, 4.0, 0.0]);
    assert_eq!(primitive.positions[13], [6.0, 1.0, 0.0]);
}

// --- materials, colours, textures ----------------------------------------

#[test]
fn simple_material_exposes_pbr_factors() {
    let document = load("SimpleMaterial.gltf");
    let material = &document.materials[0];

    assert!(!material.name.is_empty());
    assert!(material.base_color.iter().all(|c| (0.0..=1.0).contains(c)));
    assert!((0.0..=1.0).contains(&material.metallic));
    assert!((0.0..=1.0).contains(&material.roughness));
    assert_eq!(material.alpha_mode, "OPAQUE");
}

#[test]
fn vertex_colors_are_decoded_per_vertex() {
    let document = load("BoxVertexColors.glb");
    let primitive = &document.meshes[0].primitives[0];

    assert_eq!(primitive.colors.len(), primitive.positions.len());
    for color in &primitive.colors {
        for component in color {
            assert!((0.0..=1.0).contains(component), "color {color:?}");
        }
    }
    // The sample colours the cube corners, so not every vertex is white.
    assert!(
        primitive
            .colors
            .iter()
            .any(|color| color[..3] != [1.0, 1.0, 1.0]),
        "expected at least one tinted vertex"
    );
}

#[test]
fn textured_box_links_uv_texture_and_image() {
    let document = load("BoxTextured.glb");
    let primitive = &document.meshes[0].primitives[0];

    assert_eq!(primitive.uvs.len(), primitive.positions.len());
    // The sample tiles its texture, so UVs legitimately exceed 1.0 — the
    // accessor's own min/max is [0,0]..[6,1].
    assert!(primitive
        .uvs
        .iter()
        .flatten()
        .all(|c| c.is_finite() && *c >= 0.0 && *c <= 6.001));

    assert_eq!(document.textures.len(), 1);
    assert_eq!(document.images.len(), 1);
    assert!(document.images[0].buffer_view.is_some(), "image lives in the BIN chunk");
    let material = &document.materials[0];
    assert_eq!(material.base_color_texture, Some(0));
}

// --- nodes ----------------------------------------------------------------

#[test]
fn negative_scale_survives_world_matrix_decomposition() {
    let document = load("NegativeScaleTest.glb");

    let mirrored = document
        .nodes
        .iter()
        .enumerate()
        .find(|(_, node)| node.scale[0] < 0.0 || node.scale[1] < 0.0 || node.scale[2] < 0.0)
        .map(|(index, _)| index);
    let mirrored = mirrored.expect("sample contains a negatively scaled node");

    let world = document.node_world_matrix(mirrored);
    assert!(
        world.determinant() < 0.0,
        "mirroring flips the determinant (got {})",
        world.determinant()
    );
    // The local scale keeps the mirror (glam's TRS decomposition returns
    // positive lengths, so the reflection lives in the matrix, not in scale).
    let local = &document.nodes[mirrored].scale;
    assert!(
        local.iter().any(|component| *component < 0.0),
        "local scale must keep the negative component: {local:?}"
    );
}

#[test]
fn node_world_matrix_composes_the_parent_chain() {
    let document = load("Box.gltf");
    // node_0 has a rotation matrix (COLLADA -Y up conversion) and node_1 is
    // its child, so the child's world matrix must include the parent's.
    let child_world = document.node_world_matrix(1);
    let parent_local = document.nodes[0].local_matrix();
    let child_local = document.nodes[1].local_matrix();

    let composed = parent_local * child_local;
    for (a, b) in composed.to_cols_array().iter().zip(child_world.to_cols_array()) {
        assert!((a - b).abs() < 1e-5, "{composed:?} vs {child_world:?}");
    }
    assert_eq!(document.parent_of(1), Some(0));
    assert_eq!(document.parent_of(0), None);
}

// --- animation, cameras, lights ------------------------------------------

#[test]
fn box_animated_decodes_animation_channels_and_keys() {
    let document = load("BoxAnimated.glb");
    assert!(!document.animations.is_empty(), "sample animates the box");

    let animation = &document.animations[0];
    assert!(!animation.channels.is_empty());
    for channel in &animation.channels {
        assert!(
            matches!(channel.path.as_str(), "translation" | "rotation" | "scale" | "weights"),
            "unexpected path {}",
            channel.path
        );
        if let Some(node) = channel.target_node {
            assert!(node < document.nodes.len());
        }
        let sampler = &animation.samplers[channel.sampler];
        assert!(!sampler.times.is_empty());
        assert_eq!(
            sampler.values.len() % sampler.times.len(),
            0,
            "output must be evenly keyed"
        );
        assert!(sampler.times.windows(2).all(|w| w[0] <= w[1]), "times sorted");
    }
}

#[test]
fn rigged_bar_parses_skin_joints_weights_and_inverse_bind_matrices() {
    let document = load("RiggedBar.glb");
    assert_eq!(document.skins.len(), 1, "one skin");

    let skin = &document.skins[0];
    assert_eq!(skin.name, "BarSkin");
    assert_eq!(skin.joints, vec![1, 2]);
    assert_eq!(skin.skeleton, Some(1));
    assert_eq!(skin.inverse_bind_matrices.len(), 2);
    // Joint 1 sits at y = 1, so its inverse bind is translate(0, -1, 0).
    assert_eq!(
        skin.inverse_bind_matrices[0],
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(skin.inverse_bind_matrices[1][13], -1.0);

    assert_eq!(document.nodes[0].skin, Some(0), "mesh node owns the skin");
    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.joints.len(), 8);
    assert_eq!(primitive.weights.len(), 8);
    assert_eq!(primitive.joints[0], [0, 0, 0, 0]);
    assert_eq!(primitive.joints[7], [1, 0, 0, 0]);
    assert_eq!(primitive.weights[0], [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn rigged_bar_animation_targets_the_child_joint() {
    let document = load("RiggedBar.glb");
    assert_eq!(document.animations.len(), 2, "Bend + Sway");
    let animation = &document.animations[0];
    assert_eq!(animation.name, "Bend");
    assert_eq!(animation.channels.len(), 1);
    assert_eq!(animation.channels[0].path, "rotation");
    assert_eq!(animation.channels[0].target_node, Some(2));
    assert_eq!(animation.samplers[0].times, vec![0.0, 0.5, 1.0]);
    assert_eq!(animation.samplers[0].interpolation, "LINEAR");
    assert_eq!(document.animations[1].name, "Sway");
    assert_eq!(document.animations[1].channels[0].target_node, Some(2));
}

#[test]
fn skin_without_inverse_bind_matrices_defaults_to_identity() {
    let json = br#"{
        "asset": {"version": "2.0"},
        "nodes": [{"name": "root"}],
        "skins": [{"name": "s", "joints": [0]}]
    }"#;
    let document = parse_gltf(json, None).expect("parse");
    assert_eq!(document.skins.len(), 1);
    assert_eq!(
        document.skins[0].inverse_bind_matrices[0],
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn skin_referencing_a_missing_node_is_rejected() {
    let json = br#"{
        "asset": {"version": "2.0"},
        "nodes": [],
        "skins": [{"joints": [3]}]
    }"#;
    let error = parse_gltf(json, None).expect_err("skin must validate joints");
    assert!(error.to_string().contains("outside"), "{error}");
}

#[test]
fn cameras_gltf_parses_perspective_and_orthographic() {
    let document = load("Cameras.gltf");
    assert!(document.cameras.len() >= 2, "sample has two cameras");

    let perspective = document
        .cameras
        .iter()
        .find(|camera| camera.kind == "perspective")
        .expect("perspective camera");
    assert!(perspective.yfov > 0.0 && perspective.yfov < std::f32::consts::PI);
    assert!(perspective.znear > 0.0);

    let orthographic = document
        .cameras
        .iter()
        .find(|camera| camera.kind == "orthographic")
        .expect("orthographic camera");
    assert!(orthographic.orthographic.is_some());

    // Cameras hang off nodes, so the document must reference them.
    assert!(document.nodes.iter().any(|node| node.camera.is_some()));
}

#[test]
fn punctual_lights_parse_kind_color_and_intensity() {
    let document = load("LightsPunctualLamp.glb");
    assert!(
        !document.lights.is_empty(),
        "sample uses KHR_lights_punctual"
    );
    assert!(document
        .extensions_used
        .iter()
        .any(|used| used == "KHR_lights_punctual"));

    for light in &document.lights {
        assert!(matches!(
            light.kind.as_str(),
            "directional" | "point" | "spot"
        ));
        assert!(light.intensity > 0.0);
        assert!(light.color.iter().all(|c| *c > 0.0));
    }
    assert!(document.nodes.iter().any(|node| node.light.is_some()));
}

// --- primitive modes ------------------------------------------------------

#[test]
fn every_primitive_mode_is_preserved() {
    let document = load("MeshPrimitiveModes.gltf");

    let modes: Vec<u32> = document
        .meshes
        .iter()
        .map(|mesh| mesh.primitives[0].mode)
        .collect();
    assert_eq!(modes, vec![0, 1, 2, 3, 4, 5, 6]);

    let triangles: Vec<bool> = document
        .meshes
        .iter()
        .map(|mesh| mesh.primitives[0].is_triangles())
        .collect();
    assert_eq!(
        triangles,
        vec![false, false, false, false, true, false, false],
        "only mode 4 is a triangle list"
    );
    assert_eq!(document.nodes.len(), document.meshes.len());
}

// --- LoadedScene conversion ------------------------------------------------

#[test]
fn gltf_loader_builds_hierarchy_geometry_and_materials() {
    let loader = GltfLoader::new();
    let scene = loader
        .load(
            fixture("Box.gltf").to_str().unwrap(),
            &LoadOptions::default(),
        )
        .expect("load Box.gltf");

    assert_eq!(scene.objects.len(), 2, "two nodes");
    let root = scene
        .objects
        .iter()
        .find(|object| object.parent.is_none())
        .expect("root object");
    let child = scene
        .objects
        .iter()
        .find(|object| object.parent.is_some())
        .expect("child object");
    assert_eq!(child.parent.as_deref(), Some(root.name.as_str()));

    assert_eq!(scene.meshes.len(), 1, "one primitive");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.positions.len(), 24);
    assert_eq!(mesh.normals.len(), 24);
    assert_eq!(mesh.indices.len(), 36);
    assert!(mesh.material.is_some(), "primitive references a material");
    assert!(scene
        .objects
        .iter()
        .any(|object| object.mesh.as_deref() == Some(mesh.name.as_str())));

    assert!(scene.meshes[0].name.ends_with("_prim_0"));
}

#[test]
fn gltf_loader_bakes_world_transforms_for_flattened_nodes() {
    let loader = GltfLoader::new();
    let scene = loader
        .load(
            fixture("SimpleMeshes.gltf").to_str().unwrap(),
            &LoadOptions::default(),
        )
        .expect("load SimpleMeshes.gltf");

    assert_eq!(scene.objects.len(), 2);
    let moved = scene
        .objects
        .iter()
        .find(|object| (object.position[0] - 1.0).abs() < 1e-6)
        .expect("second node is translated");
    assert!(moved.parent.is_none(), "both nodes are scene roots");

    // Geometry is emitted even though both nodes share the same mesh.
    assert_eq!(scene.meshes.len(), 1);
    assert_eq!(scene.meshes[0].positions.len(), 3);
}

#[test]
fn asset_loader_exposes_gltf_entry_points() {
    let loader = AssetLoader::new();
    let scene = loader
        .load_gltf(fixture("Box.glb").to_str().unwrap())
        .expect("load_gltf");
    assert_eq!(scene.meshes.len(), 1);

    let document = loader
        .load_gltf_document(fixture("Box.glb").to_str().unwrap())
        .expect("load_gltf_document");
    assert_eq!(document.meshes[0].primitives[0].positions.len(), 24);

    let bytes = std::fs::read(fixture("Box.glb")).expect("read fixture");
    let from_bytes = loader.load_gltf_from_bytes(&bytes).expect("from bytes");
    assert_eq!(from_bytes.meshes.len(), 1);
}

// --- images (P2-A2) -------------------------------------------------------

#[test]
fn box_textured_image_decodes_to_rgba8() {
    let document = load("BoxTextured.glb");
    assert_eq!(document.images.len(), 1);

    let image = &document.images[0];
    assert_eq!(image.buffer_view, Some(3), "image lives in the BIN chunk");
    assert_eq!(image.mime_type.as_deref(), Some("image/png"));
    assert!(image.payload.is_some(), "payload resolved at parse time");

    let decoded = document.decode_image(0).expect("decode PNG");
    assert!(decoded.width > 0 && decoded.height > 0);
    assert_eq!(
        decoded.pixels.len(),
        (decoded.width * decoded.height * 4) as usize,
        "tightly packed RGBA8"
    );
    assert!(
        decoded.pixels.chunks_exact(4).all(|pixel| pixel[3] == 255),
        "the sample texture is opaque"
    );

    // The sample's UV grid is patterned, not a flat fill.
    let distinct: std::collections::HashSet<[u8; 4]> = decoded
        .pixels
        .chunks_exact(4)
        .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
        .collect();
    assert!(
        distinct.len() > 4,
        "expected a patterned texture, found {distinct:?}"
    );
}

#[test]
fn unknown_image_format_is_rejected() {
    let error = decode_image_bytes(b"BM\x00\x00 definitely not an image").unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(ref message) if message.contains("PNG, JPEG or KTX2")),
        "{error:?}"
    );
}

#[test]
fn jpeg_images_decode_to_rgba() {
    // Encode a known 4x2 RGB image in memory, then decode it back: this
    // covers the JPEG path without vendoring a lossy binary fixture.
    let (width, height) = (4u16, 2u16);
    let mut rgb = Vec::new();
    for y in 0..height {
        for x in 0..width {
            rgb.extend_from_slice(&[(x * 60) as u8, (y * 120) as u8, 200]);
        }
    }

    let mut encoded = Vec::new();
    {
        let encoder = jpeg_encoder::Encoder::new(&mut encoded, 100);
        encoder
            .encode(&rgb, width, height, jpeg_encoder::ColorType::Rgb)
            .expect("encode jpeg");
    }

    let decoded = decode_image_bytes(&encoded).expect("decode jpeg");
    assert_eq!(decoded.width, 4);
    assert_eq!(decoded.height, 2);
    assert_eq!(decoded.pixels.len(), 4 * 2 * 4, "RGBA8 output");
    assert!(
        decoded.pixels.chunks_exact(4).all(|pixel| pixel[3] == 255),
        "JPEG has no alpha; it is filled with 255"
    );
    // Lossy, but the horizontal red ramp must survive (pixel (3,0) vs (0,0)).
    let first = decoded.pixels[0];
    let last = decoded.pixels[3 * 4];
    assert!(last > first + 100, "red ramp lost: {first} -> {last}");
}

#[test]
fn image_without_payload_reports_a_clear_error() {
    let json = r#"{ "asset": { "version": "2.0" }, "images": [{ "name": "ghost" }] }"#;
    let document = parse_gltf(json.as_bytes(), None).expect("parse");
    assert_eq!(document.images.len(), 1);
    assert!(document.images[0].payload.is_none());

    let error = document.decode_image(0).unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(ref message) if message.contains("no payload")),
        "{error:?}"
    );
    assert!(matches!(
        document.decode_image(9),
        Err(LoadError::InvalidFormat(_))
    ));
}

// --- error handling -------------------------------------------------------

#[test]
fn missing_file_reports_file_not_found() {
    let error = parse_gltf_file(&fixture("does-not-exist.gltf")).unwrap_err();
    assert!(matches!(error, LoadError::FileNotFound(_)), "{error:?}");
}

#[test]
fn truncated_glb_is_rejected() {
    let bytes = std::fs::read(fixture("Box.glb")).expect("read fixture");
    let error = parse_gltf(&bytes[..20], None).unwrap_err();
    assert!(matches!(error, LoadError::InvalidFormat(_)), "{error:?}");
}

#[test]
fn external_buffer_without_base_directory_is_rejected() {
    let bytes = std::fs::read(fixture("Box.gltf")).expect("read fixture");
    let error = parse_gltf(&bytes, None).unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(_)),
        "must not silently load from CWD: {error:?}"
    );
}

#[test]
fn invalid_json_reports_a_parse_error() {
    let error = parse_gltf(b"{ not json", None).unwrap_err();
    assert!(matches!(error, LoadError::ParseError(_)), "{error:?}");
}

#[test]
fn missing_position_attribute_is_rejected() {
    let json = r#"{
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "NORMAL": 0 } }] }],
        "accessors": []
    }"#;
    let error = parse_gltf(json.as_bytes(), None).unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(ref message) if message.contains("POSITION")),
        "{error:?}"
    );
}

#[test]
fn unsupported_version_is_rejected() {
    let json = r#"{ "asset": { "version": "1.0" } }"#;
    let error = parse_gltf(json.as_bytes(), None).unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(ref message) if message.contains("2.")),
        "{error:?}"
    );
}

#[test]
fn accessor_out_of_range_is_reported() {
    let json = r#"{
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 7 } }] }],
        "accessors": []
    }"#;
    let error = parse_gltf(json.as_bytes(), None).unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(ref message) if message.contains("accessor 7")),
        "{error:?}"
    );
}

// --- EXT_meshopt_compression (P2-A8) ---------------------------------------

#[test]
fn meshopt_sphere_decodes_attributes_and_indices() {
    let document = load("MeshoptSphere.glb");
    assert!(
        document
            .extensions_used
            .iter()
            .any(|used| used == "EXT_meshopt_compression"),
        "{:?}",
        document.extensions_used
    );
    assert!(document
        .extensions_required
        .iter()
        .any(|used| used == "EXT_meshopt_compression"));

    assert_eq!(document.meshopt_buffer_views, 4, "3 attributes + indices");

    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.positions.len(), 17 * 9);
    assert_eq!(primitive.normals.len(), primitive.positions.len());
    assert_eq!(primitive.uvs.len(), primitive.positions.len());
    assert_eq!(primitive.indices.as_ref().unwrap().len(), 16 * 8 * 6);
    assert!(primitive
        .indices
        .as_ref()
        .unwrap()
        .iter()
        .all(|index| (*index as usize) < primitive.positions.len()));

    let (min, max) = bounds(&primitive.positions);
    for axis in 0..3 {
        assert!(min[axis] >= -0.51, "{min:?}");
        assert!(max[axis] <= 0.51, "{max:?}");
        assert!(max[axis] - min[axis] > 0.9, "{min:?}/{max:?}");
    }

    // Normals went through OCTAHEDRAL + normalized signed bytes; they must
    // come back as unit vectors, not raw integers.
    for normal in &primitive.normals {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        assert!((length - 1.0).abs() < 0.08, "normal length {length}");
    }
}

// --- KTX2 / Basis Universal (P2-A7) ----------------------------------------

#[test]
fn ktx2_basis_texture_transcodes_with_mip_chain() {
    let document = load("Ktx2Cube.glb");
    assert!(
        document
            .extensions_used
            .iter()
            .any(|used| used == "KHR_texture_basisu"),
        "{:?}",
        document.extensions_used
    );

    let image = &document.images[0];
    assert_eq!(image.mime_type.as_deref(), Some("image/ktx2"));
    let payload = image.payload.as_ref().expect("embedded KTX2 payload");
    assert!(payload.starts_with(&[0xAB, 0x4B, 0x54, 0x58]), "KTX2 magic");

    // KHR_texture_basisu overrides the core texture source.
    assert_eq!(document.textures[0].source, Some(0));
    assert_eq!(document.materials[0].base_color_texture, Some(0));

    let decoded = document.decode_image(0).expect("transcode");
    assert_eq!((decoded.width, decoded.height), (128, 128));
    assert_eq!(decoded.pixels.len(), 128 * 128 * 4);
    assert_eq!(decoded.level_count(), 8, "full mip chain");
    assert_eq!(decoded.mips.len(), 7);
    assert_eq!(decoded.mips[0].len(), 64 * 64 * 4);
    assert_eq!(decoded.mips[6].len(), 1 * 1 * 4);

    // The decoded checker must contain both authored colours somewhere.
    let has_warm = decoded
        .pixels
        .chunks_exact(4)
        .any(|pixel| pixel[0] > 150 && pixel[1] < 140);
    let has_cool = decoded
        .pixels
        .chunks_exact(4)
        .any(|pixel| pixel[2] > 140 && pixel[0] < 120);
    assert!(has_warm, "warm checker square survived ETC1S");
    assert!(has_cool, "cool checker square survived ETC1S");
    assert!(decoded.pixels.chunks_exact(4).all(|pixel| pixel[3] == 255));
}

#[test]
fn ktx2_requires_the_container_magic() {
    let wrong = decode_image_bytes(&[0xAB, 0x4B, 0x54, 0x58, 1, 2, 3, 4]).unwrap_err();
    assert!(
        matches!(wrong, LoadError::InvalidFormat(ref message) if message.contains("KTX")),
        "{wrong:?}"
    );

    let mut empty = [0u8; 64];
    empty[..12].copy_from_slice(&[
        0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
    ]);
    let bad = decode_image_bytes(&empty).unwrap_err();
    assert!(
        matches!(bad, LoadError::ParseError(ref message) if message.contains("ktx2")),
        "{bad:?}"
    );
}

// --- Draco compression (P2-A6) ---------------------------------------------

#[test]
fn draco_sphere_decodes_all_core_streams() {
    let document = load("DracoSphere.glb");
    assert!(
        document
            .extensions_used
            .iter()
            .any(|used| used == "KHR_draco_mesh_compression"),
        "{:?}",
        document.extensions_used
    );
    assert!(document
        .extensions_required
        .iter()
        .any(|used| used == "KHR_draco_mesh_compression"));

    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.mode, 4, "Draco only compresses triangles");
    assert!(
        primitive.positions.len() >= 325,
        "decoded {} points",
        primitive.positions.len()
    );
    assert_eq!(primitive.normals.len(), primitive.positions.len());
    assert_eq!(primitive.uvs.len(), primitive.positions.len());
    assert!(primitive.colors.is_empty());
    assert!(primitive.tangents.is_empty());
    assert!(primitive.morph_targets.is_empty());

    let indices = primitive.indices.as_ref().expect("decoded indices");
    assert_eq!(indices.len(), 24 * 12 * 6);
    assert!(indices
        .iter()
        .all(|index| (*index as usize) < primitive.positions.len()));
    assert_eq!(indices.len() % 3, 0);

    let (min, max) = bounds(&primitive.positions);
    for axis in 0..3 {
        assert!(min[axis] >= -0.51, "{min:?}");
        assert!(max[axis] <= 0.51, "{max:?}");
        assert!(
            max[axis] - min[axis] > 0.9,
            "sphere spans its diameter: {min:?}/{max:?}"
        );
    }

    // Quantised normals must stay unit length after decode.
    for normal in &primitive.normals {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        assert!((length - 1.0).abs() < 0.02, "normal length {length}");
    }
}

#[test]
fn draco_rejects_non_triangle_primitives() {
    let json = r#"{
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_draco_mesh_compression"],
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0 },
            "mode": 1,
            "extensions": {
                "KHR_draco_mesh_compression": { "bufferView": 0, "attributes": { "POSITION": 0 } }
            }
        }] }],
        "accessors": [{ "componentType": 5126, "count": 3, "type": "VEC3" }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 4 }],
        "buffers": [{ "byteLength": 4, "uri": "data:application/octet-stream;base64,AAAAAA==" }]
    }"#;
    let error = parse_gltf(json.as_bytes(), None).unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(ref message) if message.contains("TRIANGLES")),
        "{error:?}"
    );
}

// --- morph targets (P2-A5) -------------------------------------------------

#[test]
fn morph_bar_decodes_targets_and_weight_sources() {
    let document = load("MorphBar.glb");
    assert_eq!(document.meshes.len(), 1);
    assert_eq!(document.meshes[0].weights, vec![0.0, 0.0]);

    let primitive = &document.meshes[0].primitives[0];
    assert_eq!(primitive.positions.len(), 16, "4x4 grid");
    assert_eq!(primitive.morph_targets.len(), 2);

    let wave = &primitive.morph_targets[0];
    assert_eq!(wave.positions.len(), primitive.positions.len());
    assert_eq!(wave.normals.len(), primitive.positions.len());
    assert_eq!(wave.tangents.len(), primitive.positions.len());
    // The middle of the grid bulges towards +Z, the border stays flat.
    let middle = 1 * 4 + 1; // row 1, column 1
    assert!(
        wave.positions[middle][2] > 0.2,
        "{:?}",
        wave.positions[middle]
    );
    assert!(wave.positions[0][2].abs() < 1e-6);
    assert!(wave.normals[middle][2] < 0.0, "normal delta tilts inwards");

    let pinch = &primitive.morph_targets[1];
    assert_eq!(pinch.positions.len(), primitive.positions.len());
    assert!(pinch.normals.is_empty(), "target omits NORMAL");

    // Node weights override the mesh defaults; the second node inherits them.
    assert_eq!(document.nodes[0].weights.as_deref(), Some(&[0.35, 0.0][..]));
    assert!(document.nodes[1].weights.is_none());

    assert_eq!(document.animations[0].name, "Morph");
    let channel = &document.animations[0].channels[0];
    assert_eq!(channel.path, "weights");
    assert_eq!(channel.target_node, Some(0));
}

// --- material slots / vertex streams (glTF slot alignment) ----------------

#[test]
fn pbr_slots_decode_texture_infos_transforms_and_vertex_streams() {
    let document = load("pbr-slots.gltf");

    // Material texture references keep per-map texCoord + KHR_texture_transform
    // + normal scale / occlusion strength.
    let material = &document.materials[0];
    assert!(material.double_sided);
    let base = material.base_color_texture_info.as_ref().expect("base info");
    assert_eq!(base.index, 0);
    assert_eq!(base.tex_coord, 1);
    assert_eq!(base.offset, [0.05, 0.06]);
    assert_eq!(base.scale, [1.5, 2.5]);
    assert_eq!(base.rotation, 0.0);

    let mr = material
        .metallic_roughness_texture_info
        .as_ref()
        .expect("MR info");
    assert_eq!(mr.index, 1);
    assert_eq!(mr.tex_coord, 1);
    assert_eq!(mr.offset, [0.1, 0.2]);
    assert_eq!(mr.scale, [2.0, 3.0]);
    assert_eq!(mr.rotation, 0.5);

    let normal = material.normal_texture_info.as_ref().expect("normal info");
    assert_eq!(normal.index, 2);
    assert_eq!(normal.tex_coord, 1);
    assert_eq!(normal.rotation, -0.25);
    assert_eq!(material.normal_scale, 0.4);

    let occlusion = material.occlusion_texture_info.as_ref().expect("AO info");
    assert_eq!(occlusion.index, 3);
    assert_eq!(occlusion.offset, [0.3, 0.4]);
    assert_eq!(material.occlusion_strength, 0.35);

    let emissive = material.emissive_texture_info.as_ref().expect("emissive info");
    assert_eq!(emissive.index, 4);
    assert_eq!(emissive.tex_coord, 1);

    assert_eq!(document.materials[1].double_sided, false);
    assert_eq!(document.textures.len(), 5, "one slot per glTF texture");
    assert_eq!(document.samplers.len(), 3);

    // Primitive 0: TRIANGLE_STRIP + every optional vertex stream.
    let strip = &document.meshes[0].primitives[0];
    assert_eq!(strip.mode, 5);
    assert_eq!(strip.triangle_indices(), Some(vec![0, 1, 2, 2, 1, 3]));
    assert_eq!(strip.uvs1.len(), 4);
    assert_eq!(strip.uvs1[2], [0.5, 0.6]);
    assert_eq!(strip.colors.len(), 4);
    assert_eq!(strip.colors[0], [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(strip.tangents.len(), 4);
    assert_eq!(strip.tangents[1], [1.0, 0.0, 0.0, -1.0]);

    // JOINTS_0/1 are merged to the four strongest influences per vertex.
    assert_eq!(strip.joints[0], [4, 0, 0, 0]);
    assert!((strip.weights[0][0] - 0.9).abs() < 1e-6);
    assert!((strip.weights[0][1] - 0.5).abs() < 1e-6);
    assert!((strip.weights[0][2] - 0.2).abs() < 1e-6);
    assert_eq!(strip.joints[1], [1, 5, 0, 0]);
    assert!((strip.weights[1][0] - 0.6).abs() < 1e-6);
    assert!((strip.weights[1][1] - 0.55).abs() < 1e-6);
    assert!((strip.weights[1][2] - 0.1).abs() < 1e-6);

    // Primitive 1: TRIANGLE_FAN converted to a triangle list.
    let fan = &document.meshes[0].primitives[1];
    assert_eq!(fan.mode, 6);
    assert_eq!(fan.triangle_indices(), Some(vec![0, 2, 1]));

    // The flattened loader keeps the same converted topology and streams.
    let loader = GltfLoader::new();
    let scene = loader
        .load(
            fixture("pbr-slots.gltf").to_str().unwrap(),
            &LoadOptions::default(),
        )
        .expect("load pbr-slots.gltf");
    assert_eq!(scene.meshes.len(), 2, "one entry per primitive");
    assert_eq!(scene.meshes[0].indices, vec![0, 1, 2, 2, 1, 3]);
    assert_eq!(scene.meshes[0].uvs1.len(), 4);
    assert_eq!(scene.meshes[0].colors.len(), 4);
    assert_eq!(scene.meshes[0].tangents.len(), 4);
    assert_eq!(scene.meshes[1].indices, vec![0, 2, 1]);
}

#[test]
fn morph_weight_count_must_match_targets() {
    let json = r#"{
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "weights": [1.0] }],
        "meshes": [{
            "weights": [0.0, 0.0],
            "primitives": [{ "attributes": { "POSITION": 0 }, "targets": [{}, {}] }]
        }],
        "accessors": [{
            "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"
        }],
        "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
        "buffers": [{ "byteLength": 36, "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA" }]
    }"#;
    let error = parse_gltf(json.as_bytes(), None).unwrap_err();
    assert!(
        matches!(error, LoadError::InvalidFormat(ref message) if message.contains("morph targets")),
        "{error:?}"
    );
}
