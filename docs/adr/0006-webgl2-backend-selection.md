# ADR-006: WebGL2 后端选型与降级（wgpu GL vs Rust web-sys）

- 状态：**已接受**（2026-12-02，v2.2）
- 日期：2026-12-02
- 关联：[ADR-002](0002-rust-dual-renderer.md)、[Spike 3](../spikes/003-wgpu-webgl2.md)

## 背景

ADR-002 要求 WebGL2 渲染器由 Rust 实现。有两条可行路径：

1. **wgpu 的 `webgl` feature**：同一套渲染图/材质/WGSL，WebGL2 路径由 naga 转译为 GLSL ES 3.0。
2. **Rust `web-sys` 直写 WebGL2**：`WebGl2RenderingContext`，性能与兼容性最可控，但与 WebGPU 后端共享代码较少。

wgpu 的 `webgl` feature 在 30.0.2 上确实存在（已核对 docs.rs），
但其在 wasm 上的**性能、纹理格式、MSAA、shader 兼容性**未经本项目实测。

## 决策

- **主方案：wgpu 双后端**，由 P0 Spike 3 做全链路可行性验证。
- **后备：Rust `web-sys` WebGL2 后端**，仅在 Spike 3 判定 wgpu GL 不达标时启用，
  预计 **+3–4 周**。
- **两条路径都禁止**：
  - 在 JS 中创建 GL 上下文、调用 `gl.*`、管理 VAO/纹理/RenderTarget
  - 让渲染包跨边界（渲染包必须留在 Rust 内存）
- **不回退到 TS 渲染**：无论哪条路径，渲染器都在 Rust 内。

## P0 现状

P0 的三个冒烟 demo 已经用**后备路径**（`web-sys`）交付并跑通 e2e 像素验证。
因此「Rust 拥有 GL 上下文」这一架构前提**已被证明可行**，
剩下的问题只是「是否值得切到 wgpu 以换取与 WebGPU 的代码共享」。

## G0 决策门

wgpu WebGL2 必须通过：

- PBR + 纹理 + 方向光阴影 + InstancedMesh + Bloom/FXAA
- 移动端 30fps 基线

任一不达标 → 启用 web-sys 后备并触发排期调整（+3–4 周，走 §17 裁剪梯）。

## 已知限制（两条路径共同）

- WebGL2 **无 compute/storage buffer** → GPU 粒子/裁剪在 WebGL2 走 CPU 或 transform feedback
- MSAA 能力需逐机型检测（`P1-D10`）
- XR 的 `XRWebGLLayer.framebuffer` 可能无法被 wgpu 表面写入 →
  XR 构建可能必须使用 web-sys 后备（见 ADR-005）
