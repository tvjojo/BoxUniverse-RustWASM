//! BoxEngine `.boxscene` format v1 — schema, validation, canonical serialisation.
//!
//! The `.boxscene` document is a JSON value described in
//! `docs/plan/2027-ENGINE-PRODUCT-PLAN.md` §3.8 and `docs/BOXSCENE.md`. The same
//! contract is implemented twice — this Rust crate (used by the WASM runtime) and
//! `js/src/format/boxscene.ts` (used by the Node SDK and page generators). The two
//! implementations are kept in lock-step by the shared fixture corpus under
//! `testdata/boxscene/` (see `crates/boxengine-format/tests/test_boxscene.rs` and
//! `js/tests/boxscene.test.ts`).
//!
//! Validation contract:
//!   - invalid input produces structured errors (`code` + `path` + `message`);
//!   - unsupported-but-recognised fields warn instead of failing;
//!   - asset URLs must be safe relative paths (no traversal / schemes / escapes).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

pub const BOXSCENE_VERSION: &str = "1.0";

// Count / size ceilings. These are shared expectations rather than engine
// limits; the renderer clips to its own MAX_SCENE_LIGHTS in parallel.
pub const MAX_NODES: usize = 4096;
pub const MAX_LIGHTS: usize = 8;
pub const MAX_CAMERAS: usize = 8;
pub const MAX_ASSETS: usize = 256;
pub const MAX_ASSET_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB per file
pub const MAX_TOTAL_ASSET_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB per scene
pub const MAX_ID_LEN: usize = 64;
pub const MAX_URL_LEN: usize = 512;
pub const MAX_ASSET_URL_LEN: usize = 256;

/// `(code, path, message)` — one validation outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub code: String,
    pub path: String,
    pub message: String,
}

impl Issue {
    pub fn at(code: impl Into<String>, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            path: path.into(),
            message: message.into(),
        }
    }
}

/// Collection of errors (blocking) and warnings (non-blocking).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Validation {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl Validation {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn to_json(&self) -> String {
        serde_json::json!({
            "ok": self.is_ok(),
            "errors": self.errors,
            "warnings": self.warnings,
        })
        .to_string()
    }
}

// ---------------------------------------------------------------------------
// Typed model (camelCase, everything optional so a validated value always
// deserialises). Validation on the raw JSON happens first.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BoxScene {
    pub version: String,
    #[serde(skip_serializing_if = "Meta::is_empty")]
    pub meta: Meta,
    #[serde(skip_serializing_if = "EngineInfo::is_empty")]
    pub engine: EngineInfo,
    pub scene: Scene,
    #[serde(skip_serializing_if = "Assets::is_empty")]
    pub assets: Assets,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Meta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
}

impl Meta {
    pub fn is_empty(&self) -> bool {
        self.generator.is_none() && self.created.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EngineInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_version: Option<String>,
}

impl EngineInfo {
    pub fn is_empty(&self) -> bool {
        self.min_version.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Scene {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<Node>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<Light>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cameras: Vec<Camera>,
}

impl Scene {
    pub fn is_empty(&self) -> bool {
        self.background.is_none()
            && self.environment.is_none()
            && self.nodes.is_empty()
            && self.lights.is_empty()
            && self.cameras.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Node {
    pub id: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Transform::is_default")]
    pub transform: Transform,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry: Option<Geometry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// Per-object shadow casting (`castShadow`); `None` keeps the engine
    /// default (`true`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cast_shadow: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Transform {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        }
    }
}

impl Transform {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Geometry {
    pub kind: String,
    pub params: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Material {
    pub kind: String,
    pub color: String,
    pub opacity: f32,
    pub roughness: f32,
    pub metalness: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emissive: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shade: Option<String>,
    /// Alpha-test / cutout threshold (`alphaTest`, 0 = blended).
    #[serde(skip_serializing_if = "is_zero")]
    pub alpha_test: f32,
    /// Declared texture asset id (`map`); bound by `boxscene_load` once the
    /// asset has been uploaded under the same name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    /// Base-colour UV repeat (`uvRepeat`, default `[1, 1]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uv_repeat: Option<[f32; 2]>,
    /// Base-colour UV offset (`uvOffset`, default `[0, 0]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uv_offset: Option<[f32; 2]>,
    /// Base-colour UV rotation in radians (`uvRotation`, default `0`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uv_rotation: Option<f32>,
    /// Pivot for `uvRotation` (`uvCenter`, default `[0, 0]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uv_center: Option<[f32; 2]>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            kind: "standard".to_string(),
            color: "#ffffff".to_string(),
            opacity: 1.0,
            roughness: 0.8,
            metalness: 0.0,
            emissive: None,
            shade: None,
            alpha_test: 0.0,
            map: None,
            uv_repeat: None,
            uv_offset: None,
            uv_rotation: None,
            uv_center: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Light {
    pub id: String,
    pub r#type: String,
    pub color: String,
    pub intensity: f32,
    pub position: [f32; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    /// Requests the global shadow pass. v1 honours it globally for directional,
    /// point and spot lights (the renderer picks the nearest punctual caster).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cast_shadow: Option<bool>,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            id: String::new(),
            r#type: "directional".to_string(),
            color: "#ffffff".to_string(),
            intensity: 1.0,
            position: [0.0, 0.0, 0.0],
            direction: None,
            range: None,
            angle: None,
            cast_shadow: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Camera {
    pub id: String,
    pub r#type: String,
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    pub position: [f32; 3],
    pub target: [f32; 3],
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            id: String::new(),
            r#type: "perspective".to_string(),
            fov: 45.0,
            near: 0.1,
            far: 1000.0,
            position: [7.0, 6.0, 12.0],
            target: [0.0, 3.0, 0.0],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Assets {
    pub base_url: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<AssetFile>,
}

impl Assets {
    pub fn is_empty(&self) -> bool {
        self.base_url.is_empty() && self.files.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AssetFile {
    pub id: String,
    pub url: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

// ---------------------------------------------------------------------------
// Error / warning codes
// ---------------------------------------------------------------------------

pub mod codes {
    pub const INVALID_JSON: &str = "invalid_json";
    pub const INVALID_ROOT: &str = "invalid_root";
    pub const MISSING_VERSION: &str = "missing_version";
    pub const INVALID_VERSION: &str = "invalid_version";
    pub const UNSUPPORTED_VERSION: &str = "unsupported_version";
    pub const ENGINE_VERSION_UNSUPPORTED: &str = "engine_version_unsupported";
    pub const TOO_MANY_NODES: &str = "too_many_nodes";
    pub const TOO_MANY_LIGHTS: &str = "too_many_lights";
    pub const TOO_MANY_CAMERAS: &str = "too_many_cameras";
    pub const TOO_MANY_ASSETS: &str = "too_many_assets";
    pub const INVALID_ID: &str = "invalid_id";
    pub const DUPLICATE_ID: &str = "duplicate_id";
    pub const UNKNOWN_NODE_TYPE: &str = "unknown_node_type";
    pub const MISSING_GEOMETRY: &str = "missing_geometry";
    pub const GEOMETRY_NOT_ALLOWED: &str = "geometry_not_allowed";
    pub const UNSUPPORTED_GEOMETRY: &str = "unsupported_geometry";
    pub const INVALID_GEOMETRY_PARAMS: &str = "invalid_geometry_params";
    pub const INVALID_TRANSFORM: &str = "invalid_transform";
    pub const INVALID_VISIBLE: &str = "invalid_visible";
    pub const UNKNOWN_CHILD: &str = "unknown_child";
    pub const DUPLICATE_CHILD: &str = "duplicate_child";
    pub const CYCLIC_HIERARCHY: &str = "cyclic_hierarchy";
    pub const INVALID_COLOR: &str = "invalid_color";
    pub const INVALID_MATERIAL: &str = "invalid_material";
    pub const INVALID_LIGHT_TYPE: &str = "invalid_light_type";
    pub const INVALID_LIGHT: &str = "invalid_light";
    pub const INVALID_BACKGROUND: &str = "invalid_background";
    pub const INVALID_FIELD_TYPE: &str = "invalid_field_type";
    pub const INVALID_ASSET_URL: &str = "invalid_asset_url";
    pub const UNSAFE_ASSET_URL: &str = "unsafe_asset_url";
    pub const DUPLICATE_ASSET_ID: &str = "duplicate_asset_id";
    pub const UNSUPPORTED_ASSET_TYPE: &str = "unsupported_asset_type";
    pub const ASSET_TOO_LARGE: &str = "asset_too_large";
    pub const ASSETS_TOO_LARGE: &str = "assets_too_large";
    pub const INVALID_SHA256: &str = "invalid_sha256";
    pub const INVALID_TEXTURE: &str = "invalid_texture";
    pub const UNKNOWN_ASSET: &str = "unknown_asset";

    pub const UNKNOWN_FIELD: &str = "unknown_field";
    pub const SHADOW_FLAGS_IGNORED: &str = "shadow_flags_ignored";
    pub const ENVIRONMENT_UNSUPPORTED: &str = "environment_unsupported";
    pub const ASSET_SIZE_UNKNOWN: &str = "asset_size_unknown";
    pub const TORUS_GEOMETRY_APPROXIMATED: &str = "torus_geometry_approximated";
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// Parse + validate a JSON string. Returns the typed scene plus non-blocking
/// warnings, or a [`Validation`] whose `errors` explain exactly what failed.
pub fn parse(json: &str) -> Result<(BoxScene, Vec<Issue>), Validation> {
    let value: Value = match serde_json::from_str(json) {
        Ok(value) => value,
        Err(error) => {
            let mut out = Validation::default();
            out.errors.push(Issue::at(
                codes::INVALID_JSON,
                "$",
                format!("{error}"),
            ));
            return Err(out);
        }
    };
    parse_value(&value)
}

pub fn parse_value(value: &Value) -> Result<(BoxScene, Vec<Issue>), Validation> {
    let mut validation = validate(value);
    let warnings = std::mem::take(&mut validation.warnings);
    if !validation.is_ok() {
        return Err(validation);
    }
    match serde_json::from_value(value.clone()) {
        Ok(scene) => Ok((scene, warnings)),
        Err(error) => {
            let mut out = Validation::default();
            out.errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                "$",
                format!("validated value still fails to deserialise: {error}"),
            ));
            Err(out)
        }
    }
}

/// Validate a raw JSON string without deserialising it.
pub fn validate_str(json: &str) -> Validation {
    match serde_json::from_str::<Value>(json) {
        Ok(value) => validate(&value),
        Err(error) => {
            let mut out = Validation::default();
            out.errors.push(Issue::at(codes::INVALID_JSON, "$", format!("{error}")));
            out
        }
    }
}

/// Validate a parsed JSON value.
pub fn validate(value: &Value) -> Validation {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let root = match value.as_object() {
        Some(root) => root,
        None => {
            errors.push(Issue::at(
                codes::INVALID_ROOT,
                "$",
                "scene document must be a JSON object",
            ));
            return Validation { errors, warnings };
        }
    };

    unknown_keys(
        root,
        "$",
        &["version", "meta", "engine", "scene", "assets"],
        &mut warnings,
    );

    // version ---------------------------------------------------------------
    match root.get("version") {
        None => errors.push(Issue::at(
            codes::MISSING_VERSION,
            "$/version",
            "missing required field 'version'",
        )),
        Some(v) => match v.as_str() {
            Some(version) if version == BOXSCENE_VERSION => {}
            Some(version) => errors.push(Issue::at(
                codes::UNSUPPORTED_VERSION,
                "$/version",
                format!("unsupported version '{version}'; this build accepts '{BOXSCENE_VERSION}'"),
            )),
            None => errors.push(Issue::at(
                codes::INVALID_VERSION,
                "$/version",
                "'version' must be a string",
            )),
        },
    }

    validate_meta(root, &mut errors, &mut warnings);
    validate_engine(root, &mut errors, &mut warnings);
    validate_scene(root, &mut errors, &mut warnings);
    validate_assets(root, &mut errors, &mut warnings);
    validate_texture_references(root, &mut errors);

    // Global ID uniqueness + hierarchy (nodes / lights / cameras share the id space).
    if let Some(scene_obj) = root.get("scene").and_then(Value::as_object) {
        let empty = Value::Array(Vec::new());
        let nodes = scene_obj.get("nodes").unwrap_or(&empty);
        let lights = scene_obj.get("lights").unwrap_or(&empty);
        let cameras = scene_obj.get("cameras").unwrap_or(&empty);

        let mut seen: HashSet<String> = HashSet::new();
        for (value, scope) in [(nodes, "nodes"), (lights, "lights"), (cameras, "cameras")] {
            if let Some(items) = value.as_array() {
                for item in items {
                    if let Some(id) = item.get("id").and_then(Value::as_str) {
                        if !seen.insert(id.to_string()) {
                            errors.push(Issue::at(
                                codes::DUPLICATE_ID,
                                format!("$/scene/{scope}/{id}"),
                                format!("duplicate id '{id}' across nodes, lights or cameras"),
                            ));
                        }
                    }
                }
            }
        }

        // Child reference resolution + cycle detection (only when the shape is
        // sane enough to walk).
        let declared: HashSet<String> = nodes
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|n| n.get("id").and_then(Value::as_str))
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let mut graph: HashMap<String, Vec<String>> = HashMap::new();
        let mut ordered_names = Vec::new();
        if let Some(items) = nodes.as_array() {
            for node in items {
                let name = node
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                ordered_names.push(name.clone());
                let children = node
                    .get("children")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(String::from)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                graph.insert(name, children);
            }
        }
        validate_hierarchy(&ordered_names, &graph, &declared, &mut errors);
    }

    Validation { errors, warnings }
}

// ---------------------------------------------------------------------------
// Section validators
// ---------------------------------------------------------------------------

fn validate_meta(root: &Map<String, Value>, errors: &mut Vec<Issue>, warnings: &mut Vec<Issue>) {
    let Some(meta) = root.get("meta") else { return };
    let Some(meta) = meta.as_object() else {
        errors.push(Issue::at(codes::INVALID_FIELD_TYPE, "$/meta", "'meta' must be an object"));
        return;
    };
    unknown_keys(meta, "$/meta", &["generator", "created"], warnings);
    for key in ["generator", "created"] {
        if let Some(v) = meta.get(key) {
            if !v.is_string() {
                errors.push(Issue::at(
                    codes::INVALID_FIELD_TYPE,
                    format!("$/meta/{key}"),
                    format!("'meta.{key}' must be a string"),
                ));
            }
        }
    }
}

fn validate_engine(root: &Map<String, Value>, errors: &mut Vec<Issue>, warnings: &mut Vec<Issue>) {
    let Some(engine) = root.get("engine") else { return };
    let Some(engine) = engine.as_object() else {
        errors.push(Issue::at(codes::INVALID_FIELD_TYPE, "$/engine", "'engine' must be an object"));
        return;
    };
    unknown_keys(engine, "$/engine", &["minVersion"], warnings);
    if let Some(min_version) = engine.get("minVersion") {
        match min_version.as_str() {
            None => errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                "$/engine/minVersion",
                "'engine.minVersion' must be a string like \"1.0\"",
            )),
            Some(version) if version == BOXSCENE_VERSION => {}
            Some(version) if version.starts_with("1.") => {
                // Same major, later minor: warn (the doc may still be readable).
                if version != BOXSCENE_VERSION {
                    warnings.push(Issue::at(
                        codes::ENGINE_VERSION_UNSUPPORTED,
                        "$/engine/minVersion",
                        format!(
                            "scene requests engine >= {version}, this build is {BOXSCENE_VERSION}; some fields may not be honoured"
                        ),
                    ));
                }
            }
            Some(version) => errors.push(Issue::at(
                codes::ENGINE_VERSION_UNSUPPORTED,
                "$/engine/minVersion",
                format!(
                    "scene requires engine >= {version}; this build only supports {BOXSCENE_VERSION}"
                ),
            )),
        }
    }
}

fn validate_scene(root: &Map<String, Value>, errors: &mut Vec<Issue>, warnings: &mut Vec<Issue>) {
    let scene = match root.get("scene") {
        None => {
            errors.push(Issue::at(codes::INVALID_ROOT, "$/scene", "missing required field 'scene'"));
            return;
        }
        Some(s) => match s.as_object() {
            Some(o) => o,
            None => {
                errors.push(Issue::at(
                    codes::INVALID_FIELD_TYPE,
                    "$/scene",
                    "'scene' must be an object",
                ));
                return;
            }
        },
    };
    unknown_keys(
        scene,
        "$/scene",
        &["background", "environment", "nodes", "lights", "cameras"],
        warnings,
    );

    if let Some(background) = scene.get("background") {
        match background.as_str() {
            Some(hex) if parse_hex(hex).is_some() => {}
            Some(hex) => errors.push(Issue::at(
                codes::INVALID_BACKGROUND,
                "$/scene/background",
                format!("invalid background colour '{hex}'; expected #rgb or #rrggbb"),
            )),
            None => errors.push(Issue::at(
                codes::INVALID_BACKGROUND,
                "$/scene/background",
                "'scene.background' must be a hex colour string",
            )),
        }
    }

    if let Some(environment) = scene.get("environment") {
        match environment.as_str() {
            None => errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                "$/scene/environment",
                "'scene.environment' must be a string",
            )),
            Some(url) => {
                if let Some(code) = unsafe_asset_url(url) {
                    errors.push(Issue::at(
                        code,
                        "$/scene/environment",
                        format!("unsafe environment url '{url}'"),
                    ));
                } else {
                    warnings.push(Issue::at(
                        codes::ENVIRONMENT_UNSUPPORTED,
                        "$/scene/environment",
                        format!(
                            "environment '{url}' is declared but HDR environment maps are not rendered in v1"
                        ),
                    ));
                }
            }
        }
    }

    validate_nodes(scene, errors, warnings);
    validate_lights(scene, errors, warnings);
    validate_cameras(scene, errors, warnings);
}

fn validate_nodes(scene: &Map<String, Value>, errors: &mut Vec<Issue>, warnings: &mut Vec<Issue>) {
    let Some(nodes) = scene.get("nodes") else { return };
    let Some(nodes) = nodes.as_array() else {
        errors.push(Issue::at(codes::INVALID_FIELD_TYPE, "$/scene/nodes", "'scene.nodes' must be an array"));
        return;
    };
    if nodes.len() > MAX_NODES {
        errors.push(Issue::at(
            codes::TOO_MANY_NODES,
            "$/scene/nodes",
            format!("scene declares {} nodes, limit is {MAX_NODES}", nodes.len()),
        ));
    }

    for node in nodes {
        let path = "$/scene/nodes";
        let Some(node_obj) = node.as_object() else {
            errors.push(Issue::at(codes::INVALID_FIELD_TYPE, path, "each node must be an object"));
            continue;
        };
        let id = match node_obj.get("id") {
            None => {
                errors.push(Issue::at(
                    codes::INVALID_ID,
                    format!("{path}/node"),
                    "node is missing required field 'id'",
                ));
                continue;
            }
            Some(v) => v.as_str(),
        };
        let Some(id) = id else {
            errors.push(Issue::at(codes::INVALID_ID, format!("{path}/id"), "'id' must be a string"));
            continue;
        };
        let node_path = format!("{path}/{id}");
        if let Some(code) = invalid_id(id) {
            errors.push(Issue::at(
                code,
                format!("{node_path}/id"),
                format!("invalid id '{id}'"),
            ));
            continue;
        }
        unknown_keys(
            node_obj,
            &node_path,
            &[
                "id",
                "type",
                "transform",
                "children",
                "geometry",
                "material",
                "visible",
                "castShadow",
                "receiveShadow",
            ],
            warnings,
        );

        let node_type = node_obj.get("type").and_then(Value::as_str).unwrap_or("");
        if !matches!(node_type, "Group" | "Mesh") {
            errors.push(Issue::at(
                codes::UNKNOWN_NODE_TYPE,
                format!("{node_path}/type"),
                format!("unknown node type '{node_type}'; expected 'Group' or 'Mesh'"),
            ));
        }

        // castShadow is honoured per object (engine default true); receiveShadow
        // still has no per-object receiver flag in v1.
        for key in ["castShadow", "receiveShadow"] {
            if let Some(value) = node_obj.get(key) {
                if !value.is_boolean() {
                    errors.push(Issue::at(
                        codes::INVALID_FIELD_TYPE,
                        format!("{node_path}/{key}"),
                        format!("'node.{key}' must be a boolean"),
                    ));
                }
            }
        }
        if node_obj.contains_key("receiveShadow") {
            warnings.push(Issue::at(
                codes::SHADOW_FLAGS_IGNORED,
                format!("{node_path}/receiveShadow"),
                "'node.receiveShadow' accepted but ignored in v1 (shadow maps are light-level)",
            ));
        }

        validate_transform(node_obj.get("transform"), &node_path, errors, warnings);

        match node_obj.get("visible") {
            None => {}
            Some(v) if v.is_boolean() => {}
            Some(_) => errors.push(Issue::at(
                codes::INVALID_VISIBLE,
                format!("{node_path}/visible"),
                "'node.visible' must be a boolean",
            )),
        }

        let has_geometry = node_obj.contains_key("geometry");
        match node_type {
            "Group" => {
                if has_geometry {
                    errors.push(Issue::at(
                        codes::GEOMETRY_NOT_ALLOWED,
                        format!("{node_path}/geometry"),
                        "a Group node cannot carry geometry",
                    ));
                }
            }
            "Mesh" => {
                if !has_geometry {
                    errors.push(Issue::at(
                        codes::MISSING_GEOMETRY,
                        format!("{node_path}/geometry"),
                        "a Mesh node requires 'geometry'",
                    ));
                } else {
                    validate_geometry(node_obj.get("geometry"), &node_path, errors, warnings);
                }
                if let Some(material) = node_obj.get("material") {
                    validate_material(material, &node_path, errors, warnings);
                }
            }
            _ => {}
        }

        // children
        if let Some(children) = node_obj.get("children") {
            let Some(children) = children.as_array() else {
                errors.push(Issue::at(
                    codes::INVALID_FIELD_TYPE,
                    format!("{node_path}/children"),
                    "'node.children' must be an array of ids",
                ));
                continue;
            };
            let mut seen: HashSet<&str> = HashSet::new();
            for child in children {
                let Some(child) = child.as_str() else {
                    errors.push(Issue::at(
                        codes::INVALID_FIELD_TYPE,
                        format!("{node_path}/children"),
                        "child references must be strings",
                    ));
                    continue;
                };
                if !seen.insert(child) {
                    errors.push(Issue::at(
                        codes::DUPLICATE_CHILD,
                        format!("{node_path}/children/{child}"),
                        format!("duplicate child '{child}'"),
                    ));
                }
            }
        }
    }
}

fn validate_transform(
    transform: Option<&Value>,
    node_path: &str,
    errors: &mut Vec<Issue>,
    warnings: &mut Vec<Issue>,
) {
    let Some(transform) = transform else { return };
    let Some(transform) = transform.as_object() else {
        errors.push(Issue::at(
            codes::INVALID_TRANSFORM,
            format!("{node_path}/transform"),
            "'transform' must be an object",
        ));
        return;
    };
    unknown_keys(
        transform,
        &format!("{node_path}/transform"),
        &["position", "rotation", "scale"],
        warnings,
    );
    for key in ["position", "rotation"] {
        check_vec3(transform, key, &format!("{node_path}/transform/{key}"), errors);
    }
    if let Some(scale) = transform.get("scale") {
        match vec3_finite(Some(scale)) {
            Ok(Some([x, y, z])) => {
                let path = format!("{node_path}/transform/scale");
                for (name, value) in [("x", x), ("y", y), ("z", z)] {
                    if value.abs() < 1.0e-4 {
                        errors.push(Issue::at(
                            codes::INVALID_TRANSFORM,
                            format!("{path}/{name}"),
                            format!("scale.{name} must be non-zero (got {value})"),
                        ));
                    }
                    if !value.is_finite() || value.abs() > 1.0e6 {
                        errors.push(Issue::at(
                            codes::INVALID_TRANSFORM,
                            format!("{path}/{name}"),
                            format!("scale.{name} must be a finite number with |v| <= 1e6"),
                        ));
                    }
                }
            }
            Err(_) => errors.push(Issue::at(
                codes::INVALID_TRANSFORM,
                format!("{node_path}/transform/scale"),
                "'scale' must be an array of 3 finite numbers",
            )),
            Ok(None) => errors.push(Issue::at(
                codes::INVALID_TRANSFORM,
                format!("{node_path}/transform/scale"),
                "'scale' must be an array of 3 numbers",
            )),
        }
    }
}

fn validate_geometry(
    geometry: Option<&Value>,
    node_path: &str,
    errors: &mut Vec<Issue>,
    warnings: &mut Vec<Issue>,
) {
    let Some(geometry) = geometry else { return };
    let Some(geometry) = geometry.as_object() else {
        errors.push(Issue::at(
            codes::INVALID_FIELD_TYPE,
            format!("{node_path}/geometry"),
            "'geometry' must be an object",
        ));
        return;
    };
    unknown_keys(
        geometry,
        &format!("{node_path}/geometry"),
        &["kind", "params"],
        warnings,
    );
    let kind = geometry.get("kind").and_then(Value::as_str).unwrap_or("");
    let kind_path = format!("{node_path}/geometry/kind");
    let expected_len: Option<usize> = match kind {
        "box" => Some(3),
        "sphere" => Some(1),
        "plane" => Some(2),
        "cylinder" => Some(2),
        "cone" => Some(2),
        "capsule" => Some(2),
        "torus" => {
            errors.push(Issue::at(
                codes::UNSUPPORTED_GEOMETRY,
                kind_path,
                "geometry 'torus' is not part of .boxscene v1 (use the JS create_mesh API)",
            ));
            None
        }
        _ => {
            errors.push(Issue::at(
                codes::UNSUPPORTED_GEOMETRY,
                kind_path,
                format!("unsupported geometry kind '{kind}'"),
            ));
            None
        }
    };
    let Some(expected_len) = expected_len else { return };

    let params = match geometry.get("params") {
        None => {
            errors.push(Issue::at(
                codes::INVALID_GEOMETRY_PARAMS,
                format!("{node_path}/geometry/params"),
                format!("geometry '{kind}' requires {} param(s)", expected_len),
            ));
            return;
        }
        Some(params) => params,
    };
    let Some(params) = params.as_array() else {
        errors.push(Issue::at(
            codes::INVALID_GEOMETRY_PARAMS,
            format!("{node_path}/geometry/params"),
            "'geometry.params' must be an array of numbers",
        ));
        return;
    };
    if params.len() != expected_len {
        errors.push(Issue::at(
            codes::INVALID_GEOMETRY_PARAMS,
            format!("{node_path}/geometry/params"),
            format!("geometry '{kind}' expects {expected_len} param(s), got {}", params.len()),
        ));
        return;
    }
    let mut values: Vec<f32> = Vec::with_capacity(expected_len);
    for (i, param) in params.iter().enumerate() {
        match param.as_f64().filter(|f| f.is_finite()) {
            None => {
                errors.push(Issue::at(
                    codes::INVALID_GEOMETRY_PARAMS,
                    format!("{node_path}/geometry/params/{i}"),
                    "geometry params must be finite numbers",
                ));
                return;
            }
            Some(v) => values.push(v as f32),
        }
    }
    if values.iter().any(|v| *v <= 0.0) {
        errors.push(Issue::at(
            codes::INVALID_GEOMETRY_PARAMS,
            format!("{node_path}/geometry/params"),
            format!("geometry '{kind}' params must all be positive"),
        ));
        return;
    }
    // capsule: total height must be at least the diameter.
    if kind == "capsule" && values[1] < values[0] * 2.0 {
        errors.push(Issue::at(
            codes::INVALID_GEOMETRY_PARAMS,
            format!("{node_path}/geometry/params"),
            format!(
                "capsule height {} must be >= 2 * radius {}",
                values[1], values[0]
            ),
        ));
    }
}

fn validate_material(
    material: &Value,
    node_path: &str,
    errors: &mut Vec<Issue>,
    warnings: &mut Vec<Issue>,
) {
    let Some(material) = material.as_object() else {
        errors.push(Issue::at(
            codes::INVALID_MATERIAL,
            format!("{node_path}/material"),
            "'material' must be an object",
        ));
        return;
    };
    unknown_keys(
        material,
        &format!("{node_path}/material"),
        &[
            "kind",
            "color",
            "opacity",
            "roughness",
            "metalness",
            "emissive",
            "shade",
            "alphaTest",
            "map",
            "uvRepeat",
            "uvOffset",
            "uvRotation",
            "uvCenter",
        ],
        warnings,
    );
    if let Some(kind) = material.get("kind") {
        if let Some(kind) = kind.as_str() {
            if !matches!(kind, "basic" | "lambert" | "phong" | "standard") {
                errors.push(Issue::at(
                    codes::INVALID_MATERIAL,
                    format!("{node_path}/material/kind"),
                    format!("unsupported material kind '{kind}'"),
                ));
            }
        } else {
            errors.push(Issue::at(
                codes::INVALID_MATERIAL,
                format!("{node_path}/material/kind"),
                "'material.kind' must be a string",
            ));
        }
    }
    if let Some(color) = material.get("color") {
        match color.as_str() {
            Some(hex) if parse_hex(hex).is_some() => {}
            Some(hex) => errors.push(Issue::at(
                codes::INVALID_COLOR,
                format!("{node_path}/material/color"),
                format!("invalid colour '{hex}'; expected #rgb or #rrggbb"),
            )),
            None => errors.push(Issue::at(
                codes::INVALID_COLOR,
                format!("{node_path}/material/color"),
                "'material.color' must be a hex colour string",
            )),
        }
    }
    for (key, max) in [
        ("opacity", 1.0_f64),
        ("roughness", 1.0),
        ("metalness", 1.0),
        ("alphaTest", 1.0),
    ] {
        if let Some(v) = material.get(key) {
            match v.as_f64().filter(|f| f.is_finite()) {
                Some(value) if (0.0..=max).contains(&value) => {}
                _ => errors.push(Issue::at(
                    codes::INVALID_MATERIAL,
                    format!("{node_path}/material/{key}"),
                    format!("'material.{key}' must be a finite number in 0..={max}"),
                )),
            }
        }
    }
    if let Some(emissive) = material.get("emissive") {
        match emissive.as_str() {
            Some(hex) if parse_hex(hex).is_some() => {}
            Some(hex) => errors.push(Issue::at(
                codes::INVALID_COLOR,
                format!("{node_path}/material/emissive"),
                format!("invalid emissive colour '{hex}'"),
            )),
            None => errors.push(Issue::at(
                codes::INVALID_COLOR,
                format!("{node_path}/material/emissive"),
                "'material.emissive' must be a hex colour string",
            )),
        }
    }
    if let Some(map) = material.get("map") {
        match map.as_str() {
            Some(id) if invalid_id(id).is_none() => {}
            Some(id) => errors.push(Issue::at(
                codes::INVALID_TEXTURE,
                format!("{node_path}/material/map"),
                format!("invalid texture asset id '{id}'"),
            )),
            None => errors.push(Issue::at(
                codes::INVALID_TEXTURE,
                format!("{node_path}/material/map"),
                "'material.map' must be an asset id string",
            )),
        }
    }
    for key in ["uvRepeat", "uvOffset", "uvCenter"] {
        if let Some(value) = material.get(key) {
            let ok = value
                .as_array()
                .is_some_and(|a| a.len() == 2 && a.iter().all(|v| v.as_f64().is_some_and(f64::is_finite)));
            if !ok {
                errors.push(Issue::at(
                    codes::INVALID_TEXTURE,
                    format!("{node_path}/material/{key}"),
                    format!("'material.{key}' must be an array of 2 finite numbers"),
                ));
            }
        }
    }
    if let Some(value) = material.get("uvRotation") {
        if !value.as_f64().is_some_and(f64::is_finite) {
            errors.push(Issue::at(
                codes::INVALID_TEXTURE,
                format!("{node_path}/material/uvRotation"),
                "'material.uvRotation' must be a finite number (radians)",
            ));
        }
    }
}

/// Resolve `material.map` references against the declared asset manifest.
///
/// Runs after `validate_assets` so dangling ids and non-raster assets are
/// reported once, with the same codes on every end.
fn validate_texture_references(root: &Map<String, Value>, errors: &mut Vec<Issue>) {
    let Some(files) = root
        .get("assets")
        .and_then(|a| a.get("files"))
        .and_then(Value::as_array)
    else {
        // Still report dangling maps when no asset manifest exists.
        let nodes = root
            .get("scene")
            .and_then(|s| s.get("nodes"))
            .and_then(Value::as_array);
        if let Some(nodes) = nodes {
            for node in nodes {
                let Some(node_obj) = node.as_object() else { continue };
                let Some(map) = node_obj
                    .get("material")
                    .and_then(|m| m.get("map"))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                if invalid_id(map).is_some() {
                    continue;
                }
                let id = node_obj.get("id").and_then(Value::as_str).unwrap_or("?");
                errors.push(Issue::at(
                    codes::UNKNOWN_ASSET,
                    format!("$/scene/nodes/{id}/material/map"),
                    format!("texture asset '{map}' is not declared in assets.files"),
                ));
            }
        }
        return;
    };
    let mut types: HashMap<&str, &str> = HashMap::new();
    for file in files {
        if let Some(obj) = file.as_object() {
            if let (Some(id), Some(ty)) = (
                obj.get("id").and_then(Value::as_str),
                obj.get("type").and_then(Value::as_str),
            ) {
                if invalid_id(id).is_none() {
                    types.insert(id, ty);
                }
            }
        }
    }
    let Some(nodes) = root
        .get("scene")
        .and_then(|s| s.get("nodes"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for node in nodes {
        let Some(node_obj) = node.as_object() else { continue };
        let Some(map) = node_obj
            .get("material")
            .and_then(|m| m.get("map"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        if invalid_id(map).is_some() {
            continue;
        }
        let id = node_obj.get("id").and_then(Value::as_str).unwrap_or("?");
        let path = format!("$/scene/nodes/{id}/material/map");
        match types.get(map) {
            None => errors.push(Issue::at(
                codes::UNKNOWN_ASSET,
                path,
                format!("texture asset '{map}' is not declared in assets.files"),
            )),
            Some(ty) if !matches!(*ty, "png" | "jpg" | "jpeg") => errors.push(Issue::at(
                codes::INVALID_TEXTURE,
                path,
                format!("asset '{map}' has type '{ty}'; material.map requires png, jpg or jpeg"),
            )),
            Some(_) => {}
        }
    }
}

fn validate_lights(scene: &Map<String, Value>, errors: &mut Vec<Issue>, warnings: &mut Vec<Issue>) {
    let Some(lights) = scene.get("lights") else { return };
    let Some(lights) = lights.as_array() else {
        errors.push(Issue::at(
            codes::INVALID_LIGHT,
            "$/scene/lights",
            "'scene.lights' must be an array",
        ));
        return;
    };
    if lights.len() > MAX_LIGHTS {
        errors.push(Issue::at(
            codes::TOO_MANY_LIGHTS,
            "$/scene/lights",
            format!("scene declares {} lights, limit is {MAX_LIGHTS}", lights.len()),
        ));
    }
    for light in lights {
        let Some(light_obj) = light.as_object() else {
            errors.push(Issue::at(codes::INVALID_LIGHT, "$/scene/lights", "each light must be an object"));
            continue;
        };
        let id = match light_obj.get("id").and_then(Value::as_str) {
            None => {
                errors.push(Issue::at(codes::INVALID_ID, "$/scene/lights/id", "light is missing 'id'"));
                continue;
            }
            Some(id) => id,
        };
        let path = format!("$/scene/lights/{id}");
        if let Some(code) = invalid_id(id) {
            errors.push(Issue::at(code, format!("{path}/id"), format!("invalid id '{id}'")));
            continue;
        }
        unknown_keys(
            light_obj,
            &path,
            &[
                "id",
                "type",
                "color",
                "intensity",
                "position",
                "direction",
                "range",
                "angle",
                "castShadow",
            ],
            warnings,
        );
        let light_type = light_obj.get("type").and_then(Value::as_str).unwrap_or("");
        if !matches!(light_type, "directional" | "point" | "spot" | "hemisphere") {
            errors.push(Issue::at(
                codes::INVALID_LIGHT_TYPE,
                format!("{path}/type"),
                format!("unknown light type '{light_type}'"),
            ));
        }
        if let Some(color) = light_obj.get("color") {
            if !color.as_str().is_some_and(parse_hex_opt) {
                errors.push(Issue::at(
                    codes::INVALID_COLOR,
                    format!("{path}/color"),
                    "light colour must be a #rgb or #rrggbb hex string",
                ));
            }
        }
        if let Some(intensity) = light_obj.get("intensity") {
            if !intensity.as_f64().is_some_and(|f| f.is_finite() && f >= 0.0 && f <= 1.0e6) {
                errors.push(Issue::at(
                    codes::INVALID_LIGHT,
                    format!("{path}/intensity"),
                    "'light.intensity' must be a finite number in 0..1e6",
                ));
            }
        }
        check_vec3(light_obj, "position", &format!("{path}/position"), errors);
        if let Some(direction) = light_obj.get("direction") {
            match vec3_nonzero(direction) {
                Ok(Some(_)) => {}
                _ => errors.push(Issue::at(
                    codes::INVALID_LIGHT,
                    format!("{path}/direction"),
                    "'light.direction' must be a non-zero array of 3 numbers",
                )),
            }
        }
        if let Some(range) = light_obj.get("range") {
            if !range.as_f64().is_some_and(|f| f.is_finite() && f >= 0.0 && f <= 1.0e7) {
                errors.push(Issue::at(
                    codes::INVALID_LIGHT,
                    format!("{path}/range"),
                    "'light.range' must be a finite number in 0..1e7",
                ));
            }
        }
        if let Some(angle) = light_obj.get("angle") {
            if !angle.as_f64().is_some_and(|f| f.is_finite() && f > 0.0 && f < 180.0) {
                errors.push(Issue::at(
                    codes::INVALID_LIGHT,
                    format!("{path}/angle"),
                    "'light.angle' must be a finite number in (0, 180) degrees",
                ));
            }
        }
    }
}

fn validate_cameras(scene: &Map<String, Value>, errors: &mut Vec<Issue>, warnings: &mut Vec<Issue>) {
    let Some(cameras) = scene.get("cameras") else { return };
    let Some(cameras) = cameras.as_array() else {
        errors.push(Issue::at(
            codes::INVALID_FIELD_TYPE,
            "$/scene/cameras",
            "'scene.cameras' must be an array",
        ));
        return;
    };
    if cameras.len() > MAX_CAMERAS {
        errors.push(Issue::at(
            codes::TOO_MANY_CAMERAS,
            "$/scene/cameras",
            format!("scene declares {} cameras, limit is {MAX_CAMERAS}", cameras.len()),
        ));
    }
    for camera in cameras {
        let Some(camera_obj) = camera.as_object() else {
            errors.push(Issue::at(codes::INVALID_FIELD_TYPE, "$/scene/cameras", "each camera must be an object"));
            continue;
        };
        let id = match camera_obj.get("id").and_then(Value::as_str) {
            None => {
                errors.push(Issue::at(codes::INVALID_ID, "$/scene/cameras/id", "camera is missing 'id'"));
                continue;
            }
            Some(id) => id,
        };
        let path = format!("$/scene/cameras/{id}");
        if let Some(code) = invalid_id(id) {
            errors.push(Issue::at(code, format!("{path}/id"), format!("invalid id '{id}'")));
            continue;
        }
        unknown_keys(
            camera_obj,
            &path,
            &["id", "type", "fov", "near", "far", "position", "target"],
            warnings,
        );
        let cam_type = camera_obj.get("type").and_then(Value::as_str).unwrap_or("");
        if cam_type != "perspective" {
            errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                format!("{path}/type"),
                format!("camera type '{cam_type}' not supported; expected 'perspective'"),
            ));
        }
        if let Some(fov) = camera_obj.get("fov") {
            if !fov.as_f64().is_some_and(|f| f.is_finite() && f > 0.0 && f < 180.0) {
                errors.push(Issue::at(
                    codes::INVALID_FIELD_TYPE,
                    format!("{path}/fov"),
                    "'camera.fov' must be a finite number in (0, 180) degrees",
                ));
            }
        }
        for key in ["near", "far"] {
            if let Some(v) = camera_obj.get(key) {
                if !v.as_f64().is_some_and(|f| f.is_finite() && f > 0.0) {
                    errors.push(Issue::at(
                        codes::INVALID_FIELD_TYPE,
                        format!("{path}/{key}"),
                        format!("'camera.{key}' must be a finite positive number"),
                    ));
                }
            }
        }
        if camera_obj.get("near").and_then(Value::as_f64).is_some_and(|n| {
            camera_obj
                .get("far")
                .and_then(Value::as_f64)
                .is_some_and(|f| f.is_finite() && n.is_finite() && f <= n)
        }) {
            errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                format!("{path}/near"),
                "'camera.far' must be greater than 'near'",
            ));
        }
        check_vec3(camera_obj, "position", &format!("{path}/position"), errors);
        check_vec3(camera_obj, "target", &format!("{path}/target"), errors);
        for key in ["position", "target"] {
            if !camera_obj.contains_key(key) {
                errors.push(Issue::at(
                    codes::INVALID_FIELD_TYPE,
                    format!("{path}/{key}"),
                    format!("'camera.{key}' is required"),
                ));
            }
        }
        let eye = camera_obj.get("position").and_then(|v| vec3_finite(Some(v)).ok().flatten());
        let target = camera_obj.get("target").and_then(|v| vec3_finite(Some(v)).ok().flatten());
        let close = match (eye, target) {
            (Some(eye), Some(target)) => {
                let d2 = (eye[0] - target[0]).powi(2)
                    + (eye[1] - target[1]).powi(2)
                    + (eye[2] - target[2]).powi(2);
                d2 < 1.0e-8
            }
            _ => false,
        };
        if close {
            errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                format!("{path}/position"),
                "camera position and target must differ",
            ));
        }
    }
}

fn validate_assets(root: &Map<String, Value>, errors: &mut Vec<Issue>, warnings: &mut Vec<Issue>) {
    let Some(assets) = root.get("assets") else { return };
    let Some(assets) = assets.as_object() else {
        errors.push(Issue::at(
            codes::INVALID_FIELD_TYPE,
            "$/assets",
            "'assets' must be an object",
        ));
        return;
    };
    unknown_keys(assets, "$/assets", &["baseUrl", "files"], warnings);
    if let Some(base_url) = assets.get("baseUrl") {
        match base_url.as_str() {
            None => errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                "$/assets/baseUrl",
                "'assets.baseUrl' must be a string",
            )),
            Some(url) => {
                if let Some(code) = unsafe_base_url(url) {
                    errors.push(Issue::at(
                        code,
                        "$/assets/baseUrl",
                        format!("unsafe baseUrl '{url}'"),
                    ));
                }
            }
        }
    }
    let Some(files) = assets.get("files") else { return };
    let Some(files) = files.as_array() else {
        errors.push(Issue::at(
            codes::INVALID_FIELD_TYPE,
            "$/assets/files",
            "'assets.files' must be an array",
        ));
        return;
    };
    if files.len() > MAX_ASSETS {
        errors.push(Issue::at(
            codes::TOO_MANY_ASSETS,
            "$/assets/files",
            format!("scene declares {} assets, limit is {MAX_ASSETS}", files.len()),
        ));
    }
    let mut total: u64 = 0;
    let mut ids: HashSet<String> = HashSet::new();
    for file in files {
        let Some(file_obj) = file.as_object() else {
            errors.push(Issue::at(
                codes::INVALID_FIELD_TYPE,
                "$/assets/files",
                "each asset must be an object",
            ));
            continue;
        };
        let id = file_obj.get("id").and_then(Value::as_str).unwrap_or_default();
        let path = format!("$/assets/files/{id}");
        unknown_keys(file_obj, &path, &["id", "url", "type", "bytes", "sha256"], warnings);
        if let Some(code) = invalid_id(id) {
            errors.push(Issue::at(code, format!("{path}/id"), format!("invalid asset id '{id}'")));
        } else if !ids.insert(id.to_string()) {
            errors.push(Issue::at(
                codes::DUPLICATE_ASSET_ID,
                format!("{path}/id"),
                format!("duplicate asset id '{id}'"),
            ));
        }
        match file_obj.get("url") {
            None => errors.push(Issue::at(
                codes::INVALID_ASSET_URL,
                format!("{path}/url"),
                "asset is missing 'url'",
            )),
            Some(v) => match v.as_str() {
                None => errors.push(Issue::at(
                    codes::INVALID_ASSET_URL,
                    format!("{path}/url"),
                    "'asset.url' must be a string",
                )),
                Some(url) => {
                    if let Some(code) = unsafe_asset_url(url) {
                        errors.push(Issue::at(
                            code,
                            format!("{path}/url"),
                            format!("unsafe asset url '{url}'"),
                        ));
                    }
                    if url.len() > MAX_ASSET_URL_LEN {
                        errors.push(Issue::at(
                            codes::INVALID_ASSET_URL,
                            format!("{path}/url"),
                            format!("asset url exceeds {MAX_ASSET_URL_LEN} chars"),
                        ));
                    }
                }
            },
        }
        match file_obj.get("type") {
            None => errors.push(Issue::at(
                codes::UNSUPPORTED_ASSET_TYPE,
                format!("{path}/type"),
                "asset is missing 'type'",
            )),
            Some(v) => {
                let ok = v.as_str().is_some_and(|t| {
                    matches!(
                        t,
                        "glb" | "gltf" | "png" | "jpg" | "jpeg" | "ktx2" | "bin" | "hdr" | "json" | "wasm"
                    )
                });
                if !ok {
                    errors.push(Issue::at(
                        codes::UNSUPPORTED_ASSET_TYPE,
                        format!("{path}/type"),
                        format!("unsupported asset type '{}'", v.as_str().unwrap_or("?")),
                    ));
                }
            }
        }
        match file_obj.get("bytes") {
            None => warnings.push(Issue::at(
                codes::ASSET_SIZE_UNKNOWN,
                format!("{path}/bytes"),
                "asset does not declare 'bytes'; server-side loaders will enforce their own cap",
            )),
            Some(v) => match v.as_u64() {
                None => errors.push(Issue::at(
                    codes::INVALID_FIELD_TYPE,
                    format!("{path}/bytes"),
                    "'asset.bytes' must be a non-negative integer",
                )),
                Some(bytes) => {
                    if bytes > MAX_ASSET_BYTES {
                        errors.push(Issue::at(
                            codes::ASSET_TOO_LARGE,
                            format!("{path}/bytes"),
                            format!("asset declares {bytes} bytes, per-file cap is {MAX_ASSET_BYTES}"),
                        ));
                    }
                    total = total.saturating_add(bytes);
                }
            },
        }
        if let Some(sha256) = file_obj.get("sha256") {
            let ok = sha256.as_str().is_some_and(|s| {
                s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
            });
            if !ok {
                errors.push(Issue::at(
                    codes::INVALID_SHA256,
                    format!("{path}/sha256"),
                    "'asset.sha256' must be a 64-char hex string",
                ));
            }
        }
    }
    if total > MAX_TOTAL_ASSET_BYTES {
        errors.push(Issue::at(
            codes::ASSETS_TOO_LARGE,
            "$/assets/files",
            format!("declared asset total {total} bytes exceeds cap {MAX_TOTAL_ASSET_BYTES}"),
        ));
    }
}

// ---------------------------------------------------------------------------
// Hierarchy: child refs + cycle detection
// ---------------------------------------------------------------------------

fn validate_hierarchy(
    ordered_names: &[String],
    graph: &HashMap<String, Vec<String>>,
    declared: &HashSet<String>,
    errors: &mut Vec<Issue>,
) {
    for (parent_name, children) in graph {
        let path = format!("$/scene/nodes/{parent_name}/children");
        for child in children {
            if !declared.contains(child) {
                errors.push(Issue::at(
                    codes::UNKNOWN_CHILD,
                    format!("{path}/{child}"),
                    format!("child '{child}' does not name any node"),
                ));
            }
        }
    }

    // Three-state DFS: 0 = unvisited, 1 = on stack, 2 = done.
    let mut state: HashMap<String, u8> = HashMap::new();
    fn visit(
        name: &String,
        graph: &HashMap<String, Vec<String>>,
        declared: &HashSet<String>,
        state: &mut HashMap<String, u8>,
        stack: &mut Vec<String>,
        errors: &mut Vec<Issue>,
    ) {
        match state.get(name).copied().unwrap_or(0) {
            2 => return,
            1 => {
                let mut cycle = stack.clone();
                cycle.push(name.clone());
                let start = cycle.iter().position(|n| n == name).unwrap_or(0);
                let shown: Vec<String> = cycle[start..].iter().cloned().collect();
                errors.push(Issue::at(
                    codes::CYCLIC_HIERARCHY,
                    format!("$/scene/nodes/{name}"),
                    format!("cyclic hierarchy: {}", shown.join(" -> ")),
                ));
                return;
            }
            _ => {}
        }
        state.insert(name.clone(), 1);
        stack.push(name.clone());
        if let Some(children) = graph.get(name) {
            for child in children {
                if declared.contains(child) {
                    visit(child, graph, declared, state, stack, errors);
                }
            }
        }
        stack.pop();
        state.insert(name.clone(), 2);
    }
    // Traverse in declaration order so reports are deterministic and still
    // catch cycles reachable only through an isolated sub-tree.
    for name in ordered_names {
        let state_pre = state.get(name).copied().unwrap_or(0);
        if state_pre != 2 {
            visit(name, graph, declared, &mut state, &mut Vec::new(), errors);
        }
    }
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn unknown_keys(
    value: &Map<String, Value>,
    path: &str,
    known: &[&str],
    warnings: &mut Vec<Issue>,
) {
    for key in value.keys() {
        if !known.contains(&key.as_str()) {
            warnings.push(Issue::at(
                codes::UNKNOWN_FIELD,
                format!("{path}/{key}"),
                format!("unknown field '{key}' is ignored"),
            ));
        }
    }
}

fn check_vec3(object: &Map<String, Value>, key: &str, path: &str, errors: &mut Vec<Issue>) {
    // Missing vectors fall back to defaults; only a present-but-wrong value
    // is an error.
    if !object.contains_key(key) {
        return;
    }
    match vec3_finite(object.get(key)) {
        Ok(Some(_)) => {}
        Ok(None) => errors.push(Issue::at(
            codes::INVALID_TRANSFORM,
            path,
            format!("'{key}' must be an array of 3 finite numbers"),
        )),
        Err(_) => errors.push(Issue::at(
            codes::INVALID_TRANSFORM,
            path,
            format!("'{key}' must be an array of 3 finite numbers"),
        )),
    }
}

fn vec3_finite(value: Option<&Value>) -> Result<Option<[f32; 3]>, Issue> {
    let Some(value) = value else { return Ok(None) };
    let Some(arr) = value.as_array() else { return Ok(None) };
    if arr.len() != 3 {
        return Ok(None);
    }
    let mut out = [0.0f32; 3];
    for (i, v) in arr.iter().enumerate() {
        match v.as_f64().filter(|f| f.is_finite()) {
            None => {
                return Err(Issue::at(
                    codes::INVALID_TRANSFORM,
                    "",
                    format!("component {i} must be a finite number"),
                ))
            }
            Some(f) => out[i] = f as f32,
        }
    }
    Ok(Some(out))
}

fn vec3_nonzero(value: &Value) -> Result<Option<[f32; 3]>, Issue> {
    match vec3_finite(Some(value))? {
        Some([x, y, z]) if x * x + y * y + z * z > 1.0e-12 => Ok(Some([x, y, z])),
        _ => Ok(None),
    }
}

/// Validate an id. Returns the error code on failure, `None` when valid.
pub fn invalid_id(id: &str) -> Option<&'static str> {
    if id.is_empty() {
        return Some(codes::INVALID_ID);
    }
    if id.len() > MAX_ID_LEN {
        return Some(codes::INVALID_ID);
    }
    if id == "." || id == ".." {
        return Some(codes::INVALID_ID);
    }
    let mut chars = id.chars();
    let first = chars.next().unwrap();
    let ok_first = first.is_ascii_alphanumeric() || matches!(first, '_');
    if !ok_first {
        return Some(codes::INVALID_ID);
    }
    let ok_rest = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'));
    if !ok_rest {
        return Some(codes::INVALID_ID);
    }
    None
}

/// Parse `#rgb` / `#rrggbb` (case-insensitive) into linear-ish 0..1 floats.
fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

pub fn parse_hex(s: &str) -> Option<[f32; 3]> {
    let s = s.strip_prefix('#')?;
    let (r, g, b) = match s.len() {
        3 => {
            let r = u8::from_str_radix(&s[0..1], 16).ok()?;
            let g = u8::from_str_radix(&s[1..2], 16).ok()?;
            let b = u8::from_str_radix(&s[2..3], 16).ok()?;
            (r * 17, g * 17, b * 17)
        }
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            (r, g, b)
        }
        _ => return None,
    };
    Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0])
}

pub fn parse_hex_opt(s: &str) -> bool {
    parse_hex(s).is_some()
}

fn control_or_path_sep(c: char) -> bool {
    c.is_control() || c == '\\' || c == '\u{7f}'
}

/// Percent-decode once and re-check for separators / traversal after decoding.
/// Invalid escape sequences are kept as-is (they are still rejected by the
/// raw control-character pass above).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Safety rules shared by `baseUrl`, asset URLs and `environment`.
///
/// Returns an error code when the url is unsafe, `None` when it is safe to
/// hand to a server-side loader **as a relative path against a fixed base**.
pub fn unsafe_asset_url(url: &str) -> Option<&'static str> {
    if url.is_empty() {
        return Some(codes::INVALID_ASSET_URL);
    }
    if url.len() > MAX_ASSET_URL_LEN {
        return Some(codes::INVALID_ASSET_URL);
    }
    if let Some(code) = unsafe_shared_url(url) {
        return Some(code);
    }
    // Asset file urls must be relative to `baseUrl`: no leading slash.
    if url.starts_with('/') {
        return Some(codes::UNSAFE_ASSET_URL);
    }
    None
}

/// `baseUrl` may be either a plain relative dir (`assets/`) or root-relative
/// (`/assets/`) for web deployment.
pub fn unsafe_base_url(url: &str) -> Option<&'static str> {
    if url.is_empty() {
        return Some(codes::INVALID_ASSET_URL);
    }
    if url.len() > MAX_URL_LEN {
        return Some(codes::INVALID_ASSET_URL);
    }
    if let Some(code) = unsafe_shared_url(url) {
        return Some(code);
    }
    None
}

fn unsafe_shared_url(url: &str) -> Option<&'static str> {
    if url.chars().any(control_or_path_sep) {
        return Some(codes::UNSAFE_ASSET_URL);
    }
    if url.contains(':') {
        // blocks "http:", "ws:", "file:", "data:" and drive letters "C:"
        return Some(codes::UNSAFE_ASSET_URL);
    }
    if url.starts_with("//") {
        return Some(codes::UNSAFE_ASSET_URL);
    }
    // Decode once and re-check: %2e%2e -> "..", %2f -> "/".
    let decoded = percent_decode(url);
    for seg in decoded.split('/') {
        if matches!(seg, ".." | ".") {
            return Some(codes::UNSAFE_ASSET_URL);
        }
    }
    if decoded.contains('\\') || decoded.contains("//") {
        return Some(codes::UNSAFE_ASSET_URL);
    }
    None
}

// ---------------------------------------------------------------------------
// Runtime mapping helpers (used by the WASM loader)
// ---------------------------------------------------------------------------

/// Map a `.boxscene` geometry kind to the engine's mesh-type string.
pub fn geometry_mesh_name(kind: &str) -> &'static str {
    match kind {
        "sphere" => "sphere",
        "plane" => "plane",
        "cylinder" => "cylinder",
        "cone" => "cone",
        "capsule" => "capsule",
        _ => "box",
    }
}

/// Convert `.boxscene` geometry params into a unit-primitive scale. The WASM
/// loader multiplies this by the node's own `transform.scale`.
pub fn geometry_scale(kind: &str, params: &[f32]) -> [f32; 3] {
    match kind {
        "box" => {
            let [w, h, d] = [params.first().copied().unwrap_or(1.0).max(1.0e-4), params.get(1).copied().unwrap_or(1.0).max(1.0e-4), params.get(2).copied().unwrap_or(1.0).max(1.0e-4)];
            [w, h, d]
        }
        "sphere" => {
            let r = params.first().copied().unwrap_or(0.5).max(1.0e-4);
            [r * 2.0, r * 2.0, r * 2.0]
        }
        "plane" => {
            let [w, d] = [params.first().copied().unwrap_or(1.0).max(1.0e-4), params.get(1).copied().unwrap_or(1.0).max(1.0e-4)];
            [w, 1.0, d]
        }
        "cylinder" | "cone" => {
            let [r, h] = [params.first().copied().unwrap_or(0.5).max(1.0e-4), params.get(1).copied().unwrap_or(1.0).max(1.0e-4)];
            [r * 2.0, h, r * 2.0]
        }
        "capsule" => {
            let [r, h] = [params.first().copied().unwrap_or(0.25).max(1.0e-4), params.get(1).copied().unwrap_or(1.0).max(1.0e-4)];
            [r * 2.0, h, r * 2.0]
        }
        _ => [1.0, 1.0, 1.0],
    }
}

/// Serialise a validated scene back to compact canonical JSON.
pub fn to_json(scene: &BoxScene) -> String {
    serde_json::to_string(scene).unwrap_or_else(|_| "{}".to_string())
}

/// Pretty variant for humans / git diffs.
pub fn to_json_pretty(scene: &BoxScene) -> String {
    serde_json::to_string_pretty(scene).unwrap_or_else(|_| "{}".to_string())
}