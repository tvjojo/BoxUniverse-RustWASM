//! AI 可读暴露面：`instructions` / 资源 / 提示词 / 工具元数据。
//!
//! 与舰队里的 universe-mcp 同构（手写 JSON-RPC 服务端）。这里的一切都是从工具与仓库数据
//! **派生**的，不另抄一份：工具目录取自 `tool_specs()`，能力 / API / demo 取自对应工具的返回。
//! 模型在这个仓里最容易犯的错是"把没证据的能力当成可用"和"凭记忆写 API 参数"，
//! 所以 instructions 与提示词都围绕这两条写。

use crate::repo::{self, Repo, Source};
use serde_json::{json, Value};

pub const MIME_MD: &str = "text/markdown";
pub const MIME_JSON: &str = "application/json";

/// 单个资源的字节上限；超了截断并提示改用对应工具取更小的切片。
const MAX_RES_BYTES: usize = 60_000;

pub const INSTRUCTIONS: &str = r#"boxengine-mcp —— BoxEngine（RustWASM）引擎认知服务（15 个工具，全部只读：不改文件、不跑构建）。

## 一、状态只认工具返回
- 能力的 real / partial / none 来自 capability-matrix.json（由测试文件是否存在推导），不是文档里的说法。
- README / 历史 PLAN 里"计划做""曾经宣称"的功能一律不算数。给用户的方案里只许出现 status = real 的能力。
- 每个工具结果都带 source：live = 读的是仓库磁盘上的最新文件；embedded = 编译期内嵌的快照。
  freshness 里标 stale 的生成文件比源码旧，结论要打折扣。

## 二、动手的顺序
做游戏 / 场景：`engine_overview` → `game_recipe {goal}` → `capability_get {id}` 确认证据
→ `api_get {symbol}` 拿准确签名与仓库里的真实调用点 → `demo_search {status:"real"}` 找能抄的页面
→ `boundaries` 避坑。拿不准参数就查，不要猜。
改引擎：`dev_guide {topic}` → `repo_status`（体积预算 / 生成文件是否过期）→ `api_search`（别重复造）
→ 改完重新生成三个 json 并跑 verify（流程见 dev_guide add-capability）。
复用 BoxUniverse：`reference_ports` 先查是否已移植 / 是不是候选，再按 dev_guide porting 的逐字复制规则做。

## 三、包的形态（别搞混）
- 核心包 pkg/：`@boxuniverse/boxengine`，Rust WebGL2 渲染器 + three.js 兼容层 + .boxscene SDK。
- 玩法包 gameplay-pkg/：从 BoxUniverse 移植的 RNG / 本地化 / 行为树 / 瓦片 / 2D 物理 / 导航，独立加载，
  与核心包不共享 Rust 类型，数值经 TypedArray 往来；只产出数据，不负责绘制。
- WebGPU（webgpu-pkg/）是 preview；BoxUniverse 旧格式不支持。

## 四、.boxscene
写场景文档前先 `boxscene_schema`，写完必过 `boxscene_validate`（与浏览器里的运行时同一份校验代码）。
规范 §6 列的"已知边界"不是已实现的功能。
"#;

// ─── 工具元数据：title + annotations（客户端分级放行）─────────────────────────
//
// 没有 readOnlyHint，客户端只能一律弹确认，模型也不敢批量调只读查询。
// 判据：只读 = 不写文件、不跑构建、不发网络请求 —— 本服务全部如此。

/// 工具标题（中文，给客户端分级放行与人类看）。
pub fn title_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "engine_overview" => "引擎总览",
        "capabilities_query" => "能力矩阵查询",
        "capability_get" => "能力详情与证据",
        "boundaries" => "已知边界清单",
        "api_search" => "API 检索",
        "api_get" => "API 详情与调用点",
        "demo_search" => "demo 检索",
        "game_recipe" => "玩法实施配方",
        "boxscene_validate" => ".boxscene 校验",
        "boxscene_schema" => ".boxscene 规范",
        "reference_ports" => "BoxUniverse 移植对照",
        "dev_guide" => "贡献者指南",
        "doc_read" => "读仓库文档",
        "repo_status" => "仓库体检",
        "self_check" => "服务自检",
        _ => return None,
    })
}

/// 给一条工具规格补 `title` / `annotations`；没登记的工具原样返回（单测会报警）。
pub fn enrich_spec(spec: &mut Value) {
    let Some(name) = spec.get("name").and_then(Value::as_str) else { return };
    let Some(title) = title_of(name) else { return };
    if let Some(object) = spec.as_object_mut() {
        object.insert("title".into(), json!(title));
        object.insert(
            "annotations".into(),
            json!({
                "title": title,
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false,
            }),
        );
    }
}

/// 一种调用情形下工具的返回形状：顶层键 → 含义。`sample` 是能跑通的参数，
/// 单测拿它真调一遍，保证这里写的键确实存在（工具目录不许过期）。
struct Case {
    // 只在测试里被真调；非测试构建里没读过，是正常的。
    #[cfg_attr(not(test), allow(dead_code))]
    sample: &'static str,
    keys: &'static [(&'static str, &'static str)],
}

struct Shape {
    tool: &'static str,
    cases: &'static [Case],
}

const fn case(sample: &'static str, keys: &'static [(&'static str, &'static str)]) -> Case {
    Case { sample, keys }
}

const SHAPES: &[Shape] = &[
    Shape { tool: "engine_overview", cases: &[case(r#"{}"#, &[
        ("name", "引擎名"), ("version", "MCP 包版本"), ("baseline", "验收后端与 preview 的划分"),
        ("truth_rule", "real 的判定规则"), ("capabilities", "能力统计 + 非真实能力清单 not_real"),
        ("demos", "demo 徽章统计"), ("api_surface", "各语言面的符号数"), ("wasm_packages", "三个 wasm 包及入口"),
        ("layout", "目录职责"), ("commands", "构建 / 测试命令"), ("docs", "主要文档"), ("data_source", "live / embedded"),
        ("next", "建议的下一步"),
    ])]},
    Shape { tool: "capabilities_query", cases: &[case(r#"{}"#, &[
        ("filters", "生效的筛选条件"), ("source", "live / embedded"), ("totals", "real / partial / none 总数"),
        ("areas", "按领域统计（仅无筛选时）"), ("matched", "命中数"), ("returned", "本次返回数"),
        ("status_meaning", "三种状态的含义"), ("missing_evidence_refs", "登记了但磁盘上不存在的证据文件"),
        ("capabilities", "条目：id / title / status / evidence"), ("next", "建议的下一步"),
    ])]},
    Shape { tool: "capability_get", cases: &[
        case(r#"{"id":"render.shadows"}"#, &[
            ("found", "true：能力存在"), ("capability", "状态、含义、逐条证据及是否仍在磁盘上"),
            ("related_demos", "相关 demo"), ("related_api", "相关 API"), ("related_boundaries", "相关已知边界"),
            ("source", "live / embedded"), ("next", "建议的下一步"),
        ]),
        case(r#"{"id":"render.nope"}"#, &[
            ("found", "false：没有这个能力"), ("error", "说明"), ("did_you_mean", "相近的能力 id"), ("next", "建议的下一步"),
        ]),
    ]},
    Shape { tool: "boundaries", cases: &[case(r#"{}"#, &[
        ("rule", "怎么用这份清单"), ("source", "live / embedded"), ("total", "清单总条数"), ("matched", "命中数"),
        ("returned", "本次返回数"), ("levels", "missing（完全没有）/ boundary（有但不完整）各多少"),
        ("items", "条目：level / title / text"),
    ])]},
    Shape { tool: "api_search", cases: &[case(r#"{"query":"shadow"}"#, &[
        ("query", "检索词"), ("surfaces", "五个 API 面的说明"), ("source", "live / embedded"),
        ("matched", "命中数"), ("returned", "本次返回数"), ("note", "签名来源与注意事项"),
        ("symbols", "条目：surface / owner / name / jsName / kind / signature / jsCall / doc / file / line"),
        ("next", "建议的下一步"),
    ])]},
    Shape { tool: "api_get", cases: &[
        case(r#"{"symbol":"set_shadow_cascades"}"#, &[
            ("found", "true：符号存在"), ("source", "live / embedded"), ("count", "同名符号数"),
            ("symbols", "完整条目：params（名 + 类型）/ returns / 文档 / file / line / usages（仓库里的真实调用点）"),
        ]),
        case(r#"{"symbol":"no_such_symbol_xyz"}"#, &[
            ("found", "false：没有这个符号"), ("error", "说明"), ("did_you_mean", "相近的符号名"), ("next", "建议的下一步"),
        ]),
    ]},
    Shape { tool: "demo_search", cases: &[case(r#"{}"#, &[
        ("filters", "生效的筛选条件"), ("source", "live / embedded"), ("totals", "徽章统计"), ("legend", "徽章含义"),
        ("matched", "命中数"), ("returned", "本次返回数"), ("warning", "返回里有非 real 页面时的提醒"),
        ("demos", "条目：path / status / renderer / kind / evidence / url"),
    ])]},
    Shape { tool: "game_recipe", cases: &[case(r#"{"goal":"带方向光阴影的 3D 场景"}"#, &[
        ("goal", "归一化后的目标"), ("source", "live / embedded"), ("matched_recipes", "命中的配方"),
        ("steps", "实施步骤"), ("capabilities", "real / partial 能力清单"), ("api", "要调的 API（surface / owner / name / jsCall）"),
        ("demos", "起步 demo"), ("not_available", "配方里目前没有证据的能力 / API / demo —— 不要用"),
        ("known_limits", "相关已知边界"), ("other_relevant_capabilities", "目标里其它词在矩阵里的 real 命中"),
        ("bootstrap", "起步代码片段"), ("warning", "没命中配方或存在缺失项时的提醒"), ("next", "建议的下一步"),
    ])]},
    Shape { tool: "boxscene_validate", cases: &[case(r#"{"scene":{"version":"1.0","scene":{"nodes":[]}}}"#, &[
        ("ok", "是否零错误"), ("validator", "校验器来源"), ("error_count", "错误数"), ("warning_count", "警告数"),
        ("errors", "错误：path / code / message"), ("warnings", "警告：path / code / message"), ("next", "建议的下一步"),
    ])]},
    Shape { tool: "boxscene_schema", cases: &[case(r#"{}"#, &[
        ("section", "summary / full"), ("source", "live / embedded"), ("spec", "规范的若干节原文"),
        ("codes", "错误码与警告码"), ("example", "已校验通过的最小示例"), ("example_validated", "示例确实通过校验"),
        ("next", "建议的下一步"),
    ])]},
    Shape { tool: "reference_ports", cases: &[case(r#"{}"#, &[
        ("reference", "参考仓是否定位到、比对模式"), ("query", "筛选词"), ("summary", "已移植 / 漂移 / 未移植 / 候选的数量"),
        ("ported", "已移植条目：crate / js / capability / deviations / upstream（逐文件比对结果）"),
        ("not_ported", "未移植条目：category / reason / siblings / native / source_check"),
        ("categories", "类别含义"), ("apps", "参考仓 apps/ 的说明"), ("data_source", "live / embedded"),
        ("rule", "移植规则"), ("next", "建议的下一步"),
    ])]},
    Shape { tool: "dev_guide", cases: &[
        case(r#"{"topic":"architecture"}"#, &[
            ("topic", "主题"), ("title", "标题"), ("commands", "构建 / 测试命令"),
            ("layers", "分层（仅 architecture）"), ("layout", "目录职责（仅 architecture）"), ("next", "建议的下一步"),
        ]),
        case(r#"{"topic":"add-capability"}"#, &[
            ("steps", "步骤（仅 add-capability / build-and-test）"), ("status_rule", "real / partial / none 的判定（仅 add-capability）"),
        ]),
    ]},
    Shape { tool: "doc_read", cases: &[
        case(r#"{}"#, &[
            ("note", "path 可带 #章节名"), ("readme_sections", "README 的章节清单"), ("primary", "主要文档"),
            ("embedded_only_note", "没定位到仓库时的提示"), ("docs", "docs/ 下的文档"), ("root_docs", "根目录文档"),
        ]),
        case(r#"{"path":"README.md","max_chars":500}"#, &[
            ("path", "读取的路径"), ("source", "live / embedded"), ("truncated", "是否截断"),
            ("headings", "标题清单"), ("text", "正文"),
        ]),
    ]},
    Shape { tool: "repo_status", cases: &[case(r#"{}"#, &[
        ("source", "live / embedded"), ("budget", "核心 wasm 体积预算"), ("packages", "三个 wasm 包的体积 / 预算 / 镜像"),
        ("generated", "三个生成文件是否过期"), ("toolchain", "工具链探测（需 probe_toolchain: true，否则为 null）"),
        ("notes", "发现的问题"), ("next", "建议的下一步"),
    ])]},
    Shape { tool: "self_check", cases: &[case(r#"{}"#, &[
        ("ok", "服务可用"), ("server", "服务名"), ("version", "版本"), ("mcp_protocol", "协议版本"),
        ("data", "仓库根 / 数据来源 / 三个生成文件的规模"), ("freshness", "生成文件是否过期"),
        ("protocol_surface", "工具 / 资源 / 提示词的统计与注解覆盖率"), ("tools", "工具名清单"),
    ])]},
];

fn shape_of(tool: &str) -> Option<&'static Shape> {
    SHAPES.iter().find(|shape| shape.tool == tool)
}

/// 有返回形状说明的工具数；必须等于工具数，否则 AI 会去猜返回里的键。
pub fn tool_dictionary_covered() -> usize {
    crate::tool_specs().iter().filter(|spec| shape_of(spec["name"].as_str().unwrap_or("")).is_some()).count()
}

/// 工具目录（资源 `boxengine://catalog/tools` 与 `boxengine://tools/index`）。
pub fn tool_catalog() -> Value {
    let tools: Vec<Value> = crate::tool_specs()
        .iter()
        .map(|spec| {
            let shape = shape_of(spec["name"].as_str().unwrap_or(""));
            // 多种调用情形的键取并集，保持首次出现的顺序。
            let mut returns: Vec<Value> = Vec::new();
            for (key, meaning) in shape.into_iter().flat_map(|s| s.cases.iter()).flat_map(|c| c.keys.iter()) {
                if !returns.iter().any(|r| r["key"] == *key) {
                    returns.push(json!({ "key": key, "meaning": meaning }));
                }
            }
            json!({
                "name": spec["name"],
                "title": spec["title"],
                "description": spec["description"],
                "required": spec.pointer("/inputSchema/required").cloned().unwrap_or(json!([])),
                "params": spec.pointer("/inputSchema/properties").cloned().unwrap_or(json!({})),
                "returns": returns,
            })
        })
        .collect();
    json!({
        "note": "全部只读。参数说明取自各工具的 inputSchema；returns 是真实返回里的顶层键（多种调用情形取并集）。",
        "start_here": "engine_overview → 按需选工具；排障用 self_check",
        "count": tools.len(),
        "tools": tools,
    })
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

fn call(name: &str, args: Value) -> String {
    match crate::call_tool(name, &args) {
        Ok(value) => pretty(&value),
        Err(error) => json!({ "error": error, "tool": name }).to_string(),
    }
}

/// 资源正文超限时截断（不切断 UTF-8 字符）。
pub fn truncate(text: String) -> String {
    if text.len() <= MAX_RES_BYTES {
        return text;
    }
    let mut end = MAX_RES_BYTES - 256;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n\n…（已截断；用对应工具带参数取更小的切片）", &text[..end])
}

fn source_name(repo: &Repo) -> &'static str {
    match repo.source() {
        Source::Live => "live",
        Source::Embedded => "embedded",
    }
}

/// 能力矩阵的紧凑版：只有 id 与状态，整份塞得进一个资源。
fn capabilities_compact() -> Value {
    let repo = Repo::load();
    let entries: Vec<Value> = repo.matrix["capabilities"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| json!([c["id"], c["status"]]))
        .collect();
    json!({
        "totals": repo.matrix["totals"],
        "areas": crate::capabilities::area_totals(&repo.matrix),
        "meaning": { "real": "有自动化测试证据", "partial": "只有源码 / demo 证据", "none": "没有证据" },
        "source": source_name(&repo),
        "capabilities": entries,
        "detail": "证据与相关项用 capability_get {id}",
    })
}

/// 一个 API 面的紧凑版：类型 → 成员名。
fn api_compact(surface: &str) -> Value {
    let repo = Repo::load();
    let data = &repo.api["surfaces"][surface];
    let js_name = |member: &Value| member["jsName"].as_str().or(member["name"].as_str()).unwrap_or("").to_string();
    let types: Vec<Value> = data["types"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|ty| json!({ "type": ty["name"], "members": ty["members"].as_array().into_iter().flatten().map(&js_name).collect::<Vec<_>>() }))
        .collect();
    json!({
        "surface": surface,
        "totals": data["totals"],
        "source": source_name(&repo),
        "types": types,
        "functions": data["functions"].as_array().into_iter().flatten().map(js_name).collect::<Vec<_>>(),
        "detail": "签名 / 文档 / 调用点用 api_get {symbol}",
    })
}

fn demos_compact(status: &str) -> Value {
    let repo = Repo::load();
    let pages: Vec<Value> = repo.manifest["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|page| page["status"] == status)
        .map(|page| json!([page["path"], page["renderer"]]))
        .collect();
    json!({
        "status": status,
        "meaning": crate::demos::legend()[status],
        "source": source_name(&repo),
        "serve": "node tools/serve.mjs → http://localhost:4173/<path>",
        "count": pages.len(),
        "pages": pages,
    })
}

fn ports_compact() -> Value {
    let full = crate::ports::report(&json!({})).unwrap_or(Value::Null);
    let ported: Vec<Value> = full["ported"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|port| json!({
            "id": port["id"], "crate": port["crate"], "kind": port["kind"], "js": port["js"],
            "capability": port["capability"], "deviations": port["deviations"],
            "upstream_check": port["upstream"]["status"],
        }))
        .collect();
    let candidates: Vec<Value> = full["not_ported"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["category"] == "candidate")
        .map(|item| json!({ "id": item["id"], "reason": item["reason"] }))
        .collect();
    json!({
        "reference": full["reference"],
        "summary": full["summary"],
        "ported": ported,
        "candidates": candidates,
        "categories": full["categories"],
        "apps": full["apps"],
        "detail": "未移植条目的原因与依赖用 reference_ports {query}",
    })
}

fn boundaries_markdown() -> String {
    let all = crate::capabilities::boundaries(&json!({"limit": 100})).unwrap_or(Value::Null);
    let mut out = String::from("# 已知边界（**不要**在生产中依赖）\n\n");
    out.push_str(all["rule"].as_str().unwrap_or(""));
    out.push_str("\n\n");
    for item in all["items"].as_array().into_iter().flatten() {
        let mark = if item["level"] == "missing" { "❌" } else { "⚠️" };
        out.push_str(&format!("- {mark} {}\n", item["text"].as_str().unwrap_or("")));
    }
    out
}

fn docs_index_markdown() -> String {
    let index = repo::doc_read(&json!({})).unwrap_or(Value::Null);
    let mut out = String::from("# 文档索引\n\n");
    out.push_str(index["note"].as_str().unwrap_or(""));
    out.push_str("\n\n");
    if let Some(note) = index["embedded_only_note"].as_str().filter(|s| !s.is_empty()) {
        out.push_str(note);
        out.push_str("\n\n");
    }
    for item in index["primary"].as_array().into_iter().flatten() {
        out.push_str(&format!("- `{}` —— {}\n", item["path"].as_str().unwrap_or(""), item["what"].as_str().unwrap_or("")));
    }
    for (section, title) in [("docs", "docs/"), ("root_docs", "根目录")] {
        let items: Vec<&str> = index[section].as_array().into_iter().flatten().filter_map(|d| d["path"].as_str()).collect();
        if !items.is_empty() {
            out.push_str(&format!("\n## {title}\n\n"));
            for path in items {
                out.push_str(&format!("- `{path}`\n"));
            }
        }
    }
    out
}

/// 百分号解码（URI 模板里的 `{path}` 可能被客户端编码，比如把 `/` 写成 `%2F`）。
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(byte) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// `doc_read` 的结果还原成 markdown（标题行保留原样，方便客户端渲染）。
fn markdown_page(page: &Value) -> String {
    let text = page["text"].as_str().unwrap_or("");
    if page["truncated"] == true {
        format!("{text}\n\n…（{}）", page["note"].as_str().unwrap_or("已截断"))
    } else {
        text.to_string()
    }
}

pub fn list_resources() -> Value {
    json!({ "resources": [
        { "uri": "boxengine://overview", "name": "引擎总览", "mimeType": MIME_JSON,
          "description": "engine_overview 的结果：基线、能力统计、包形态、目录、命令" },
        { "uri": "boxengine://catalog/tools", "name": "工具目录", "mimeType": MIME_JSON,
          "description": "每个工具的参数与返回形状" },
        { "uri": "boxengine://capabilities", "name": "能力矩阵（紧凑）", "mimeType": MIME_JSON,
          "description": "全部能力的 id 与状态；证据用 capability_get" },
        { "uri": "boxengine://boundaries", "name": "已知边界", "mimeType": MIME_MD,
          "description": "README「尚未实现」清单（markdown）" },
        { "uri": "boxengine://api/wasm", "name": "核心 wasm API（紧凑）", "mimeType": MIME_JSON,
          "description": "BoxEngineWasm 的类型与成员名；签名用 api_get" },
        { "uri": "boxengine://api/gameplay", "name": "玩法包 API（紧凑）", "mimeType": MIME_JSON,
          "description": "gameplay-pkg 的类型与成员名；签名用 api_get" },
        { "uri": "boxengine://demos/real", "name": "real demo 清单", "mimeType": MIME_JSON,
          "description": "有自动化测试证据的 demo 页面" },
        { "uri": "boxengine://ports", "name": "BoxUniverse 移植对照（紧凑）", "mimeType": MIME_JSON,
          "description": "已移植 / 候选 / 类别统计" },
        { "uri": "boxengine://docs/index", "name": "文档索引", "mimeType": MIME_MD,
          "description": "README 章节、docs/、ADR、Spike、计划" },
        { "uri": "boxengine://dev/contributing", "name": "贡献指南", "mimeType": MIME_JSON,
          "description": "新增能力的端到端流程 + 仓库约定" },
        { "uri": "boxengine://status", "name": "仓库体检", "mimeType": MIME_JSON,
          "description": "体积预算 / 生成文件是否过期（不含工具链探测）" },
    ]})
}

pub fn list_templates() -> Value {
    json!({ "resourceTemplates": [
        { "uriTemplate": "boxengine://docs/{path}", "name": "仓库文档", "mimeType": MIME_MD,
          "description": "读一份文档，path 可带 #章节名，如 docs/BOXSCENE.md 或 README.md#已验证可用" },
        { "uriTemplate": "boxengine://capability/{id}", "name": "能力详情", "mimeType": MIME_JSON,
          "description": "同 capability_get，如 boxengine://capability/render.shadows" },
        { "uriTemplate": "boxengine://api/{symbol}", "name": "API 详情", "mimeType": MIME_JSON,
          "description": "同 api_get（不含调用点扫描），如 boxengine://api/set_shadow_cascades" },
    ]})
}

/// 读一个资源，返回 (mimeType, 正文)。
pub fn read_resource(uri: &str) -> Result<(String, String), String> {
    let static_resource = match uri {
        "boxengine://overview" => Some((MIME_JSON, call("engine_overview", json!({})))),
        "boxengine://catalog/tools" => Some((MIME_JSON, pretty(&tool_catalog()))),
        "boxengine://capabilities" => Some((MIME_JSON, pretty(&capabilities_compact()))),
        "boxengine://boundaries" => Some((MIME_MD, boundaries_markdown())),
        "boxengine://api/wasm" => Some((MIME_JSON, pretty(&api_compact("wasm")))),
        "boxengine://api/gameplay" => Some((MIME_JSON, pretty(&api_compact("gameplay")))),
        "boxengine://demos/real" => Some((MIME_JSON, pretty(&demos_compact("real")))),
        "boxengine://ports" => Some((MIME_JSON, pretty(&ports_compact()))),
        "boxengine://docs/index" => Some((MIME_MD, docs_index_markdown())),
        "boxengine://dev/contributing" => Some((MIME_JSON, format!(
            "{}\n\n{}\n",
            call("dev_guide", json!({"topic": "add-capability"})),
            call("dev_guide", json!({"topic": "conventions"}))
        ))),
        "boxengine://status" => Some((MIME_JSON, call("repo_status", json!({})))),
        _ => None,
    };
    let (mime, body) = match static_resource {
        Some(found) => found,
        None => return read_template(uri),
    };
    Ok((mime.to_string(), truncate(body)))
}

/// 模板资源：`boxengine://docs/{path}`、`capability/{id}`、`api/{symbol}`。
fn read_template(uri: &str) -> Result<(String, String), String> {
    let owned = |mime: &str, body: String| Ok((mime.to_string(), truncate(body)));
    if let Some(path) = uri.strip_prefix("boxengine://docs/") {
        let page = repo::doc_read(&json!({ "path": percent_decode(path), "max_chars": repo::MAX_DOC_CHARS }))?;
        return owned(MIME_MD, markdown_page(&page));
    }
    if let Some(id) = uri.strip_prefix("boxengine://capability/") {
        let result = crate::capabilities::get(&json!({ "id": percent_decode(id) }))?;
        if result["found"] != true {
            return Err(result["error"].as_str().unwrap_or("没有这个能力").to_string());
        }
        return owned(MIME_JSON, pretty(&result));
    }
    if let Some(symbol) = uri.strip_prefix("boxengine://api/") {
        let result = crate::api::get(&json!({ "symbol": percent_decode(symbol), "usages": false }))?;
        if result["found"] != true {
            return Err(format!("没有符号 {symbol}；相近的有 {:?}", result["did_you_mean"]));
        }
        return owned(MIME_JSON, pretty(&result));
    }
    Err(format!(
        "未知资源: {uri}（静态资源见 resources/list；模板见 boxengine://docs/{{path}} / boxengine://capability/{{id}} / boxengine://api/{{symbol}}）"
    ))
}

pub fn list_prompts() -> Value {
    json!({ "prompts": [
        { "name": "build-game", "title": "用已验证的能力做游戏",
          "description": "由玩法目标反推步骤，只采用有测试证据的能力，逐项核对 API 与边界。",
          "arguments": [
            { "name": "goal", "description": "要做的游戏 / 场景，一句话", "required": true }
          ]},
        { "name": "migrate-from-threejs", "title": "从 three.js 迁移",
          "description": "把 three.js 代码迁到 BoxEngine：先查兼容层覆盖面，再按 real demo 改写。",
          "arguments": [
            { "name": "code", "description": "要迁移的代码或用到的类名清单（可省略）", "required": false }
          ]},
        { "name": "add-capability", "title": "给引擎加能力",
          "description": "从实现到登记证据的端到端流程，遵守真相文化与体积预算。",
          "arguments": [
            { "name": "title", "description": "要加的能力", "required": true }
          ]},
        { "name": "port-from-boxuniverse", "title": "移植 BoxUniverse 的 crate",
          "description": "先查移植对照表，再按逐字复制规则落地并登记偏离。",
          "arguments": [
            { "name": "crate", "description": "参考仓里的 crate 名，如 boxuniverse-bvh", "required": true }
          ]},
        { "name": "audit-claims", "title": "核对能力说法",
          "description": "逐条核对「某能力可用」的说法有没有测试证据，用于写文档 / 作答之前。",
          "arguments": [
            { "name": "claims", "description": "要核对的说法，一行一条", "required": true }
          ]}
    ]})
}

pub fn get_prompt(name: &str, args: &Value) -> Result<Value, String> {
    let arg = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("(未指定)").to_string();
    let (description, body) = match name {
        "build-game" => {
            let goal = arg("goal");
            ("用已验证的能力做游戏", format!(
                "目标：{goal}\n\n\
只用**有自动化测试证据**的能力。按顺序：\n\
1. `game_recipe {{goal:\"{goal}\"}}` 拿步骤、要调的 API、起步代码；`not_available` 里的东西不要用。\n\
2. `capabilities_query` / `capability_get {{id}}` 逐项确认 status = real，证据文件真实存在。\n\
3. `api_get {{symbol}}` 取准确签名与仓库里的真实调用点 —— 不要凭记忆写参数。\n\
4. `demo_search {{status:\"real\"}}` 找可以抄的页面（先 node tools/serve.mjs 再打开 url）。\n\
5. `boundaries` 过一遍相关边界。\n\
6. 场景用 .boxscene 时：`boxscene_schema` 取格式 → 写完 `boxscene_validate` 校验。\n\n\
包形态：核心 pkg/（`@boxuniverse/boxengine`，Rust WebGL2）；玩法包 gameplay-pkg/ 独立加载、只产出数据；WebGPU 是 preview。"
            ))
        }
        "migrate-from-threejs" => {
            let code = arg("code");
            ("从 three.js 迁移到 BoxEngine", format!(
                "要迁移的代码 / 类名：{code}\n\n\
1. `engine_overview` 看 baseline（验收后端是 Rust WebGL2）与 wasm_packages。\n\
2. 用到的每个类 / 方法：`api_search {{surface:\"js\"}}`。three.js 兼容层是子集 —— 查不到的符号就是不支持，\
不要猜一个「差不多」的写法。\n\
3. `demo_search {{renderer:\"three-compat-wasm\"}}` 看兼容层页面怎么写；`demo_search {{status:\"real\"}}` 看 Rust 渲染路径的页面。\n\
4. `boundaries {{query:\"兼容\"}}` 与 `boundaries {{query:\"渲染路径\"}}` 看兼容层的边界。\n\
5. 迁完在浏览器里跑页面，并用 `npm --prefix js run test:e2e` 做像素级验证。\n\n\
铁律：不要往 js/src 里加 gl.* 调用；渲染归 Rust，TS 只留 façade / 控制器 / DOM。"
            ))
        }
        "add-capability" => {
            let title = arg("title");
            ("给引擎加能力", format!(
                "目标：给引擎加「{title}」。\n\n\
1. `dev_guide {{topic:\"add-capability\"}}` —— 端到端流程（实现 → wasm32 → e2e → demo → 矩阵 → 文档）。\n\
2. `dev_guide {{topic:\"conventions\"}}` —— 真相文化 / 体积预算 / JS 零 GL / 五件套。\n\
3. 先查重：`api_search {{query:\"…\"}}` 有没有现成符号；`capabilities_query` 与 `boundaries` 看是不是已登记的缺口。\n\
4. 体积：`repo_status` 看核心包余量（预算 2560 KB）；不够就做成独立包（gameplay-pkg/ 那样）。\n\
5. BoxUniverse 已有同类 crate 的话：`reference_ports` → `dev_guide {{topic:\"porting\"}}`。\n\n\
做完必须：重新生成 capability-matrix / demo-manifest / api-surface，并跑通 verify（见 `dev_guide {{topic:\"build-and-test\"}}`）。\
没有自动化测试证据的能力不许标 real。"
            ))
        }
        "port-from-boxuniverse" => {
            let crate_name = arg("crate");
            ("移植 BoxUniverse 的 crate", format!(
                "目标：把 BoxUniverse 的 `{crate_name}` 移植到 web。\n\n\
1. `reference_ports {{query:\"{crate_name}\"}}` —— 是否已移植、类别、源码里的依赖声明。\n\
2. `dev_guide {{topic:\"porting\"}}` —— 逐字复制规则（只改 crate 路径 / 数学类型 / Entity / 时钟 / 原生 dev-dependency）。\n\
3. 依赖必须已满足（glam 或已移植 crate）；否则先移植依赖。\n\
4. 落地：新建 crates/boxengine-<name>（头部写来源与改动清单）→ `cargo test -p <crate>` → \
`cargo check --target wasm32-unknown-unknown -p <crate>` → 要给 JS 用就在 boxengine-gameplay-wasm 加绑定 → 重新生成三个 json。\n\
5. 完成后在 crates/boxengine-mcp/src/ports.rs 登记：allowed_diff 必须与逐行比对的结果完全一致（有单测守着）。\n\n\
不要在移植提交里顺手「修」上游的逻辑；发现问题记进计划文档的待办。"
            ))
        }
        "audit-claims" => {
            let claims = arg("claims");
            ("核对能力说法有没有证据", format!(
                "逐条核对下面的说法有没有**自动化测试证据**：\n\n{claims}\n\n\
对每一条：\n\
1. 找到对应能力：`capabilities_query {{query:\"关键字\"}}` → `capability_get {{id}}`，看 evidence 里的文件是否真实存在。\n\
2. API 是否存在：`api_get {{symbol}}`；在哪个包（wasm / gameplay / js / node / php）。\n\
3. 是否踩了已知边界：`boundaries`。\n\n\
判定只有三种，并写明证据文件：有证据（real）/ 部分证据（partial）/ 没有证据。\
没有证据的说法不许写成「可用」，最多写「有源码但未验证」。"
            ))
        }
        other => {
            return Err(format!(
                "未知 prompt：{other}。可用：build-game / migrate-from-threejs / add-capability / port-from-boxuniverse / audit-claims"
            ))
        }
    };
    Ok(json!({
        "description": description,
        "messages": [ { "role": "user", "content": { "type": "text", "text": body } } ]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_titled_and_has_a_true_return_shape() {
        let specs = crate::tool_specs();
        for spec in &specs {
            let name = spec["name"].as_str().unwrap();
            assert!(title_of(name).is_some(), "{name} 没有标题");
            let Some(shape) = shape_of(name) else {
                panic!("{name} 没有返回形状说明（SHAPES）");
            };
            assert!(!shape.cases.is_empty());
            // 真调一遍：说明里列的每个键都必须在返回里，工具目录不许过期。
            for case in shape.cases {
                let args: Value = serde_json::from_str(case.sample).unwrap();
                let result = crate::call_tool(name, &args).unwrap_or_else(|error| panic!("{name} 用 {:?} 调用失败: {error}", case.sample));
                for (key, _) in case.keys {
                    assert!(result.get(key).is_some(), "{name} 用 {:?} 调用的返回里没有键 {key}", case.sample);
                }
            }
        }
        assert_eq!(tool_dictionary_covered(), specs.len());
        // 反向：SHAPES 里没有已下线的工具。
        for shape in SHAPES {
            assert!(specs.iter().any(|s| s["name"] == shape.tool), "{} 不在工具清单里", shape.tool);
        }
    }

    #[test]
    fn catalog_and_resources_read_back() {
        let catalog = tool_catalog();
        assert_eq!(catalog["count"], 15);
        for tool in catalog["tools"].as_array().unwrap() {
            assert!(!tool["returns"].as_array().unwrap().is_empty(), "{} 没有 returns", tool["name"]);
            assert!(tool["params"].is_object());
        }
        let listed = list_resources()["resources"].as_array().unwrap().clone();
        assert_eq!(listed.len(), 11);
        for resource in &listed {
            let uri = resource["uri"].as_str().unwrap();
            let (mime, body) = read_resource(uri).unwrap_or_else(|error| panic!("{uri} 读不出: {error}"));
            assert_eq!(mime, resource["mimeType"].as_str().unwrap());
            assert!(body.len() > 40, "{uri} 内容过短");
            assert!(!body.contains("\"error\":"), "{uri} 里有工具报错: {}", &body[..body.len().min(300)]);
        }
        let (mime, body) = read_resource("boxengine://boundaries").unwrap();
        assert_eq!(mime, MIME_MD);
        assert!(body.contains("BoxUniverse 旧格式兼容") && body.contains("❌"));
        let caps: Value = serde_json::from_str(&read_resource("boxengine://capabilities").unwrap().1).unwrap();
        assert_eq!(caps["capabilities"].as_array().unwrap().len(), Repo::load().matrix["capabilities"].as_array().unwrap().len());
        assert!(read_resource("boxengine://nope").unwrap_err().contains("未知资源"));
    }

    #[test]
    fn templates_resolve_and_decode() {
        assert_eq!(percent_decode("docs/plan/a%20b.md"), "docs/plan/a b.md");
        assert_eq!(percent_decode("docs%2FBOXSCENE.md"), "docs/BOXSCENE.md");
        assert_eq!(percent_decode("100%"), "100%");
        let templates = list_templates()["resourceTemplates"].as_array().unwrap().clone();
        assert_eq!(templates.len(), 3);
        let (mime, body) = read_resource("boxengine://docs/README.md#尚未实现（**不要**在生产中依赖）").unwrap();
        assert_eq!(mime, MIME_MD);
        assert!(body.contains("BoxUniverse 旧格式兼容"));
        let (mime, body) = read_resource("boxengine://capability/render.shadows").unwrap();
        assert_eq!(mime, MIME_JSON);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["found"], true);
        let (_, body) = read_resource("boxengine://api/set_shadow_cascades").unwrap();
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["found"], true);
        assert!(read_resource("boxengine://docs/nope.md").is_err());
        assert!(read_resource("boxengine://capability/render.nope").is_err());
        assert!(read_resource("boxengine://api/no_such_symbol_xyz").is_err());
    }

    #[test]
    fn truncate_keeps_whole_characters() {
        let long = "汉".repeat(MAX_RES_BYTES / 3 + 100);
        let cut = truncate(long);
        assert!(cut.ends_with("取更小的切片）"));
        assert!(cut.len() <= MAX_RES_BYTES);
        let short = "短".to_string();
        assert_eq!(truncate(short.clone()), short);
    }

    /// 提示词里按工具名写的东西必须真的存在：下划线标识符要么是工具，要么在白名单里
    /// （返回键 / 字件名）。改了工具名而忘了改提示词，这条会报。
    #[test]
    fn prompts_render_and_only_name_real_tools() {
        let tools: Vec<String> = crate::tool_specs().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        let allow = ["not_available", "allowed_diff", "wasm_packages"];
        let prompts = list_prompts()["prompts"].as_array().unwrap().clone();
        assert_eq!(prompts.len(), 5);
        for prompt in &prompts {
            let name = prompt["name"].as_str().unwrap();
            let sample = json!(prompt["arguments"].as_array().unwrap().iter().map(|a| (a["name"].as_str().unwrap(), "示例")).collect::<std::collections::BTreeMap<_, _>>());
            let rendered = get_prompt(name, &sample).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(rendered["messages"][0]["role"], "user");
            let text = rendered["messages"][0]["content"]["text"].as_str().unwrap();
            assert!(text.contains("示例"), "{name} 没有把参数写进提示词");
            for token in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                if token.contains('_') && !tools.iter().any(|t| t == token) {
                    assert!(allow.contains(&token), "{name} 的提示词提到了不存在的工具 / 标识符 {token:?}");
                }
            }
        }
        assert!(get_prompt("nope", &json!({})).is_err());
    }
}
