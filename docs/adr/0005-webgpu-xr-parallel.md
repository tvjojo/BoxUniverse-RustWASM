# ADR-005: WebGPU 与 WebXR 现在并行开发，WebGL2 仍是 v1.0 验收基线

- 状态：**已接受**（2026-12-01，D5 / D10）
- 日期：2026-12-01
- 关联：[升级计划 §8](../plan/2027-ENGINE-PRODUCT-PLAN.md)

## 背景

three.js r187 已同时提供 `WebGLRenderer` 与 `WebGPURenderer`，
WebGPU 路径支持 compute、storage buffer、indirect draw。
若完全押注 WebGL2，会失去 compute 粒子、GPU 裁剪等差异化能力。

但核心渲染管线尚未闭环，此时全面押注 WebGPU 会稀释 PBR/glTF/测试投入。

## 决策

- **WebGPU 与 WebXR 立即并行启动**（独立工作流 C），不等到 P1 结束。
- **WebGL2 始终是 v1.0 的验收基线**：所有功能必须先在 WebGL2 上通过，
  再评估是否进入 WebGPU。
- WebGPU 允许以 **preview / flag** 形式发布；功能覆盖 <60% WebGL2 时不宣称「双后端生产可用」。
- **WebXR 走 WebGL2 先行**（`XRWebGLLayer`）；WebGPU XR 仅预研，不承诺 v1.0。

## 后果

### 正面

- 两条后端同时推进，不会在发布时才发现 WebGPU 不可用
- WebGL2 基线保证最大覆盖面与可回归性

### 负面 / 风险

- 资源稀释：核心渲染未闭环时双线作战
- WebGL2 **没有 compute/storage buffer**，GPU 粒子与 GPU 裁剪在 WebGL2 必须回退到
  CPU 或 transform feedback，WebGPU 才能用 compute → 两条实现路径
- XR 的 framebuffer 桥接可能要求使用 ADR-006 的 web-sys 后备

## 未采用的替代方案

1. **先 WebGL2 后 WebGPU**：排期更安全，但 WebGPU 会拖到 v1.1，已否决（D5）。
2. **只做 WebGPU**：覆盖率不足以作为 v1.0 基线，已否决。

## 降级路径（预先批准）

- **G4（W20）未达标**：WebGPU 降为 preview，不进入默认构建；
  XR 降为「VR 进入/退出 + 控制器」demo，AR/hit-test 移入 v1.1。
- WebGL2 为唯一验收后端。
