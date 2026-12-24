# 能力检测与回退（P4-10）

本页说明 BoxEngine 如何把 **WebGL2 设备的限制与扩展**转换成一组确定的质量选择，
以及当某项能力缺失时引擎会怎样降级。目标不是“探测到就报错”，而是
**在一次检测里决定画什么、关什么**，避免在 draw 时才发现设备不支持。

## 1. 数据流

```
WebGL2 context
  ├─ gl.getParameter(...)                 → 限制（纹理/采样/属性/样本数）
  ├─ getExtension("EXT_color_buffer_float")→ RGBA16F / 粒子状态目标
  ├─ getExtension("EXT_disjoint_timer_query_webgl2") → GPU frame timer
  └─ getExtension("EXT_texture_filter_anisotropic") + MAX_TEXTURE_MAX_ANISOTROPY_EXT
        ↓
DeviceCapabilities（Rust, capabilities.rs）
        ↓ plan()
RenderPlan（MSAA / 颜色目标 / 阴影尺寸 / 粒子 / HDR 环境 / timer / 各向异性）
        ↓ capability_json()
WASM `capabilityReport()` → JSON
```

- **检测在 Rust**：`webgl2.rs::query_device_capabilities` 只做浏览器侧取值，
  策略与阈值全部在 `capabilities.rs`，可在原生 `cargo test` 中验证。
- **JS 只做渲染以外的东西**：WebGPU（`navigator.gpu`）与 WebXR
  （`isSessionSupported`）由演示页探测并合并进报告，不涉及任何 `gl.*`。

## 2. 回退策略

| 能力 | 要求 | 缺失时 |
|---|---|---|
| MSAA | `MAX_SAMPLES >= 4` | 使用 `min(4, MAX_SAMPLES)`；为 0 时关闭 MSAA |
| 颜色目标 | `EXT_color_buffer_float` | 回退 **RGBA8**（HDR 高光会被截断） |
| HDR 场景 / Bloom 目标 | `EXT_color_buffer_float` | 场景与 Bloom ping-pong 都用 RGBA16F；否则 RGBA8 |
| 方向光阴影 | WebGL2 核心深度纹理 + 纹理 ≥2048 | 纹理 ≥4096 → 1024²；≥2048 → 512²；否则关闭 |
| 10 万 GPU 粒子 | 浮点颜色目标 + 纹理 ≥512 | 关闭粒子（`enable_particles` 返回 0） |
| IBL / HDR 环境 | 浮点颜色目标 | 回退 RGBA8 cubemap |
| GPU frame timer | `EXT_disjoint_timer_query_webgl2` | 面板显示 `n/a`，不编造数字 |
| 各向异性过滤 | `EXT_texture_filter_anisotropic` + mipmap 过滤 | 关闭；可用时取 `min(8, deviceMax)` 并写入 `TEXTURE_MAX_ANISOTROPY_EXT` |

> WebGL2 的深度纹理是**核心能力**，不再探测 WebGL1 的
> `WEBGL_depth_texture` 扩展名。P4-10 修正了旧探测在此处误报
> “无深度纹理”的问题（真实 headless 设备从错误报告阴影关闭变为 1024²）。

### 2.1 自动质量档位

`QualityPreset::auto(device, mobileHint)` 是保守策略，**永不自动选择 `high`**：

| 条件 | 档位 | 主要效果 |
|---|---|---|
| 纹理 <2048，或同时无浮点颜色且无 MSAA | `low` | 无 Bloom/FXAA、0.55 缩放、60 阴影距离 |
| 移动提示 / 纹理 <4096 / 无浮点颜色 | `mobile` | 无 SSAO/DOF、0.7 缩放、1 级阴影 |
| 其余（能力完整的桌面） | `balanced` | SSAO/Bloom/FXAA、0.85 缩放、2 级阴影 |

页面可用 `auto_quality_preset(mobileHint)` 只读取推荐值，或
`apply_auto_quality(mobileHint)` 直接应用；`high` 仍需用户显式选择。

## 3. API

| WASM API | 返回 | 说明 |
|---|---|---|
| `capabilityReport()` | JSON 字符串 | 当前渲染器的 `{device, plan, rows}` |
| `capabilityPlan(maxTexture, maxSamples, depth, floatColor, timer, maxAniso)` | JSON 字符串 | 用给定事实生成回退计划，用于文档/模拟低端机 |
| `texture_anisotropy(name)` | `u32` | 某张已上传纹理**实际生效**的各向异性倍数（0=关闭） |
| `hdr_enabled()` / `set_hdr_enabled(bool)` | `bool` | 场景目标是否为 / 切换 RGBA16F 线性 HDR |
| `bloom_hdr_enabled()` / `set_bloom_hdr_enabled(bool)` | `bool` | Bloom ping-pong 是否为 / 切换 RGBA16F |
| `auto_quality_preset(mobileHint)` / `apply_auto_quality(mobileHint)` | `string` | 预测 / 应用自动质量档位（low/mobile/balanced，永不自动 high） |
| `gl_capabilities()` | `Uint32Array` | 旧接口：6 个原始限制（P1-D10） |

`rows` 每项为 `{feature, status, detail}`，`status` 只能是：

- `on`：能力可用，按请求值启用；
- `fallback`：能力存在降级路径（如 RGBA16F → RGBA8）；
- `off`：能力被关闭（如无浮点目标时的 GPU 粒子）。

## 4. 演示与预设

`examples/rust/capabilities.html` 显示实时报告，并提供三个**模拟设备**：

| 预设 | 纹理 | MSAA | 浮点颜色 | Depth | Timer | 各向异性 | 结果 |
|---|---|---|---|---|---|---|---|
| 低端 | 2048² | 0× | 无 | 有 | 无 | 0× | RGBA8、512² 阴影、粒子/HDR 关闭 |
| 中端 | 4096² | 4× | 有 | 有 | 无 | 4× | RGBA16F、1024² 阴影、粒子开启 |
| 高端 | 16384² | 8× | 有 | 有 | 有 | 16× | RGBA16F、1024²、4× MSAA、8× 各向异性 |

模拟只调用纯函数 `capabilityPlan(...)`，**不会改变当前渲染器**；真实画质仍由
`capabilityReport()` 的 `plan` 决定。

## 5. 验收证据

- `crates/boxengine-wasm/src/capabilities.rs`：7 项单测（高端/低端、无深度纹理、
  小纹理/无浮点、MSAA/各向异性钳制、报告行、JSON 结构）。
- `js/e2e/rust-demos.spec.ts`「Capability report (P4-10)」：真实报告与回退公式
  逐项一致；低端预设关闭粒子/HDR/timer，阴影 512²；高端预设全部 `on`；
  UI 行数与选中预设同步；演示页的上传纹理实际各向异性等于计划值。
- `js/e2e/rust-demos.spec.ts`「textured scene ...」：棋盘格纹理
  `texture_anisotropy('checker')` 与计划一致（本机 headless 为 8×）。
- `js/e2e/rust-demos.spec.ts`「HDR scene target ... / HDR bloom buffers ...」：
  RGBA16F 场景目标与 Bloom 缓冲在 float 设备上生效；强制执行 LDR 时亮度/
  近白像素下降（Bloom：3810 vs 3273）。
- 本机 headless 实测：`maxTextureSize=16384`、`RGBA16F`、`1024²` 阴影、
  8× 各向异性；GPU timer 在无头环境不可用（显示 `off`/`n/a`）。

## 6. 边界

- 策略是**建议值**，渲染器仍会在使用点再次钳制（MSAA、阴影瓦片、纹理尺寸），
  两层都保留是为了让单独调用 API 的路径也安全。
- 只覆盖 WebGL2；WebGPU preview 的能力/回退在独立 wasm 包内自行判断。
- 各向异性已接入 **mipmapped 基础色纹理**；非 mipmap 过滤、其他纹理角色
  （阴影/后处理/环境）不设置该参数。
- e2e 仅覆盖 Chromium headless；真实移动 GPU 的扩展组合、iOS Safari 的
  深度纹理/浮点目标行为仍需真机抽验。
- 检测结果在 context restore 后重新读取；扩展被驱动临时撤销属于未覆盖场景。
