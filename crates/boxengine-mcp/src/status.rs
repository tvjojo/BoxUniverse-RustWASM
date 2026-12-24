//! `repo_status`：只读体检。wasm 产物体积对比体积预算、生成文件相对源码是否过期、
//! JS 侧的包镜像是否同步、（可选）工具链版本。不触发任何构建，不写任何文件。

use crate::repo::{Repo, Source};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

/// 核心 wasm 包的体积预算（README「体积预算」：2.5 MiB = 2560 KB）。
/// 玩法包与 WebGPU preview 是独立包，不占这个预算。
pub const CORE_BUDGET_BYTES: u64 = 2560 * 1024;

/// (目录, wasm 文件, 预算, JS 侧镜像)。镜像为空 = 没有镜像。
const PACKAGES: &[(&str, &str, Option<u64>, &str)] = &[
    ("pkg", "boxengine_wasm_bg.wasm", Some(CORE_BUDGET_BYTES), "js/pkg/boxengine_wasm_bg.wasm"),
    ("gameplay-pkg", "boxengine_gameplay_wasm_bg.wasm", None, "js/gameplay-pkg/boxengine_gameplay_wasm_bg.wasm"),
    ("webgpu-pkg", "boxengine_wgpu_spike_bg.wasm", None, ""),
];

/// 工具链探测的单条超时：卡住的命令不能把 MCP 调用挂死。
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

fn kb(bytes: u64) -> u64 {
    (bytes + 512) / 1024
}

fn modified_unix(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

/// 一个 wasm 产物的体积 / 预算 / 镜像。
fn package(repo: &Repo, (dir, file, budget, mirror): &(&str, &str, Option<u64>, &str)) -> Value {
    let rel = format!("{dir}/{file}");
    let path = repo.path(&rel);
    let meta = path.as_deref().and_then(|p| std::fs::metadata(p).ok());
    match meta {
        Some(meta) => {
            let bytes = meta.len();
            let mirror_state = if mirror.is_empty() {
                Value::Null
            } else {
                match repo.path(mirror).and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()) {
                    Some(size) if size == bytes => json!("synced"),
                    Some(size) => json!({ "state": "differs", "mirror_bytes": size }),
                    None => json!("missing"),
                }
            };
            json!({
                "wasm": rel,
                "exists": true,
                "bytes": bytes,
                "kb": kb(bytes),
                "budget_kb": budget.map(kb),
                "within_budget": budget.map(|b| bytes <= b),
                "headroom_kb": budget.map(|b| kb(b.saturating_sub(bytes))),
                "modified_unix": modified_unix(path.as_deref().unwrap()),
                "js_mirror": mirror_state,
            })
        }
        None => json!({
            "wasm": rel,
            "exists": false,
            "budget_kb": budget.map(kb),
            "note": "还没构建（npm --prefix js run build:wasm / build:gameplay / build:webgpu）",
        }),
    }
}

/// 跑一条命令并取输出文本（成功取 stdout，失败取 stderr）；超过 [`PROBE_TIMEOUT`] 返回 Err。
/// 命令在子线程里跑，超时后调用方照常返回，不被卡住的工具拖住。
fn run_timeout(program: &str, args: &[&str], cwd: Option<&Path>) -> Result<String, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let program = program.to_string();
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let cwd = cwd.map(|p| p.to_path_buf());
    std::thread::spawn(move || {
        let mut command = std::process::Command::new(&program);
        command.args(&args).stdin(std::process::Stdio::null());
        if let Some(cwd) = cwd {
            command.current_dir(cwd);
        }
        let result = command.output().map_or_else(
            |e| Err(format!("启动失败: {e}")),
            |out| {
                let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
                if out.status.success() { Ok(text(&out.stdout)) } else { Err(text(&out.stderr)) }
            },
        );
        let _ = tx.send(result);
    });
    rx.recv_timeout(PROBE_TIMEOUT).unwrap_or_else(|_| Err("超时（10 秒）".into()))
}

/// 工具链版本探测。每条都如实报成败，任何一条失败不影响其它。
fn toolchain(root: Option<&Path>) -> Vec<Value> {
    let probe = |name: &str, program: &str, args: &[&str]| {
        let mut item = match run_timeout(program, args, root) {
            Ok(text) => json!({ "name": name, "ok": true, "version": text.lines().next().unwrap_or("").trim() }),
            Err(error) => json!({ "name": name, "ok": false, "error": error }),
        };
        item["args"] = json!(args);
        item
    };
    let args = ["target", "list", "--installed"];
    // rustup 列出的是全部已装目标；真正要回答的是"有没有 wasm32-unknown-unknown"。
    let wasm32 = match run_timeout("rustup", &args, root) {
        Ok(text) => {
            let installed = text.lines().any(|line| line.trim() == "wasm32-unknown-unknown");
            json!({
                "name": "wasm32_target",
                "ok": true,
                "wasm32_installed": installed,
                "version": if installed { "wasm32-unknown-unknown 已安装" } else { "已装目标里没有 wasm32-unknown-unknown（rustup target add wasm32-unknown-unknown）" },
                "args": args,
            })
        }
        Err(error) => json!({ "name": "wasm32_target", "ok": false, "wasm32_installed": false, "error": error, "args": args }),
    };
    let mut tools = vec![
        probe("cargo", "cargo", &["--version"]),
        probe("rustc", "rustc", &["--version"]),
        wasm32,
        probe("node", "node", &["--version"]),
        // Windows 上 npm 是 .cmd 垫片，CreateProcess 不认无后缀的 npm。
        probe("npm", if cfg!(windows) { "npm.cmd" } else { "npm" }, &["--version"]),
        probe("wasm-pack", "wasm-pack", &["--version"]),
        probe("wasm-bindgen", "wasm-bindgen", &["--version"]),
        probe("php", "php", &["--version"]),
    ];
    // git：仓库还没有提交时 HEAD 取不到，这本身就是要如实报告的现状。
    if let Some(root) = root {
        let head = run_timeout("git", &["rev-parse", "--short", "HEAD"], Some(root));
        let dirty = run_timeout("git", &["status", "--porcelain"], Some(root));
        tools.push(json!({
            "name": "git",
            "ok": head.is_ok(),
            "version": head.unwrap_or_else(|error| error),
            "changed_entries": dirty.ok().map(|out| out.lines().filter(|line| !line.trim().is_empty()).count()),
            "args": ["rev-parse --short HEAD", "status --porcelain"],
        }));
    }
    tools
}

pub fn report(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let packages: Vec<Value> = PACKAGES.iter().map(|spec| package(&repo, spec)).collect();
    let core = &packages[0];
    let freshness = repo.freshness();
    let mut notes = Vec::new();
    match core["within_budget"].as_bool() {
        Some(false) => notes.push(format!(
            "核心 wasm 超出体积预算：{} KB / {} KB。新功能请放进独立包（gameplay-pkg/、webgpu-pkg/）",
            core["kb"], core["budget_kb"]
        )),
        Some(true) => notes.push(format!("核心 wasm {} KB，预算内（余量 {} KB）", core["kb"], core["headroom_kb"])),
        None => notes.push("核心 wasm 还没构建：体积预算未检验".to_string()),
    }
    for (name, flag) in [
        ("capability-matrix.json", freshness.capability_matrix),
        ("demo-manifest.json", freshness.demo_manifest),
        ("api-surface.json", freshness.api_surface),
    ] {
        if flag == Some(true) {
            notes.push(format!("{name} 比它的源码旧：重新生成（node tools/verify-capability-matrix.mjs 等）"));
        }
    }
    for item in &packages {
        if item["js_mirror"] == "differs" || item["js_mirror"] == "missing" {
            notes.push(format!("{} 的 JS 镜像没同步：node tools/sync-pkg.mjs", item["wasm"].as_str().unwrap_or("")));
        }
    }
    let probe = args["probe_toolchain"].as_bool().unwrap_or(false);
    let toolchain = if probe {
        let tools = toolchain(repo.root.as_deref());
        for item in &tools {
            if item["ok"] == false {
                notes.push(format!("工具链 {} 不可用：{}", item["name"], item["error"].as_str().unwrap_or("")));
            } else if item["wasm32_installed"] == false {
                notes.push("wasm32-unknown-unknown 目标没装：rustup target add wasm32-unknown-unknown".to_string());
            }
        }
        Some(tools)
    } else {
        None
    };
    Ok(json!({
        "source": match repo.source() { Source::Live => "live", Source::Embedded => "embedded" },
        "budget": {
            "core_wasm": "2560 KB（2.5 MiB）",
            "core_wasm_bytes": CORE_BUDGET_BYTES,
            "rule": "预算只管核心包 pkg/；玩法包与 WebGPU preview 是独立包，各自报告体积、不设预算",
        },
        "packages": packages,
        "generated": freshness.to_json(),
        "toolchain": toolchain,
        "notes": notes,
        "next": if probe {
            "体积 / 过期 / 工具链问题都列在 notes 里；怎么重新生成见 dev_guide {topic:\"build-and-test\"}"
        } else {
            "要看 cargo / rustc / node / wasm-pack / wasm-bindgen / php 版本与 wasm32 目标，带 probe_toolchain: true 再调一次"
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_checks_the_core_budget_against_the_real_artifact() {
        let status = report(&json!({})).unwrap();
        assert!(status["toolchain"].is_null(), "缺省不探测工具链");
        assert_eq!(status["budget"]["core_wasm_bytes"], CORE_BUDGET_BYTES);
        let packages = status["packages"].as_array().unwrap();
        assert_eq!(packages.len(), 3);
        let core = &packages[0];
        assert_eq!(core["wasm"], "pkg/boxengine_wasm_bg.wasm");
        assert_eq!(core["budget_kb"], 2560);
        assert_eq!(packages[1]["budget_kb"], Value::Null, "玩法包不占核心预算");
        assert!(packages[2]["js_mirror"].is_null());
        if core["exists"] == true {
            let bytes = core["bytes"].as_u64().unwrap();
            assert_eq!(core["within_budget"], Value::Bool(bytes <= CORE_BUDGET_BYTES));
            assert_eq!(core["kb"], kb(bytes));
        }
        // 过期标记与 self_check 用的是同一个来源。
        let check = crate::self_check();
        assert_eq!(status["generated"], check["freshness"]);
        assert_eq!(status["source"], check["data"]["source"]);
        // 说明里至少有一句是关于体积的。
        assert!(status["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("预算")));
    }

    #[test]
    fn toolchain_probe_reports_every_tool_honestly() {
        let probed = report(&json!({"probe_toolchain": true})).unwrap();
        let tools = probed["toolchain"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        for expected in ["cargo", "rustc", "wasm32_target", "node", "npm", "wasm-pack", "wasm-bindgen", "php", "git"] {
            assert!(names.contains(&expected), "{expected} 缺失: {names:?}");
        }
        // 测试本身是 cargo 跑起来的，所以 cargo 一定可用。
        let cargo = tools.iter().find(|t| t["name"] == "cargo").unwrap();
        assert_eq!(cargo["ok"], true);
        assert!(cargo["version"].as_str().unwrap().starts_with("cargo "));
        for tool in tools {
            assert!(tool["ok"].is_boolean(), "{tool}");
            assert!(tool["version"].is_string() || tool["error"].is_string(), "{tool}");
        }
        assert!(probed["next"].as_str().unwrap().contains("build-and-test"));
    }

    #[test]
    fn run_timeout_reports_missing_programs_and_never_panics() {
        assert!(run_timeout("zzz-no-such-binary-xyz", &[], None).is_err());
        assert_eq!(kb(0), 0);
        assert_eq!(kb(2560 * 1024), 2560);
        assert_eq!(kb(2501901), 2443, "与 README 的 2443 KB 同一口径");
    }
}
