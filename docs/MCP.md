# boxengine-mcp — 让 AI 以测试证据认识 BoxEngine

`crates/boxengine-mcp` 是 BoxEngine（RustWASM）自己的 MCP 服务器：Rust 可执行文件 + 手写
stdio JSON-RPC 2.0（只依赖 `serde_json`），**全程只读** —— 不改文件、不跑构建、不发网络请求。
它与用户的舰队（`universe-mcp` / `p2d` / `3dbuild` / `fx2d`）同构，形态便于 ZCode 直接注册。

它解决的问题：大模型对引擎的认知常常来自 README 的历史宣称或旧计划。本仓库的文化是
**没有自动化测试证据就不算 `real`**，而这份证据分散在能力矩阵、API 面、demo 清单与 README
边界里。MCP 把这些"真相文件"变成可检索的工具，并在结果里永远带上**证据路径**与
**数据来源**（live / embedded）。

## 1. 快速开始

```powershell
cargo build -p boxengine-mcp --release
node tools/mcp-smoke.mjs --exe target/release/boxengine-mcp.exe   # 冒烟：15 工具 / 11 资源 / 5 提示词

# 单次直调（不经 JSON-RPC，排障最方便）
target/release/boxengine-mcp.exe --once engine_overview
target/release/boxengine-mcp.exe --once capability_get '{"id":"gameplay.nav"}'
target/release/boxengine-mcp.exe --tools
```

无参数启动即 MCP stdio 服务器（一行一条消息）。

## 2. 注册

### 工作区（已就位，团队共享）

`.zcode/config.json`：

```json
{
  "mcp": {
    "servers": {
      "boxengine-mcp": {
        "type": "stdio",
        "command": "E:\\C\\BoxUniverse-RustWASM\\target\\release\\boxengine-mcp.exe",
        "args": [],
        "cwd": "E:\\C\\BoxUniverse-RustWASM",
        "env": { "BOXENGINE_ROOT": "E:\\C\\BoxUniverse-RustWASM" },
        "timeoutMs": 30000
      }
    }
  }
}
```

- 工作区声明的 MCP 服务器在会话启动时**自动连接**；改完配置重开会话，或到
  **Settings → MCP** 看状态。
- 配置文件的 MCP 条目**不展开 `${...}`**，必须是具体绝对路径；**未知字段会让整条被丢弃**。
- `.mcp.json`（仓库根，`mcpServers` 顶层键）是给 Claude Code 等其它客户端用的同一份注册。
- 换机器 / 换路径：重新 `cargo build -p boxengine-mcp --release`，把上面两处路径改成新位置。

### 用户级舰队（可选，不代改）

个人配置在 `~/.zcode/cli/config.json` 的 `mcp.servers`（旧的 `~/.zcode/mcp.json` 用
`mcpServers`）。同名的用户条目会**覆盖**工作区条目。片段同上，把 `command` 指向本机 exe。

## 3. 工具（15 个，全部 `readOnlyHint: true`）

| 工具 | 作用 | 关键参数 |
|---|---|---|
| `engine_overview` | 一次定位：版本、验收基线、能力统计、包形态、目录、命令 | — |
| `capabilities_query` | 筛能力矩阵（状态由测试证据推导） | `query` / `status` / `area` / `limit` |
| `capability_get` | 单能力详情：逐条证据（live 时复核文件存在）、相关 demo / API / 边界 | `id` |
| `boundaries` | README「尚未实现（不要在生产中依赖）」清单 | `query` / `limit` |
| `api_search` | 检索五个 API 面（wasm / gameplay / js / node / php） | `query` / `surface` / `limit` |
| `api_get` | 精确签名、参数、文档，以及仓库里的**真实调用点** `file:line` | `symbol` / `owner` / `usages` |
| `demo_search` | 按徽章找 demo（只有 `real` 有自动化测试证据） | `query` / `status` / `renderer` |
| `game_recipe` | 由玩法目标反推步骤、API、起步 demo、缺失项 | `goal` |
| `boxscene_validate` | 用**引擎同一份** `boxengine-format` 校验 `.boxscene` | `scene` |
| `boxscene_schema` | `.boxscene` 规范摘要 / 全文、错误码、已校验示例 | `section` |
| `reference_ports` | BoxUniverse 移植对照：已移植 / 漂移 / 未移植原因 / 候选 | `query` |
| `dev_guide` | 架构 / 约定 / 新增能力 / 构建测试 / 移植 / MCP 用法 | `topic` |
| `doc_read` | 读仓库文档（`path#章节` 可下钻） | `path` / `max_chars` |
| `repo_status` | 核心 wasm 体积预算、生成文件是否过期、可选工具链探测 | `probe_toolchain` |
| `self_check` | 服务自检：数据来源、过期、注解与工具字典覆盖率 | — |

每个工具还有 `title` 与 `annotations`（`readOnlyHint` / `destructiveHint: false` /
`idempotentHint: true` / `openWorldHint: false`），客户端可据此分级放行、批量调用。

### 资源（11）与模板（3）

`boxengine://overview`、`catalog/tools`、`capabilities`、`boundaries`、`api/wasm`、
`api/gameplay`、`demos/real`、`ports`、`docs/index`、`dev/contributing`、`status`；
模板：`boxengine://docs/{path}`、`boxengine://capability/{id}`、`boxengine://api/{symbol}`。

### 提示词（5）

`build-game`（用已验证能力做游戏）、`migrate-from-threejs`、`add-capability`、
`port-from-boxuniverse`、`audit-claims`（核对"某能力可用"有没有证据）。

## 4. 数据从哪来

| 数据 | 权威文件 | 生成方式 |
|---|---|---|
| 能力状态 | `capability-matrix.json` | `node tools/build-capability-matrix.mjs`（状态由证据文件是否存在推导） |
| demo 徽章 | `demo-manifest.json` | `node tools/build-demo-manifest.mjs` |
| API 面 | `api-surface.json` | `node tools/build-api-surface.mjs` |
| 边界 | `README.md`「尚未实现」 | 手写（`boundaries` 解析） |
| 文档 | `README.md`、`docs/**`、ADR、Spike、计划 | 仓库 |
| 移植登记 | `crates/boxengine-mcp/src/ports.rs` | 手写登记 + **单测机检** |
| `.boxscene` 校验 | `boxengine-format` | 与 WASM 运行时同一份代码 |

**live 优先**：能定位到仓库根（`BOXENGINE_ROOT` → cwd 向上 → exe 向上，判据是根下有
`capability-matrix.json`）就读磁盘上的最新文件；否则用编译期 `include_str!` 的内嵌快照。
`self_check` / `repo_status` 如实报告用的是哪一种；`repo_status` 还会比较生成文件与其源码的
修改时间，标出 `stale`。

## 5. 守门（为什么它可以被信任）

- 工具注解覆盖率 100%、工具字典（返回形状）覆盖数 == 工具数 —— 缺一个单测就红。
- 每个工具声明的返回键都会用真实参数**调一遍**核对，目录不会过期。
- `reference_ports` 在能定位到参考仓时**逐行比对**已移植 crate：与上游的差异必须**恰好**
  等于登记的 `allowed_diff`（`src/lib.rs` 里"逐字复制"的说法有机器背书）；参考仓里每个
  `boxuniverse-*` crate 都必须归类。
- 真实 stdio 会话由 `tests/stdio_session.rs` 起子进程验证：通知不回包、坏 JSON 回 `-32700`、
  未知方法回 `-32601`、工具错误 `isError` 而不破坏会话、`--once` / `--tools` 退出码。
- `tools/mcp-smoke.mjs` 是 CI 可用的 Node 客户端（不依赖 SDK）。

## 6. 它**不**做什么

- 不写文件、不改配置、不触发构建；`repo_status` 只有在 `probe_toolchain: true` 时才运行
  `cargo --version` 这类**只读**命令（10 秒超时）。
- 不复制真相：能力状态来自矩阵，签名来自 `api-surface.json`，边界来自 README；这里只有
  检索与"相关项联想"。
- 不声称未比对的事：找不到参考仓时 `reference_ports` 报 `unavailable`，不会说"已核对"。
- 内嵌快照是编译期固定的：exe 更新后快照才更新；在仓库内运行时总是读磁盘，不受影响。