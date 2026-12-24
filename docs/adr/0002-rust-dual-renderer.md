# ADR-002: 两个 GPU 后端都由 Rust 实现

- 状态：**已接受**（2026-12-02，v2.2 修订）
- 日期：2026-12-02
- 关联：[升级计划 §3.2](../plan/2027-ENGINE-PRODUCT-PLAN.md)

## 背景

v2.1 曾计划「场景图在 Rust，WebGL2 渲染器用 TypeScript，WebGPU 用 Rust/wgpu」。
产品负责人于 2026-12-02 明确要求：**WebGL2 渲染器也必须是 Rust**。

理由是双渲染器如果一边是 TS、一边是 Rust，材质/排序/裁剪逻辑必然出现两份实现，
长期会退化回审计所发现的「四套割裂实现」。

## 决策

- WebGL2 与 WebGPU 后端**都用 Rust 实现**，共享渲染图、材质定义与 shader。
- TS 层**不允许出现任何 GL 调用**：`js/src` 中不得出现 `gl.*` 或 `WebGL2RenderingContext`。
  CI 通过架构检查强制该约束（见 `.github/workflows/ci.yml` 与 `P1-D11`）。
- `WebGLRenderer` / `WebGPURenderer` 只是 JS 包装器：构造时把 canvas 交给 WASM，
  `render()` 触发 Rust 内部的更新、裁剪与绘制。
- 存量 `js/src/WebGLRenderer.ts`、`Scene.renderWebGL` 标记 legacy，
  Rust 路径通过验收后删除，避免双实现漂移。

## 实现路径

| 方案 | 说明 | 状态 |
|---|---|---|
| **主方案：wgpu 双后端** | wgpu 的 `webgl` feature 在 wasm 上走 GLES/WebGL2；与 WebGPU 共享渲染图与 WGSL | 待 P0 Spike 3 验证 |
| **后备：Rust `web-sys` WebGL2** | 直接用 `web_sys::WebGl2RenderingContext`，shader 由 naga 转 GLSL ES 3.0 或共享材质规格生成 | **P0 已用此后备路径交付冒烟 demo** |

> P0 的三个冒烟 demo 走的是**后备路径**（`crates/boxengine-wasm/src/webgl2.rs`）。
> 这条路径已经证明「Rust 拥有 GL 上下文、JS 零 `gl.*`」是可行的；
> 是否切换到 wgpu 统一实现由 Spike 3 决定，不阻塞 P0。

## 后果

### 正面

- 单一渲染实现，材质/排序/裁剪只有一份
- 渲染逻辑可被 `cargo test` 覆盖（几何、绕序、布局均有宿主测试）
- 与 ADR-001 的内核位置一致，边界只传命令不传绘制

### 负面 / 风险

- wgpu 的 WebGL2 后端能力/性能未知（**最高风险**，见 ADR-006）
- Rust 编译到 WASM 的迭代速度慢于 TS 热重载
- XR 的 `XRWebGLLayer` framebuffer 可能无法被 wgpu 直接写入

## 未采用的替代方案

**TS 直写 WebGL2**：交付更快、调试更容易，但会永久产生两份渲染逻辑，
且与 D3「全内核」冲突。已否决。

## 验证

- `crates/boxengine-wasm/src/webgl2.rs`：Rust 持有 context/program/VAO/texture
- `js/e2e/rust-demos.spec.ts`：真实浏览器中回读 framebuffer 像素，证明绘制确实发生
- `crates/boxengine-wasm/tests/test_webgl2_geometry.rs`：绕序/步长/UV 等宿主测试
