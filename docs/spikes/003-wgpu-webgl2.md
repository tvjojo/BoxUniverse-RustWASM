# Spike 3 — wgpu 的 WebGL2 后端可行性

- 日期：2026-12-02
- 关联：[ADR-006](../adr/0006-webgl2-backend-selection.md)、[计划 §3.2](../plan/2027-ENGINE-PRODUCT-PLAN.md)
- 代码：`crates/boxengine-wgpu-spike/`、`crates/boxengine-wasm/src/webgl2.rs`

## 问题

ADR-002 要求 WebGL2 渲染器由 Rust 实现。两条路径：

- **A. wgpu `webgl` feature**：与 WebGPU 共享渲染图/材质/WGSL
- **B. Rust `web-sys` 直写 WebGL2**：兼容性与性能最可控，但与 WebGPU 共享代码少

需要在 P0 给出「主方案 or 后备」的初步结论。

## 实测

### 路径 A：wgpu `webgl` feature

| 检查项 | 结果 |
|---|---|
| wgpu 23.0.1 是否有 `webgl` feature | ✅ 有（`webgl = ["dep:hal", "wgc/gles"]`） |
| 宿主编译 | ✅ 通过 |
| **wasm32 编译** `--target wasm32-unknown-unknown` | ✅ **通过**（1m21s 首次编译） |
| `Instance::enabled_backend_features()` 在 wasm 上 | `BROWSER_WEBGPU`（`webgpu`）+ `GL`（`webgl`） |

**结论：wgpu 的 WebGL2 路径在编译层面成立，没有 API 阻断。**

### 路径 B：Rust `web-sys` WebGL2（已实际运行）

P0 的三个冒烟 demo 走的就是这条路径，**已在真实浏览器中跑通**：

| 检查项 | 结果 |
|---|---|
| Rust 持有 `WebGl2RenderingContext` | ✅ `crates/boxengine-wasm/src/webgl2.rs` |
| JS 零 `gl.*` 调用 | ✅ `js/src` 不含任何 GL 调用 |
| shader 编译 / 程序链接 / VAO / 纹理 | ✅ 运行时验证 |
| 深度测试 + 背面剔除 + 方向光 + 索引绘制 + UV 纹理 | ✅ 运行时验证 |
| 像素回读（`readPixels`） | ✅ `js/e2e/rust-demos.spec.ts` |
| 代码量 | 591 行（含 3 个 demo 的全部渲染能力） |

## 过程中发现的真实问题（路径 B 已修复）

1. **GLSL 精度不匹配**：vertex 默认 `highp`，fragment 我写成 `mediump`，
   链接报 `Precisions of uniform 'u_time' differ between VERTEX and FRAGMENT shaders`。
   → 三个 fragment shader 统一 `precision highp float;`
2. **canvas 尺寸取错**：demo 用 CSS `100vw/100vh`，但 `canvas.width()` 属性仍是
   默认 300×150，导致绘制缓冲只有 300×150。
   → 改为「CSS 盒 × devicePixelRatio」优先
3. **wasm-bindgen 初始化顺序**：`new BoxEngineWasm()` 必须在 `await init()` **之后**，
   否则报 `Cannot read properties of undefined (reading '__wbindgen_malloc')`

## 对比

| 维度 | A. wgpu `webgl` | B. Rust `web-sys` |
|---|---|---|
| 编译到 wasm | ✅ 已验证 | ✅ 已验证 |
| 浏览器实际运行 | ⏳ 未验证 | ✅ **已验证** |
| 与 WebGPU 共享代码 | ✅ 同一套渲染图/WGSL | ❌ 需维护两套后端 |
| 代码量（当前能力） | 未知（三角形 291 行样板） | 591 行 |
| compute/storage buffer | ❌ WebGL2 无 | ❌ WebGL2 无 |
| XR framebuffer 桥接 | ⚠️ 可能不支持 | ✅ 可直接写 |
| 风险 | 性能/格式/MSAA 长尾未知 | 已知可控 |

## 决策（初步，待 G0 正式确认）

1. **P0 交付以路径 B（web-sys）为准** —— 它是唯一已在浏览器验证的路径。
2. **路径 A 保留为主方案候选**：编译已通过，需在 P1 做 PBR+阴影+实例化+后处理
   的全链路运行验证，才能判定是否切换。
3. **不回退到 TS 渲染**：两条路径都在 Rust 内。
4. 若路径 A 不达标 → 启用 B 并 **+3–4 周**，走 §17 裁剪梯。

## 尚未完成（G0 完整清单）

计划中 P0-10 要求「PBR + 纹理 + 阴影 + 实例化 + Bloom/FXAA 冒烟」。
**当前完成度**：纹理 ✅、光照 ✅；**PBR ❌、阴影 ❌、实例化 ❌、Bloom/FXAA ❌**。
→ 这些属于 P1/P3 范围，G0 只需给出「主方案 or 后备」的明确结论（已给出）。
