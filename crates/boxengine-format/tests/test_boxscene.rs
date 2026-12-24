//! Dual-end `.boxscene` validation: the fixture corpus in
//! `testdata/boxscene/cases.json` is the single source of truth and must be
//! satisfied identically by this Rust implementation and the TypeScript one in
//! `js/src/format/boxscene.ts` (see `js/tests/boxscene.test.ts`).

use boxengine_format::{
    codes, geometry_mesh_name, geometry_scale, invalid_id, parse, parse_hex, to_json,
    unsafe_asset_url, validate_str, MAX_ASSET_BYTES, MAX_LIGHTS,
};
use serde::Deserialize;
use serde_json::Value;

const CASES: &str = include_str!("../../../testdata/boxscene/cases.json");

#[derive(Debug, Deserialize)]
struct CaseFile {
    cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Case {
    name: String,
    ok: bool,
    #[serde(default)]
    errors: Vec<String>,
    #[serde(default)]
    warnings: Vec<String>,
    #[serde(default)]
    json: Option<Value>,
    #[serde(default)]
    raw: Option<String>,
}

fn render(case: &Case) -> String {
    if let Some(raw) = &case.raw {
        return raw.clone();
    }
    case.json
        .as_ref()
        .expect("case must carry `json` or `raw`")
        .to_string()
}

#[test]
fn every_fixture_agrees_with_the_validator() {
    let file: CaseFile = serde_json::from_str(CASES).expect("fixture corpus parses");
    let mut failures: Vec<String> = Vec::new();

    for case in &file.cases {
        let text = render(case);
        let report = validate_str(&text);
        if report.is_ok() != case.ok {
            failures.push(format!(
                "{}: expected ok={}, got ok={} (errors={:?})",
                case.name,
                case.ok,
                report.is_ok(),
                report.errors.iter().map(|e| &e.code).collect::<Vec<_>>()
            ));
            continue;
        }

        let mut got_errors: Vec<String> = report.errors.iter().map(|e| e.code.clone()).collect();
        got_errors.sort();
        let mut want_errors = case.errors.clone();
        want_errors.sort();
        if got_errors != want_errors {
            failures.push(format!(
                "{}: error codes mismatch\n  want: {want_errors:?}\n  got:  {got_errors:?}",
                case.name
            ));
        }

        let mut got_warnings: Vec<String> = report.warnings.iter().map(|w| w.code.clone()).collect();
        got_warnings.sort();
        let mut want_warnings = case.warnings.clone();
        want_warnings.sort();
        if got_warnings != want_warnings {
            failures.push(format!(
                "{}: warning codes mismatch\n  want: {want_warnings:?}\n  got:  {got_warnings:?}",
                case.name
            ));
        }

        // Every issue must carry a JSON-pointer-ish path for tooling.
        for issue in report.errors.iter().chain(report.warnings.iter()) {
            if issue.path.is_empty() {
                failures.push(format!("{}: issue '{}' has an empty path", case.name, issue.code));
            }
            if issue.message.is_empty() {
                failures.push(format!("{}: issue '{}' has an empty message", case.name, issue.code));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "fixture mismatches:\n{}",
        failures.join("\n")
    );
    assert_eq!(file.cases.len(), 41, "corpus should keep growing with each rule");
}

#[test]
fn cast_shadow_and_alpha_test_deserialize_into_the_typed_scene() {
    let json = r##"{
        "version": "1.0",
        "scene": {
            "nodes": [{
                "id": "leaf",
                "type": "Mesh",
                "geometry": { "kind": "plane", "params": [2, 2] },
                "castShadow": false,
                "material": {
                    "color": "#ffffff",
                    "alphaTest": 0.4,
                    "map": "checker",
                    "uvRepeat": [2, 2],
                    "uvOffset": [0.25, 0.5]
                }
            }]
        },
        "assets": {
            "baseUrl": "assets/",
            "files": [
                { "id": "checker", "url": "checker.png", "type": "png", "bytes": 1024 }
            ]
        }
    }"##;
    let (scene, warnings) = parse(json).expect("scene must parse");
    assert!(warnings.is_empty(), "{warnings:?}");
    let node = &scene.scene.nodes[0];
    assert_eq!(node.cast_shadow, Some(false));
    let material = node.material.as_ref().expect("material");
    assert_eq!(material.alpha_test, 0.4);
    assert_eq!(material.map.as_deref(), Some("checker"));
    assert_eq!(material.uv_repeat, Some([2.0, 2.0]));
    assert_eq!(material.uv_offset, Some([0.25, 0.5]));
}

#[test]
fn valid_garden_parses_into_a_typed_scene() {
    let file: CaseFile = serde_json::from_str(CASES).unwrap();
    let garden = file.cases.iter().find(|c| c.name == "garden").unwrap();
    let (scene, warnings) = parse(&render(garden)).expect("garden must parse");

    assert_eq!(scene.version, "1.0");
    assert_eq!(scene.meta.generator.as_deref(), Some("boxengine-node/1.0"));
    assert_eq!(scene.engine.min_version.as_deref(), Some("1.0"));
    assert_eq!(scene.scene.background.as_deref(), Some("#0b1020"));
    assert_eq!(scene.scene.nodes.len(), 7);
    assert_eq!(scene.scene.lights.len(), 2);
    assert_eq!(scene.scene.cameras.len(), 1);
    assert_eq!(scene.assets.base_url, "assets/");
    assert_eq!(scene.assets.files.len(), 1);
    assert_eq!(scene.assets.files[0].bytes, Some(1048576));
    assert!(warnings.is_empty(), "garden must be warning-free: {warnings:?}");

    // Typed geometry survives deserialisation with its params intact.
    let cube = scene
        .scene
        .nodes
        .iter()
        .find(|n| n.id == "cube")
        .expect("cube node");
    let geometry = cube.geometry.as_ref().expect("cube has geometry");
    assert_eq!(geometry.kind, "box");
    assert_eq!(geometry.params, vec![1.2, 1.2, 1.2]);
    assert_eq!(cube.material.as_ref().unwrap().color, "#ff8a3d");

    let camera = &scene.scene.cameras[0];
    assert_eq!(camera.fov, 48.0);
    assert_eq!(camera.far, 200.0);
}

#[test]
fn canonical_json_round_trips() {
    let file: CaseFile = serde_json::from_str(CASES).unwrap();
    let garden = file.cases.iter().find(|c| c.name == "garden").unwrap();
    let (scene, _) = parse(&render(garden)).unwrap();

    let encoded = to_json(&scene);
    let reparsed = parse(&encoded).expect("canonical output must re-validate");
    assert_eq!(reparsed.0.scene.nodes.len(), 7);
    assert_eq!(reparsed.0.assets.files[0].sha256, scene.assets.files[0].sha256);
}

#[test]
fn geometry_mapping_matches_the_engine_primitives() {
    assert_eq!(geometry_mesh_name("box"), "box");
    assert_eq!(geometry_mesh_name("sphere"), "sphere");
    assert_eq!(geometry_mesh_name("capsule"), "capsule");
    assert_eq!(geometry_mesh_name("unknown"), "box");

    // unit primitives: cube 1x1x1, sphere radius .5, capsule radius .25 / height 1
    assert_eq!(geometry_scale("box", &[2.0, 3.0, 4.0]), [2.0, 3.0, 4.0]);
    assert_eq!(geometry_scale("sphere", &[0.8]), [1.6, 1.6, 1.6]);
    assert_eq!(geometry_scale("plane", &[8.0, 6.0]), [8.0, 1.0, 6.0]);
    assert_eq!(geometry_scale("cylinder", &[0.5, 2.0]), [1.0, 2.0, 1.0]);
    assert_eq!(geometry_scale("capsule", &[0.35, 1.6]), [0.7, 1.6, 0.7]);
    // Unknown / empty params degrade to a unit scale rather than NaN.
    assert_eq!(geometry_scale("box", &[]), [1.0, 1.0, 1.0]);
}

#[test]
fn hex_colours_accept_short_and_long_forms() {
    assert_eq!(parse_hex("#fff"), Some([1.0, 1.0, 1.0]));
    assert_eq!(parse_hex("#FFFFFF"), Some([1.0, 1.0, 1.0]));
    let rgb = parse_hex("#ff8a3d").unwrap();
    assert!((rgb[0] - 1.0).abs() < 1e-6);
    assert!((rgb[1] - (138.0 / 255.0)).abs() < 1e-5);
    assert!(parse_hex("fff").is_none());
    assert!(parse_hex("#ff8a").is_none());
    assert!(parse_hex("#zzzzzz").is_none());
}

#[test]
fn asset_urls_reject_every_known_escape() {
    assert!(unsafe_asset_url("env/studio.hdr").is_none());
    assert!(unsafe_asset_url("textures/wood.png").is_none());

    for bad in [
        "../../etc/passwd",
        "%2e%2e/%2e%2e/secret",
        "..\\..\\secret",
        "http://169.254.169.254/latest/meta-data",
        "file:///etc/passwd",
        "C:\\windows\\system32",
        "/etc/passwd",
        "//evil.example/x.png",
        "",
        "a\u{0}b.png",
        "very/".repeat(100).trim_end_matches('/'),
    ] {
        assert!(
            unsafe_asset_url(bad).is_some(),
            "expected '{bad}' to be rejected"
        );
    }

    // baseUrl may be root-relative (the plan's example uses /assets/) but the
    // asset *file* urls must stay relative to it.
    assert!(boxengine_format::unsafe_base_url("/assets/").is_none());
    assert!(boxengine_format::unsafe_base_url("assets/").is_none());
    assert!(boxengine_format::unsafe_base_url("http://cdn.example/").is_some());
}

#[test]
fn ids_are_constrained_but_practical() {
    assert!(invalid_id("cube").is_none());
    assert!(invalid_id("root_01").is_none());
    assert!(invalid_id("a.b:c-d").is_none());
    assert!(invalid_id(".hidden").is_some());
    assert!(invalid_id("..").is_some());
    assert!(invalid_id("").is_some());
    assert!(invalid_id("9lives").is_none(), "leading digit is allowed");
    assert!(invalid_id(&"x".repeat(65)).is_some(), "ids cap at 64 chars");
    assert!(invalid_id("bad id").is_some());
    assert!(invalid_id("bad/id").is_some());
}

#[test]
fn limits_and_codes_are_exported_for_the_type_script_port() {
    assert_eq!(MAX_ASSET_BYTES, 64 * 1024 * 1024);
    assert_eq!(MAX_LIGHTS, 8);
    // The codes module is the contract mirrored by js/src/format/boxscene.ts.
    assert_eq!(codes::UNSAFE_ASSET_URL, "unsafe_asset_url");
    assert_eq!(codes::CYCLIC_HIERARCHY, "cyclic_hierarchy");
    assert_eq!(codes::SHADOW_FLAGS_IGNORED, "shadow_flags_ignored");
    assert_eq!(codes::ASSET_TOO_LARGE, "asset_too_large");
}

#[test]
fn malformed_json_reports_invalid_json() {
    let report = validate_str("{\"version\": \"1.0\",");
    assert!(!report.is_ok());
    assert_eq!(report.errors[0].code, codes::INVALID_JSON);
    assert_eq!(report.errors[0].path, "$");
}
