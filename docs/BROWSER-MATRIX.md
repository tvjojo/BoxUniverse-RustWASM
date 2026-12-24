# 浏览器兼容性矩阵（P6-3）

> 验收日期：**2026-12-18**；最近全量复跑：**2026-12-22**  
> 范围：WebGL2 渲染基线（Rust 渲染器 + three.js 兼容层 + BatchedMesh/InstancedMesh + 游戏运行时示例）。  
> 运行方式：`js/playwright.config.ts` 支持 `PW_BROWSER=chromium|firefox|webkit`；
> 默认仍是系统 Edge（`PW_CHANNEL=chromium` 可切换 CI 的 Playwright Chromium）。

## 1. 环境与结果

| 浏览器 | 版本 | 引擎 / 渲染器 | 矩阵冒烟 | 完整 e2e |
|---|---|---|---|---|
| **Microsoft Edge** | 159.0.4402.55 | Chromium / ANGLE (Intel HD) | ✅ 3/3 | ✅ **139/139**（2026-12-22 复跑，含游戏/3D 示例、PHP 样例 6 项、compat 控制/动画 2 项、compat 曲线/LOD/CSS2D 2 项、compat 几何体 2 项、compat 图层/事件/钩子 2 项、compat 纹理/加载器 2 项、compat PBR maps 1 项、compat 后处理/环境 3 项，以及 glTF PBR slots 1 项） |
| **Firefox** | 159.0（Playwright firefox v1572） | Gecko / ANGLE (Intel HD) | ✅ 3/3 | 未跑全量（矩阵冒烟） |
| **WebKit** | 27.2（Playwright webkit v2388） | WebKit / WebKit WebGL | ✅ 3/3 | 未跑全量（矩阵冒烟） |
| **Chromium** | Playwright 1.65.1 bundled | Chromium | 未单独运行（本机用系统 Edge；CI 使用 Playwright Chromium） | CI 全量 |

**矩阵冒烟**（`js/e2e/browser-matrix.spec.ts`，3 项）：

1. `triangle.html?fixed`：Rust WebGL2 真实像素回读，WebGL 2.0，前景 9.5%，
   约 24.6k 种颜色；页面零 `console.error`。
2. `batched-mesh.html`：4 批 / 256 个逻辑实例 / **5 draw calls**（地面 + 4 批），
   像素非空，页面零 `console.error`。
3. `compat/pbr-room.html`：three.js 兼容层驱动 Rust 渲染器，17 calls（Firefox）/
   12 calls（WebKit），WebGL2 上下文存在，页面零 `console.error`。

完整 Edge 套件同时覆盖 100k GPU 实例、CSM/SSAO/Bloom/FXAA、透明/alpha cutout、
WebGPU preview、WebXR shim、玩法包、SDK demo、游戏运行时/3D 示例（`examples/games/`）、
PHP 样例（`js/e2e/php-samples.spec.ts`：路由动态页面 + 静态画廊/页面 + showcase 动画）、
compat 控制/动画（`js/e2e/compat-controls-animation.spec.ts`）、compat 曲线/LOD/CSS2D
（`js/e2e/compat-curves-lod-css2d.spec.ts`：真实曲线采样与 orb 同步、LOD 三级像素、
CSS2D 标签投影/滞回/清理）、compat 几何体生成（`js/e2e/compat-shapes.spec.ts`：五种生成几何体
上传/逐网格像素贡献/属性重传/`dispose()` 释放/图元切换）、compat 图层/事件/钩子
（`js/e2e/compat-layers-events.spec.ts`：相机图层遮罩、renderOrder 共面交换、EventDispatcher、
`onBeforeRender`/`onAfterRender` 与 Object3D 变换辅助）、compat 动态纹理/加载器
（`js/e2e/compat-texture-loaders.spec.ts`：CanvasTexture 重绘重传、LoadingManager +
FileLoader/ImageLoader/TextureLoader）、compat PBR maps（`js/e2e/compat-demos.spec.ts`：normal/roughness/metalness/ao/emissive/alphaMap 槽位、DoubleSide、alphaTest 镂空与精确恢复）、
glTF PBR slots（`js/e2e/rust-demos.spec.ts`：5 贴图槽、多 primitive 子对象、独立采样器、doubleSided）、
compat 后处理/环境（`js/e2e/compat-post-environment.spec.ts`：
Bloom/SSAO/DOF/Outline/Vignette/FXAA/HDR、SSAO/HDAO 切换与 5×5 双边 AO、五参调色/3D LUT/色差/胶片颗粒，以及 IBL 预设/天空/清除）与 212 页 demo 清单。

## 2. 本轮修复

浏览器矩阵发现 6 个历史 `examples/compat/*.html` 的 `initialising…` 中省略号
被写成非法 UTF-8 字节 `e2 80 3f`（`…` 的最后一个字节被 `?` 替换）。Firefox 会记录
“byte stream was erroneous according to the character encoding”并可能拒绝解析页面。
已做**纯字节级修复**为 `e2 80 a6`（`…`），不改动 demo 逻辑或画面；新增架构测试
`every demo page is valid UTF-8` 扫描全部 `examples/**/*.html`，防止回归。

## 3. 边界（不要当成已验收）

- ❌ **未在真实 macOS Safari / iOS Safari 上运行**；WebKit 27.2 是 Playwright 的
  Safari 引擎构建，不能替代 Apple 平台的真机/模拟器验收。
- ❌ **未单独安装品牌 Chrome**；Edge 159 与 Playwright Chromium 同属 Chromium
  内核，但发布前仍建议在品牌 Chrome 最近 2 个版本各跑一次矩阵冒烟。
- ⚠️ Firefox/WebKit 的 WebGL2 走 ANGLE/软件实现，性能数字（fps/drawMs）不作为
  发布性能基线；只用于验证“能渲染、像素正确、无报错”。
- ⚠️ **WebGPU 仅 Edge/Chromium 可用**；Firefox/WebKit 不跑 WebGPU preview，
  v1.0 基线仍是 WebGL2。
- ⚠️ **WebXR 真机/模拟器手动验收仍待补**（P4-8/P4-9 的 shim e2e 已通过）。

## 4. 复现

```powershell
cd js
npx playwright install chromium firefox webkit   # 首次
$env:PW_BROWSER='firefox'; npx playwright test e2e/browser-matrix.spec.ts
$env:PW_BROWSER='webkit';  npx playwright test e2e/browser-matrix.spec.ts
npx playwright test                              # 默认 Edge / 全量
```

CI 使用 `PW_CHANNEL=chromium` 跑全量；`browser-matrix.spec.ts` 会随全量套件一起
在 Chromium 上执行。
