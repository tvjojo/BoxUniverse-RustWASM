# BoxEngine 升级方案（2027）— 入口摘要

> 状态：**P0 完成 + 物理 v1 已交付（2026-12-02），P1 进行中**  
> 详细文档：
> - [差距分析与研究方案](docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)
> - [产品与工程升级计划 v2.2](docs/plan/2027-ENGINE-PRODUCT-PLAN.md)
> - [P0 Spike 报告](docs/spikes/README.md) ｜ [ADR 目录](docs/adr/) ｜ [能力矩阵](capability-matrix.json)

---

## 1. 审计结论（一句话）

当前不是"比 three.js 少几个功能"，而是**核心渲染管线尚未成立、四套实现彼此割裂、演示与真实能力脱节**。  
应先做"真实性重置 + 核心管线重建"，再谈高级特性。

## 2. 五个关键事实

1. WebGL 主路径对所有网格使用**无光照 Basic Shader**，灯光从未参与渲染（`js/src/Scene.ts:254`、`WebGLRenderer.ts:200`）。
2. 材质纹理槽位从未绑定/采样，纹理系统是死代码（`Material.ts:21`，渲染器无 `bindTexture`）。
3. Rust/WASM **不参与渲染**且 `cargo check` 失败（`boxengine-wasm/src/lib.rs:130`、`:175`）。
4. 存在四套互不连通的实现：Rust crates / TS 引擎 / Canvas2D 引擎 / PHP SDK；119 个 HTML 的能力取决于打开哪一个。
5. **0 个自动化测试、0 个性能基准**；构建脚本先删 `dist` 再失败；CI 不可能绿。

## 3. 已确认战略（2026-12-01）

> **双主线：后端驱动 + three.js 兼容；Rust 全内核 + Rust 双渲染器；WebGPU/XR 并行；自研物理受控子集；5 人 6 个月。**

| 主线 | 内容 | 目的 |
|---|---|---|
| 兼容线 | Object3D / BufferGeometry / PBR / glTF / OrbitControls | 降低迁移成本，复用 three.js 知识 |
| 差异线 | PHP/Node 场景 DSL、`.boxscene`、服务端生成 | 避开与 three.js 正面竞争 |
| 内核线 | Rust 负责场景图、变换、动画、裁剪、物理、资产、渲染后端 | 状态一致、批处理性能、可序列化 |
| 质量线 | 测试/截图/基准/能力矩阵/真实 demo | 修复信任，建立长期壁垒 |

### 3.1 已确认决策

| # | 决策 | 结果 |
|---|---|---|
| D1 | 产品定位 | 双主线（后端驱动 + three.js 兼容） |
| D2 | API 策略 | 双 API（兼容子集 + 自有语法糖） |
| D3 | WASM 角色 | **全内核（场景图/动画/裁剪/物理/渲染后端在 Rust）** |
| D4 | 团队 / 周期 | **5 人 / 6 个月到 v1.0** |
| D5 | WebGPU / XR | **现在并行开发**（WebGL2 仍为验收基线） |
| D6 | 旧 demo | **全部保留 + 真实性徽章**（manifest 自动注入） |
| D7 | 物理 | **继续自研**（受控子集 + W10 降级门） |
| D8 | PHP 优先级 | 一等公民 |
| D9 | BoxUniverse 格式 | **不兼容旧格式（已确认）** |
| D10 | 目标平台 | 桌面 + 移动优先，XR 并行预研 |

## 4. 路线图（26 周 / 6 个月）

| 阶段 | 周期 | 目标 | 里程碑 |
|---|---|---|---|
| P0 | W1–2 | 真实性重置、工程基线、4 个架构 Spike | CI 绿、3 个 Rust 冒烟 demo、边界/物理/wgpu 双后端结论 |
| P1 | W3–8 | Rust 内核地基 + Rust WebGL2 | PBR + 纹理 + 光照 + 阴影 + 兼容 API |
| P2 | W5–12 | 资产、动画、物理 | glTF + 骨骼动画 + 物理 v1 + PHP SDK |
| P3 | W9–16 | 性能与高级渲染 | 100k 实例、IBL、Bloom/SSAO、3 个旗舰 demo |
| P4 | W11–20 | WebGPU 与 XR（并行） | Rust/wgpu 双后端、compute、XR、5 个双后端 demo |
| P5 | W17–24 | 生态与文档 | 50 个真实 demo、文档、npm/PHP 包 |
| P6 | W23–26 | 发布 | 审计、RC、v1.0 |

**关键架构决策**：

- **全内核 + 全 Rust 渲染 = 场景图/动画/裁剪/物理/资产 + WebGL2/WebGPU 渲染器都在 Rust**；TS 只保留 façade、控制器、DOM 与 XR 桥接，代码中不允许 `gl.*`。WebGL2 由 wgpu 的 GLES 后端承担；若不达标，改用 Rust `web-sys` 自定义后端（+3–4 周）。
- **JS façade 采用"本地镜像 + 每帧批量提交"**，禁止逐属性调用 WASM；目标每帧跨边界 ≤20 次。
- **自研物理只做受控子集**：sphere/box/capsule/convex/trimesh + 角色控制器 + 基础关节；W10 不达标即换 Rapier（API 不变）。

## 5. 决策门与降级

| 门 | 时间 | 未达标动作 |
|---|---|---|
| G0 | W2 | 边界不达标 → 变换图回 JS；wgpu GL 不达标 → 启用 Rust web-sys WebGL2 后备（+3–4 周） |
| G1 | W8 | 砍高级材质，保 PBR；延后 Raycaster |
| G2-P | W10 | 物理切 Rapier 后备 |
| G2 | W12 | 砍 Morph/压缩纹理，保核心 glTF + 动画 |
| G3 | W16 | 砍 CSM/DOF，保实例化/IBL/Bloom |
| G4 | W20 | WebGPU 降 preview；XR 降 demo |
| G5 | W24 | demo 50 → 30；文档保 P0 API |
| G6 | W26 | 延期发布，不带病上线 |

## 6. 批准后的第一周 — 已完成（2026-12-02）

- [x] 修复 `cargo check` 与构建脚本；
- [x] 加 lockfile、Vitest/Playwright/Rust 测试、CI；
- [x] 建立 `demo-manifest.json` 与 `capability-matrix.json`，给 135 个 HTML 注入徽章；
- [x] 跑通 3 个 Rust 渲染冒烟 demo（triangle / lit cube / textured cube）；glTF 延后到 P2；
- [x] 启动 4 个 Spike：批量边界、wgpu WebGPU、wgpu WebGL2、物理原型；
- [x] 建立边界性能基线（10k 节点 0.208ms release）；
- [x] README 改为"当前真实能力"；CHANGELOG 增加真实性说明。

## 7. P0 实测结果

| 项 | 结果 |
|---|---|
| `cargo check --workspace` | ✅ 绿（原 `physics_body_id` 编译错误已修） |
| `cargo test --workspace` | ✅ 全绿，**190 项通过 / 0 ignored**（物理门槛已转正） |
| `npm test`（Vitest） | ✅ 35 项通过（含 27 项 JS 零 GL 架构测试） |
| `npm run typecheck` | ✅ 通过 |
| **Playwright e2e（真实浏览器）** | ✅ **16 项通过，含物理、1k 场景、嵌套变换、7 图元、多光源、材质/缓存、阴影、后处理、资源生命周期、渲染标志/事件与像素回读** |
| demo 清单 | ✅ 143 页 / 130 demo 全覆盖，0 unknown |
| 能力矩阵 | ✅ 39 项（33 real / 4 partial / 2 none，由测试证据推导） |
| WASM 构建 | ✅ `pkg/boxengine_wasm_bg.wasm` 产出（含 wasm-opt） |

**三个冒烟 demo 的像素证据**（960×540，Edge/Chromium）：

| demo | 不同颜色数 | 前景占比 | 绘制耗时 |
|---|---|---|---|
| triangle | 25,872（顶点渐变） | 9.5% | <0.1ms |
| lit-cube | 26（平面着色） | 6.4% | <0.1ms |
| textured-cube | 1,054（纹理+光照） | 6.6% | <0.1ms |

**四个 Spike 结论**（详见 [docs/spikes/](docs/spikes/README.md)）：

1. **边界** ✅ 通过：release 0.208ms / 10k 节点（门槛 1.5ms，裕量 7.2×）
2. **wgpu WebGPU** ✅ 编译层通过：宿主 + wasm32 均可编译，6 项测试通过
3. **wgpu WebGL2** ⚠️ 编译通过、运行未验证；**P0 交付走 `web-sys` 后备（已在浏览器验证）**
4. **物理** ✅ v1 达标：SAP + AABB 窄相 + 顺序冲量 + split impulse；100 盒 60s 全部睡眠，1k 盒 release **3.888ms/步**；角色控制器与 OBB 旋转待 W10 前交付

## 8. 验收底线

- 每个功能：API + 类型 + 测试 + 截图 + 文档 + `dispose()`。
- 每个 demo：真实可运行，禁止 UI 模拟冒充引擎能力。
- 每个版本：CI 绿、基准可重复、CHANGELOG/迁移说明齐全。

---

> **P0 已执行完毕，物理 v1 已按方案 A 交付，P1 继续进行。**
> 架构按"WebGL2 与 WebGPU 渲染器均为 Rust、不兼容 BoxUniverse 旧格式"修订为 v2.2。
> 物理：100 盒堆叠与 1k 盒性能已达标，**不切 Rapier**；
> W10 前只剩角色控制器与 OBB 旋转两项风险（见 [Spike 4](docs/spikes/004-physics.md)）。
