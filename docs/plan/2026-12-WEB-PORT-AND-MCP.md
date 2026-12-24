# 2026-12 方案：参考 BoxUniverse 移植 web 端 + `boxengine-mcp`

> 状态：**方案已保存，按 §5 逐步实施**（进度见 §8）
> 创建：2026-12-13 ｜ AI-COLLAB 租约 `zcode-rw-port-mcp`
> 上位文档：[ENGINE-UPGRADE-2027.md](../../ENGINE-UPGRADE-2027.md) ｜ [2027 产品与工程升级计划](2027-ENGINE-PRODUCT-PLAN.md)

---

## 0. 一句话

把姊妹引擎 **BoxUniverse**（原生 Rust，`E:\C\boxrust-universe\BoxUniverse`）里**与平台无关的游戏玩法
crate** 机械移植成 wasm 可用的 `boxengine-*` crate；并交付一个 Rust 实现的 MCP 服务端
**`boxengine-mcp`**，让 ZCode 与其它大模型以**测试证据**为准认识、研发和使用 RustWASM。

## 1. 摸底结论（2026-12-13 实测）

| # | 事实 | 影响 |
|---|---|---|
| F1 | 参考仓几乎**没有 web 代码**（仅 `apps/web` 852 行 wasm 绑定 + 4 个构建产物）。"值得参考的功能"= 约 70 个 `boxuniverse-*` crate 的领域逻辑 | 移植对象是 **Rust crate**，不是 JS 文件 |
| F2 | 游戏向 crate 对兄弟 crate 的**耦合极浅**：`boxuniverse-math` 只是 `pub use glam::{Vec2, Vec3, …}`（同为 glam 0.29）；`boxuniverse-ecs` 只用到 `Entity { id: u32, generation: u32 }` 一个类型 | "直接复制"可行，只需改 import |
| F3 | 原生专属 crate（`render` 108k 行 wgpu/glow、`core`/`platform` winit、`ecs`/`math` rayon、`script` mlua、`audio` rodio、`net-*`/`network` tokio）**不移植** | 见 §2 不做清单 |
| F4 | 参考仓与用户舰队（fireRoad / p2d / 3dbuild / fx2d）的 MCP 约定一致：**Rust exe + 手写 stdio JSON-RPC 2.0**（仅 `serde_json`），`tool_specs`/`call_tool`/`surface`，工具带 `title` + `annotations`，`--once`/`--tools` 直调 | 我们的 MCP 同构实现 |
| F5 | 当前仓真相源：`capability-matrix.json`（132 项：129 real / 2 partial / 1 none，由测试证据推导）、`demo-manifest.json`（198 页：66 real）、README「已验证可用 / 尚未实现」 | MCP **只认这些源**，不读历史 PLAN 的宣称 |
| F6 | 当前仓核心 WASM **2470 KB / 2560 KB 预算**（余量 90 KB）；WebGPU 已有独立 `webgpu-pkg/` 的先例 | 新功能**不进核心包**，另起 `gameplay-pkg/` |
| F7 | 决策 D9：**不兼容 BoxUniverse 旧格式** | 本方案移植玩法逻辑，不碰 `.boxgame` 旧格式，不违反 D9 |
| F8 | 两仓同为 **Apache-2.0**、同一作者 | 复制合规；每个移植 crate 头部注明来源 |

## 2. 范围

**做**
- A. 第一批 6 个纯 Rust 游戏 crate 移植 + 独立 wasm 包 + JS 导出 + demo + 测试 + 能力矩阵。
- B. `boxengine-mcp`：15 工具 / 资源 / 提示词；注册到 ZCode 工作区与 `.mcp.json`；仓库 `AGENTS.md`。

**不做（记录为后续批次）**
- 原生专属 crate（见 F3）；`boxuniverse-quest`（耦合旧 `format`）、`timeline`（耦合 `render::camera_system`）、
  `prefab`/`effects`/`weapons`（线程/时间依赖待评估）、`lab`（406k 行实验仓）。
- 把新功能并入核心 `pkg/`（会击穿体积预算）。
- 旧 `.boxgame/.boxscene`（BoxUniverse 版）格式转换。

## 3. A 部分：移植到 web 端

### 3.1 第一批（按价值/风险排序）

| 参考 crate | → 本仓 crate | 行数 | 耦合点与改法 |
|---|---|---|---|
| `boxuniverse-ecs`（子集） | `boxengine-ecs` | 498 | 只取 `Entity` + `pool.rs`（EntityPool/TypedPool，18 测试）。Archetype 存储 / rayon 调度**不移植** |
| `boxuniverse-random` | `boxengine-random` | 319 | 仅 serde。SplitMix64 确定性随机流 + fork 子流 |
| `boxuniverse-localization` | `boxengine-localization` | 426 | thiserror/tracing。多语言字符串表 + 变量插值 |
| `boxuniverse-ai-game` | `boxengine-ai` | 1745 | `Vec3`→`glam`；`SeededRng`→`boxengine_random`。行为树/Blackboard/EQS/感知/战术/小队 |
| `boxuniverse-tilemap` | `boxengine-tilemap` | 1379 | `Vec2`→`glam`。瓦片地图/规则瓦片/blob/分块/批处理 |
| `boxuniverse-physics2d` | `boxengine-physics2d` | 1115 | `Entity`→本地同形类型；`Vec2`→`glam` |
| `boxuniverse-nav` | `boxengine-nav` | 7138 | `Vec3`→`glam`；`Entity`→本地；`Instant`→遥测时钟垫片 |

### 3.2 移植规则（保证"复制不走样"）

- **R1 源码逐字复制**：只允许改 5 类东西 —— crate 路径（`boxuniverse_*`→`boxengine_*`）、
  数学类型（→ `glam`）、`Entity`（同形本地类型）、`Instant`（→ 遥测时钟垫片）、原生 dev-dependency（criterion 基准不进第一批）。
- **R2 测试随源码走**：`#[cfg(test)]` 与 `tests/` 原样保留并全部通过，作为能力矩阵的 `unit-test` 证据。
- **R3 双目标通过**：host `cargo test` 与 `wasm32-unknown-unknown` `cargo check` 都必须过。
- **R4 不改语义**：发现参考实现的 bug 不在移植提交里顺手改，记录到 §8 待办。
- **R5 注明来源**：lib.rs 头部注明来源 crate、日期、许可证与改动清单。
- **R6 诚实遥测**：wasm32 无 `Instant`（运行期 panic），遥测时钟在 wasm 上读数为 0 = "未测量"，文档写明。

### 3.3 wasm 暴露

- 新 crate `boxengine-gameplay-wasm`（wasm-bindgen）→ `gameplay-pkg/`，**独立于核心 `pkg/`**。
- `js/package.json` 新增导出 `./gameplay`。
- demo：`examples/rust/` 下新增页面，并登记到 `demo-manifest`。
- 能力矩阵新增 `gameplay.*` 条目（证据 = Rust 单测 + e2e + demo）。

## 4. B 部分：`boxengine-mcp`

### 4.1 数据源与新鲜度

| 数据 | 首选（live） | 兜底（编译内嵌） |
|---|---|---|
| 能力矩阵 / demo 清单 | 仓库根 `*.json` | `include_str!` 快照 |
| API 面 | `api-surface.json`（`tools/build-api-surface.mjs` 从 wasm-bindgen 源码与 JS/PHP 入口生成） | 内嵌快照 |
| 文档 | `docs/**`、`README.md` | 索引内嵌，正文 live |
| `.boxscene` 校验 | **直接链接 `boxengine-format`**（与引擎同一份校验代码） | — |

仓库根解析顺序：`BOXENGINE_ROOT` → 从 cwd 向上找 `capability-matrix.json` → exe 目录向上。
`self_check` / `repo_status` 如实报告用的是 live 还是内嵌、是否过期。

### 4.2 工具（15，全部只读；`boxscene_validate` 为纯函数）

| 工具 | 作用 |
|---|---|
| `engine_overview` | 一次调用完成定位：版本、基线、能力统计、目录、构建/测试命令 |
| `capabilities_query` | 按关键字/状态/领域筛能力矩阵，带证据 |
| `capability_get` | 单能力详情 + 证据 + 相关 demo/API/已知边界 |
| `boundaries` | 「尚未实现 / 不要依赖」清单，可按关键字筛 |
| `api_search` / `api_get` | 检索 wasm / JS façade / Node SDK / PHP SDK 的 API 面（签名 + 文档 + 文件行号） |
| `demo_search` | 按关键字/真实性徽章找 demo |
| `game_recipe` | 给定玩法目标 → 只用 **real** 能力给出步骤、API、起步 demo，并明示缺失项 |
| `boxscene_validate` / `boxscene_schema` | 用引擎同源校验器校验 `.boxscene`；返回类型模型与错误码 |
| `reference_ports` | 参考 BoxUniverse crate → 本仓 crate → JS 暴露面 → 测试 的登记表 |
| `dev_guide` | 贡献者指南：架构 / 约定 / 加能力的流程 / 构建测试 / 体积预算 |
| `doc_read` | 读文档（空路径 = 索引；超长截断） |
| `repo_status` | 构建产物体积 vs 预算、api-surface 是否过期、可选探测工具链版本 |
| `self_check` | 服务自检 + 协议面统计（注解覆盖率必须 100%） |

### 4.3 资源与提示词

- 资源：`boxengine://overview`、`capabilities`、`api/wasm`、`demos/real`、`boundaries`、`ports`、
  `dev/contributing`、`docs/index`、模板 `docs/{path}`、工具字典 `tools/index` + `tools/{name}`。
- 提示词：`build-game`、`migrate-from-threejs`、`add-capability`、`port-from-boxuniverse`。

### 4.4 注册

- ZCode 工作区：`.zcode/config.json` → `mcp.servers.boxengine-mcp`（exe + `cwd`）。
- 通用：仓库根 `.mcp.json`（Claude Code 等）。
- 仓库 `AGENTS.md`：指路牌 + 真相规则 + "先问 MCP"。
- 用户级舰队注册（`~/.zcode/mcp.json`）属用户个人配置，**只在 README 给出片段，不代改**。

## 5. 实施步骤

| # | 步骤 | 验收 |
|---|---|---|
| S0 | 基线：改动前 `cargo test --workspace` | 记录通过数 |
| S1 | 移植 6 crate（R1–R6） | host 测试通过；wasm32 check 通过 |
| S2 | `boxengine-gameplay-wasm` + `gameplay-pkg/` + `./gameplay` 导出 | wasm-pack 构建成功；核心 `pkg/` 体积不变 |
| S3 | demo 页 + e2e + 能力矩阵 + 清单 | `verify-demos` / `verify-capability-matrix` 通过 |
| S4 | `tools/build-api-surface.mjs` → `api-surface.json` | 覆盖全部 wasm-bindgen 导出 |
| S5 | `boxengine-mcp` crate（rpc / surface / capabilities / api / demos / recipe / boxscene / ports / status） | 单测通过；注解覆盖率 100%；工具字典覆盖数 == 注册表 |
| S6 | 真实 stdio 会话实测（Node 客户端：initialize → tools/list → tools/call ×N） | 全部返回合法 JSON-RPC |
| S7 | 注册：`.zcode/config.json`、`.mcp.json`、`AGENTS.md` | 文件就位、路径可解析 |
| S8 | 文档：README、CHANGELOG、`docs/MCP.md` | 与实测一致 |

## 6. 验收标准

1. `cargo check --workspace`、`cargo test --workspace` 全绿，且通过数 **≥ 基线**。
2. 新 crate 在 `wasm32-unknown-unknown` 上 `cargo check` 通过。
3. 核心 `pkg/boxengine_wasm_bg.wasm` 体积不变（未被新功能污染）。
4. MCP：15 工具均有 `title` + `annotations`；`tools/index` 覆盖数 == 15；真实 stdio 握手与调用成功。
5. 没有任何新能力在缺少测试证据的情况下被标为 `real`。

## 7. 风险

| 风险 | 应对 |
|---|---|
| 移植中暴露参考实现的隐藏原生依赖 | 该 crate 退出第一批，如实记入 §8，不硬凑 |
| e2e 依赖本机浏览器/构建产物 | 不以 e2e 作为 `real` 的唯一证据；跑不通则如实写"未跑" |
| MCP 内嵌快照过期 | live 优先 + `repo_status` 过期提示 |
| 上下文过长导致中途遗忘 | 本文件 §8 持续回写进度 |

## 8. 进度记录

| 时间 | 步骤 | 结果 |
|---|---|---|
| 2026-12-13 | S0 基线 | `cargo test --workspace` **475 通过**（改动前） |
| 2026-12-13 | S1 移植 7 crate | 逐字复制 + 登记偏离；host **284 通过**（含物理新增 2 项回归）；wasm32 `cargo check` 通过 |
| 2026-12-13 | S2 玩法包 | `gameplay-pkg/` **334 KB**（wasm-opt 后）；核心 `pkg/` 2443 KB 未变；npm/build/CI 已接入；绑定层 **35** 测试 |
| 2026-12-13 | S3 demo + e2e + 矩阵 | `examples/rust/gameplay.html`；`js/e2e/gameplay.spec.ts` **10 项全过**（真实 Edge、`?fixed` 确定性步进）；能力矩阵 +6 条 `gameplay.*`（118 项 / 115 real）；demo 清单 194 页 / 181 demo；README 增补玩法包与导航网格边界 |
| 2026-12-13 | S4 API 面 | `api-surface.json`：wasm 322+1 / gameplay 163 / js 151 / node 28 / php 80；CI 加 `--check` |
| 2026-12-13 | S5 MCP | 15 工具 / 11 资源 / 3 模板 / 5 提示词；**53** 单测（注解 100%、返回形状逐工具实调、live/内嵌双模式、移植逐行比对）+ **3** stdio 集成测试 |
| 2026-12-13 | S6 真实会话 | `tests/stdio_session.rs` 起子进程跑完整握手；`tools/mcp-smoke.mjs`（Node，无 SDK）通过 |
| 2026-12-13 | S7 注册 | `.zcode/config.json`（`mcp.servers`，工作区自动连接）+ `.mcp.json` + `AGENTS.md`；用户级个人配置未改 |
| 2026-12-13 | S8 文档 | `docs/MCP.md`、README、CHANGELOG、本文件 |

### 补充（2026-12-14，S9）

| 时间 | 步骤 | 结果 |
|---|---|---|
| 2026-12-14 | 第 8 个移植 crate | `boxuniverse-bvh` 逐字移植（内联 7 测试通过）；`Bvh` 暴露 AABB 重叠查询 / 最近射线 / 自重叠对；`overlap_pairs` 返回调用方 id（上游是项下标）这一处登记为偏离 |
| 2026-12-14 | 绑定补齐 | `Squads`（多小队 / 指令 / 队形）、`TileBatch`（脏矩形 `[min_x,min_y,w,h]` + 视口 / 分块合批）；绑定层测试 35 → **44** |
| 2026-12-14 | 玩法包 | `gameplay-pkg/` **377 KB**（+43 KB，含 BVH 与两个新绑定）；核心 `pkg/` 仍 2443 KB |
| 2026-12-14 | e2e | `js/e2e/gameplay.spec.ts` 10 → **13 项**（Squads / TileBatch / Bvh），全部通过 |
| 2026-12-14 | 能力矩阵 | +`gameplay.spatial` → 当时 **119 项 / 116 real**（并发会话新增 `compat.textures` 后现为 120 / 117）；gameplay.ai 与 gameplay.tilemap 的证据补到新绑定 |
| 2026-12-14 | CI / 构建 | rust 作业加 Node + `node tools/mcp-smoke.mjs`；`build.bat` / `build.sh` 末尾构建 MCP release（`.zcode` 注册的 exe 不再变旧） |
| 2026-12-14 | 并发协作 | 另一会话在 09:37–09:38 新增 `examples/compat/texture.html` 与其 e2e 测试（未认领本租约路径）；未改动其文件，重新生成 demo 清单后 195 页 / 182 demo 全覆盖，其测试通过 |
| 2026-12-15 | 分瓦片导航绑定 | 新增 `TiledNav`（`crates/boxengine-gameplay-wasm/src/nav.rs`）：`build_tiled` + 跨瓦片 `find_path` / `project_point` / 门户表 / `stats()`；host 绑定测试 44 → 46，e2e 13 → 14；`gameplay-pkg/` 419 KB；能力矩阵 +`gameplay.nav.tiled`（131 / 128 real） |
| 2026-12-15 | 全量校验 | Rust **880 通过 / 0 failed**；Vitest **323**；Playwright **110**；PHP **21**；三个 verify 脚本全过；核心 wasm 2460 KB / 2560 KB（由并发会话推进，本轮未改核心包） |
| 2026-12-14 | 全量校验 | Rust **866 通过 / 0 failed**（`--no-fail-fast` 汇总）；Vitest **275**；Playwright **95**；PHP **21**；三个 verify 脚本全过；核心 wasm 2443 KB 未变 |
| 2026-12-14 | UV / cutout / 排序 | 兼容层 UV 变换（`set_uv_transform` + `Vector2` repeat/offset）、逐实例 alpha cutoff（location 9 + flat varying + instanced shadow）、透明对象逐三角形排序（opt-in、动态 EBO、20k 预算）；Rust **875**、Vitest **279**（架构 122、兼容 54）、e2e **97**、PHP **21**、矩阵 **122 / 119 real**、demo **196 页 / 183 demo（64 real）**、核心 wasm **2459 KB** |
| 2026-12-14 | Inspector（P5-6） | 零依赖诊断浮层 `js/src/inspector`（FPS/帧时/draws/裁剪/实例/对象/组/混合/程序/纹理/状态切换/堆/实例容量/GPU timer），`F2` 切换、`dispose()` 清理定时器/热键/DOM；新增 `examples/rust/inspector.html` 与 6 项单测 + 3 项 e2e；Vitest **287**（架构 124）、e2e **100**、矩阵 **123 / 120 real**、demo **197 页 / 184 demo（65 real）** |
| 2026-12-14 | CLI（P5-5） | `boxengine create/validate/serve/version/help`：create 生成 5 文件起步项目，validate 复用运行时校验器（非法退出 2），serve 带 MIME + 穿越防护；`bin`/`./cli` 导出与 `dist/package.json` ESM；Vitest **297**（CLI 10）、e2e **103**（CLI 3）、矩阵 **124 / 121 real**；demo/WASM 不变 |
| 2026-12-14 | 迁移 codemod（P5-7） | `boxengine migrate` 改写 three 根导入 / OrbitControls、side-effect 与动态 import，报告不兼容模块/符号/默认导入；默认 dry-run，`--write` 落盘，`--strict` 退出 2；10 项单测（含与 compat 导出对齐、幂等、目录扫描）+ 1 项 e2e；Vitest **307**、e2e **104**、矩阵 **125 / 122 real** |
| 2026-12-14 | CLI 截图/基准 + 排序优化 | `boxengine screenshot/bench`：本地文件临时服务、可选 Playwright、PNG/median/p95/fps/引擎统计、`--json`；3 项单测 + 1 项 e2e；透明三角形排序改为只算 `view*model` 第三行 z（结果不变、WASM 2459 KB）；Vitest **310**、e2e **105**、矩阵 **126 / 123 real** |
| 2026-12-14 | React 适配器（P5-3） | `@boxuniverse/boxengine/react`：`BoxEngineCanvas` 惰性 wasm、setup/onReady/onFrame/onError、ResizeObserver + DPR、rAF 循环、imperative handle、StrictMode dispose、可注入 factory、`useId` SSR id；7 项 jsdom 单测；Vitest **317**、矩阵 **127 / 124 real** |
| 2026-12-14 | Vue 适配器（P5-4） | 抽出框架无关 `EngineHost`（React 同步复用）；`@boxuniverse/boxengine/vue` 的 `BoxEngineCanvas` 提供 setup/onError props、expose、可注入 factory、Vue `useId` SSR id；3 项 jsdom 单测；Vitest **320**、矩阵 **128 / 125 real**；js API surface **235** exports |
| 2026-12-14 | 实例上传优化 | `matrix_version` / `tint_version` / `cutoff_version` 分离 + 脏区间合并，静态帧 0 字节；10 万实例 e2e：单实例颜色 **16 B**、矩阵 **64 B**、cutoff **4 B**；新增 `instance_upload_bytes()`；Rust **877**、e2e **108**、矩阵 **130 / 127 real**、WASM **2460 KB** |
| 2026-12-14 | 静态文档站（P5-1） | `marked` 渲染全部 docs/README/CHANGELOG + 自动生成 matrix/demos/api-surface 页面；29 页 / 802 本地链接 / 130 能力 / 197 demo / 864 API 行校验；2 项浏览器 e2e（导航、矩阵过滤、API/demo 搜索）；build/CI 接入；e2e **108**、矩阵 **130 / 127 real** |
| 2026-12-14 | `.boxscene` 扩展 | 节点 `castShadow` 逐对象生效、材质 `alphaTest` 映射 cutout；`receiveShadow` 仍警告；Rust/TS/PHP 校验 + Node/PHP builder + loader e2e；夹具 34 条；Rust **878**、Vitest **323**、e2e **109**、PHP **22** |
| 2026-12-14 | 已知抖动 | `crates/boxengine-core/tests/test_scene_graph.rs::ten_thousand_nodes_update_within_budget` 是 **1.5ms 性能门**，并发会话在用机器时偶发 1.7ms 失败（多次复跑 2/3 通过）；与本轮改动无关，未放宽门限 |
| 2026-12-15 | `.boxscene` 纹理贴图 | 材质 `map` + `uvRepeat`/`uvOffset`；错误码 `invalid_texture` / `unknown_asset`；`boxscene_missing_textures()` 诊断；JS `loadBoxScene()`（校验 → fetch → bytes/sha256 → RGBA8 解码 → 上传 → 绑定，失败回滚，可注入 fetch/decode）；夹具 34 → 38；确定性 64×64 PNG + `examples/rust/boxscene-texture.html`；Rust **880**、Vitest **344**、e2e **111**、PHP **23**；矩阵 **132 / 129 real**、demo **198 页 / 185 demo（66 real）**、WASM **2467 KB** |
| 2026-12-17 | `.boxscene` UV 旋转/中心点 | 材质 `uvRotation` / `uvCenter`（three.js `texture.rotation` / `texture.center` 语义：先绕中心旋转 → 乘 repeat → 加 center+offset）；`u_uv_rotation` 覆盖场景/实例/阴影/cutout/XR/深度预通道；WASM `set_uv_rotation` / `uv_rotation`；TS/Node/PHP 校验与 builder、兼容层 diff 推送；夹具 38 → 41；demo 30° 旋转 + e2e；Rust **886**、Vitest **348**、e2e **111**、PHP **23**；WASM **2470 KB**（余 90 KB）；矩阵 **132 / 129 real**、demo **198 页 / 185 demo（66 real）**、文档站 29 页 / 804 本地链接 / 905 API 行 |

### 过程中的事实与偏离（必须如实记录）

- **上游 2D 物理缺陷（已修复并登记）**：`boxuniverse-physics2d` 的宽阶段只扫 `+x/+y` 邻格，
  跨格边界的静态体（如以原点为中心的地面）对一侧刚体**完全没有接触对** —— 表现为"原点左侧
  的刚体穿过地面"。修复为扫满八邻域（`src/lib.rs` 7 行差异，登记在 `ports.rs`），新增
  `tests/ported_regressions.rs`（2 项）。这是移植中唯一一处**有意**改变语义的地方。
- **上游编译告警保留**：`boxengine-physics2d/src/lib.rs:470`（多余括号）、
  `boxengine-nav/src/navmesh.rs:1409`（未用 mut）、`navmesh.rs:1951` / `pathfinding.rs:245,313`
  （未用赋值）共 5 处，按"不改上游语义"保留，不影响测试。
- **默认体素下导航网格路径会锯齿**：`NavMesh` 用缺省 `cell_size` 0.3 时，斜向 16√2 ≈ 22.6 m
  的直线距离会烘焙出 24.2 m 的路径；`{"cell_size":0.25}` 接近直线。已写入 README 边界。
- **wasm32 上没有 `Instant`**：`NavGrid::stats()` 的 `elapsed_us` 恒为 0（= 未测量），
  不是"很快"。e2e 明确断言这一点。
- **未绑定到 JS 的上游模块**：`squad`、`batching`、`elevation`、`tiled`、
  `RandomSelector` / `RandomSequence`；`boxengine-ecs` 只移植了 `Entity` + 对象池。
  已写入 README 边界与 `reference_ports`。
- **根 `Cargo.toml` 的 `[workspace.dependencies]` 仍留有 `../BoxUniverse/boxuniverse-*` 路径依赖**
  （改动前就存在、当前没有任何成员使用）。属既有遗留，未在本次改动中清理。
- 仓库仍**没有任何提交**（`git status` 全是未跟踪文件）；本次未执行 `git add/commit`。
