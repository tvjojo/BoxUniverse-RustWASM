# ADR-001: Rust 全内核（场景状态与计算的权威实现在 Rust）

- 状态：**已接受**（2026-12-01，产品负责人确认 D3）
- 日期：2026-12-01
- 关联：[升级计划 §3](../plan/2027-ENGINE-PRODUCT-PLAN.md)、[差距分析 §6.2](../analysis/2026-12-THREEJS-GAP-ANALYSIS.md)

## 背景

仓库内并存四套互不连通的实现：Rust crates、TypeScript WebGL 引擎、独立 Canvas2D bundle、PHP SDK。
`cargo check` 曾直接失败，119 个 demo 的能力取决于打开哪一个文件。

产品定位（D1/D2）是「后端驱动 + three.js 兼容」双主线，需要**一份权威状态**支撑：
服务端（PHP/Node）生成的场景、客户端运行时状态、序列化格式必须一致。

## 决策

场景图、层级传播、变换、动画、裁剪、物理、资产解析的**权威状态与计算全部放在 Rust**。
JS/TS 只保留：

- three.js 兼容 façade 与 `Object3D` 本地镜像
- 控制器、DOM、事件分发
- 浏览器 XR 会话桥接

**渲染后端同样全部为 Rust**（见 ADR-002 / ADR-006）。

## 后果

### 正面

- 状态单一来源，服务端与客户端不会漂移
- 计算可批量、可测试、可在宿主环境跑 `cargo test`
- 为 WebGPU 与 compute 路径保留统一实现

### 负面 / 风险

- JS↔Rust 边界成本是头号风险（见 ADR-003）
- 调试链路变长（Rust ↔ wasm ↔ 浏览器）
- 需要 JS façade 维护属性镜像，存在同步语义复杂度

## 未采用的替代方案

1. **JS 内核 + WASM 计算加速**：交付更快，但服务端/客户端状态仍需两套实现，长期漂移。
2. **双内核（JS 与 Rust 各一套）**：维护成本不可接受。

## 验证

- `crates/boxengine-wasm/src/boundary.rs` + `tests/test_boundary.rs`：批量提交与增量更新
- G0 决策门对 10k 节点提交+更新设定 ≤1.5ms 预算（实测数据见 `docs/spikes/001-boundary.md`）
