# Spike 2 — wgpu 驱动 WebGPU

- 日期：2026-12-02
- 关联：[ADR-005](../adr/0005-webgpu-xr-parallel.md)、[计划 §8.1](../plan/2027-ENGINE-PRODUCT-PLAN.md)
- 代码：`crates/boxengine-wgpu-spike/`（291 行渲染器 + 6 项测试）

## 问题

团队没有 wgpu/WebGPU 经验，而计划要求 WebGPU 与 WebGL2 **现在并行**（D5）。
需要在 P0 回答：Rust/wgpu 能否在 wasm 上跑起来？样板代码量多大？

## 实测

| 检查项 | 结果 |
|---|---|
| wgpu 版本 | **23.0.1**（`Cargo.lock` 锁定） |
| `webgpu` feature | ✅ 存在且为 default |
| 宿主编译 `cargo check -p boxengine-wgpu-spike` | ✅ 通过 |
| 宿主测试 `cargo test -p boxengine-wgpu-spike` | ✅ **6 项通过** |
| wasm32 编译 `--target wasm32-unknown-unknown` | ✅ 通过（见 Spike 3） |
| 实例化 + 适配器 + 设备 + 管线 + 提交 | ✅ 编译通过，API 可用 |

## 关键 API 结论（wgpu 23）

- `Instance::new(InstanceDescriptor)` — **按值**传入（不是引用）
- `instance.create_surface(target) -> Result<Surface<'_>, CreateSurfaceError>`
- `instance.request_adapter(&RequestAdapterOptions) -> impl Future<Output = Option<Adapter>>`
- `adapter.request_device(&DeviceDescriptor, Option<&Path>) -> impl Future<...>`
  - `DeviceDescriptor` 字段：`label` / `required_features` / `required_limits` / `memory_hints`
- `VertexState::entry_point` 是 **`Option<&str>`**（不是 `&str`）
- `VertexBufferLayout.attributes` 借用数组 → `vertex_attr_array!` 必须绑定到命名局部变量，
  否则临时值提前释放

## 样板代码量

单个三角形（不含 surface 创建）约 **291 行**，其中：

| 部分 | 行数（约） |
|---|---|
| WGSL shader | 25 |
| 顶点数据 + 布局 | 20 |
| device/queue/pipeline 构建 | 90 |
| 每帧 render pass | 55 |
| 宿主测试 | 100 |

**含义**：wgpu 的样板是**固定成本**，一旦写好可被渲染图复用；
但每新增一个 pass / 资源类型都要重复类似的描述符样板。
对比 P0 已交付的 `web-sys` 路径（591 行含 3 个 demo、纹理、光照），
**两者的样板量级相当**，wgpu 的优势在于与 WebGPU 共享同一份管线代码。

## 残留风险 / 未完成

1. **尚未在浏览器中实际运行 WebGPU**：本次只证明「编译 + API 面可用」。
   浏览器运行需要 wasm-bindgen 包装 + `navigator.gpu.requestAdapter()`，
   计划在 P4 的 wgpu 工作流中完成。
2. **headless CI 的 WebGPU 可用性未知**：Chromium headless 需要
   `--enable-unsafe-webgpu` 等 flag，可能需要真机/有头模式做视觉回归。
3. **功能覆盖 <60% 前不得宣称双后端生产可用**（ADR-005）。

## 决策门结论

**Spike 2 通过（编译层面）**：Rust/wgpu 路线可行，无 API 层面的阻断。
浏览器端到端与功能覆盖是 P4 的交付内容，不阻塞 P0 退出。
