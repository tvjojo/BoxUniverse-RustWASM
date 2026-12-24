//! Worker-side glTF preprocessing (P2-A10).
//!
//! Parsing a GLB, decoding Draco/meshopt buffers and transcoding PNG/JPEG/KTX2
//! images is the expensive part of `load_gltf`. This entry point does all of
//! it without a GL context and returns a bincode-serialized
//! [`GltfDocument`] with `decoded_images` filled in. The main thread only
//! deserializes and uploads, so long decodes stay off the UI thread.

use wasm_bindgen::prelude::*;

use boxengine_loader::GltfDocument;

/// Parse `bytes` and decode every embedded image, returning a serialized
/// document suitable for [`crate::BoxEngineWasm::load_gltf_prepared`].
#[wasm_bindgen]
pub fn preprocess_gltf(bytes: &[u8]) -> Result<Vec<u8>, JsValue> {
    preprocess(bytes).map_err(|error| JsValue::from_str(&error))
}

pub(crate) fn preprocess(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut document = boxengine_loader::GltfLoader::new()
        .load_document_from_bytes(bytes, None)
        .map_err(|error| error.to_string())?;

    let mut decoded_images = Vec::with_capacity(document.images.len());
    for (index, image) in document.images.iter().enumerate() {
        if image.payload.is_none() {
            decoded_images.push(None);
            continue;
        }
        let decoded = document
            .decode_image(index)
            .map_err(|error| format!("image `{index}`: {error}"))?;
        decoded_images.push(Some(decoded));
    }
    document.decoded_images = decoded_images;

    bincode::serialize(&document).map_err(|error| format!("serialize prepared glTF: {error}"))
}

/// Deserialize a document produced by [`preprocess`] (used by the main thread).
pub(crate) fn deserialize(bytes: &[u8]) -> Result<GltfDocument, String> {
    bincode::deserialize(bytes).map_err(|error| format!("deserialize prepared glTF: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("boxengine-loader")
            .join("tests")
            .join("fixtures")
            .join("gltf")
            .join(name);
        std::fs::read(path).expect("fixture")
    }

    #[test]
    fn preprocesses_ktx2_images_and_geometry() {
        let prepared = preprocess(&fixture("Ktx2Cube.glb")).expect("preprocess");
        let document = deserialize(&prepared).expect("deserialize");

        assert_eq!(document.meshes.len(), 1);
        assert_eq!(document.meshes[0].primitives[0].positions.len(), 24);
        assert_eq!(document.decoded_images.len(), 1);
        let image = document.decoded_images[0]
            .as_ref()
            .expect("KTX2 image decoded in the worker");
        assert_eq!((image.width, image.height), (128, 128));
        assert_eq!(image.level_count(), 8);
    }

    #[test]
    fn preprocesses_draco_and_meshopt_geometry() {
        for (name, vertices, indices) in [
            ("DracoSphere.glb", 325, 24 * 12 * 6),
            ("MeshoptSphere.glb", 17 * 9, 16 * 8 * 6),
        ] {
            let prepared = preprocess(&fixture(name)).expect(name);
            let document = deserialize(&prepared).expect(name);
            let primitive = &document.meshes[0].primitives[0];
            assert_eq!(primitive.positions.len(), vertices, "{name}");
            assert_eq!(primitive.indices.as_ref().unwrap().len(), indices, "{name}");
        }
    }

    #[test]
    fn rejects_malformed_input() {
        assert!(preprocess(b"not a glb").is_err());
        assert!(deserialize(b"garbage").is_err());
    }
}
