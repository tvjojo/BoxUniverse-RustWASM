//! boxengine-mcp｜BoxEngine（RustWASM）的 MCP 服务器。
//!
//! 让 ZCode 与其它大模型以**测试证据**为准认识、研发和使用 RustWASM：
//!
//! | 问题 | 数据源 | 工具 |
//! |---|---|---|
//! | 能不能做？证据在哪？ | `capability-matrix.json`（由测试证据推导） | `capabilities_query` / `capability_get` |
//! | 什么**不能**依赖？ | README「尚未实现」 | `boundaries` |
//! | 怎么调？ | `api-surface.json`（从 wasm-bindgen / TS / PHP 源码生成） | `api_search` / `api_get` |
//! | 哪个页面能抄？ | `demo-manifest.json` | `demo_search` |
//! | 怎么起步？ | 以上三者 + 配方表 | `engine_overview` / `game_recipe` |
//! | 我写的场景合法吗？ | `boxengine-format`（引擎同源校验器） | `boxscene_validate` / `boxscene_schema` |
//! | 引擎怎么改？ | 约定 / 流程 / 构建命令 | `dev_guide` / `reference_ports` / `repo_status` |
//!
//! 形态与用户舰队（universe-mcp / p2d / 3dbuild / fx2d）一致：Rust exe + 手写 stdio
//! JSON-RPC 2.0（仅依赖 serde_json），**只读**，不改任何文件、不跑任何构建。
//!
//! 数据 live 优先、内嵌兜底：在仓库内运行时读磁盘上的最新文件；exe 被拷到别处时用
//! 编译期 `include_str!` 的快照。`self_check` / `repo_status` 如实报告用的是哪一种、是否过期。

pub mod api;
pub mod boxscene;
pub mod capabilities;
pub mod demos;
pub mod guide;
pub mod ports;
pub mod recipe;
pub mod repo;
pub mod rpc;
pub mod status;
pub mod surface;

use serde_json::{json, Value};

pub const SERVER_NAME: &str = "boxengine-mcp";
/// 基线协议版本；客户端请求更新的版本时按其请求回显（见 [`rpc::negotiate_version`]）。
pub const PROTOCOL_VERSION: &str = "2024-11-05";
pub const PKG_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 工具清单（MCP tools/list 用）。与 [`call_tool`] 的分支一一对应。
pub fn tool_specs() -> Vec<Value> {
    let mut specs = raw_tool_specs();
    for spec in specs.iter_mut() {
        surface::enrich_spec(spec);
    }
    specs
}

fn raw_tool_specs() -> Vec<Value> {
    vec![
        json!({
            "name": "engine_overview",
            "description": "一次调用完成定位：版本、验收基线、能力统计（real/partial/none）、demo 统计、API 面规模、目录结构、构建与测试命令。动手前先调它。",
            "inputSchema": { "type": "object", "additionalProperties": false, "properties": {} }
        }),
        json!({
            "name": "capabilities_query",
            "description": "按关键字 / 状态 / 领域筛能力矩阵。status=real 表示有自动化测试证据；partial 只有源码或 demo 证据；none 没有证据。不带参数返回领域统计。",
            "inputSchema": { "type": "object", "properties": {
                "query":  { "type": "string", "description": "关键字，匹配 id 与标题（子串，不区分大小写）" },
                "status": { "type": "string", "enum": ["real", "partial", "none"], "description": "只看某一状态" },
                "area":   { "type": "string", "description": "能力 id 的首段，如 render / physics / gltf / compat" },
                "limit":  { "type": "integer", "minimum": 1, "maximum": 200, "description": "最多返回条数（缺省 40）" }
            } }
        }),
        json!({
            "name": "capability_get",
            "description": "单个能力的详情：证据（测试 / e2e / demo 文件）、相关 demo、相关 API、相关已知边界。写代码前用它确认证据路径真实存在。",
            "inputSchema": { "type": "object", "required": ["id"], "properties": {
                "id": { "type": "string", "description": "能力 id，如 render.shadows、physics.character" }
            } }
        }),
        json!({
            "name": "boundaries",
            "description": "「尚未实现 / 不要在生产中依赖」清单（README 的已知边界与缺口）。规划功能前必查：这里列出的都不要当成可用。可按关键字筛。",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "关键字（子串）" },
                "limit":  { "type": "integer", "minimum": 1, "maximum": 100 }
            } }
        }),
        json!({
            "name": "api_search",
            "description": "检索 API 面：核心 wasm（BoxEngineWasm）、玩法包（gameplay）、JS façade、three.js 兼容层、Node SDK、PHP SDK。返回签名、文档与源码 file:line。",
            "inputSchema": { "type": "object", "required": ["query"], "properties": {
                "query":   { "type": "string", "description": "符号名关键字；下划线不敏感（shadowcascade 也能命中 set_shadow_cascades）" },
                "surface": { "type": "string", "enum": ["all", "wasm", "gameplay", "js", "node", "php"], "description": "缺省 all" },
                "limit":   { "type": "integer", "minimum": 1, "maximum": 100, "description": "最多返回条数（缺省 25）" }
            } }
        }),
        json!({
            "name": "api_get",
            "description": "按符号名取精确 API：完整参数与返回类型、文档，以及仓库里真实调用点（demo / e2e / 测试的 file:line 与代码行）。拿不准参数时用它，不要猜。",
            "inputSchema": { "type": "object", "required": ["symbol"], "properties": {
                "symbol":  { "type": "string", "description": "符号名，如 set_shadow_cascades、SceneBuilder、addBox" },
                "surface": { "type": "string", "enum": ["all", "wasm", "gameplay", "js", "node", "php"] },
                "owner":   { "type": "string", "description": "限定所属类型，如 BoxEngineWasm、NavGrid" },
                "usages":  { "type": "boolean", "description": "是否扫描真实调用点（缺省 true；只在 live 仓库内可用）" }
            } }
        }),
        json!({
            "name": "demo_search",
            "description": "按关键字 / 真实性徽章找 demo 页面。只有 status=real 有自动化测试证据；partial / canvas2d / ui-mock / broken 都不能当成引擎能力的证明。",
            "inputSchema": { "type": "object", "properties": {
                "query":    { "type": "string", "description": "关键字，匹配路径与证据说明" },
                "status":   { "type": "string", "enum": ["real", "partial", "canvas2d", "broken", "ui-mock", "legacy"] },
                "renderer": { "type": "string", "description": "渲染路径，如 wasm-webgl2 / three-compat-wasm / wasm-webgpu" },
                "limit":    { "type": "integer", "minimum": 1, "maximum": 200, "description": "最多返回条数（缺省 30）" }
            } }
        }),
        json!({
            "name": "game_recipe",
            "description": "给定玩法目标（如「第三人称收集 + 无人机巡逻」「放置类 2D 游戏」），只用 real 能力给出实施步骤、要调的 API、起步 demo，并明示缺失项。做技术选型 / 写方案前用它。",
            "inputSchema": { "type": "object", "required": ["goal"], "properties": {
                "goal": { "type": "string", "description": "玩法目标或功能清单（自然语言）" }
            } }
        }),
        json!({
            "name": "boxscene_validate",
            "description": "用引擎同一份校验代码（boxengine-format）校验 .boxscene v1 文档，返回结构化错误码 / 警告码。AI 生成场景后先过这一关再落盘。",
            "inputSchema": { "type": "object", "required": ["scene"], "properties": {
                "scene": { "description": "场景文档：JSON 对象或 JSON 字符串" }
            } }
        }),
        json!({
            "name": "boxscene_schema",
            "description": ".boxscene v1 的格式说明：文档结构、几何 / 材质 / 灯光 / 相机字段、全部错误码与警告码、一个已校验通过的最小示例。",
            "inputSchema": { "type": "object", "properties": {
                "section": { "type": "string", "enum": ["summary", "full"], "description": "summary（缺省）= 摘要 + 错误码 + 示例；full = 规范全文" }
            } }
        }),
        json!({
            "name": "reference_ports",
            "description": "姊妹引擎 BoxUniverse（原生 Rust）的 crate 哪些已移植到 web、以什么 JS 类暴露、测试在哪；哪些没移植及原因。想复用 BoxUniverse 功能时先查这里。",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "按 crate 名 / 用途关键字筛" }
            } }
        }),
        json!({
            "name": "dev_guide",
            "description": "给引擎贡献者的指南：架构分层、仓库约定（真相文化 / 体积预算 / 边界规则）、新增一个能力的完整流程、构建与测试命令、从 BoxUniverse 移植 crate 的规则、本 MCP 的用法。",
            "inputSchema": { "type": "object", "required": ["topic"], "properties": {
                "topic": { "type": "string", "enum": ["architecture", "conventions", "add-capability", "build-and-test", "porting", "mcp"], "description": "主题" }
            } }
        }),
        json!({
            "name": "doc_read",
            "description": "读仓库文档。path 为空返回文档索引（README 章节、docs/**、ADR、Spike、计划）；给路径返回正文（超长按章节截断）。",
            "inputSchema": { "type": "object", "properties": {
                "path":      { "type": "string", "description": "仓库相对路径，如 docs/CAPABILITIES.md、README.md#已验证可用" },
                "max_chars": { "type": "integer", "minimum": 500, "maximum": 60000, "description": "最多返回字符数（缺省 12000）" }
            } }
        }),
        json!({
            "name": "repo_status",
            "description": "仓库现状：wasm 产物体积对比体积预算、生成文件（能力矩阵 / demo 清单 / API 面）相对源码是否过期、可选探测工具链版本。只读，不触发构建。",
            "inputSchema": { "type": "object", "properties": {
                "probe_toolchain": { "type": "boolean", "description": "是否运行 cargo / node / wasm-pack / wasm-bindgen --version（缺省 false）" }
            } }
        }),
        json!({
            "name": "self_check",
            "description": "服务自检：版本、协议、仓库根是否定位到、数据来自 live 还是内嵌快照、是否过期、协议面统计（工具注解覆盖率必须 100%）。排障第一步。",
            "inputSchema": { "type": "object", "additionalProperties": false, "properties": {} }
        }),
    ]
}

/// 工具调用统一入口（stdio 循环与 `--once` 直调共用；测试亦直调此函数）。
pub fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "engine_overview" => Ok(engine_overview()),
        "capabilities_query" => capabilities::query(args),
        "capability_get" => capabilities::get(args),
        "boundaries" => capabilities::boundaries(args),
        "api_search" => api::search(args),
        "api_get" => api::get(args),
        "demo_search" => demos::search(args),
        "game_recipe" => recipe::run(args),
        "boxscene_validate" => boxscene::validate(args),
        "boxscene_schema" => boxscene::schema(args),
        "reference_ports" => ports::report(args),
        "dev_guide" => guide::read(args),
        "doc_read" => repo::doc_read(args),
        "repo_status" => status::report(args),
        "self_check" => Ok(self_check()),
        other => Err(format!(
            "unknown tool: {other}（可用工具见 tools/list，或读资源 boxengine://tools/index）"
        )),
    }
}

pub fn self_check() -> Value {
    let repo = repo::Repo::load();
    let specs = tool_specs();
    let dictionary = surface::tool_dictionary_covered();
    json!({
        "ok": true,
        "server": SERVER_NAME,
        "version": PKG_VERSION,
        "mcp_protocol": PROTOCOL_VERSION,
        "data": {
            "repo_root": repo.root.as_ref().map(|p| p.to_string_lossy().to_string()),
            // live = 读的是仓库磁盘上的最新文件；embedded = 编译期内嵌的快照。
            "source": match repo.source() { repo::Source::Live => "live", repo::Source::Embedded => "embedded" },
            "capability_matrix": { "entries": repo.matrix["capabilities"].as_array().map_or(0, Vec::len),
                                   "totals": repo.matrix["totals"], "generatedBy": repo.matrix["generatedBy"] },
            "demo_manifest": { "pages": repo.manifest["pages"].as_array().map_or(0, Vec::len),
                               "totals": repo.manifest["totals"] },
            "api_surface": repo.api["totals"],
        },
        "freshness": repo.freshness().to_json(),
        "protocol_surface": {
            "instructions_bytes": surface::INSTRUCTIONS.len(),
            "tools": specs.len(),
            "titled_tools": specs.iter().filter(|t| t.get("title").is_some()).count(),
            "annotated_tools": specs.iter().filter(|t| t.get("annotations").is_some()).count(),
            "read_only_tools": specs.iter()
                .filter(|t| t.pointer("/annotations/readOnlyHint") == Some(&Value::Bool(true))).count(),
            "destructive_tools": specs.iter()
                .filter(|t| t.pointer("/annotations/destructiveHint") == Some(&Value::Bool(true))).count(),
            "resources": surface::list_resources().pointer("/resources").and_then(Value::as_array).map_or(0, Vec::len),
            "resource_templates": surface::list_templates().pointer("/resourceTemplates").and_then(Value::as_array).map_or(0, Vec::len),
            "prompts": surface::list_prompts().pointer("/prompts").and_then(Value::as_array).map_or(0, Vec::len),
            // 工具字典必须覆盖全部工具，否则 AI 会去猜参数。
            "tool_dictionary_covered": dictionary,
            "tool_dictionary_complete": dictionary == specs.len(),
        },
        "tools": specs.iter().map(|t| t["name"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>(),
    })
}

fn engine_overview() -> Value {
    let repo = repo::Repo::load();
    let areas = capabilities::area_totals(&repo.matrix);
    json!({
        "name": "BoxUniverse-RustWASM（BoxEngine）",
        "version": PKG_VERSION,
        "what": "Rust + WebAssembly 3D engine for the web, with a three.js-compatible facade.",
        // v1.0 验收基线是 Rust WebGL2；WebGPU 是 preview；WebXR 需真机手动验收。
        "baseline": {
            "acceptance_backend": "Rust WebGL2（JS 零 gl.* 调用）",
            "preview": ["WebGPU（独立 wasm 包 webgpu-pkg/，未整体接入场景 / 资产管线）", "WebXR VR / AR（e2e 用注入 shim，真机验收待补）"],
            "not_supported": ["BoxUniverse 旧格式（决策 D9）"],
        },
        "truth_rule": "没有自动化测试证据的能力一律不算 real；本服务的一切状态都来自仓库里的测试 / e2e 文件是否存在。",
        "capabilities": { "totals": repo.matrix["totals"], "areas": areas,
                          "not_real": repo.matrix["capabilities"].as_array().map(|all| all.iter()
                              .filter(|c| c["status"] != "real")
                              .map(|c| json!({"id": c["id"], "status": c["status"], "title": c["title"]}))
                              .collect::<Vec<_>>()).unwrap_or_default() },
        "demos": repo.manifest["totals"],
        "api_surface": repo.api["totals"],
        "wasm_packages": {
            "core": { "dir": "pkg/", "entry": "pkg/boxengine_wasm.js", "budget": "2560 KB（2.5 MiB）" },
            "gameplay": { "dir": "gameplay-pkg/", "entry": "gameplay-pkg/boxengine_gameplay_wasm.js",
                          "contents": ["SeededRng", "Localization", "BehaviorTree", "EnemyAi", "Eqs", "Perception",
                                       "Tilemap", "ChunkedTilemap", "Physics2d", "NavGrid", "FlowField", "NavMesh", "Crowd"] },
            "webgpu_preview": { "dir": "webgpu-pkg/" },
        },
        "layout": guide::layout(),
        "commands": guide::commands(),
        "docs": repo.doc_index().get("primary").cloned().unwrap_or(Value::Null),
        "data_source": match repo.source() { repo::Source::Live => "live", repo::Source::Embedded => "embedded" },
        "next": [
            "capabilities_query {area:\"…\"} / capability_get {id} —— 确认能力与证据",
            "api_search {query} / api_get {symbol} —— 拿到准确签名与真实调用点",
            "demo_search {status:\"real\"} —— 找可以抄的页面",
            "boundaries —— 看什么不能依赖",
            "game_recipe {goal} —— 由目标反推步骤",
        ],
    })
}

#[cfg(test)]
mod surface_guard_tests {
    use super::*;

    /// 守门：每个工具都必须带 title + annotations，否则客户端分级放行失效。
    #[test]
    fn all_tools_carry_title_and_annotations() {
        let specs = tool_specs();
        assert_eq!(specs.len(), 15, "工具数变化时同步更新文档与本断言");
        for spec in &specs {
            let name = spec["name"].as_str().unwrap_or("");
            assert!(spec.get("title").is_some(), "工具 {name} 缺 title");
            let annotations = spec.get("annotations").unwrap_or(&Value::Null);
            assert!(annotations.get("readOnlyHint").is_some(), "工具 {name} 缺 readOnlyHint");
            assert!(annotations.get("destructiveHint").is_some(), "工具 {name} 缺 destructiveHint");
            // 本服务只读：不改文件、不跑构建。
            assert_eq!(annotations["readOnlyHint"], Value::Bool(true), "工具 {name} 应标只读");
            assert_eq!(annotations["destructiveHint"], Value::Bool(false), "工具 {name} 不得标破坏性");
            assert_eq!(spec.pointer("/inputSchema/type"), Some(&Value::String("object".into())));
        }
    }

    /// 工具名唯一，且都在 call_tool 里有分支。
    #[test]
    fn tool_names_are_unique_and_dispatchable() {
        let specs = tool_specs();
        let names: Vec<String> = specs.iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(names.len(), unique.len());
        for name in &names {
            let err = call_tool(name, &json!({})).err().unwrap_or_default();
            assert!(!err.contains("unknown tool"), "{name} 没有分发分支");
        }
        assert!(call_tool("nope", &json!({})).unwrap_err().contains("unknown tool"));
    }

    #[test]
    fn self_check_reports_live_or_embedded_and_full_surface() {
        let check = self_check();
        assert_eq!(check["server"], SERVER_NAME);
        assert_eq!(check["protocol_surface"]["tools"], 15);
        assert_eq!(check["protocol_surface"]["tool_dictionary_complete"], true);
        let entries = check["data"]["capability_matrix"]["entries"].as_u64().unwrap();
        assert!(entries >= 112, "能力矩阵条目只会增加: {entries}");
        let source = check["data"]["source"].as_str().unwrap();
        assert!(source == "live" || source == "embedded", "{source}");
        // live / embedded 两种模式都必须能装载同一份数据；API 面只增不减。
        assert!(
            check["data"]["api_surface"]["wasmMembers"]
                .as_u64()
                .is_some_and(|members| members >= 329),
            "the embedded API surface lost members"
        );
        assert_eq!(check["freshness"]["source"], source);
    }

    #[test]
    fn overview_matches_the_matrix() {
        let repo = repo::Repo::load();
        let overview = engine_overview();
        assert_eq!(overview["capabilities"]["totals"], repo.matrix["totals"]);
        assert_eq!(overview["api_surface"], repo.api["totals"]);
        assert_eq!(overview["demos"], repo.manifest["totals"]);
    }
}
