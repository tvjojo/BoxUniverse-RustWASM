//! `reference_ports`：姊妹引擎 BoxUniverse（原生 Rust）的 crate 哪些已移植到 web、
//! 以什么 JS 类暴露、与上游偏离几行；哪些没移植、为什么；哪些是下一批候选。
//!
//! 登记表是手写的，但可机检的部分都有守门：
//! - 本仓一侧（单测硬性要求）：crate 目录存在、JS 类在 api-surface 的 gameplay 面里、
//!   能力 id 在能力矩阵里；
//! - 参考仓一侧（本机有检出时）：已移植文件逐行比对，"逐字复制"必须**恰好**等于登记的
//!   偏离；每个 `boxuniverse-*` crate 都必须被归类；候选条目的依赖声明必须与源码一致。
//!
//! 比对只读两个检出，不写任何文件。

use crate::repo::Repo;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// 一个已移植的 crate。
pub struct Port {
    pub id: &'static str,
    /// 参考仓里的 crate 目录名。
    pub reference: &'static str,
    /// `ported` = 源码逐字；`subset` = 只取了一部分。
    pub kind: &'static str,
    pub summary: &'static str,
    /// 在 gameplay-pkg/ 里暴露的 JS 类；空 = 只在 Rust 内部用。
    pub js: &'static [&'static str],
    /// 能力矩阵里的 id；`None` = 内部依赖，没有独立条目。
    pub capability: Option<&'static str>,
    /// 与上游的差异（给人读的清单）。
    pub deviations: &'static [&'static str],
    /// 文件 → 按移植规则归一化（crate 路径 / glam / Instant 垫片）之后，与上游**恰好**相差的行数。
    /// 没列的文件必须归一化后逐行相同。
    pub allowed_diff: &'static [(&'static str, usize)],
    /// 不是逐字复制、而是重写的文件。
    pub rewritten: &'static [&'static str],
}

pub const PORTS: &[Port] = &[
    Port {
        id: "random",
        reference: "boxuniverse-random",
        kind: "ported",
        summary: "确定性带种随机数：SplitMix64、可 fork 的子流、加权抽取、洗牌",
        js: &["SeededRng"],
        capability: Some("gameplay.random"),
        deviations: &[],
        allowed_diff: &[],
        rewritten: &[],
    },
    Port {
        id: "localization",
        reference: "boxuniverse-localization",
        kind: "ported",
        summary: "本地化：多语言文本表、缺键回退到默认语言、变量插值",
        js: &["Localization"],
        capability: Some("gameplay.localization"),
        deviations: &[],
        allowed_diff: &[],
        rewritten: &[],
    },
    Port {
        id: "ai",
        reference: "boxuniverse-ai-game",
        kind: "ported",
        summary: "游戏 AI：数据驱动的行为树、感知（视野 / 记忆）、EQS 环境查询、战术状态的敌人 AI、小队指挥",
        js: &["BehaviorTree", "EnemyAi", "Eqs", "Perception", "Squads"],
        capability: Some("gameplay.ai"),
        deviations: &[],
        allowed_diff: &[],
        rewritten: &[],
    },
    Port {
        id: "tilemap",
        reference: "boxuniverse-tilemap",
        kind: "ported",
        summary: "瓦片地图：矩形填充、blob 掩码、规则瓦片、分块流式加载、脏矩形 / 视口合批（只产出数据，不绘制）",
        js: &["Tilemap", "ChunkedTilemap", "TileBatch"],
        capability: Some("gameplay.tilemap"),
        deviations: &[
            "chunked.rs 一处文档注释改写（原文指向未移植的上游渲染器）",
            "benches/ 未移植",
        ],
        allowed_diff: &[("src/chunked.rs", 5)],
        rewritten: &[],
    },
    Port {
        id: "physics2d",
        reference: "boxuniverse-physics2d",
        kind: "ported",
        summary: "自研 2D 物理：刚体、盒 / 圆碰撞体、材质、关节、触发器事件",
        js: &["Physics2d"],
        capability: Some("gameplay.physics2d"),
        deviations: &[
            "已修复上游缺陷：宽阶段原来只扫 +x/+y 邻格，导致跨格边界的静态体（如以原点为中心的地面）对一侧刚体完全没有接触对；现在扫满八邻域",
            "回归测试：tests/ported_regressions.rs（新增文件）",
        ],
        allowed_diff: &[("src/lib.rs", 7)],
        rewritten: &[],
    },
    Port {
        id: "nav",
        reference: "boxuniverse-nav",
        kind: "ported",
        summary: "导航：网格 A*（4 / 8 向、格子代价、高程步高）、流场、多边形导航网格的生成与寻路、人群",
        js: &["NavGrid", "FlowField", "NavMesh", "Crowd"],
        capability: Some("gameplay.nav"),
        deviations: &[
            "std::time::Instant → 遥测垫片 src/telemetry.rs（wasm32 上 elapsed 读数为 0 = 未测量）",
            "lib.rs 多一行 mod telemetry;（上游对照表里的 crate 名也改成了本仓的）",
            "上游 Cargo.toml 声明的 boxuniverse-physics 依赖在源码里没有用到，未带入",
            "benches/ 未移植",
        ],
        allowed_diff: &[("src/lib.rs", 1)],
        rewritten: &[],
    },
    Port {
        id: "bvh",
        reference: "boxuniverse-bvh",
        kind: "ported",
        summary: "SAH BVH 空间索引：AABB 重叠查询、最近射线、自重叠对（拾取 / 宽相位 / 射线）",
        js: &["Bvh"],
        capability: Some("gameplay.spatial"),
        deviations: &["overlap_pairs 返回调用方的 id（上游是项下标）；其余逐字"],
        allowed_diff: &[],
        rewritten: &[],
    },
    Port {
        id: "ecs",
        reference: "boxuniverse-ecs",
        kind: "subset",
        summary: "世代句柄 Entity 与对象池（实体池 / 类型化池）—— physics2d / nav / tilemap 的依赖，未暴露到 JS",
        js: &[],
        capability: None,
        deviations: &[
            "lib.rs 是手写的 wasm 最小子集：只有 Entity（字段与方法同上游）+ pub mod pool",
            "archetype / query / dynamic / parallel（rayon）/ terrain / volume 等未移植",
            "tests/ 与 benches/ 未移植",
        ],
        allowed_diff: &[],
        rewritten: &["src/lib.rs"],
    },
];

/// 一个未移植的 crate 及原因。
pub struct Skipped {
    pub id: &'static str,
    pub category: &'static str,
    pub reason: &'static str,
    /// 源码里实际用到的兄弟 crate（不含 math —— 它就是 glam）。
    pub siblings: &'static [&'static str],
    /// 源码里出现的原生 / 线程 / 序列化相关的符号（子串扫描，含注释）。
    pub native: &'static [&'static str],
}

pub const NOT_PORTED: &[Skipped] = &[
    // ---- 候选：纯 Rust，依赖已满足 ----
    Skipped { id: "boxuniverse-sprite", category: "candidate", reason: "精灵数据，只用到 ecs 的 Entity（已移植）", siblings: &["ecs"], native: &[] },
    Skipped { id: "boxuniverse-audio-game", category: "candidate", reason: "游戏音频逻辑层（混响区、动态音乐、脚步材质），不依赖播放后端", siblings: &[], native: &[] },
    Skipped { id: "boxuniverse-weapons", category: "candidate", reason: "通用 FPS 武器系统，只依赖 glam", siblings: &[], native: &[] },
    Skipped { id: "boxuniverse-quantum", category: "candidate", reason: "量子模拟模块，无任何依赖", siblings: &[], native: &[] },
    Skipped { id: "boxuniverse-asset-store", category: "candidate", reason: "资产清单 / 打包 / 校验 / 版本的数据层，源码里没有网络调用", siblings: &[], native: &[] },
    Skipped { id: "boxuniverse-fbx", category: "candidate", reason: "FBX 相关，只依赖 byteorder（纯 Rust）；属于资产管线一侧", siblings: &[], native: &["byteorder"] },
    // ---- 连锁：本身纯 Rust，但依赖未移植的 crate ----
    Skipped { id: "boxuniverse-camera", category: "chain", reason: "第一人称相机控制器；依赖 boxuniverse-weapons（同为纯 Rust候选，可以一起移植）", siblings: &["weapons"], native: &[] },
    Skipped { id: "boxuniverse-character", category: "chain", reason: "依赖旧 format（本仓的 boxengine-format 是 .boxscene v1，格式不兼容）", siblings: &["format"], native: &[] },
    Skipped { id: "boxuniverse-rig", category: "chain", reason: "依赖上游 animation 与旧 format", siblings: &["animation", "format"], native: &[] },
    Skipped { id: "boxuniverse-humanoid", category: "chain", reason: "依赖旧 format", siblings: &["format"], native: &[] },
    Skipped { id: "boxuniverse-config", category: "chain", reason: "外部配置表；依赖旧 format", siblings: &["format"], native: &["std::time::Instant"] },
    Skipped { id: "boxuniverse-quest", category: "chain", reason: "任务状态机；依赖旧 format，另有 egui", siblings: &["format"], native: &["egui"] },
    Skipped { id: "boxuniverse-prefab", category: "chain", reason: "用到完整 ECS 的组件类型（本仓只移植了 Entity）", siblings: &["ecs"], native: &[] },
    Skipped { id: "boxuniverse-timeline", category: "chain", reason: "依赖完整 ECS 与上游 render", siblings: &["ecs", "render"], native: &[] },
    Skipped { id: "boxuniverse-effects", category: "chain", reason: "依赖上游 particle（未移植），另有 egui / glow", siblings: &["particle"], native: &["egui", "glow"] },
    Skipped { id: "boxuniverse-vfx", category: "chain", reason: "依赖上游 particle（未移植）", siblings: &["particle"], native: &[] },
    // ---- 已被本仓自己的 crate 取代 ----
    Skipped { id: "boxuniverse-render", category: "superseded", reason: "本仓的渲染器是 boxengine-wasm 里的 Rust WebGL2 实现；上游是 wgpu / glow 抽象层，还带 rayon / winit / 字体光栅化", siblings: &["animation", "bvh", "core", "format", "particle", "platform"], native: &["ab_glyph", "bytemuck", "eframe", "egui", "glow", "half::", "image::", "pollster", "raw_window_handle", "rayon", "std::thread", "std::time::Instant", "wgpu", "winit"] },
    Skipped { id: "boxuniverse-core", category: "superseded", reason: "本仓的引擎内核是 boxengine-core；上游 core 依赖 winit 窗口循环与完整 ECS", siblings: &["format", "input", "particle", "platform", "render"], native: &["winit"] },
    Skipped { id: "boxuniverse-scene", category: "superseded", reason: "本仓有 boxengine-scene；上游还依赖 bincode 与完整 ECS", siblings: &["ecs", "format"], native: &["bincode::", "glow", "std::time::Instant"] },
    Skipped { id: "boxuniverse-physics", category: "superseded", reason: "本仓的 3D 物理是 boxengine-physics（自研受控子集）；上游用 rayon 并行", siblings: &["bvh"], native: &["eframe", "rayon", "std::time::Instant"] },
    Skipped { id: "boxuniverse-animation", category: "superseded", reason: "本仓有 boxengine-animation；上游依赖完整 ECS 的 AnimatorComponent 与旧 format", siblings: &["ecs", "format"], native: &["std::time::Instant"] },
    Skipped { id: "boxuniverse-particle", category: "superseded", reason: "本仓有 boxengine-particle；上游依赖 core / render", siblings: &["core", "ecs", "effects", "render"], native: &["bytemuck", "glow"] },
    Skipped { id: "boxuniverse-gltf", category: "superseded", reason: "本仓的 boxengine-loader 已有 glTF 2.0 导入；上游依赖 wgpu / image", siblings: &["animation", "format", "render"], native: &["image::", "wgpu"] },
    Skipped { id: "boxuniverse-asset-loader", category: "superseded", reason: "boxengine-loader 已覆盖 glTF 与纹理；上游依赖 image crate", siblings: &[], native: &["image::"] },
    Skipped { id: "boxuniverse-math", category: "superseded", reason: "上游只是 re-export glam 0.29；本仓直接用 glam", siblings: &[], native: &["rayon", "std::time::Instant"] },
    Skipped { id: "boxuniverse-format", category: "superseded", reason: "本仓的 boxengine-format 定义 .boxscene v1；BoxUniverse 旧格式不兼容是既定决策（D9）。上游还带 bincode / 加密 / 压缩", siblings: &["animation", "audio", "core", "ecs", "render"], native: &["bincode::", "chacha20poly1305", "flate2::", "glow", "image::", "sha2", "uuid::"] },
    // ---- 原生专属：wasm32-unknown-unknown 上没有对应的运行时 ----
    Skipped { id: "boxuniverse-audio", category: "native-only", reason: "播放后端：rodio / symphonia / lewton + 线程。本仓的 boxengine-audio 目前只是占位", siblings: &["core"], native: &["lewton", "ogg::", "rodio", "std::thread", "std::time::Instant", "symphonia"] },
    Skipped { id: "boxuniverse-platform", category: "native-only", reason: "窗口与事件：winit / wgpu", siblings: &[], native: &["raw_window_handle", "std::time::Instant", "wgpu", "winit"] },
    Skipped { id: "boxuniverse-input", category: "native-only", reason: "winit / gilrs（手柄）；web 侧的输入在 TS façade", siblings: &["core", "platform"], native: &["gilrs", "winit"] },
    Skipped { id: "boxuniverse-network", category: "native-only", reason: "tokio / std::net；wasm32-unknown-unknown 没有套接字", siblings: &["ecs", "net-udp"], native: &["bincode::", "flate2::", "std::net", "tokio"] },
    Skipped { id: "boxuniverse-net-udp", category: "native-only", reason: "tokio / std::net；同上", siblings: &["anticheat", "network"], native: &["bincode::", "std::net", "std::time::Instant", "tokio"] },
    Skipped { id: "boxuniverse-script", category: "native-only", reason: "Lua（mlua）", siblings: &["random"], native: &["mlua"] },
    Skipped { id: "boxuniverse-asset", category: "native-only", reason: "资产加载管线用 parking_lot 与线程；本仓的加载走 boxengine-loader", siblings: &[], native: &["parking_lot", "std::thread", "std::time::Instant"] },
    Skipped { id: "boxuniverse-ai-enhanced", category: "native-only", reason: "多模型 AI 编排，用 parking_lot 与线程；和游戏运行时无关", siblings: &[], native: &["parking_lot", "std::thread"] },
    Skipped { id: "boxuniverse-anticheat", category: "native-only", reason: "用 parking_lot；反作弊要在可信端运行，浏览器里没有意义", siblings: &[], native: &["parking_lot"] },
    // ---- 工具 / 基础设施，不是游戏运行时能力 ----
    Skipped { id: "boxuniverse-editor", category: "not-gameplay", reason: "编辑器 IDE（egui / eframe / winit）", siblings: &["ecs", "prefab"], native: &["eframe", "egui", "parking_lot"] },
    Skipped { id: "boxuniverse-ui", category: "not-gameplay", reason: "egui 界面", siblings: &["ecs", "render"], native: &["egui", "glow"] },
    Skipped { id: "boxuniverse-lsp", category: "not-gameplay", reason: "LSP 客户端", siblings: &[], native: &["egui", "std::thread", "std::time::Instant", "wgpu", "winit"] },
    Skipped { id: "boxuniverse-lab", category: "not-gameplay", reason: "40 万行实验 / 概念验证", siblings: &["core", "format", "platform", "render", "scene"], native: &["bincode::", "eframe", "glow", "parking_lot", "sha2", "std::thread", "std::time::Instant", "tar::", "tokio", "toml::", "wgpu"] },
    Skipped { id: "boxuniverse-mod-sdk", category: "not-gameplay", reason: "动态库加载（libloading）的 Mod SDK", siblings: &[], native: &["libloading", "toml::"] },
    Skipped { id: "boxuniverse-micro", category: "not-gameplay", reason: "AI 微编辑核心（.boxgame patch/版本树），编辑器工具链，不进入游戏运行时", siblings: &["format", "humanoid"], native: &["sha2"] },
    Skipped { id: "boxuniverse-unitypkg", category: "not-gameplay", reason: "Unity / Unreal 资产迁移工具", siblings: &[], native: &["egui", "flate2::", "tar::"] },
    Skipped { id: "boxuniverse-runtime", category: "not-gameplay", reason: "打包 .boxgame 的原生运行时，串起全部原生 crate", siblings: &["ai", "ai-game", "animation", "asset", "audio", "camera", "core", "ecs", "format", "humanoid", "nav", "network", "physics", "platform", "profiler", "random", "render", "rig", "scene", "script", "timeline"], native: &["glow", "image::", "mlua", "rayon", "rodio", "std::net", "std::thread", "std::time::Instant", "tokio", "wgpu", "winit"] },
    Skipped { id: "boxuniverse-bridge", category: "not-gameplay", reason: "ECS ↔ 渲染 / 物理的同步桥，依赖上游 render", siblings: &["core", "ecs", "format", "physics", "render"], native: &["glow", "wgpu"] },
    Skipped { id: "boxuniverse-profiler", category: "not-gameplay", reason: "线程采样的性能分析器", siblings: &["runtime"], native: &["std::thread", "std::time::Instant"] },
    Skipped { id: "boxuniverse-experimental", category: "not-gameplay", reason: "实验模块", siblings: &[], native: &["std::time::Instant"] },
    Skipped { id: "boxuniverse-ai", category: "not-gameplay", reason: "给编辑器助手用的 JSON 工具 API，依赖旧 format 与上游 gltf", siblings: &["format", "gltf"], native: &[] },
];

/// 参考仓里的应用。`apps/web` 最容易被误当成"可复用的 web 层"，所以单独说明。
pub const APPS_NOTE: &str = "apps/web 是 wgpu 后端的 Trunk 壳（约 1000 行，调上游 render 的 present），与本仓的 Rust WebGL2 渲染器不是一条栈，未采用；apps/* 其余是原生编辑器 / 运行器 / CLI。";

const CATEGORIES: &[(&str, &str)] = &[
    ("candidate", "纯 Rust、依赖已满足（只用 glam 与已移植的 crate），可以按移植规则直接搬"),
    ("chain", "本身是纯 Rust，但依赖未移植的 crate（旧 format / 完整 ECS / 上游 particle）；要连着依赖一起搬"),
    ("superseded", "本仓已有自己的同职责 crate"),
    ("native-only", "依赖原生运行时（winit / tokio / rayon / 线程 / 动态库…），wasm32-unknown-unknown 上没有"),
    ("not-gameplay", "工具 / 基础设施，不是游戏运行时能力"),
];

/// 子串扫描用的"原生"符号表。
const NATIVE_TOKENS: &[&str] = &[
    "parking_lot", "rayon", "tokio", "winit", "egui", "mlua", "rodio", "symphonia", "lewton",
    "libloading", "gilrs", "std::thread", "std::net", "std::time::Instant", "snap::", "bincode::",
    "flate2::", "image::", "chacha20poly1305", "sha2", "uuid::", "toml::", "half::", "bytemuck",
    "ab_glyph", "crossbeam", "ogg::", "tar::", "byteorder", "pollster", "raw_window_handle",
    "eframe", "glow", "wgpu",
];

/// 参考仓根目录：`BOXUNIVERSE_ROOT`，或本机舰队布局 `<本仓>/../boxrust-universe/BoxUniverse`。
/// 判据是根下有 `boxuniverse-ecs`。找不到就返回 `None`（比对与归类复核整体跳过）。
pub fn reference_root() -> Option<PathBuf> {
    let is_reference = |path: &Path| path.join("boxuniverse-ecs").is_dir();
    if let Ok(dir) = std::env::var("BOXUNIVERSE_ROOT") {
        let candidate = PathBuf::from(dir);
        if is_reference(&candidate) {
            return Some(candidate);
        }
    }
    let our_root = crate::repo::resolve_root()?;
    let sibling = our_root.parent()?.join("boxrust-universe").join("BoxUniverse");
    is_reference(&sibling).then_some(sibling)
}

pub fn categories() -> Value {
    json!(CATEGORIES.iter().map(|(id, meaning)| json!({ "id": id, "meaning": meaning })).collect::<Vec<_>>())
}

// ---------- 与上游比对 ----------

/// 把上游源码按移植规则归一化，之后应当与本仓的文件逐行相同。
fn normalize_upstream(text: &str) -> String {
    text.replace("boxuniverse_math::", "glam::")
        .replace("std::time::Instant", "crate::telemetry::Instant")
        .replace("boxuniverse_", "boxengine_")
        .replace("boxuniverse-", "boxengine-")
}

/// 去掉文件开头的注释与空行（本仓的来源说明 + 上游的模块文档都不参与比对）。
fn body<'a>(lines: &'a [&'a str]) -> &'a [&'a str] {
    let mut start = 0;
    while start < lines.len() {
        let line = lines[start].trim();
        if line.is_empty() || line.starts_with("//") {
            start += 1;
        } else {
            break;
        }
    }
    &lines[start..]
}

/// 两个行序列相差的行数（增 + 删）。两头相同的部分先掐掉，中间做 LCS。
fn diff_lines(a: &[&str], b: &[&str]) -> usize {
    let mut start = 0;
    while start < a.len() && start < b.len() && a[start] == b[start] {
        start += 1;
    }
    let (mut end_a, mut end_b) = (a.len(), b.len());
    while end_a > start && end_b > start && a[end_a - 1] == b[end_b - 1] {
        end_a -= 1;
        end_b -= 1;
    }
    let (x, y) = (&a[start..end_a], &b[start..end_b]);
    if x.is_empty() || y.is_empty() {
        return x.len() + y.len();
    }
    // 中段很大（上游整篇重写）时不做平方级的 LCS，改用行多重集合的交集估计。
    let common = if x.len().saturating_mul(y.len()) <= 4_000_000 {
        lcs_len(x, y)
    } else {
        let mut xs = x.to_vec();
        let mut ys = y.to_vec();
        xs.sort_unstable();
        ys.sort_unstable();
        xs.iter().filter(|line| ys.binary_search(line).is_ok()).count()
    };
    x.len() + y.len() - 2 * common
}

fn lcs_len(a: &[&str], b: &[&str]) -> usize {
    let mut previous = vec![0usize; b.len() + 1];
    let mut current = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            current[j] = if a[i - 1] == b[j - 1] {
                previous[j - 1] + 1
            } else {
                previous[j].max(current[j - 1])
            };
        }
        std::mem::swap(&mut previous, &mut current);
        current.iter_mut().for_each(|v| *v = 0);
    }
    previous[b.len()]
}

/// 取 `pub struct Entity { … }` 的正文并压掉空白，用来核对"字段同上游"。
fn entity_shape(text: &str) -> Option<String> {
    let start = text.find("pub struct Entity {")? + "pub struct Entity {".len();
    let end = start + text[start..].find('}')?;
    Some(text[start..end].split_whitespace().collect::<String>())
}

/// `dir/src` 与 `dir/tests` 下的全部 `.rs`（相对路径排序）。
fn rust_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    for sub in ["src", "tests"] {
        collect_rs(&dir.join(sub), dir, &mut files);
    }
    files.sort();
    files
}

fn collect_rs(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, base, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let rel = path.strip_prefix(base).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            out.push((rel, path));
        }
    }
}

fn read_lines(path: &Path) -> Option<Vec<String>> {
    std::fs::read_to_string(path).ok().map(|text| text.lines().map(str::to_string).collect())
}

/// 单个已移植 crate 与上游的逐文件比对。`reference` 为 `None` 时整体为 unavailable。
fn compare(port: &Port, our_dir: Option<&Path>, reference: Option<&Path>) -> Value {
    let Some(our_dir) = our_dir else {
        return json!({ "status": "unavailable", "note": "本仓 crate 目录不存在" });
    };
    let Some(upstream_dir) = reference.map(|root| root.join(port.reference)) else {
        return json!({
            "status": "unavailable",
            "note": "未定位到 BoxUniverse 参考仓；设置 BOXUNIVERSE_ROOT 后可逐行比对",
        });
    };
    let ours = rust_files(our_dir);
    let theirs = rust_files(&upstream_dir);
    let name = |file: &(String, PathBuf)| file.0.clone();
    let their_names: Vec<String> = theirs.iter().map(&name).collect();
    let our_names: Vec<String> = ours.iter().map(&name).collect();
    let mut files = Vec::new();
    let mut drifted = Vec::new();
    let mut entity_shape_matches = None;
    for (rel, path) in &ours {
        let allowed = port.allowed_diff.iter().find(|(f, _)| f == rel).map_or(0, |(_, n)| *n);
        let status;
        let mut changed = None;
        if port.rewritten.contains(&rel.as_str()) {
            status = "rewritten";
            if let (Some(up), Some(me)) = (
                their_names.iter().position(|n| n == rel).and_then(|i| read_lines(&theirs[i].1)),
                read_lines(path),
            ) {
                let squashed = |lines: &[String]| lines.join("\n");
                entity_shape_matches = Some(entity_shape(&squashed(&up)) == entity_shape(&squashed(&me)));
            }
        } else if let Some(index) = their_names.iter().position(|n| n == rel) {
            match (read_lines(&theirs[index].1), read_lines(path)) {
                (Some(up), Some(me)) => {
                    let up = normalize_upstream(&up.join("\n"));
                    let me = me.join("\n");
                    let (a, b): (Vec<&str>, Vec<&str>) = (up.lines().collect(), me.lines().collect());
                    let n = diff_lines(body(&a), body(&b));
                    changed = Some(n);
                    status = if n == allowed { if n == 0 { "verbatim" } else { "as documented" } } else { "drifted" };
                    if status == "drifted" {
                        drifted.push(json!({ "file": rel, "changed_lines": n, "allowed": allowed, "upstream_lines": a.len(), "ported_lines": b.len() }));
                    }
                }
                _ => {
                    status = "unreadable";
                    drifted.push(json!({ "file": rel, "problem": "读取失败" }));
                }
            }
        } else {
            status = "ported-only";
        }
        files.push(json!({ "file": rel, "status": status, "changed_lines": changed, "allowed": allowed }));
    }
    let upstream_only: Vec<&String> = their_names.iter().filter(|n| !our_names.contains(n)).collect();
    let status = if drifted.is_empty() { "verified" } else { "drifted" };
    json!({
        "status": status,
        "files": files,
        "upstream_only": upstream_only,
        "drifted": drifted,
        "entity_shape_matches_upstream": entity_shape_matches,
        "note": if status == "verified" {
            "与上游逐行比对通过：差异恰好是登记的那几处"
        } else {
            "上游或本仓的文件变了，和登记的偏离对不上 —— 先看 drifted[]，再决定是同步上游还是更新登记"
        },
    })
}

// ---------- 源码依赖扫描（未移植条目的复核） ----------

/// 源码里用到的兄弟 crate（短名，不含 math 与测试夹具名）。
fn source_siblings(text: &str, reference: &Path, self_id: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("boxuniverse_") {
        rest = &rest[at + "boxuniverse_".len()..];
        let name: String = rest.chars().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_').collect();
        if name.is_empty() || name == "math" || name.starts_with("test") {
            continue;
        }
        // 只认真实存在的 crate 目录；`ai_game` 对应 `boxuniverse-ai-game`。
        let dir = format!("boxuniverse-{}", name.replace('_', "-"));
        if dir != self_id && reference.join(&dir).is_dir() && !found.contains(&name) {
            found.push(name.replace('_', "-"));
        }
    }
    found.sort();
    found
}

fn source_native(text: &str) -> Vec<String> {
    let mut found: Vec<&str> = NATIVE_TOKENS.iter().copied().filter(|token| text.contains(*token)).collect();
    found.sort_unstable();
    found.iter().map(|t| t.to_string()).collect()
}

/// 一个 crate 的 src + tests 全部源码拼成一段文本；读不到任何文件时为 `None`。
fn crate_text(dir: &Path) -> Option<String> {
    let mut text = String::new();
    for (_, path) in rust_files(dir) {
        text.push_str(&std::fs::read_to_string(path).ok()?);
        text.push('\n');
    }
    (!text.is_empty()).then_some(text)
}

fn missing(registered: &[&str], actual: &[String]) -> Vec<String> {
    registered.iter().filter(|r| !actual.iter().any(|a| a == *r)).map(|r| r.to_string()).collect()
}

// ---------- 工具入口 ----------

pub fn report(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let needle = args["query"].as_str().unwrap_or("").trim().to_lowercase();
    let reference = reference_root();
    let gameplay_types: Vec<&str> = repo.api["surfaces"]["gameplay"]["types"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["name"].as_str())
        .collect();
    let capability_status = |id: &str| {
        repo.matrix["capabilities"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["id"] == id)
            .and_then(|c| c["status"].as_str())
            .map(str::to_string)
    };

    let mut ported = Vec::new();
    let mut drifted_ports = 0usize;
    for port in PORTS {
        let crate_dir = format!("crates/boxengine-{}", port.id);
        let js_missing: Vec<&&str> = port.js.iter().filter(|t| !gameplay_types.contains(t)).collect();
        let upstream = compare(port, repo.path(&crate_dir).as_deref(), reference.as_deref());
        if upstream["status"] == "drifted" {
            drifted_ports += 1;
        }
        let haystack = format!("{} {} {} {}", port.id, port.reference, port.summary, port.js.join(" ")).to_lowercase();
        if !needle.is_empty() && !haystack.contains(&needle) {
            continue;
        }
        ported.push(json!({
            "id": port.id,
            "crate": crate_dir,
            "reference": port.reference,
            "kind": port.kind,
            "summary": port.summary,
            "package": if port.js.is_empty() { Value::Null } else { json!("gameplay-pkg/") },
            "js": port.js,
            "js_types_in_api_surface": js_missing.is_empty(),
            "js_types_missing": js_missing,
            "capability": port.capability,
            "capability_status": port.capability.map(&capability_status),
            "deviations": port.deviations,
            "upstream": upstream,
        }));
    }

    let mut not_ported = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    for skipped in NOT_PORTED {
        *counts.entry(skipped.category).or_insert(0usize) += 1;
        let haystack = format!("{} {} {}", skipped.id, skipped.category, skipped.reason).to_lowercase();
        if !needle.is_empty() && !haystack.contains(&needle) {
            continue;
        }
        let mut item = json!({
            "id": skipped.id,
            "category": skipped.category,
            "reason": skipped.reason,
            "siblings": skipped.siblings,
            "native": skipped.native,
        });
        if let Some(root) = reference.as_deref() {
            let text = crate_text(&root.join(skipped.id));
            item["source_check"] = match text {
                Some(text) => {
                    let siblings = source_siblings(&text, root, skipped.id);
                    let native = source_native(&text);
                    let missing_siblings = missing(skipped.siblings, &siblings);
                    let missing_native = missing(skipped.native, &native);
                    let extra_siblings: Vec<&String> = siblings.iter().filter(|s| !skipped.siblings.contains(&s.as_str())).collect();
                    let extra_native: Vec<&String> = native.iter().filter(|n| !skipped.native.contains(&n.as_str())).collect();
                    let present = missing_siblings.is_empty() && missing_native.is_empty();
                    let gone = [missing_siblings, missing_native].concat();
                    json!({
                        "registered_deps_present": present,
                        "unregistered_siblings": extra_siblings,
                        "unregistered_native": extra_native,
                        "registered_but_gone": gone,
                    })
                }
                None => json!("无法读取源码"),
            };
        }
        not_ported.push(item);
    }

    let candidates = NOT_PORTED.iter().filter(|s| s.category == "candidate").count();
    Ok(json!({
        "reference": match reference.as_deref() {
            Some(root) => json!({
                "available": true,
                "root": root.to_string_lossy().replace('\\', "/"),
                "mode": "live：已移植的 crate 逐行比对，未移植的 crate 复核依赖声明",
            }),
            None => json!({
                "available": false,
                "mode": "registry：只报手写登记表；设置 BOXUNIVERSE_ROOT 指向 BoxUniverse 检出后启用逐行比对",
            }),
        },
        "query": needle,
        "summary": {
            "ported": PORTS.len(),
            "drifted": drifted_ports,
            "not_ported": NOT_PORTED.len(),
            "by_category": counts,
            "candidates": candidates,
        },
        "ported": ported,
        "not_ported": not_ported,
        "categories": categories(),
        "apps": APPS_NOTE,
        "data_source": match repo.source() { crate::repo::Source::Live => "live", crate::repo::Source::Embedded => "embedded" },
        "rule": "移植 = 源码逐字复制，只改 crate 路径 / 数学类型 / Entity / 时钟 / 原生 dev-dependency；规则见 dev_guide {topic:\"porting\"}。",
        "next": if drifted_ports > 0 {
            "有 crate 与上游对不上：看对应 ported[].upstream.drifted[]，先同步或更新登记，再继续移植候选。"
        } else {
            "要搬候选 crate：先看 dev_guide {topic:\"porting\"}，再按 game_recipe {goal} 核对要暴露的 API。"
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gameplay_type_names(repo: &Repo) -> Vec<String> {
        repo.api["surfaces"]["gameplay"]["types"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str().map(str::to_string))
            .collect()
    }

    #[test]
    fn diff_counting_and_normalization() {
        let a = ["x", "y", "z"];
        assert_eq!(diff_lines(&a, &a), 0);
        assert_eq!(diff_lines(&a, &["x", "q", "z"]), 2);
        assert_eq!(diff_lines(&a, &["x", "y"]), 1);
        assert_eq!(diff_lines(&a, &["w"]), 4);
        let up = normalize_upstream("use boxuniverse_ecs::Entity;\nlet v = boxuniverse_math::Vec3::ZERO;\nlet t = std::time::Instant::now();\n// boxuniverse-render\n");
        assert_eq!(up, "use boxengine_ecs::Entity;\nlet v = glam::Vec3::ZERO;\nlet t = crate::telemetry::Instant::now();\n// boxengine-render\n");
        let lines = ["//! a", "", "// b", "code", "// tail"];
        assert_eq!(body(&lines), &["code", "// tail"][..]);
        assert_eq!(entity_shape("pub struct Entity {\n    pub id: u32,\n    pub generation: u32,\n}\n").unwrap(), "pubid:u32,pubgeneration:u32,");
        assert_eq!(entity_shape("no struct here"), None);
    }

    /// 本仓一侧的登记必须是真的：目录在、JS 类在 API 面里、能力 id 在矩阵里。
    #[test]
    fn registry_matches_our_repo() {
        let repo = Repo::load();
        let types = gameplay_type_names(&repo);
        let mut ids = Vec::new();
        for port in PORTS {
            assert!(!ids.contains(&port.id), "重复的移植 id {}", port.id);
            ids.push(port.id);
            let dir = repo.path(&format!("crates/boxengine-{}", port.id)).expect("测试在仓库内运行");
            assert!(dir.is_dir(), "{} 不存在", dir.display());
            for ty in port.js {
                assert!(types.iter().any(|t| t == ty), "{} 暴露的 JS 类 {ty} 不在 api-surface 的 gameplay 面里", port.id);
            }
            if let Some(capability) = port.capability {
                assert!(
                    repo.matrix["capabilities"].as_array().unwrap().iter().any(|c| c["id"] == capability),
                    "{} 登记的能力 {capability} 不在能力矩阵里",
                    port.id
                );
            }
            for (file, _) in port.allowed_diff {
                assert!(dir.join(file).is_file(), "{} 登记偏离的文件 {file} 不存在", port.id);
            }
        }
        let categories: Vec<&str> = CATEGORIES.iter().map(|(id, _)| *id).collect();
        let mut skipped_ids = Vec::new();
        for skipped in NOT_PORTED {
            assert!(categories.contains(&skipped.category), "{} 的类别 {} 不合法", skipped.id, skipped.category);
            assert!(!skipped_ids.contains(&skipped.id) && !PORTS.iter().any(|p| p.reference == skipped.id), "重复登记 {}", skipped.id);
            skipped_ids.push(skipped.id);
        }
    }

    /// "逐字复制"是机检的：有参考仓时，每个已移植文件与上游的差异必须恰好等于登记值。
    #[test]
    fn ports_match_upstream_exactly_as_documented() {
        let Some(root) = reference_root() else {
            eprintln!("[skip] 没有参考仓检出，跳过逐行比对");
            return;
        };
        for port in PORTS {
            let our_dir = crate::repo::resolve_root().unwrap().join(format!("crates/boxengine-{}", port.id));
            let result = compare(port, Some(&our_dir), Some(&root));
            assert_eq!(result["status"], "verified", "{} 与上游对不上: {}", port.id, result["drifted"]);
        }
        // ecs 的 lib.rs 是重写的：Entity 的字段必须和上游一致。
        let ours = std::fs::read_to_string(crate::repo::resolve_root().unwrap().join("crates/boxengine-ecs/src/lib.rs")).unwrap();
        let theirs = std::fs::read_to_string(root.join("boxuniverse-ecs/src/lib.rs")).unwrap();
        assert_eq!(entity_shape(&ours), entity_shape(&theirs));
    }

    /// 参考仓里每个 boxuniverse-* crate 都要有着落：要么在 PORTS，要么在 NOT_PORTED。
    #[test]
    fn every_upstream_crate_is_classified() {
        let Some(root) = reference_root() else {
            eprintln!("[skip] 没有参考仓检出，跳过归类完整性检查");
            return;
        };
        let mut upstream = Vec::new();
        for entry in std::fs::read_dir(&root).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("boxuniverse-") && entry.path().is_dir() {
                upstream.push(name);
            }
        }
        assert!(upstream.len() >= PORTS.len() + NOT_PORTED.len());
        for name in &upstream {
            let classified = PORTS.iter().any(|p| &p.reference == name) || NOT_PORTED.iter().any(|s| &s.id == name);
            assert!(classified, "{name} 在参考仓里但没有登记：加进 NOT_PORTED 并写明类别与原因");
        }
    }

    /// 候选条目是可执行的承诺（"纯 Rust、依赖已满足"），所以要求与源码**完全**一致；
    /// 其它类别只要求"登记的依赖确实存在"，不因为上游多了一个依赖就报错。
    #[test]
    fn dependency_claims_match_upstream_source() {
        let Some(root) = reference_root() else {
            eprintln!("[skip] 没有参考仓检出，跳过依赖复核");
            return;
        };
        for skipped in NOT_PORTED {
            let text = crate_text(&root.join(skipped.id)).unwrap_or_else(|| panic!("读不到 {} 的源码", skipped.id));
            let siblings = source_siblings(&text, &root, skipped.id);
            let native = source_native(&text);
            let registered_siblings: Vec<String> = skipped.siblings.iter().map(|s| s.to_string()).collect();
            assert!(missing(skipped.siblings, &siblings).is_empty(), "{} 登记了源码里没有的兄弟 crate: {:?}", skipped.id, missing(skipped.siblings, &siblings));
            assert!(missing(skipped.native, &native).is_empty(), "{} 登记了源码里没有的原生符号: {:?}", skipped.id, missing(skipped.native, &native));
            if skipped.category == "candidate" {
                assert_eq!(siblings, registered_siblings, "{} 的 siblings 与源码不一致", skipped.id);
                assert_eq!(native, skipped.native, "{} 的 native 与源码不一致", skipped.id);
            }
        }
    }

    #[test]
    fn report_is_honest_about_what_it_checked() {
        let all = report(&json!({})).unwrap();
        assert_eq!(all["ported"].as_array().unwrap().len(), PORTS.len());
        assert_eq!(all["not_ported"].as_array().unwrap().len(), NOT_PORTED.len());
        let by_category = all["summary"]["by_category"].as_object().unwrap();
        let total: u64 = by_category.values().map(|v| v.as_u64().unwrap()).sum();
        assert_eq!(total as usize, NOT_PORTED.len());
        assert_eq!(all["summary"]["candidates"], by_category["candidate"]);
        for port in all["ported"].as_array().unwrap() {
            assert_eq!(port["js_types_in_api_surface"], true, "{port}");
            let status = port["upstream"]["status"].as_str().unwrap();
            assert!(matches!(status, "verified" | "drifted" | "unavailable"), "{status}");
            assert_eq!(all["reference"]["available"], status != "unavailable");
            if status == "unavailable" {
                // 没有参考仓就不能说"已比对"。
                assert!(port["upstream"]["files"].is_null());
            }
        }
        let nav = report(&json!({"query": "navmesh"})).unwrap();
        assert_eq!(nav["ported"].as_array().unwrap().len(), 1, "query 只留匹配的条目");
        assert_eq!(nav["ported"][0]["id"], "nav");
        assert_eq!(report(&json!({"query": "zzz-no-such-crate"})).unwrap()["ported"].as_array().unwrap().len(), 0);
        // 没绑定到 JS 的 ecs 如实说 null。
        let ports = report(&json!({})).unwrap();
        let ecs = ports["ported"].as_array().unwrap().iter().find(|p| p["id"] == "ecs").unwrap();
        assert!(ecs["package"].is_null() && ecs["capability"].is_null() && ecs["kind"] == "subset");
    }

    #[test]
    fn candidate_lists_are_exactly_what_the_tool_calls_candidates() {
        let names: Vec<&str> = NOT_PORTED.iter().filter(|s| s.category == "candidate").map(|s| s.id).collect();
        // bvh 已移植，不再出现在候选里；weapons 仍是候选。
        assert!(names.contains(&"boxuniverse-weapons"));
        assert!(!names.iter().any(|n| *n == "boxuniverse-bvh" || *n == "boxuniverse-render"));
        assert!(PORTS.iter().any(|p| p.reference == "boxuniverse-bvh"));
    }
}
