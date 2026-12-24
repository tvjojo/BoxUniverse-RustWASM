# Spike 005 · WebGPU XR 预研（P4-11）

- 状态：**已完成（技术报告，不承诺生产）**
- 日期：2026-12
- 关联：ADR-0005（WebGPU/XR 并行）、P4-2~P4-10
- 结论：**v1.0 的 XR 继续以 Rust WebGL2 为唯一验收后端；WebGPU XR 留作 v1.1 预研，
  不进入发布承诺。** 原因不是渲染能力，而是 **XR/WebGPU 互操作（`XRGPUBinding`）
  的浏览器可用性与 wgpu 外部纹理导入路径都尚未稳定**。

## 1. 结论摘要

| 问题 | 结论 |
|---|---|
| WebGPU 能渲染 XR 吗？ | 规范与官方样例已给出完整路径：`XRGPUBinding` + `XRProjectionLayer` + 每眼 `getViewSubImage` |
| 现在能用吗？ | 需要浏览器暴露 `XRGPUBinding`（页面用 `'XRGPUBinding' in window` 检测）；当前不是稳定通用能力 |
| BoxEngine 能否直接复用 P4-8/P4-9 的 XR 路径？ | **矩阵/控制器/reticle 数学可复用**；`XRWebGLLayer.framebuffer` 桥接不可复用，必须换成 XR layer 纹理 |
| 最大技术风险 | JS 侧 `GPUTexture` 与 Rust `wgpu::Texture` 的零拷贝互操作没有稳定公开 API |
| v1.0 决策 | **不交付 WebGPU XR**；WebGL2 XR 满足 G4；WebGPU 仍为 preview |

## 2. 官方路径（已核对 WebXR Samples）

官方 WebGPU XR 样例（`immersive-web/webxr-samples/webgpu/`）的关键流程：

```js
// 1. 能力检测
if (!navigator.xr || !navigator.gpu || !('XRGPUBinding' in window)) return;

// 2. 会话显式请求 webgpu 特性
const session = await navigator.xr.requestSession('immersive-vr', {
  requiredFeatures: ['webgpu'],
});

// 3. adapter 必须声明兼容 XR
const adapter = await navigator.gpu.requestAdapter({ xrCompatible: true });
const device = await adapter.requestDevice();

// 4. XR/WebGPU 绑定 + 投影层
const binding = new XRGPUBinding(session, device);
const colorFormat = binding.getPreferredColorFormat(); // 可能不同于 canvas
const layer = binding.createProjectionLayer({
  colorFormat,
  depthStencilFormat: 'depth24plus',
});
session.updateRenderState({ layers: [layer] });

// 5. 每帧每眼取子图像
for (const view of pose.views) {
  const sub = binding.getViewSubImage(layer, view);
  const pass = encoder.beginRenderPass({
    colorAttachments: [{
      view: sub.colorTexture.createView(sub.getViewDescriptor()),
      loadOp: 'clear', storeOp: 'store', clearValue: [0.1, 0, 0.4, 1],
    }],
    depthStencilAttachment: {
      view: sub.depthStencilTexture.createView(sub.getViewDescriptor()),
      depthLoadOp: 'clear', depthStoreOp: 'store', depthClearValue: 1,
    },
  });
  pass.setViewport(sub.viewport.x, sub.viewport.y, sub.viewport.width, sub.viewport.height, 0, 1);
  // draw ...
  pass.end();
}
```

要点：

- 不是 `XRWebGLLayer`，而是 **XR composition layer**；帧缓冲由 `XRGPUBinding`
  以 `GPUTexture` 形式逐眼给出。
- 颜色格式由 `getPreferredColorFormat()` 决定，可能和 canvas 首选格式不同，切换
  XR/桌面时可能需要重建管线。
- 每眼一个 render pass，viewport 来自 `sub.viewport`，纹理视图来自
  `sub.getViewDescriptor()`。
- AR 的透明/透视由投影层的 alpha 与 clear alpha 控制，语义与 P4-9 的
  `transparent` 清屏一致，但 API 不同。
- 官方样例仍需要真实 `immersive-vr`/`immersive-ar` 设备；普通 WebXR Emulator
  不一定暴露 `XRGPUBinding`。

## 3. 与 BoxEngine 现有架构的映射

| 现有资产 | WebGPU XR 可复用性 | 说明 |
|---|---|---|
| `xr.rs` 的 `XrFrame` / `XrEye` / `XrViewport` / `XrController` / `XrReticle` | **高** | 纯 Rust 数学/校验，与 GL 无关；只需把每眼 viewport 换成 `sub.viewport` |
| P4-8/P4-9 的会话、参考空间、输入、hit-test 桥接（JS/TS） | **高** | 会话/姿态/hit-test 与后端无关 |
| `WebGl2Renderer::draw_xr` | **低** | 绑定 `XRWebGLLayer.framebuffer`；WebGPU 必须改为逐眼 `GPUTexture` 渲染目标 |
| `RenderGraph`（P4-1） | **中** | XR 目前是专用 pass，接入 WebGPU 后可把每眼描述成图节点；资源仍是 wgpu 自有 |
| P4-3 的 256B 动态 uniform 偏移 | **高** | 每眼/每对象 uniform 可用同一布局 |
| P4-4~P4-7 的 WebGPU 管线（PBR/阴影/Bloom/粒子） | **中** | XR 若只做场景 + 控制器/reticle，可直接复用 PBR 管线；后处理需逐眼或重新设计 |
| XR 性能预算（72/90fps、动态分辨率） | **待验证** | 每眼一次 submit、两个 render pass；无头环境无法测 |

## 4. 核心障碍：JS `GPUTexture` ↔ Rust `wgpu::Texture`

这是决定工期/可行性的关键，不是渲染算法问题。

1. `XRGPUBinding` 在 **JS** 侧创建/持有 `GPUDevice` 与 `GPUTexture`。
2. `boxengine-wgpu-spike` 的 wgpu 设备由 **Rust** 创建；wgpu 当前锁定的 23.x
   没有面向 Web 的“从外部 `GPUTexture` 零拷贝导入”稳定公开 API。
3. 可选方案：

| 方案 | 做法 | 风险 |
|---|---|---|
| A. Rust 主导 + 原生导入 | Rust 创建 `GPUDevice`，通过 wgpu 内部/HAL 把 JS `GPUTexture` 转成 `wgpu::Texture` | 依赖非稳定 API；wasm 目标支持未验证；升级 wgpu 易碎 |
| B. JS 主导提交，Rust 只产命令 | JS 持有 device/binding，Rust 输出绘制参数/命令描述，由 JS 编码提交 | 渲染仍在 JS，违背“Rust 渲染器”边界；且 JS 需要大量 WebGPU 代码 |
| C. WebGL2 桥 | WebGPU 离屏渲染 → 拷贝/转纹理 → 现有 WebGL2 XR 层 | 额外一次 GPU/CPU 拷贝，延迟与带宽不可接受；双上下文复杂 |
| D. 等待生态 | 等 `XRGPUBinding` 稳定 + wgpu 提供外部纹理导入 | 时间不可控，但风险最低 |

**本报告建议 D（v1.0 不做），同时保留 A 的技术验证入口**：一旦 wgpu 暴露稳定的
Web 外部纹理导入，P4-8/P4-9 的数学与会话桥接可立即复用。

## 5. 若立项，原型范围（建议 v1.1）

1. **能力门**：`navigator.xr` + `navigator.gpu` + `'XRGPUBinding' in window` +
   `isSessionSupported('immersive-vr'/'immersive-ar')`；任一不满足回退 WebGL2 XR。
2. **单眼/双眼简单场景**：复用 P4-3 PBR 管线；每眼 `getViewSubImage`，viewport
   来自子图像；颜色格式跟随 `getPreferredColorFormat()`。
3. **XR 输入**：直接复用 `XrFrame`（视图/投影/控制器/reticle 数组），不复制数学。
4. **AR**：投影层 alpha + clear alpha 0；hit-test 桥接不变。
5. **验收**：真实头显（Quest/Android XR）上的进入/退出、双眼画面、控制器；
   截图对比仅作辅助，不能替代真机。
6. **明确不做**：阴影/CSM/SSAO/Bloom/后处理/IBL/粒子的 XR 版本；与 WebGL2 XR
   保持同样的“专用 pass”边界。

## 6. 决策与风险

| 风险 | 等级 | 缓解 |
|---|---|---|
| `XRGPUBinding` 仅部分浏览器/flag 可用 | 高 | 特性检测 + WebGL2 XR 回退；不承诺生产 |
| wgpu 外部纹理导入不稳定 | 高 | 不进入 v1.0；原型限定在独立 wasm 包 |
| XR 颜色格式与 canvas 不一致 | 中 | 运行时重建管线（官方样例同样处理） |
| 每眼 submit/带宽导致掉帧 | 中 | 单 pass/眼、动态分辨率、限制 XR 特性集 |
| 无真机验收 | 高 | 不以 shim/模拟器宣称“WebGPU XR 可用” |
| 与 WebGL2 XR 行为漂移 | 中 | 共用 `xr.rs` 数据模型与场景/材质描述 |

**v1.0 决策**：G4 的“XR 可进入/退出”由 WebGL2（P4-8/P4-9）满足；WebGPU XR 仅保留
本报告，不进入默认构建、不计入能力矩阵的 `real`。

## 7. 参考

- WebXR Layers API Level 1（Editor's Draft）：
  <https://immersive-web.github.io/layers/>
- WebXR WebGPU Samples：
  <https://immersive-web.github.io/webxr-samples/webgpu/>
- Barebones WebGPU VR（`XRGPUBinding` / `getViewSubImage` 流程）：
  <https://immersive-web.github.io/webxr-samples/webgpu/vr-barebones.html>
- 本仓库：`docs/adr/0005-webgpu-xr-parallel.md`、`docs/spikes/002-wgpu-webgpu.md`、
  `docs/spikes/003-wgpu-webgl2.md`
