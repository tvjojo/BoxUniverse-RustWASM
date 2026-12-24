//! `.boxscene` v1：用引擎同源的校验器（`boxengine-format`）校验 AI 写出的场景。
//!
//! 校验不是另写一份：直接链接 WASM 运行时用的那个 crate，所以 MCP 说合法 / 非法的结论
//! 与浏览器里的 `boxscene_validate` 完全一致。

use boxengine_format::{codes, validate_str};
use repo::Repo;
use serde_json::{json, Value};

use crate::repo::{self, Source};

/// 警告码（不阻塞）；`codes` 里其余的都是错误码。
const WARNING_CODES: &[&str] = &[
    codes::UNKNOWN_FIELD,
    codes::SHADOW_FLAGS_IGNORED,
    codes::ENVIRONMENT_UNSUPPORTED,
    codes::ASSET_SIZE_UNKNOWN,
    codes::TORUS_GEOMETRY_APPROXIMATED,
];

const ERROR_CODES: &[&str] = &[
    codes::INVALID_JSON, codes::INVALID_ROOT, codes::MISSING_VERSION, codes::INVALID_VERSION,
    codes::UNSUPPORTED_VERSION, codes::ENGINE_VERSION_UNSUPPORTED, codes::TOO_MANY_NODES,
    codes::TOO_MANY_LIGHTS, codes::TOO_MANY_CAMERAS, codes::TOO_MANY_ASSETS, codes::INVALID_ID,
    codes::DUPLICATE_ID, codes::UNKNOWN_NODE_TYPE, codes::MISSING_GEOMETRY,
    codes::GEOMETRY_NOT_ALLOWED, codes::UNSUPPORTED_GEOMETRY, codes::INVALID_GEOMETRY_PARAMS,
    codes::INVALID_TRANSFORM, codes::INVALID_VISIBLE, codes::UNKNOWN_CHILD, codes::DUPLICATE_CHILD,
    codes::CYCLIC_HIERARCHY, codes::INVALID_COLOR, codes::INVALID_MATERIAL,
    codes::INVALID_LIGHT_TYPE, codes::INVALID_LIGHT, codes::INVALID_BACKGROUND,
    codes::INVALID_FIELD_TYPE, codes::INVALID_ASSET_URL, codes::UNSAFE_ASSET_URL,
    codes::DUPLICATE_ASSET_ID, codes::UNSUPPORTED_ASSET_TYPE, codes::ASSET_TOO_LARGE,
    codes::ASSETS_TOO_LARGE, codes::INVALID_SHA256, codes::INVALID_TEXTURE,
    codes::UNKNOWN_ASSET,
];

/// 随 `boxscene_schema` 一起下发的最小可运行场景；单测保证它零错误通过校验。
pub const EXAMPLE: &str = r##"{
  "version": "1.0",
  "meta": { "generator": "boxengine-mcp/1", "created": "2026-12-13T00:00:00Z" },
  "scene": {
    "background": "#0b1020",
    "nodes": [
      {
        "id": "ground",
        "type": "Mesh",
        "geometry": { "kind": "plane", "params": [20, 20] },
        "material": { "kind": "standard", "color": "#3a4a5a", "roughness": 0.9 }
      },
      {
        "id": "hero",
        "type": "Mesh",
        "geometry": { "kind": "box", "params": [1, 1, 1] },
        "transform": { "position": [0, 0.5, 0] },
        "material": { "kind": "standard", "color": "#e0a030", "metalness": 0.6, "roughness": 0.3 }
      }
    ],
    "lights": [
      { "id": "sun", "type": "directional", "direction": [-0.5, -1, -0.3], "color": "#fff4e0", "intensity": 2.5, "castShadow": true }
    ],
    "cameras": [
      { "id": "main", "type": "perspective", "fov": 50, "near": 0.1, "far": 200, "position": [6, 4, 8], "target": [0, 0.5, 0] }
    ]
  }
}"##;

pub fn validate(args: &Value) -> Result<Value, String> {
    let Some(scene) = args.get("scene") else {
        return Err("缺少 scene（场景文档：JSON 对象或 JSON 字符串）".into());
    };
    let text = match scene {
        Value::String(text) => text.clone(),
        Value::Object(_) => scene.to_string(),
        _ => return Err("scene 必须是 JSON 对象或 JSON 字符串".into()),
    };
    let validation = validate_str(&text);
    let fixes: Vec<Value> = validation
        .errors
        .iter()
        .map(|issue| json!({ "path": issue.path, "code": issue.code, "message": issue.message }))
        .collect();
    let mut warnings: Vec<Value> = validation
        .warnings
        .iter()
        .map(|issue| json!({ "path": issue.path, "code": issue.code, "message": issue.message }))
        .collect();
    warnings.dedup();
    Ok(json!({
        "ok": validation.is_ok(),
        "validator": "boxengine-format（与 WASM 运行时 boxscene_validate 同一份代码）",
        "error_count": validation.errors.len(),
        "warning_count": warnings.len(),
        "errors": fixes,
        "warnings": warnings,
        "next": if validation.is_ok() {
            "合法。加载方式：WASM engine.boxscene_load(json)；或 boxscene_schema 看运行时 API。"
        } else {
            "按 errors[].path / code 修正后再校验；码的含义见 boxscene_schema。"
        },
    }))
}

/// 规范的若干节（原文），用于 `summary`。
fn spec_sections(repo: &Repo, names: &[&str]) -> Value {
    let doc = repo.read_text("docs/BOXSCENE.md").unwrap_or_default();
    let mut sections = serde_json::Map::new();
    for name in names {
        if let Some(body) = repo::extract_section(&doc, name) {
            sections.insert((*name).to_string(), Value::String(body));
        }
    }
    Value::Object(sections)
}

pub fn schema(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    if args["section"].as_str() == Some("full") {
        let doc = repo.read_text("docs/BOXSCENE.md")?;
        return Ok(json!({
            "section": "full",
            "source": match repo.source() { Source::Live => "live", Source::Embedded => "embedded" },
            "text": doc,
        }));
    }
    Ok(json!({
        "section": "summary",
        "source": match repo.source() { Source::Live => "live", Source::Embedded => "embedded" },
        "spec": spec_sections(&repo, &["1. 文档结构", "3. 运行时 API（WASM）", "6. 已知边界（**不要**当成已实现）"]),
        "codes": {
            "errors": ERROR_CODES,
            "warnings": WARNING_CODES,
            "descriptions": "每个码的触发条件见 boxscene_schema {section:\"full\"} 的 §2。",
        },
        "example": EXAMPLE,
        "example_validated": true,
        "next": "改完场景用 boxscene_validate {scene} 校验；SDK 生成见 api_get {symbol:\"SceneBuilder\"}。",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_example_validates_cleanly() {
        let validation = validate_str(EXAMPLE);
        assert!(validation.errors.is_empty(), "{:?}", validation.errors);
        assert!(validation.warnings.is_empty(), "示例不应带警告: {:?}", validation.warnings);
    }

    #[test]
    fn validate_accepts_object_or_string_and_reports_structured_errors() {
        let object: Value = serde_json::from_str(EXAMPLE).unwrap();
        let ok = validate(&json!({"scene": object})).unwrap();
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["error_count"], 0);
        let as_text = validate(&json!({"scene": EXAMPLE})).unwrap();
        assert_eq!(as_text["ok"], true);

        // 校验器是引擎那一份：版本不支持时还会报出 id 非法，但不会继续往下报节点类型。
        let broken = validate(&json!({"scene": {"version": "2.0", "scene": {"nodes": [{"id": "a b", "type": "Nope"}]}}})).unwrap();
        assert_eq!(broken["ok"], false);
        fn codes(result: &Value) -> Vec<&str> {
            result["errors"].as_array().unwrap().iter().map(|e| e["code"].as_str().unwrap()).collect()
        }
        assert!(codes(&broken).contains(&codes::UNSUPPORTED_VERSION), "{}", broken["errors"]);
        assert!(codes(&broken).contains(&codes::INVALID_ID), "{}", broken["errors"]);
        assert_eq!(broken["error_count"], broken["errors"].as_array().unwrap().len());

        let bad_type = validate(&json!({"scene": {"version": "1.0", "scene": {"nodes": [{"id": "a", "type": "Nope"}]}}})).unwrap();
        assert_eq!(bad_type["ok"], false);
        assert!(codes(&bad_type).contains(&codes::UNKNOWN_NODE_TYPE), "{}", bad_type["errors"]);

        let not_json = validate(&json!({"scene": "{not json"})).unwrap();
        assert_eq!(not_json["errors"][0]["code"], "invalid_json");
        assert!(validate(&json!({})).is_err());
        assert!(validate(&json!({"scene": 42})).is_err());
    }

    #[test]
    fn warning_codes_are_not_errors() {
        // castShadow 已逐对象生效；只有 receiveShadow 仍产生忽略警告。
        let mut scene: Value = serde_json::from_str(EXAMPLE).unwrap();
        scene["scene"]["nodes"][1]["castShadow"] = json!(true);
        let cast_only = validate(&json!({"scene": scene.clone()})).unwrap();
        assert_eq!(cast_only["ok"], true);
        assert_eq!(cast_only["warnings"].as_array().unwrap().len(), 0);

        scene["scene"]["nodes"][1]["receiveShadow"] = json!(true);
        let result = validate(&json!({"scene": scene})).unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(result["warnings"][0]["code"], "shadow_flags_ignored");
        for warning in WARNING_CODES {
            assert!(!ERROR_CODES.contains(warning), "{warning} 不应同时是错误码");
        }
        let mut sorted = ERROR_CODES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ERROR_CODES.len(), "错误码不得重复");
    }

    #[test]
    fn schema_summary_and_full_are_available() {
        let summary = schema(&json!({})).unwrap();
        assert!(summary["spec"]["1. 文档结构"].as_str().unwrap().contains("### 1.5 相机"));
        assert!(summary["spec"]["6. 已知边界（**不要**当成已实现）"].is_string());
        assert!(summary["errors"].as_array().is_none(), "errors 在 codes 下");
        assert_eq!(summary["codes"]["errors"].as_array().unwrap().len(), ERROR_CODES.len());
        let full = schema(&json!({"section": "full"})).unwrap();
        assert!(full["text"].as_str().unwrap().starts_with("# `.boxscene` v1"));
    }
}
