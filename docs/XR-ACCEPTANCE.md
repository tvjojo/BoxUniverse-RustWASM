# WebXR 真机验收清单（VR / AR）

- 状态：**自动化 shim 已通过，真机/模拟器手动验收待执行**
- 关联：P4-8（VR）、P4-9（AR）、`examples/rust/xr.html`、`examples/rust/xr-ar.html`
- 目的：在没有真机 CI 的情况下，给验收人一份可重复、可记录、可排障的步骤。

## 1. 自动化已验证 / 仍需手动的边界

| 项 | 自动化（注入 shim） | 真机/模拟器 |
|---|---|---|
| 进入/退出 `immersive-vr` / `immersive-ar` | ✅ | 待验证 |
| 双眼/单眼 viewport 分割 | ✅ 480×540 ×2 / 960×540 | 待验证 |
| `XRWebGLLayer.framebuffer` 绑定 | ✅ `null` 回退默认帧缓冲 | 待验证真实 framebuffer |
| 控制器 grip/前向 ray、扳机高亮 | ✅ 注入左右手 | 待验证真实输入 |
| AR hit-test reticle + select 放置 | ✅ 注入 hit pose | 待验证平面检测 |
| 透明 AR 清屏（摄像头透视） | ✅ 页面背景透出 | 待验证真实 passthrough |
| 真机帧率/散热/延迟 | ❌ | 待验证 |

> 结论：shim 只能证明“协议与渲染路径正确”，不能证明头显/手机上的追踪、合成器、
> 姿态延迟与热稳定性。

## 2. 前置条件

- **安全上下文**：`https://` 或 `http://localhost`（WebXR 要求 secure context）。
- **浏览器**：
  - Quest：Meta Quest Browser（`immersive-vr`）
  - Android：Chrome + ARCore（`immersive-ar` + `hit-test`）
  - 桌面：Chrome + WebXR Emulator 扩展（仅用于 UI/输入冒烟，不等于真机）
- **服务**：`node tools/serve.mjs`，默认 `http://localhost:4173/`
- **构建**：`npm --prefix js run build:wasm` 后打开页面。
- **诊断**：页面底部「诊断」按钮会把当前模式、参考空间、framebuffer、
  viewport、控制器/输入源、hit-test、帧数复制到剪贴板（同时 `console.log`）。

## 3. VR 验收（`/examples/rust/xr.html`）

| # | 步骤 | 期望 | 结果 |
|---|---|---|---|
| 1 | 打开页面，观察底部按钮 | 支持时「进入 VR」可点；不支持时按钮禁用并显示原因 | ☐ |
| 2 | 点击「进入 VR」 | 进入沉浸式会话，无白屏/闪退 | ☐ |
| 3 | 看展示台 | 12 个彩色图元、基座、发光核心可见；左右眼画面视差正确 | ☐ |
| 4 | 转头/移动 | 画面跟头，无明显抖动/漂移；`local-floor` 高度正确 | ☐ |
| 5 | 看双手 | 控制器 grip cube + 前向 ray；左右手颜色不同 | ☐ |
| 6 | 扣扳机 | 控制器 ray 变亮，场景核心变暖色；松开恢复 | ☐ |
| 7 | 点击「诊断」 | 剪贴板得到 `mode immersive-vr`、`ref space local-floor`、`eyes 2`、两行 viewport、`blended`、`culled`、`controllers 2` | ☐ |
| 8 | 打开 `xr.html?xr=1&transparent=1&group=1` | 展示台前出现 alpha 渐变玻璃面板，上方出现 6 个纹理 cutout 方块；半透明/镂空区域正确，左右眼一致 | ☐ |
| 9 | 点击「退出 VR」/系统返回 | 回到桌面预览，画面继续渲染，无 console 错误 | ☐ |
| 10 | 再次进入/退出 | 可重复，无资源泄漏或状态残留 | ☐ |

## 4. AR 验收（`/examples/rust/xr-ar.html`）

| # | 步骤 | 期望 | 结果 |
|---|---|---|---|
| 1 | 打开页面 | 支持时「进入 AR」可点；桌面预览显示 diorama | ☐ |
| 2 | 点击「进入 AR」 | 摄像头透视可见，虚拟场景叠加，无白屏 | ☐ |
| 3 | 缓慢扫描桌面/地面 | 命中平面后出现青色圆环 + 中心点，HUD `reticle hit` | ☐ |
| 4 | 点击屏幕/轻触 | diorama 移到命中点，HUD `placed 1`；圆环仍可用于再次放置 | ☐ |
| 5 | 移开设备再回来 | 圆环消失/重现；已放置场景保持不动 | ☐ |
| 6 | 点击「诊断」 | `mode immersive-ar`、`ref space local`、`viewer y`、`hit test source`、`eyes 1`、`960x540`、`reticle hit` | ☐ |
| 7 | 点击「退出 AR」 | 回到桌面预览，正常渲染 | ☐ |

## 5. 常见失败与排查

| 现象 | 可能原因 | 处理 |
|---|---|---|
| `navigator.xr` 不存在 | 非 secure context / 浏览器不支持 | 用 localhost 或 HTTPS；换 Quest Browser/Chrome |
| `XRWebGLLayer` 构造失败 | 未先 `makeXRCompatible()`，或上下文已丢失 | 刷新页面；确认 `xrMakeCompatible()` 在 `xrCreateLayer` 前 await |
| 进入后全黑 | 绑定到 XR framebuffer 失败/viewport 越界 | 看「诊断」的 `framebuffer`/`viewports`；检查 `xrRender` 抛错 |
| AR 无摄像头透视 | layer `alpha=false` 或 clear alpha=1 | 确认 `xrCreateLayer(session, true)` 与 `xrRenderAr` 透明清屏 |
| AR 找不到平面 | 未请求 `hit-test` 或环境太暗/无纹理 | 加 `requiredFeatures:['hit-test']`；换有纹理的桌面，缓慢移动 |
| 控制器不显示 | `inputSources` 无 `gripSpace` 或姿态丢失 | 看「诊断」`sources`；确认手柄已配对/唤醒 |
| 画面卡顿/发热 | XR 路径只做场景+控制器，仍受设备限制 | 降低场景对象数；确认没有开启桌面后处理（XR 会跳过） |

## 6. 已知边界（不是缺陷）

- XR 是专用 stereo pass：**跳过**阴影/CSM/SSAO/Bloom/后处理/IBL/粒子。
- 场景中的贴图材质在头显内显示为纯色（XR 用无贴图 variant）。
- 控制器只支持 grip + select 高亮，**无射线拾取/传送/手部追踪**。
- AR 只取首个 hit result；**无 `XRAnchor` 持久化、平面分类、遮挡/深度估计、光照估计**。
- 放置仅平移 + 偏航，不支持任意姿态/缩放。
- 真机帧率目标（72/90fps）尚未在本仓库 CI 中验证。

## 7. 结果记录模板

```
日期：
设备 / 浏览器 / 版本：
场景：VR / AR
构建：commit + WASM KB
VR：进入 ☐ 双眼 ☐ 追踪 ☐ 控制器 ☐ 扳机 ☐ 退出 ☐
AR：进入 ☐ 透视 ☐ 平面 ☐ 放置 ☐ 重放 ☐ 退出 ☐
诊断粘贴：
问题/截图：
结论：通过 / 阻塞（原因）
```
