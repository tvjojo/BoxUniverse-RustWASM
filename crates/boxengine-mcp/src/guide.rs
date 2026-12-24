//! 给引擎贡献者的指南：架构、约定、新增能力的流程、构建与测试、移植规则、本 MCP 的用法。
//!
//! 这些是"怎么在本仓工作"的知识，不是能力事实 —— 能力事实一律引导回
//! `capabilities_query` / `boundaries`，避免这里出现第二份真相。目录职责、构建命令
//! 都会被单测对着磁盘核一遍（见 [`layout`] / [`commands`]）。

use serde_json::{json, Value};

/// 目录 → 职责。键是仓库相对路径；`{a,b}` 形式是同职责的一组 crate。
pub fn layout() -> Value {
        json!({
        "crates/boxengine-wasm": "★ wasm-bindgen 绑定 + Rust WebGL2 渲染器（webgl2.rs）+ 批量边界（boundary.rs）；构建为核心包 pkg/",
        "crates/boxengine-core": "引擎生命周期、日志、性能、场景图内核",
        "crates/boxengine-physics": "自研 3D 物理（受控子集，见 Spike 4）",
        "crates/boxengine-loader": "glTF 2.0 + Draco / KTX2 / meshopt + RGBE / EXR 解码",
        "crates/boxengine-format": "★ .boxscene v1 类型 + Rust / TS 双端同码校验",
        "crates/boxengine-shader": "材质着色器库：WGSL 是唯一源，build.rs 用 naga 转成 GLSL ES 3.00 并内嵌（着色器编译器不进 WASM）",
        "crates/boxengine-render": "渲染抽象层（骨架，未接入渲染路径）",
        "crates/boxengine-scene": "场景 / 相机 / 灯光 / 材质 / 变换的数据结构",
        "crates/boxengine-mesh": "网格几何与顶点布局",
        "crates/boxengine-particle": "粒子系统数据结构",
        "crates/boxengine-animation": "动画剪辑 / 关键帧 / 骨骼",
        "crates/boxengine-{camera,light,material,audio}": "占位 crate（lib.rs 只有一行注释）：没有独立的 API，能力在 boxengine-wasm / scene 里",
        "crates/boxengine-wgpu-spike": "WebGPU preview（独立 wasm 包 webgpu-pkg/，未整体接入场景 / 资产管线）",
        "crates/boxengine-{ecs,random,localization,ai,tilemap,physics2d,nav}": "从 BoxUniverse 逐字移植的纯 Rust 玩法 crate",
        "crates/boxengine-gameplay-wasm": "玩法包绑定（RNG / 本地化 / 行为树 / 瓦片 / 2D 物理 / 导航）→ gameplay-pkg/",
        "crates/boxengine-mcp": "本 MCP 服务器（stdio JSON-RPC，只读）",
        "js/src": "TypeScript façade（three.js 兼容层 compat/、format/、sdk/、node/）；不允许 gl.* 调用",
        "js/tests": "Vitest 单元测试",
        "js/e2e": "Playwright 像素级验证（真实浏览器 + 像素回读）",
        "php/src": "PHP SDK（SceneBuilder / Engine / AssetLoader）",
        "php/tests": "PHP SDK 测试（无 PHPUnit 依赖）",
        "examples/rust": "★ Rust 渲染路径的 demo（wasm-webgl2）",
        "examples/compat": "three.js 兼容层 demo（three-compat-wasm）",
        "examples/webgpu": "WebGPU preview demo",
        "examples": "全部 demo 页；真实性徽章见 demo-manifest.json",
        "testdata/boxscene": ".boxscene 的 Rust / TS 共享校验夹具",
        "tools": "生成与校验脚本：能力矩阵、demo 清单与徽章、API 面、静态服务器、wasm 优化、包镜像",
        "docs/BOXSCENE.md": "★ .boxscene v1 规范 + 校验码 + 安全策略",
        "docs/CAPABILITIES.md": "设备能力检测 / 回退策略与 API",
        "docs/XR-ACCEPTANCE.md": "VR / AR 真机验收清单与诊断",
        "docs/plan": "路线图与实施计划（含移植与 MCP 的计划）",
        "docs/adr": "架构决策记录",
        "docs/spikes": "Spike 报告",
        "gallery.html": "全部 demo 的来源 / 徽章 / 筛选画廊",
        "capability-matrix.json": "由测试证据推导的能力状态（tools/build-capability-matrix.mjs 生成，不许手改）",
        "demo-manifest.json": "每个 HTML 的真实性徽章（tools/build-demo-manifest.mjs 生成，不许手改）",
        "api-surface.json": "API 面（tools/build-api-surface.mjs 生成，不许手改）",
    })
}

/// 命令 → 作用。单测会核对其中的脚本 / 入口在仓库里真实存在。
pub fn commands() -> Value {
        json!({
        "rust_check": "cargo check --workspace",
        "rust_tests": "cargo test --workspace（单元 + 集成 + doctest）",
        "wasm_check": "cargo check --target wasm32-unknown-unknown -p <crate>",
        "build_wasm": "npm --prefix js run build:wasm（wasm-pack → wasm-opt → 镜像到 js/pkg/）",
        "build_gameplay": "npm --prefix js run build:gameplay（玩法包 → gameplay-pkg/ → wasm-opt → 镜像到 js/gameplay-pkg/）",
        "build_webgpu": "npm --prefix js run build:webgpu（WebGPU preview → webgpu-pkg/）",
        "build_js": "npm --prefix js run build:js（tsc + 浏览器 bundle）",
        "build_all": "build.bat（Windows）/ ./build.sh（一键：check → wasm → npm build → 测试）",
        "js_tests": "npm --prefix js test（Vitest）",
        "e2e": "npm --prefix js run test:e2e（Playwright；需先构建 wasm 与 JS）",
        "php_tests": "php php/tests/run.php",
        "serve": "node tools/serve.mjs → http://localhost:4173/gallery.html",
        "verify_demos": "node tools/verify-demos.mjs（清单覆盖每个 HTML）",
        "verify_matrix": "node tools/verify-capability-matrix.mjs（重新生成并比对，过期即失败）",
        "regen_api_surface": "node tools/build-api-surface.mjs（--check 只校验）",
        "mcp": "cargo run -p boxengine-mcp --release；单次直调 boxengine-mcp --once <tool> '<json>'",
    })
}

fn architecture() -> Value {
    json!({
        "title": "架构分层",
        "layers": [
            { "layer": "Rust 内核 + Rust 渲染器", "where": "crates/boxengine-*", "rule": "场景图、动画、裁剪、物理、资产、WebGL2 渲染都在 Rust；TS 只保留 façade、控制器、DOM 与 XR 桥接" },
            { "layer": "wasm 边界", "where": "crates/boxengine-wasm/src/boundary.rs", "rule": "本地镜像 + 每帧批量提交 + 脏标记；不要逐属性跨边界调用" },
            { "layer": "JS façade", "where": "js/src", "rule": "js/src 里不允许 gl.* 调用（架构测试 js/tests/architecture.test.ts 守着）" },
            { "layer": "SDK", "where": "js/src/sdk、js/src/node、php/src", "rule": ".boxscene 文档 → 自包含 HTML；Rust / TS / PHP 三端校验码一致" },
            { "layer": "玩法包", "where": "crates/boxengine-gameplay-wasm → gameplay-pkg/", "rule": "与核心 wasm 模块不共享 Rust 类型，数值经 JS 以 TypedArray 往来；只产出数据，不绘制" },
        ],
        "layout": layout(),
        "evidence_chain": "功能 → Rust / TS 单测 → e2e（像素回读）→ demo 页 → demo-manifest 徽章 → capability-matrix 状态",
        "next": [
            "dev_guide {topic:\"conventions\"}",
            "doc_read {path:\"README.md#项目结构\"}",
            "api_search {query:\"…\"}",
        ],
    })
}

fn conventions() -> Value {
    json!({
        "title": "仓库约定",
        "rules": [
            { "rule": "真相文化", "detail": "没有自动化测试证据的能力一律不算 real。README「已验证可用」与 capability-matrix.json 由测试推导；历史上宣称过但没接线的功能已被审计纠正（PLAN.md 顶部有警示）。不要在文档 / README 里写没有证据的能力。" },
            { "rule": "生成文件不许手改", "detail": "capability-matrix.json / demo-manifest.json / api-surface.json 由 tools/ 脚本生成；改了源码就重新生成并一起提交，CI 会比对。" },
            { "rule": "核心 wasm 体积预算", "detail": "pkg/boxengine_wasm_bg.wasm 预算 2560 KB（2.5 MiB），当前约 2443 KB。新功能默认进独立包（gameplay-pkg/、webgpu-pkg/），不要往核心包里塞；repo_status 可以看余量。" },
            { "rule": "JS 零 GL", "detail": "渲染走 Rust；js/src 不得出现 gl.* 调用。" },
            { "rule": "每个功能五件套", "detail": "API + 类型 + 测试 + 文档 + dispose()；每个 demo 必须真实可运行，禁止 UI 模拟冒充引擎能力。" },
            { "rule": "历史 demo 不手改", "detail": "examples/ 下的历史页面保持原样，真实性徽章由 tools/build-demos.mjs 构建期注入。" },
            { "rule": "移植走逐字复制", "detail": "从 BoxUniverse 移植 crate 时源码逐字复制，只改 crate 路径 / 数学类型 / Entity / 时钟 / 原生 dev-dependency；与上游的偏离在 MCP 的 ports.rs 里登记并由单测逐行比对。详见 dev_guide {topic:\"porting\"}。" },
            { "rule": "边界要写出来", "detail": "功能有不支持的情况时，写进 README「尚未实现（不要在生产中依赖）」，让 boundaries 工具能查到。" },
            { "rule": "大模型先问 MCP", "detail": "动引擎之前先用 boxengine-mcp 查能力状态、API 签名与边界，不要凭记忆或旧文档下结论。" },
        ],
        "next": [
            "dev_guide {topic:\"add-capability\"}",
            "boundaries",
        ],
    })
}

fn add_capability() -> Value {
    json!({
        "title": "新增一个能力（端到端）",
        "steps": [
            "在 Rust 里实现：能进核心就进 boxengine-wasm；否则新建 crate + 独立 wasm 包（参考 boxengine-gameplay-wasm）。写 host 单测（cargo test -p <crate>）",
            "过 wasm32：cargo check --target wasm32-unknown-unknown -p <crate>；绑定层返回 TypedArray / 标量，找不到返回 None 而不是 panic",
            "加 e2e：js/e2e/*.spec.ts 用真实浏览器 + 像素回读验证（不是只看 DOM）",
            "加 demo 页：examples/rust/<name>.html（或 compat/ / webgpu/）；在 tools/demo-manifest-lib.mjs 或 tools/build-demo-manifest.mjs 登记，证据说明写清由哪个测试验证",
            "登记能力：在 tools/build-capability-matrix.mjs 的 capabilities 数组加 { id, title, evidence:[{type:'unit-test' | 'e2e' | 'demo', ref}] } —— 证据文件必须真实存在，状态由脚本推导",
            "重新生成：node tools/build-capability-matrix.mjs、node tools/build-demo-manifest.mjs、node tools/build-api-surface.mjs",
            "校验：node tools/verify-demos.mjs、node tools/verify-capability-matrix.mjs、node tools/build-api-surface.mjs --check",
            "文档：README「已验证可用」加一行（能力 + 证据）；有不支持的情况就写进「尚未实现」；CHANGELOG 记一条",
            "提交前：cargo test --workspace、npm --prefix js test；核心包体积不超预算（repo_status）",
        ],
        "status_rule": "real = 至少一个 unit-test / e2e 证据；partial = 只有源码 / demo；none = 没有证据。脚本自动判定，不许手标。",
        "next": [
            "dev_guide {topic:\"build-and-test\"}",
            "repo_status",
            "capabilities_query {area:\"…\"}",
        ],
    })
}

fn build_and_test() -> Value {
    json!({
        "title": "构建与测试",
        "commands": commands(),
        "order": [
            "cargo check --workspace（host 编译）",
            "cargo test --workspace（Rust 单测：核心 crate、玩法 crate、MCP 登记表核对）",
            "cargo check --target wasm32-unknown-unknown -p <crate>（wasm 目标编译）",
            "构建 wasm 包：build:wasm / build:gameplay / build:webgpu（wasm-pack → wasm-opt → 镜像到 js/）",
            "npm --prefix js run build:js（tsc + 浏览器 bundle）",
            "npm --prefix js test（Vitest）；npm --prefix js run test:e2e（Playwright，像素回读）",
            "php php/tests/run.php（PHP SDK）",
            "node tools/verify-demos.mjs、node tools/verify-capability-matrix.mjs、node tools/build-api-surface.mjs --check",
        ],
        "what_each_layer_proves": {
            "cargo_test": "Rust 逻辑正确；玩法 crate 的测试是随上游源码一起移植的",
            "wasm32_check": "能在 wasm32-unknown-unknown 上编译（没有线程 / Instant 之类原生依赖）",
            "vitest": "TS façade 逻辑、.boxscene 校验器与 Rust 同码、架构规则（js 零 gl）",
            "playwright_e2e": "真实浏览器里的渲染结果（像素回读）；是能力矩阵里 e2e 证据的来源",
            "php_tests": "PHP SDK",
            "verify_scripts": "三个生成文件与源码一致（真相文件没过期）",
        },
        "ci": {
            "file": ".github/workflows/ci.yml",
            "jobs": {
                "rust": "cargo check + cargo test",
                "javascript": "typecheck + Vitest + 构建 JS 与 bundle",
                "demos": "verify-demos + 构建（徽章注入）+ verify-capability-matrix + api-surface --check",
                "wasm": "构建核心 / 玩法 / WebGPU wasm 包并上传产物",
                "e2e": "下载产物后跑 Playwright",
            },
        },
        "next": [
            "repo_status {probe_toolchain:true}",
            "dev_guide {topic:\"add-capability\"}",
        ],
    })
}

fn porting() -> Value {
    json!({
        "title": "从 BoxUniverse（原生 Rust 引擎）移植 crate 到 web",
        "why_it_works": "参考仓的游戏向 crate 对兄弟 crate 耦合极浅：boxuniverse-math 只是 re-export glam（同版本 0.29），用到 boxuniverse-ecs 的几个 crate 只用 Entity 一个类型。",
        "rules": [
            "源码逐字复制：只允许改 5 类东西 —— crate 路径（boxuniverse_* → boxengine_*）、数学类型（→ glam）、Entity（→ boxengine_ecs::Entity，同形）、std::time::Instant（→ 遥测时钟垫片：wasm32 上读数为 0 = 未测量）、原生 dev-dependency（criterion 基准不进第一批）",
            "测试随源码走：#[cfg(test)] 与 tests/ 原样保留并全部通过，作为能力矩阵的 unit-test 证据",
            "双目标通过：host cargo test 与 wasm32-unknown-unknown cargo check",
            "不改语义：发现上游 bug 不在移植提交里顺手改，记进计划文档的待办",
            "注明来源：lib.rs 头部写明来源 crate、日期、许可证（同为 Apache-2.0）与改动清单",
            "不进核心包：玩法 crate 经 boxengine-gameplay-wasm 构建成独立的 gameplay-pkg/",
            "登记偏离：在 crates/boxengine-mcp/src/ports.rs 写明每个文件与上游相差几行；单测会在有参考仓检出时逐行比对，对不上就失败",
        ],
        "not_portable": "render（wgpu / glow / rayon）、core / platform（winit）、ecs 全量（rayon）、script（mlua）、audio（rodio）、network（tokio）、editor（egui）—— 完整清单与原因见 reference_ports",
        "plan": "docs/plan/2026-12-WEB-PORT-AND-MCP.md",
        "next": [
            "reference_ports",
            "dev_guide {topic:\"build-and-test\"}",
        ],
    })
}

fn mcp() -> Value {
    json!({
        "title": "本 MCP 的用法",
        "start": "engine_overview 一次拿到全局；然后按问题选工具",
        "when_building_a_game": [
            "game_recipe {goal}",
            "capabilities_query / capability_get 确认证据",
            "api_get {symbol} 拿签名与真实调用点",
            "demo_search {status:\"real\"} 找页面",
            "boundaries 避坑",
            "boxscene_validate 校验手写场景",
        ],
        "when_changing_the_engine": [
            "dev_guide {topic}",
            "repo_status 看体积 / 过期",
            "api_search 看现有符号避免重复造",
            "capabilities_query 找要更新的矩阵条目",
        ],
        "hard_rules": [
            "状态只认工具返回：不要凭 README 历史 PLAN 或印象说某能力可用",
            "partial / none / not_available 的东西不要写进给用户的方案",
            "拿不准参数就 api_get，不要猜",
        ],
        "cli": "boxengine-mcp --once <tool> '<json>'（不经 JSON-RPC 的单次直调）；--tools 列工具名",
        "data_freshness": "live = 读仓库磁盘；embedded = 编译期内嵌快照。self_check / repo_status 会说当前是哪种、是否过期。",
        "next": [
            "engine_overview",
            "self_check",
        ],
    })
}

fn topic(name: &str) -> Option<Value> {
    Some(match name {
        "architecture" => architecture(),
        "conventions" => conventions(),
        "add-capability" => add_capability(),
        "build-and-test" => build_and_test(),
        "porting" => porting(),
        "mcp" => mcp(),
        _ => return None,
    })
}

const TOPICS: &[(&str, &str)] = &[
    ("architecture", "架构分层与目录职责"),
    ("conventions", "仓库约定（真相文化 / 体积预算 / 边界规则）"),
    ("add-capability", "新增一个能力的端到端流程"),
    ("build-and-test", "构建与测试：命令、每层测试证明什么、CI"),
    ("porting", "从 BoxUniverse 移植 crate 的规则"),
    ("mcp", "本 MCP 的用法"),
];

/// 全部主题（名称 + 一句话），供出错的提示与文档使用。
pub fn topics() -> &'static [(&'static str, &'static str)] {
    TOPICS
}

pub fn read(args: &Value) -> Result<Value, String> {
    let name = args["topic"].as_str().unwrap_or("").trim();
    match topic(name) {
        Some(mut guide) => {
            if let Some(object) = guide.as_object_mut() {
                object.insert("topic".into(), json!(name));
                object.insert("commands".into(), commands());
            }
            Ok(guide)
        }
        None => Err(format!(
            "未知主题 {name:?}；可用 {}",
            TOPICS.iter().map(|(id, _)| *id).collect::<Vec<_>>().join(" / ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_reads_back_with_commands_and_a_next_step() {
        assert_eq!(TOPICS.len(), 6);
        for (name, _) in TOPICS {
            let guide = read(&json!({ "topic": name })).unwrap();
            assert_eq!(guide["topic"], *name);
            assert!(guide["commands"].is_object());
            assert!(guide["title"].is_string());
            assert!(guide["next"].as_array().is_some_and(|next| !next.is_empty()), "{name} 缺 next");
        }
        assert!(read(&json!({"topic": "nope"})).unwrap_err().contains("build-and-test"));
        assert!(read(&json!({})).is_err());
    }

    /// 指南里的目录与命令不是凭记忆写的：路径必须真实存在。
    #[test]
    fn layout_points_at_real_paths() {
        let root = crate::repo::resolve_root().expect("测试在仓库内运行");
        for (path, what) in layout().as_object().unwrap() {
            if let (Some(start), Some(end)) = (path.find('{'), path.find('}')) {
                // `crates/boxengine-{a,b}`：逐个展开核对。
                let (prefix, suffix) = (&path[..start], &path[end + 1..]);
                for name in path[start + 1..end].split(',') {
                    let expanded = format!("{prefix}{name}{suffix}");
                    assert!(root.join(&expanded).exists(), "{expanded} 不存在");
                }
            } else {
                assert!(root.join(path).exists(), "{path} 不存在");
            }
            assert!(what.as_str().is_some_and(|w| w.len() >= 8), "{path} 的说明太短");
        }
        // 被指南点名的东西必须真的在。
        for (rel, needle) in [
            ("crates/boxengine-wasm/src/boundary.rs", None),
            ("js/tests/architecture.test.ts", None),
            ("tools/build-demo-manifest.mjs", None),
            ("tools/demo-manifest-lib.mjs", None),
            ("tools/verify-demos.mjs", None),
            ("tools/verify-capability-matrix.mjs", None),
            ("tools/build-api-surface.mjs", None),
            ("tools/serve.mjs", Some("4173")),
            ("js/package.json", Some("build:gameplay")),
            (".github/workflows/ci.yml", Some("Verify capability matrix")),
            ("docs/plan/2026-12-WEB-PORT-AND-MCP.md", None),
            ("crates/boxengine-mcp/src/ports.rs", Some("allowed_diff")),
            ("testdata/boxscene", None),
        ] {
            let path = root.join(rel);
            assert!(path.exists(), "指南引用的 {rel} 不存在");
            if let Some(needle) = needle {
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(text.contains(needle), "{rel} 里找不到 {needle:?}（指南过期了）");
            }
        }
        // CI 作业名与 ci.yml 对得上。
        let ci = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
        let guide = build_and_test();
        let jobs = guide["ci"]["jobs"].as_object().unwrap();
        for (job, _) in jobs {
            assert!(ci.contains(&format!("\n  {job}:")), "ci.yml 里没有作业 {job}");
        }
        // 体积预算数字只在一处定义（status），这里只复述。
        assert!(conventions().to_string().contains("2560 KB"));
        assert_eq!(crate::status::CORE_BUDGET_BYTES, 2560 * 1024);
    }

    #[test]
    fn commands_exist_as_npm_scripts_or_scripts() {
        let root = crate::repo::resolve_root().unwrap();
        let package: Value = serde_json::from_str(&std::fs::read_to_string(root.join("js/package.json")).unwrap()).unwrap();
        let scripts = package["scripts"].as_object().unwrap();
        for script in ["build:wasm", "build:gameplay", "build:webgpu", "build:js", "test", "test:e2e"] {
            assert!(scripts.contains_key(script), "js/package.json 缺脚本 {script}");
        }
        for file in ["build.bat", "build.sh"] {
            assert!(root.join(file).is_file(), "{file} 不存在");
        }
        for tool in ["tools/serve.mjs", "tools/verify-demos.mjs", "tools/verify-capability-matrix.mjs", "tools/build-api-surface.mjs"] {
            assert!(commands().to_string().contains(tool), "commands() 没提 {tool}");
        }
    }
}
