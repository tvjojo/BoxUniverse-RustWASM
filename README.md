# BoxUniverse-RustWASM

Rust + WebAssembly 3D engine for the web, with a three.js-compatible façade.

> **当前状态：P0–P4 全部任务完成（2026-12-12）；P5-8 npm/PHP 可安装性、P6-3 浏览器矩阵（2026-12-18）、游戏运行时/快速起步模板/3D 示例（2026-12-20）与 compat 数学/控制/动画/曲线/LOD/CSS2D/几何体/图层与事件/动态纹理与加载器/后处理与环境扩展/AO 算法（SSAO+HDAO）与显示滤镜（调色/LUT/色差/胶片颗粒）/glTF 数据槽位对齐与 compat PBR 次级贴图、PHP 样例套件（2026-12-22）已交付，v1.0 代码与文档就绪，待发布流程**
> v1.0 验收基线是 Rust WebGL2；WebGPU 为 preview；WebXR 的 VR/AR 已通过注入
> WebXR shim 的 e2e，但**真机/模拟器手动验收仍待补**。版本号仍为 `0.4.0-p2`，
> 正式发布前需 bump 到 `1.0.0` 并执行 `release.bat`（当前仓库尚无 commit）。
> 下方「已验证可用」与「尚未实现」两节由测试与 `capability-matrix.json` 推导，
> **没有测试覆盖的能力一律不宣称可用**。
> 总体路线见 [2027 产品与工程升级计划](docs/plan/2027-ENGINE-PRODUCT-PLAN.md)，
> 与 three.js r187 的差距见 [差距分析](docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)。

## v1.0 就绪状态

| 项 | 状态 |
|---|---|
| **实现范围** | ✅ P0、物理 v1、P1、P2、P3-1~P3-19、P4-1~P4-11 全部完成；G4 退出标准已逐项记录证据 |
| **性能优化** | ✅ 实例世界矩阵/AABB 每帧只算一次：1k 场景 draw **1.10ms → 0.60–0.70ms**；**静态帧快路径**跳过实例重建/排序（重建 **0.9ms → 0ms/帧**）；**静态阴影复用**跳过未变化的 CSM/点光/聚光 pass；初始 MSAA 跟随能力计划；mip 纹理各向异性按计划生效；WebGL2 场景/ Bloom 目标升级 **RGBA16F 线性 HDR**（RGBA8 回退）；自动质量档位按设备选择 `low/mobile/balanced`；纹理 alpha 自动分类到透明通道并支持重传重分类；阴影采样改为运行时门控，场景着色变体 **32 → 16**、核心 WASM **-132 KB**；XR 逐眼视锥剔除在程序/VAO/draw 之前跳过屏外对象；构建期 `wasm-opt -Oz` 再省 **22 KB**；**BatchedMesh 静态合批**：4 批 256 个多几何对象合并后 **5 draw**（地面 + 4 批），独立对象 **243 draw**（约 **48.6×** 降低，像素一致） |
| **测试** | ✅ Rust **892** / Vitest **501** / Playwright e2e **136** / PHP SDK **29** 全绿；`build.bat` → **Build OK** |
| **体积预算** | ✅ 核心 WASM **2484 KB** / 2560 KB（余量 76 KB，构建后 `wasm-opt -Oz` 再省 22 KB）；WebGPU preview 独立 **1937 KB** |
| **文档** | ✅ README、`BOXSCENE.md`、`CAPABILITIES.md`、`API_DOCUMENTATION.md`、`BROWSER-MATRIX.md`、计划/ADR/Spike、demo 清单与能力矩阵 |
| **v1.0 基线** | ✅ WebGL2（Rust 渲染器、JS 零 `gl.*`）；WebGPU 为 preview；WebGPU XR 仅预研、不承诺 |
| **发布待办** | ⏳ bump 版本到 `1.0.0`、生成 Release notes、确认 LICENSE 元数据（根 LICENSE/PHP 为 MIT，`package.json`/`Cargo.toml` 写 Apache-2.0）、真实 macOS/iOS Safari 与品牌 Chrome 最近 2 版手动验收、XR 真机/模拟器手动验收、首次 git commit |

## 已验证可用（有自动化测试）

| 能力 | 证据 |
|---|---|
| **Rust WebGL2 渲染器**（三角形 / 光照立方体 / 纹理立方体） | `crates/boxengine-wasm/tests/test_webgl2_geometry.rs` + `js/e2e/rust-demos.spec.ts`（回读 framebuffer） |
| **Rust 场景渲染器**：任意实例（位置/旋转/缩放/颜色）、可配置相机、立方体 + UV 球 | 同上（19 项几何/矩阵/剔除/缓存测试 + e2e） |
| **1k 对象场景**：1025 个对象，951 绘制 / 74 视锥剔除，绘制提交 **0.60–0.70ms**（世界矩阵/AABB 每帧缓存后；此前 1.10ms） | `examples/rust/scene-grid.html` + `js/e2e/rust-demos.spec.ts` |
| **静态帧快路径**：场景图 + 对象存储 revision 未变时跳过世界矩阵更新、实例收集与排序；变换/颜色/可见性/LOD/实例组变更会失效；1k 场景重建 **0.9ms → 0ms/帧** | `crates/boxengine-core/tests/test_scene_graph.rs` + `js/e2e/rust-demos.spec.ts` + `scene-grid.html` |
| **自动质量档位**：按设备能力 + 页面移动提示选择 `low` / `mobile` / `balanced`，**从不自动选 `high`**；`auto_quality_preset()` 预测、`apply_auto_quality()` 应用；应用走现有 MSAA/缩放/效果预设 | `performance.rs`（自动档位单测）+ `capabilities.html` + e2e（推荐值与策略一致、按钮应用） |
| **静态阴影复用**：相机、灯光、场景 revision、阴影设置均未变化时跳过 CSM/点光/聚光阴影视图重绘；蒙皮/morph 变形、移动相机、增删/移动投射者都会失效；`shadow_update_count()` 可观测 | `webgl2.rs` + `shadows.html` + e2e（静态帧 1→1，移动相机 1→2，新增投射者 2→3） |
| **场景图内核**：代际句柄节点、父子层级嵌套变换、脏传播（10k 节点 clean pass 0.9ms）、added/removed/beforeRender 事件 | `crates/boxengine-core/tests/test_scene_graph.rs`（11 项）+ `test_handle.rs`（9 项） |
| **浏览器内嵌套变换**：moon 局部坐标不变、世界坐标随父级公转，父级隐藏子级可见 | `examples/rust/hierarchy.html` + `js/e2e/rust-demos.spec.ts` |
| **WASM 内存增长安全**：跨边界数组全部是拷贝，64MiB 强制增长后旧数组仍有效 | `js/e2e/rust-demos.spec.ts`（P1-A5） |
| **渲染标志与节点事件**：layers/renderOrder/frustumCulled 可从 JS 控制；added/removed/beforeRender 仅注册节点派发 | `crates/boxengine-core/tests/test_scene_graph.rs` + `js/e2e/rust-demos.spec.ts`（P1-B3/B4） |
| **7 种图元**：box/sphere/plane/cylinder/cone/torus/capsule，拓扑/单位法线/外向绕序/包围盒均有测试 | `crates/boxengine-wasm/tests/test_primitives.rs`（8 项）+ `examples/rust/primitives.html` |
| **几何工具**：局部包围盒、面积加权重算法线（退化面相对阈值）、UV 切线 + 手性 | `crates/boxengine-wasm/tests/test_geometry_utils.rs`（8 项） |
| **多光源**：ambient/半球/平行光/点光/聚光（衰减 + Blinn-Phong 高光），最多 8 个并按距离优先 | `crates/boxengine-wasm/src/lib.rs`（6 项）+ `examples/rust/lights.html` + e2e |
| **非法线矩阵**：法线走逆转置，非均匀缩放不扭曲光照（15:1 拉伸亮度 0.192 vs 基线 0.195） | `crates/boxengine-wasm/tests/test_geometry_utils.rs`（4 项）+ e2e |
| **4 种材质着色**：Basic/Lambert/Phong/Standard(GGX 金属度-粗糙度) + shader program 缓存 | `crates/boxengine-wasm/src/material.rs`（13 项）+ `examples/rust/materials.html` + e2e |
| **方向光阴影**：1024² 深度贴图 + 3×3 PCF + 斜率偏置，可开关（关闭不编译阴影变体） | `crates/boxengine-wasm/tests/test_geometry_utils.rs`（3 项）+ `examples/rust/shadows.html` + e2e |
| **点光/聚光阴影（P3-12）**：单个 2048×1024 深度图集（4×2 瓦片），点光 6 个立方体面（tile 0-5）+ 聚光 1 个透视瓦片（tile 6）；3×3 PCF、瓦片内夹紧、方向光与点光/聚光可同帧共存 | `crates/boxengine-wasm/tests/test_punctual_shadows.rs`（8 项）+ `crates/boxengine-shader/tests/pipeline.rs` + e2e + `examples/rust/shadows.html?mode=point|spot|both` |
| **级联阴影 CSM（P3-13）**：4 级方向光级联打包进 2048² 深度图集（每级 1024²），70% 对数 + 30% 均匀分割；按相机视锥切片拟合光源正交盒、包围球定尺寸、纹素对齐防闪烁；3×3 PCF + 每级视锥剔除；**级联分割后 10%（最小 0.5 单位）混合带**，`set_shadow_blend(false)` 可关闭；级联数与覆盖距离运行时可调（1–4 级、1–10000 单位） | `crates/boxengine-wasm/tests/test_cascades.rs`（7 项）+ `crates/boxengine-shader/tests/pipeline.rs` + e2e + `examples/rust/csm.html`（1 级 vs 4 级 + 混合开关） |
| **SSAO + HDAO 与双边降噪（P3-14 / V966 适配）**：单采样相机深度预通道 + 半分辨率 **16 采样半球核（SSAO）** 或 **8 方向 × 4 步地平线深度 AO（HDAO）**，`set_ao_mode("off"|"ssao"|"hdao")` 切换；由深度导数重建法线，AO 经 **5×5 线性视深双边模糊**（替代 4×4 box blur）；后处理按 `strength` 乘入线性颜色；强度/半径运行时可调，首次开启才分配资源（SSAO/HDAO/双边 blur 共用 AO 缓冲与深度预通道） | `crates/boxengine-shader/tests/pipeline.rs` + `examples/rust/ssao.html` + e2e（开/关、强度、半径、资源增量）+ compat AO/滤镜 e2e |
| **后处理链（P3-15）**：**Bloom**（亮部提取 + 半分辨率 5-tap 分离高斯）+ **DOF**（共享深度预通道上的 5-tap CoC 模糊）+ **深度轮廓描边**（四邻域深度差）+ **Vignette**；AO/DOF/Outline/Bloom/Vignette 在同一 post shader 中按 uniform 门控组合 | `crates/boxengine-shader/tests/pipeline.rs` + `examples/rust/post-effects.html` + e2e（单效果、组合、强度/阈值/对焦、资源增量、context restore） |
| **线性 HDR 场景目标**：场景离屏目标优先 **RGBA16F**（`EXT_color_buffer_float`），无浮点颜色时回退 **RGBA8**；HDR 高光保留到 ACES/Reinhard 色调映射；**Bloom half-res ping-pong 同步 RGBA16F**，保留超过 1 的能量；`set_hdr_enabled(false)` / `set_bloom_hdr_enabled(false)` 可强制 LDR 对比；MSAA 解析与 resize 保持同一格式 | `webgl2.rs` `build_scene_target` / `build_bloom_resources` + `examples/rust/post-effects.html` + e2e（场景 HDR 与 Bloom HDR 的亮度/近白像素增量、RGBA8 回退） |
| **FXAA（P3-16）**：**FXAA 3.11** 最终显示空间单 pass；5 tap luma 十字 + 边缘方向搜索 + 两档混合；post 先写入全分辨率 LDR 中间目标，再由 FXAA 输出到画布；关闭 MSAA 的对比 demo 证明边缘中间像素 1460→5618 | `crates/boxengine-shader/tests/pipeline.rs` + `examples/rust/fxaa.html` + e2e（MSAA 关闭、开关、资源增量、context restore） |
| **GPU 粒子（P3-17）**：**10 万粒子**状态存在 **RGBA32F 双缓冲纹理**（位置+寿命 / 速度+种子），全屏 fragment pass 积分 + 重生；渲染用 **instanced 四边形**（`instance_index` + `texelFetch`）加法混合，渲染单 draw call（另有 1 个全屏模拟 pass）；CPU 零回读，默认 100k / 上限 200k | `crates/boxengine-shader/tests/pipeline.rs` + `examples/rust/particles.html` + e2e（分配资源 +2 program/+4 texture/+2 FBO/+1 VAO、异步动画、数量/重力/尺寸、59.9fps 中位帧、context restore） |
| **三个旗舰 demo（P3-18）** | **G1 `m1-pbr-room`**（PBR/阴影/Orbit/ACES，59.9fps）· **G2 `flagship-arena`**（24 个独立蒙皮角色 + IBL + CSM + SSAO + bloom + DOF + FXAA，59.9fps，25,385 色 / 前景 70.8%）· **G3 `flagship-city`**（100k 实例 1 组 + 20k 粒子 + 夜间 IBL + CSM/SSAO/bloom/DOF/FXAA，59.9fps，147,389 色 / 前景 67.5%） | `examples/compat/pbr-room.html` + `examples/rust/flagship-arena.html` + `examples/rust/flagship-city.html` + 两套 e2e |
| **移动端质量（P3-19）**：4 档预设（high/balanced/mobile/low）联动 MSAA、CSM 级数/距离、SSAO/DOF/Bloom/FXAA、渲染缩放；`set_render_scale(0.4–1.0)` 只降 GPU 分辨率（CSS 尺寸不变）；按帧时间自动降/升缩放（20 慢帧降 0.1、90 快帧升 0.05、冷却+滞回）；手机尺寸 DPR2 + mobile 档实测 **59.9fps** | `crates/boxengine-wasm/src/performance.rs`（8 项）+ `examples/rust/mobile.html` + e2e（预设/缩放/自适应/30fps） |
| **后端无关渲染图（P4-1）**：`boxengine-render` 新增 `RenderGraph` —— 类型化资源（纹理/缓冲/表面）、颜色/深度附件、`LoadOp`/`StoreOp`、显式读/写依赖、使用位校验、确定性拓扑执行计划（稳定队列，检测环与缺失生产者）；WebGL2 渲染器按图执行 World→Resolve→SSAO→Bloom→Post→FXAA→Filter（Filter 仅滤镜激活时出现），并把顺序暴露为 `frame_graph_passes()`；不依赖 `wgpu`/`glow` 类型 | `crates/boxengine-render/src/graph.rs`（7 项）+ e2e（无效果时 World>Post，开 Bloom/SSAO/FXAA 后顺序与唯一性）+ `examples/rust/post-effects.html` |
| **WebGPU 运行时（P4-2，preview）**：独立 `boxengine-wgpu-spike` wasm 包（约 1.9 MB，不计入 2.5 MiB 核心预算）用 **wgpu 23** 直接创建 `Instance`/adapter/device/queue/swapless surface，WGSL 三角管线绘制到 canvas；`WebGpuTriangle.create(canvas)` 异步初始化，`resize`/`render`/`adapterName`/`format` 暴露给 JS；WebGPU 不可用时页面显示降级提示 | `crates/boxengine-wgpu-spike/src/lib.rs`（6 项 host 测试）+ `examples/webgpu/triangle.html` + e2e（Edge WebGPU：BrowserWebGpu、960×540、61.0fps、50.9k 亮像素/154 色） |
| **WebGPU PBR 场景（P4-3，preview）**：在 P4-2 之上加入 **顶点/索引缓冲**、**Depth32Float 深度缓冲**、**uniform bind group + 256B 动态偏移**（每对象 model/base_color/metallic/roughness）；WGSL **Cook-Torrance GGX**（GGX NDF + Smith 几何 + Fresnel-Schlick、金属/介电、Reinhard + gamma）；场景为 1 地面 + 3 球（金/铜/红介电），自动环绕相机 | `crates/boxengine-wgpu-spike/src/pbr.rs`（8 项）+ `examples/webgpu/pbr.html` + e2e（4 对象、55.0fps、398k 亮像素/160 色、无错误） |
| **WebGPU 纹理与阴影（P4-4，preview）**：**256² 程序化 albedo**（棋盘 + 网格，sRGB + repeat 采样）+ **1024² 方向光深度图**（正交投影）+ **3×3 PCF**（comparison sampler、斜率相关 bias）；阴影贴图单独 bind group 与 command buffer（避免同同步域读写冲突）；`setShadowsEnabled` 可运行时开关 | `crates/boxengine-wgpu-spike/src/pbr.rs`（UV/纹理/阴影视图/PCF 着色）+ `examples/webgpu/shadow.html` + e2e（同帧开/关阴影均值 0.2837 → 0.2583、53.0fps、160 色） |
| **WebGPU Bloom（P4-5，preview）**：PBR 改为 **RGBA16F 线性 HDR 离屏目标**；**亮部提取**（阈值 0.6）→ **半分辨率 9-tap 分离高斯**（水平/垂直，2.5× 纹素间距）→ **合成 pass**（`scene + bloom × intensity`、Reinhard + gamma）输出到交换链；`setBloomIntensity(0–4)` / `setBloomThreshold(0–8)` 运行时可调；红色球自发光 8.0，形成可见 halo | `crates/boxengine-wgpu-spike/src/pbr.rs`（8 项）+ `examples/webgpu/bloom.html` + e2e（同帧 bloom 开/关均值 0.2559 vs 0.2479、51.2fps、173 色） |
| **WebGPU compute 粒子（P4-6，preview）**：**10 万粒子**状态存于两个 **3.2 MB storage buffer**（位置+寿命 / 速度+种子），**compute ping-pong**（`dispatch(1563,1,1)`、`workgroup_size(64)`）每帧积分重力/阻尼/地面反弹/越界回弹与确定性重生；渲染用 `instance_index` 读取当前状态，**6 顶点 billboard + 加法混合**单 draw call；CPU 零回读；`reset()` 重传初始云 | `crates/boxengine-wgpu-spike/src/particles.rs`（5 项）+ `examples/webgpu/particles.html` + e2e（100k / 1563 workgroups、59.4fps、固定相机 60 步 compute 位移 0.805、16.8k 亮像素/128 色） |
| **双后端截图一致性（P4-7）**：WebGPU 三角与 WebGL2 `triangle` 使用同一顶点/颜色/`x/aspect`/时间旋转/脉冲；两页 `?fixed=1` 在 t=0 各渲染一帧，隐藏 HUD 后逐像素比较（最大通道差 >8 计为不同）；960×540 下 **0.09%** 差异（门限 <3%），maxΔ 102 / meanΔ 0.056（仅边缘像素） | `examples/rust/triangle.html` + `examples/webgpu/triangle.html` + `js/e2e/rust-demos.spec.ts`（P4-7） |
| **WebXR VR 会话（P4-8）**：JS 只负责 `navigator.xr` 会话、`local-floor` 参考空间、viewer/控制器姿态与 `XRWebGLLayer.getViewport()`；WASM 在 **Rust 内**构造 `XRWebGLLayer`、绑定 `layer.framebuffer`、逐眼 viewport/scissor/clear，并用 **runtime 提供的视图/投影矩阵**绘制场景与控制器 grip cube + 前向 ray（纹理、`alphaTest`、透明排序、实例组与**逐眼视锥剔除**在 XR 中同样生效；仍跳过阴影/SSAO/Bloom/后处理/IBL/粒子）；扳机（select）使场景核心发光；`xrRender` 校验 NaN/退化矩阵/视口越界并返回 `[eyes, draws, instances, transparent, culled]`；无 XR 时桌面预览继续渲染并显示降级提示 | `crates/boxengine-wasm/src/xr.rs`（8 项：矩阵/视口/控制器/相机/overlay）+ `webgl2.rs` `draw_xr` + `examples/rust/xr.html` + e2e（注入 WebXR shim：进入/退出、双眼各 130k 亮像素、2 控制器、透明面板每眼 1 次混合、6 实例组每眼 1 draw、屏外对象双眼各剔除 1 次（draws 保持 42）、扳机按下/松开、无 XR 回退） |
| **WebXR AR / hit-test（P4-9）**：`immersive-ar` 会话由 JS 持有 `local`/`viewer` 参考空间与 `XRHitTestSource`，每帧把 hit pose 的 **16 个列主序浮点**交给 WASM；Rust 在 `xrRenderAr` 内解析/校验 reticle（拒绝 NaN/奇异矩阵），以透明 alpha 清屏（合成器显示摄像头透视），并在命中点绘制 **青色圆环 + 中心点**；select 把整个 diorama 按 hit pose 平移/偏航放置；无 AR 时自动回退桌面预览 | `crates/boxengine-wasm/src/xr.rs`（新增 3 项 reticle 单测）+ `webgl2.rs` `draw_xr`（reticle overlay + transparent clear）+ `examples/rust/xr-ar.html` + e2e（注入 AR shim：单眼、13 draws、透明背景、hit 丢失 13→11、重获 11→13、select 放置到 0.20/0.00/-2.20、退出恢复） |
| **能力检测/回退计划（P4-10）**：Rust 读取 WebGL2 限制与扩展 → `DeviceCapabilities` → `RenderPlan`（MSAA 钳制 4×、RGBA16F→RGBA8、阴影 1024/512/关闭、粒子/IBL/GPU timer/各向异性门控）；`capabilityReport()` 返回 `{device, plan, rows}` JSON，`capabilityPlan(...)` 可用模拟设备事实生成计划；**各向异性过滤已真正应用到 mipmapped 纹理**（无扩展时自动关闭）；**修正 WebGL2 深度纹理探测**（核心能力，不再查 WebGL1 扩展名）；演示页提供本机/低端/中端/高端预设与逐项状态 | `crates/boxengine-wasm/src/capabilities.rs`（7 项）+ `webgl2.rs` `query_device_capabilities` + `examples/rust/capabilities.html` + e2e（真实报告与公式逐项一致；纹理实际各向异性=计划值；低端 RGBA8/512²/粒子关闭；高端全 `on`）+ `docs/CAPABILITIES.md` |
| **WebGPU XR 预研（P4-11，仅报告）**：核对官方 `XRGPUBinding` + `XRProjectionLayer` + 每眼 `getViewSubImage` 流程；结论是 v1.0 继续以 WebGL2 XR 为唯一验收后端，WebGPU XR 不进入发布承诺（JS `GPUTexture` ↔ Rust `wgpu::Texture` 尚无稳定零拷贝导入）；`xr.rs` 数学与会话桥接可复用 | `docs/spikes/005-webgpu-xr.md`（不进入能力矩阵 `real`） |
| **RenderTarget/MSAA/色调映射/色彩空间**：离屏 4×MSAA + blit 解析、Reinhard/ACES、linear/sRGB 输出 | `crates/boxengine-wasm/tests/test_geometry_utils.rs`（1 项）+ `examples/rust/post.html` + e2e |
| **JS 零 GL 调用（G1 门槛）**：53 个 `examples/rust/` 页面（52 个 WASM 引擎页 + 1 个玩法包页）无任何 WebGL 调用；`js/src` 的 GL 使用被限制在可收缩的白名单内 | `js/tests/architecture.test.ts`（128 项） |
| **资源生命周期**：DPR 感知尺寸、`dispose()` 把句柄归零、context lost/restore 自动重建资源 | `js/e2e/rust-demos.spec.ts`（P1-D7/D8） |
| **能力检测与降级**：纹理/MSAA/属性上限查询，超额请求被钳制而非失败 | `crates/boxengine-wasm/tests/test_geometry_utils.rs` + e2e（P1-D10） |
| **WGSL 材质库 + naga 转译管线**：WGSL 为唯一源，构建期转成 GLSL ES 3.00，22 个变体；shader 错误带 WGSL 行号 | `crates/boxengine-shader/tests/pipeline.rs`（7 项）+ e2e |
| **three.js 兼容层**：Object3D/Scene/Camera/Mesh/Group、四元数↔欧拉、lookAt、Color 线性转换、`BatchedMesh` 多几何合批、`InstancedMesh`（经桥接增量同步到 Rust 批次/实例化 API，组 `castShadow` 整组同步，`receiveShadow` 仅兼容字段）、`Clock`/`MathUtils`、`castShadow` 同步、曲线/路径、`LOD`、`CSS2DObject`/`CSS2DRenderer` 标注层、`BufferGeometry`/`Shape`/`Extrude`/`Lathe`/`Tube` 生成几何与自定义网格上传、`Layers`/`renderOrder`/`EventDispatcher`/`Object3D` 变换辅助与 `onBeforeRender`/`onAfterRender` 钩子、`CanvasTexture`/`VideoTexture`/`LoadingManager`/`Cache`/`Loader`/`FileLoader`/`ImageLoader`/`TextureLoader` 加载器、`renderer.postProcessing`/`renderer.environment` 后处理与环境 facade；渲染全部走 Rust | `js/tests/compat.test.ts`（68 项）+ `js/tests/compat-curves.test.ts`（15 项）+ `js/tests/compat-lod-css2d.test.ts`（8 项）+ `js/tests/compat-geometries.test.ts`（12 项）+ `js/tests/compat-scene-layers.test.ts`（12 项）+ `js/tests/compat-loaders.test.ts`（9 项）+ `js/tests/compat-post-environment.test.ts`（3 项）+ `js/src/compat` |
| **增量同步桥**：每帧只把变化的节点/材质/灯光推给 WASM，普通字段赋值（`position.x = …`）也会被检测 | `js/tests/compat.test.ts` + `js/e2e/compat-demos.spec.ts` |
| **兼容层五种灯光**：Ambient/Hemisphere/Directional/Point/Spot，方向由 `light.target` 世界位置推导 | `js/e2e/compat-demos.spec.ts` + `examples/compat/lights.html` |
| **兼容层四种材质**：MeshBasic/Lambert/Phong/Standard，粗糙度/金属度/高光指数/颜色可运行时修改 | `js/tests/compat.test.ts` + `examples/compat/materials.html` + e2e |
| **兼容层纹理 `map`**：`DataTexture` / `TextureLoader` RGBA8 上传，每个版本只传一次并在多个网格间共享；`wrapS/T`、`minFilter` 映射到 Rust 采样器；`texture.repeat` / `texture.offset` 下发 per-material UV 变换；`alphaTest` → cutout，`opacity` → 透明混合 | `js/src/compat/textures.ts` + `js/tests/compat.test.ts` + `examples/compat/texture.html` + e2e |
| **兼容层阴影/后处理开关**：`renderer.shadowMap.enabled`、`toneMapping`/`toneMappingExposure`/`outputColorSpace` 直达 Rust 渲染器 | `js/e2e/compat-demos.spec.ts` + `examples/compat/post.html` |
| **OrbitControls**：拖拽旋转/平移/滚轮缩放/触摸，驱动注入的引擎相机 | `js/e2e/compat-demos.spec.ts` + `examples/compat/orbit.html` |
| **Raycaster（P1-E4）**：Rust BVH 拾取 + 相机反投影，子树过滤、near/far、指针点击高亮 | `crates/boxengine-wasm/src/raycast.rs`（7 项）+ `js/tests/compat.test.ts` + e2e + `examples/compat/pick.html` |
| **G1 m1-pbr-room**：PBR 材质 + 方向光软阴影 + ACES，17 draw calls，**59.9 fps**（中位帧 16.70ms） | `examples/compat/pbr-room.html` + `js/e2e/compat-demos.spec.ts` |
| 深度测试、法线、方向光、透视矩阵、索引绘制、UV、程序化纹理 | 同上 |
| **JS↔Rust 批量变换提交**（10k 节点单次调用，release 0.208ms） | `crates/boxengine-wasm/tests/test_boundary.rs` |
| 场景图脏标记增量更新（只重建脏子树） | 同上 |
| **物理 v1**：球/盒/平面窄相、SAP 宽相、摩擦、恢复系数、睡眠、热启动 | `crates/boxengine-physics/tests/test_box_stack.rs`（12 项） |
| **胶囊窄相（P2-C1）**：Y 轴胶囊 vs 球/盒/平面/胶囊，解析接触法线/深度 | `crates/boxengine-physics/src/capsule.rs`（4 项）+ `test_physics_extensions.rs`（动态胶囊落地） |
| **角色控制器（P2-C6）**：胶囊扫掠 + 滑动、0.35m 台阶、20° 斜坡、地面吸附、跳跃 | `crates/boxengine-physics/src/character.rs`（5 项）+ `examples/rust/physics-character.html` e2e |
| **触发器/射线（P2-C7）**：Enter/Stay/Exit 帧级事件、碰撞 `started`、胶囊射线 + body id | `crates/boxengine-physics/tests/test_physics_extensions.rs` + `examples/rust/physics-joints.html` e2e |
| **关节（P2-C8）**：fixed/hinge/slider/ball/distance，锚点、slider 限位、warm start、反力与断裂事件 | `crates/boxengine-physics/src/joint.rs`（2 项）+ `test_physics_extensions.rs`（7 项）+ `examples/rust/physics-joints.html` e2e |
| **100 盒堆叠 60s**：100/100 睡眠、无穿地 | 同上 |
| **1k 盒物理**：release **3.9ms/步**（2623 流形，强制全清醒） | 同上 |
| **浏览器内真实物理 demo**：101 个刚体（100 盒 + 地面），100/100 睡眠，底盒 y=0.495 | `examples/rust/physics-stack.html` + `js/e2e/rust-demos.spec.ts` |
| 物理确定性（同输入同结果） | 同上 |
| wgpu 23 宿主 + wasm32 编译（Spike 2/3） | `crates/boxengine-wgpu-spike/src/lib.rs`（6 项测试） |
| **glTF 2.0 核心解析（P2-A1）**：GLB/.gltf、外链/data-URI/BIN 缓冲、全访问器（交错/sparse/normalized）、层级/材质/相机/灯光/动画结构 | `crates/boxengine-loader/tests/test_gltf.rs`（35 项）+ 16 个 Khronos 样例 |
| **glTF 图片解码（P2-A2）**：PNG/JPEG → RGBA8（bufferView / data URI / 外链文件），采样器参数解析 | `crates/boxengine-loader/tests/test_gltf.rs`（+4 项，含内存生成 JPEG 往返） |
| **基础色纹理管线（P2-A2）**：RGBA8 上传、repeat/clamp/mirror、nearest/linear/mipmap、纹理着色变体、白底回退、context 恢复重传 | `crates/boxengine-wasm/src/webgl2.rs`（4 项）+ `crates/boxengine-shader/tests/pipeline.rs` + e2e + `examples/rust/textured-scene.html` |
| **任意网格上屏（P2-A3）**：上传三角形几何（缺法线自动重算、自定义包围盒参与视锥剔除与 BVH 拾取、context 恢复重传） | `crates/boxengine-wasm/src/raycast.rs` + e2e + `examples/rust/gltf-box.html` |
| **引擎直载 glTF（P2-A3）**：几何/材质/解码纹理/点光/相机采纳，每次加载独立命名前缀 | `crates/boxengine-wasm/src/gltf_scene.rs`（8 项）+ e2e + `examples/rust/gltf-box.html` |
| **glTF alphaMode（OPAQUE / MASK / BLEND）**：`OPAQUE` 强制 alpha=1 并忽略纹理 alpha（内部 `-1` 哨兵）；`MASK` 把 `alphaCutoff` 映射为逐片元 cutout（默认 0.5，阴影/SSAO/DOF 同步）；`BLEND` 保留 baseColor/texture alpha 进入透明排序 | `crates/boxengine-loader/src/gltf.rs`（解析）+ `object_store.rs`（映射单测）+ `gltf_scene.rs`（alpha-modes 夹具）+ e2e + `examples/rust/gltf-alpha.html` |
| **glTF 动画（P2-A4）**：Step/Linear/Cubic 关键帧、TRS 通道、Mixer（循环/暂停/速度/权重混合），采样结果写回场景图 | `crates/boxengine-core/src/animation.rs`（25 项）+ `crates/boxengine-wasm/src/gltf_scene.rs` + e2e + `examples/rust/gltf-animation.html` |
| **CPU 蒙皮（P2-A4）**：JOINTS_0/WEIGHTS_0、逆绑定矩阵、每蒙皮节点独立网格副本、逐帧关节矩阵与 VBO 更新 | `crates/boxengine-loader/tests/test_gltf.rs`（+4 项）+ `crates/boxengine-wasm/tests/test_geometry_utils.rs` + e2e + `examples/rust/rigged-bar.html` |
| **Morph targets（P2-A5）**：POSITION/NORMAL delta、mesh/node 默认权重、每目标分量权重轨、每节点独立网格副本、CPU 混合（先 morph 后蒙皮） | `crates/boxengine-loader/tests/test_gltf.rs`（+2 项）+ `crates/boxengine-core/src/animation.rs` + `crates/boxengine-wasm/src/gltf_scene.rs` + `crates/boxengine-wasm/tests/test_geometry_utils.rs` + e2e + `examples/rust/morph-targets.html` |
| **Draco 压缩（P2-A6）**：纯 Rust `draco-core` 解码 `KHR_draco_mesh_compression`，POSITION/NORMAL/TANGENT/TEXCOORD/COLOR/JOINTS/WEIGHTS 语义、normalized 整数缩放、解码上限、占位 accessor | `crates/boxengine-loader/src/draco.rs`（3 项）+ `crates/boxengine-loader/tests/test_gltf.rs`（+2 项）+ `crates/boxengine-wasm/src/gltf_scene.rs`（+1 项）+ e2e + `examples/rust/draco-model.html` |
| **KTX2 / Basis（P2-A7）**：纯 Rust `basisu` 转码 ETC1S/UASTC → RGBA8，`KHR_texture_basisu`、内嵌 mip 链上传、Zstd 超压缩、2D 校验 | `crates/boxengine-loader/src/ktx2.rs` + `crates/boxengine-loader/tests/test_gltf.rs`（+2 项）+ `crates/boxengine-wasm/src/gltf_scene.rs`（+1 项）+ `crates/boxengine-wasm/src/webgl2.rs` + e2e + `examples/rust/ktx2-texture.html` |
| **meshopt（P2-A8）**：纯 Rust `meshopt-pure` 解码 `EXT_meshopt_compression`，顶点/索引编解码、OCTAHEDRAL/QUATERNION/EXPONENTIAL 滤波、无 fallback bufferView | `crates/boxengine-loader/src/meshopt.rs`（4 项）+ `crates/boxengine-loader/tests/test_gltf.rs`（+1 项）+ `crates/boxengine-wasm/src/gltf_scene.rs`（+1 项）+ e2e + `examples/rust/meshopt-model.html` |
| **LoadingManager（P2-A9）**：流式字节进度、单 URL/全局取消、并发请求去重、URL 缓存与驱逐、可注入 fetch | `js/src/LoadingManager.ts`（7 项单测）+ e2e + `examples/rust/loading-manager.html` |
| **Worker 预解码（P2-A10）**：Worker 内完成 glTF 解析 / Draco / meshopt / KTX2 图像解码，bincode 交接，主线程 `load_gltf_prepared` 仅上传；主线程无 >50ms 长任务 | `crates/boxengine-wasm/src/preprocess.rs`（3 项）+ `js/src/GltfWorkerClient.ts`（5 项）+ `js/gltf-worker.js` + e2e + `examples/rust/worker-decode.html` |
| **运行时属性绑定（P2-B2）**：position/scale 分量、color/emissive、metallic/roughness/shininess、灯光 intensity/range、visible；每个通道独立混合桶，图属性与材质/灯光分路写回 | `crates/boxengine-wasm/src/animation_binding.rs`（7 项）+ `crates/boxengine-core/src/animation.rs`（25 项）+ e2e + `examples/rust/animation-properties.html` |
| **动作混合/淡入淡出/事件（P2-B3）**：每 action 权重、fade_in/out、cross_fade、循环事件跨越与 drain API；Bend/Sway 双动作混合 | `crates/boxengine-core/src/animation.rs` + `crates/boxengine-shader/tests/pipeline.rs`（`u_emissive` 变体）+ e2e + `examples/rust/animation-blend.html` |
| **100 蒙皮角色性能（P2-B4）**：100 个独立 glTF 蒙皮副本（980 顶点/角色，共 98,000 顶点 / 182,400 三角形 / 101 draw calls），200 个 Bend/Sway action 同帧推进；浏览器中位 **16.70ms（59.9 fps）**、同步渲染 **5.4ms** | `tools/make-rigged-crowd-fixture.mjs` + e2e + `examples/rust/animation-crowd.html` |
| **`.boxscene` v1 格式（P2-D1）**：JSON Schema 级类型模型 + **Rust/TS 双端校验**（41 条共享夹具断言相同 `ok`/错误码/警告码）、33 个错误码 + 5 个警告码、资产 URL 安全规则（相对路径/无 scheme/无穿越/编码复查）；节点 `castShadow` 逐对象生效，材质 `alphaTest` 映射到 cutout、`map` + `uvRepeat`/`uvOffset`/`uvRotation`/`uvCenter` 引用贴图与 UV 变换（`receiveShadow` 仍警告忽略） | `crates/boxengine-format/tests/test_boxscene.rs`（10 项）+ `js/tests/boxscene.test.ts`（50 项）+ `js/tests/node-sdk.test.ts` + `php/tests/run.php` + `docs/BOXSCENE.md` |
| **`.boxscene` 运行时载入（P2-D1）**：`boxscene_validate` / `boxscene_load`（失败不改场景）/ `boxscene_warnings` / `boxscene_missing_textures`、Group 层级节点、相机裁剪、自发光、贴图绑定与 per-material UV（repeat/offset/rotation/center）；任一方向光/点光/聚光 `castShadow` 开启全局阴影 | `crates/boxengine-format` + `crates/boxengine-wasm` + `js/e2e/sdk-demos.spec.ts` + `examples/rust/boxscene.html` |
| **`.boxscene` 贴图加载（`loadBoxScene`）**：TS 校验 → 只抓被引用的 `png`/`jpg`/`jpeg` → 校验 `bytes`/`sha256` → 解码 RGBA8 → `upload_texture` → `boxscene_load` 绑定；复用已上传贴图、失败回滚、可注入 `fetch`/`decode`/`signal` | `js/src/sdk/load.ts` + `js/tests/boxscene-load.test.ts`（14 项）+ `examples/rust/boxscene-texture.html` + e2e（真实像素） |
| **Node SDK（P2-D3）**：`SceneBuilder`（6 种几何 / 3 类灯光 / 父子层级 / 资产清单）+ `renderPage` 自包含 HTML（内联 JSON HTML 安全转义）；`build()` 幂等、非法文档抛结构化 `BoxSceneError` | `js/tests/node-sdk.test.ts`（34 项）+ `js/src/sdk/scene.ts` + `examples/rust/boxscene.html` e2e |
| **PHP SDK（P2-D2）**：`Engine::page($scene)` **一行生成可交互场景**，校验码与 Rust/TS 一致；免 Composer 自动加载；2026-12-22 增补 basic/showcase 样例、中文画廊与动态路由器（`/`、`/basic`、`/boxscene`、`/showcase`、`/health`、`/samples.json`，非 GET/HEAD 405 + `Allow`，未知路径静态透传） | `php/tests/run.php`（29 项）+ `php/src/SceneBuilder.php` + `php/examples/{basic,showcase,gallery,router}.php` + `examples/php/boxscene.html` e2e + `js/e2e/php-samples.spec.ts`（6 项） |
| **资产安全（P2-D4）**：路径穿越/编码穿越/符号链接逃逸拒绝、单文件 64MiB 与清单 256MiB 上限、扩展名白名单、远程默认拒绝 + 私网 SSRF 阻断 + `timeoutMs` | `js/tests/node-sdk.test.ts` + `php/tests/run.php` + `js/src/node/assets.ts` + `php/src/AssetLoader.php` |
| **PHP↔Node 跨语言一致**：两种 SDK 构建出的 `scene`/`assets` 深度相等，且 PHP JSON 通过 TS 校验器 | `js/tests/node-sdk.test.ts` + `js/e2e/sdk-demos.spec.ts` |
| **GPU 实例化（P3-1）**：`create_instanced` + `drawElementsInstanced`，**100 000 实例 / 1 次 draw call / 中位 59.9 fps**；每组独立 VAO（矩阵 4×vec4 + 颜色 + cutoff 属性 divisor=1）；矩阵/颜色/cutoff **各自版本化 + 脏区间合并**，单实例颜色只传 16 B、变换 64 B、cutoff 4 B，静态帧 0 字节；`instance_upload_bytes()` 报告上一帧上传量 | `crates/boxengine-wasm/src/instanced.rs`（13 项）+ `crates/boxengine-shader/tests/pipeline.rs` + e2e（10 万实例静态 0 / 颜色 16 B / 矩阵 64 B / cutoff 4 B）+ `examples/rust/instances.html` |
| **实例组阴影（opt-in）**：`set_instance_cast_shadows(name, true)` 让实例组进入 CSM/点光/聚光深度图；专用 instanced depth shader 复用同一 VAO，每级一次 instanced draw，逐视图按组包围体剔除；组版本/变换/可见性参与阴影缓存签名 | `shadow_vs_instanced.wgsl` + `pipeline.rs` + e2e（开启 mean 0.4004/dark 175k，关闭 0.4182/160k）+ `examples/rust/instanced-shadows.html` |
| **逐对象阴影（castShadow）**：`set_cast_shadows(name, bool)` / `cast_shadows(name)` 控制单个对象是否进入方向光/点光/聚光深度图；关闭只影响阴影贴图，主通道仍正常绘制；对象修改会 bump scene revision，阴影缓存自动失效 | `webgl2.rs` + `shadows.html` + e2e（默认 true；关闭 pillar 亮度 0.2159→0.2181、全部关闭 0.2233、恢复单开 0.2211；`shadow_update_count` 1→2） |
| **透明混合**：`set_opacity(name, a)` / `color.a` 与基础色**纹理 alpha**共同决定片元 alpha；上传时扫描 RGBA 像素，任一 texel 非 255 即把使用该纹理的材质自动送入透明通道；普通/实例对象先画不透明，再按相机距离**从远到近**画透明对象（`SRC_ALPHA / ONE_MINUS_SRC_ALPHA`，深度写关闭）；透明对象不投射阴影、不进入 SSAO/DOF 深度预通道；纹理重传会立即重分类并失效阴影缓存；**透明三角形排序（opt-in）**：`set_transparent_triangle_sort(name, true)` 在每个透明 draw 前按视空间三角形质心远→近重排索引并上传动态 EBO（≤20 000 三角；排序键只取 `view * model` 第三行算 z，每顶点 4 次乘加而非完整 mat4 变换；超出/蒙皮网格回退并计入 `state_stats`）；`transparent_draws()` 报告混合绘制数 | `scene_fs.wgsl` + `test_webgl2_geometry.rs`（排序/分类）+ `webgl2.rs`（三角形排序单测）+ e2e（材质重叠蓝 216 > 红 102；纹理 alpha 0/0.5/1 重分类与遮挡；三层透明面片排序前后中心色 147,106,91 ↔ 83,124,158）+ `examples/rust/transparency.html` + `examples/rust/texture-alpha.html` + `examples/rust/triangle-sort.html` |
| **Alpha test / cutout**：`set_alpha_cutoff(name, a)` / `alpha_cutoff(name)`（three.js `alphaTest`）；运行时阈值，低于阈值的片元直接 `discard`，幸存片元 alpha 强制为 1 并写深度，对象保持在**不透明**路径；阴影/SSAO/DOF 深度 pass 同样采样基础色 alpha（仅当 cutoff > 0），因此镂空对象投射同样镂空的阴影；实例组通过其 backing object 的同一 API 获得**组级 cutoff**；`set_instance_alpha_cutoff(name, index, cutoff)` / `set_instance_alpha_cutoffs` 通过第 6 个实例属性（location 9）做**逐实例 cutout**，负值回退组级阈值，任一实例 > 0 时整组走不透明路径；cutoff=0 时回到混合路径 | `scene_fs.wgsl` + `shadow_fs.wgsl` + `scene_vs_instanced.wgsl` + `shadow_vs_instanced.wgsl` + `pipeline.rs`（cutout 阴影 uniform/discard/逐实例 varying）+ `instanced.rs`（cutoff 单测）+ e2e（cutoff 0.6 左半丢弃/右半不透明、cutoff 0 回到混合、cutoff 1 全丢弃；64 实例组 cutoff 0→1 重分类与阴影差异；逐实例 0/1 交替时半数组出现镂空，切到 -1 回退组级并回到混合）+ `examples/rust/alpha-cutout.html` + `examples/rust/instanced-shadows.html` |
| **逐实例颜色/可见性/包围体（P3-2）**：`rgb`+可见性走片元 `discard`（隐藏不重建缓冲）；包围体为逐实例 AABB 并集，整组可被视锥剔除 | 同上（隐藏一半：前景 33.9%→28.2%；相机背向：drawn 0 / culled 1） |
| **BatchedMesh 多几何合批（P3-3）**：Rust CPU 静态合批（1 批 = 1 draw call），多几何/多实例合并为单张 `pos+normal+uv` 网格并复用自定义网格路径；逐实例矩阵/可见性、标脏后下次 `render()`/`batch_build()` 重烘焙、整批隐藏回退 `group` 不绘制；源几何在注册时快照（删除源上传网格不影响重烘焙）；TS 兼容层 `BatchedMesh` 经桥接增量同步，静态帧零调用，无 batch API 的引擎回退隐藏代理并写入 `lastError` | `crates/boxengine-wasm/src/batched.rs`（6 项）+ `js/tests/compat.test.ts`（+4 项）+ e2e（4 批 256 对象：5 vs 243 draw = 48.6×，画面一致、静态帧不重建、隐藏/移动/整批回退、上传网格快照与边界拒绝）+ `examples/rust/batched-mesh.html` |
| **视锥裁剪全局开关（P3-4）**：`set_frustum_culling` 一键开/关整趟裁剪测试 | `examples/rust/scene-grid.html` e2e（951/74 → 1025/0，画面 distinct 3970→3970 一致） |
| **距离 LOD（P3-5）**：每对象 ≤8 级阶梯，级别引用内置图元或上传网格，切换零缓冲抖动；包围体随级别更新 | `crates/boxengine-wasm/src/lod.rs`（6 项）+ e2e + `examples/rust/lod.html`（10m→hi、60m→lo，帧哈希与色数 730→72 均变化） |
| **绘制排序 + 状态切换统计（P3-7）**：按 `(renderOrder, 程序, 网格)` 稳定排序，`state_stats()` 报告程序/VAO/纹理切换与 draw 数 | `examples/rust/state-stats.html` e2e（257 绘制：**384 → 9 次切换**，画面不变） |
| **Inspector 浮层（P5-6）**：零依赖 DOM 面板读取 Rust 诊断（FPS/帧耗时、draws/culled/instances、对象/组/混合数、程序/纹理、状态切换、堆与实例容量、GPU timer）；`F2` 切换，关闭按钮隐藏，`dispose()` 同时移除定时器、热键监听与 DOM；不触碰 GL，可挂到任意 demo | `js/src/inspector/index.ts` + `js/tests/inspector.test.ts`（6 项）+ `examples/rust/inspector.html` + `js/e2e/inspector.spec.ts`（3 项） |
| **CLI（P5-5）**：`boxengine create <dir> [--template basic|game|showcase]` 生成可直接运行的项目（basic 为 package.json / index.html / main.js / scene.boxscene / README；game 为可玩收集玩法运行时模板；showcase 为 PBR/阴影/ACES/OrbitControls/GPU 实例化 3D 展示模板；未知模板退出码 1）；`validate` 复用运行时校验器并输出结构化错误（非法场景退出码 **2**）；`serve` 带 MIME 映射与路径穿越防护；`screenshot` / `bench` 按需加载 Playwright，输出 PNG 与 rAF 中位/p95/fps + 引擎统计（可选依赖，缺失时给出安装提示）；`version` / `help` | `js/src/cli/index.ts` + `js/src/cli/templates.ts` + `js/src/cli/capture.ts` + `js/bin/boxengine.mjs` + `js/tests/cli.test.ts`（13 项）+ `js/tests/capture.test.ts`（3 项）+ `js/e2e/cli.spec.ts`（6 项） |
| **three.js 迁移 codemod（P5-7）**：`boxengine migrate <dir>` 把 `three` 根导入与 `OrbitControls` 子路径改为 `@boxuniverse/boxengine/compat`，同步处理 side-effect / 动态 import；报告无兼容实现的模块、未知符号与默认导入；默认 dry-run，`--write` 应用，`--strict` 在有告警时退出 **2**；符号表与 compat 导出由单测对齐 | `js/src/cli/migrate.ts` + `js/tests/migrate.test.ts`（10 项）+ `js/e2e/cli.spec.ts`（1 项） |
| **npm/PHP 包可安装性（P5-8）**：`npm pack` 生成 tarball 后在临时消费者项目中**真实安装**，用原生 Node ESM 逐个导入根入口、`compat`、`format`、`node`、`inspector`、`cli`、`wasm`、`gameplay` 并运行 `boxengine --version`；PHP 侧 Composer 2.11.4 `validate` 通过，并用 path repository 实际安装 `boxuniverse/boxengine@0.4.0-p2` 后通过 `vendor/autoload.php` 调用 `Engine::page`；npm 包补 `README.md`，`sync-pkg` 移除 wasm-pack 的 `.gitignore` 以免 tarball 丢 `pkg/` | `tools/verify-packages.mjs` + `js/tests/architecture.test.ts`（+3 项：显式 `.js` 导入、README/CLI bin、demo UTF-8）+ `php/tests/run.php` |
| **浏览器兼容矩阵（P6-3）**：`PW_BROWSER=chromium|firefox|webkit` 切换 Playwright 引擎；矩阵冒烟覆盖 Rust WebGL2 真实像素、BatchedMesh 4 批/256 实例/5 draw、three.js 兼容层 PBR；Edge 159 全量 **136/136**（2026-12-22 复跑，含游戏/3D 示例、PHP 样例 6 项、compat 控制/动画 2 项、compat 曲线/LOD/CSS2D 2 项、compat 几何体 2 项、compat 图层/事件/钩子 2 项、compat 纹理/加载器 2 项、compat 后处理/环境 2 项），Firefox 159 与 WebKit 27.2 各 **3/3**；同时修复 6 个历史 compat demo 的非法 UTF-8 省略号 | `js/e2e/browser-matrix.spec.ts` + `js/playwright.config.ts` + `js/tests/architecture.test.ts` + `docs/BROWSER-MATRIX.md` |
| **游戏运行时（`@boxuniverse/boxengine/game`）**：纯 TS 零 `gl.*`、不依赖 WASM 包：固定步长 `GameLoop`（插值 alpha、帧钳制、子步上限、暂停/恢复/变速）、`ActionInput`（动作/轴映射、边沿保持到 `endFrame()`、blur 清理）、`KinematicCharacter`（XZ 加速/阻尼、圆/AABB 障碍滑动、世界边界、teleport）、`FollowCamera`（指数平滑/`snap`）、`SaveStore`（命名空间 JSON 存档、内存回退、损坏/配额不抛）、`GameSession`（分数/最佳持久化、单局状态机）；全部带 `dispose()` | `js/src/game/*` + `js/tests/game.test.ts`（17 项）+ `examples/games/collect-quest.html` + `js/e2e/game-demos.spec.ts` + `docs/GAME-RUNTIME.md` |
| **游戏/3D 示例页（2026-12-20）**：`examples/games/collect-quest.html` 可玩收集玩法（键盘输入驱动位移/计分、`P` 暂停、`R` 重开、最佳分持久化）；`examples/games/showcase-3d.html` PBR 展品 + 方向光阴影 + 点光源 + ACES + `OrbitControls` + 12 柱 `InstancedMesh` 环形；共享 `common.js` 通过 `setEngineFactory` 注册 Rust 引擎，页面零 `gl.*` | `js/e2e/game-demos.spec.ts` + `js/tests/architecture.test.ts` + `js/tests/compat.test.ts` |
| **compat 数学原语（2026-12-22）**：`Vector4` / `Matrix3` / `Spherical` / `Box3` / `Sphere` / `Plane` / `Ray` / `Frustum`，`Matrix4` basis 辅助与 `Vector3` 向量/矩阵/法线/clamp 扩展；`lookAt` 真实视图矩阵、`applyNormalMatrix` 列主序、`Frustum.intersectsBox` 逐平面球半径；`Raycaster` 复用新 `Ray` | `js/src/compat/geometry.ts` + `js/src/compat/math.ts` + `js/tests/compat-geometry.test.ts`（12 项） |
| **compat 相机控制（2026-12-22）**：`OrbitControls` 可配置 `mouseButtons`/`touches`/`screenSpacePanning`、MIDDLE 缩放、指针捕获、双指缩放；`MapControls` 地面平移、`PointerLockControls` 指针锁定视角 + `moveForward`/`moveRight`、`FlyControls` 六自由度飞行；全部 `connect`/`disconnect`/`dispose` | `js/src/compat/controls.ts` + `js/tests/compat-controls.test.ts`（10 项）+ `examples/compat/controls.html` + `js/e2e/compat-controls-animation.spec.ts` |
| **compat 动画系统（2026-12-22）**：`AnimationClip` + `KeyframeTrack` 子类（Number/Vector/Quaternion/Color）、`AnimationAction`、`AnimationMixer`；`node.property` 绑定（含材质/灯光）、权重混合与原值回混、四元数符号对齐、淡入淡出/交叉淡化、`LoopOnce`/`LoopRepeat`/`LoopPingPong`、`loop`/`finished` 事件、`dispose()`；详见 `docs/COMPAT.md` | `js/src/compat/animation.ts` + `js/tests/compat-animation.test.ts`（12 项）+ `examples/compat/animation.html` + `js/e2e/compat-controls-animation.spec.ts` |
| **compat 曲线与路径（2026-12-22）**：`Curve` 基类（`getPoint`/`getPointAt`/`getSpacedPoints`/`getLength`/`updateArcLengths`/`getTangentAt` 等）、`LineCurve`/`LineCurve3`、`QuadraticBezierCurve(3)`、`CubicBezierCurve(3)`、`SplineCurve`、`EllipseCurve`、`CatmullRomCurve3`（centripetal/chordal/uniform、闭合环）、`CurvePath`、`Path`；`Vector2` 算术补全与 `Vector3.distanceToSquared`；纯数据对象无 `dispose()` | `js/src/compat/curves.ts` + `js/tests/compat-curves.test.ts`（15 项）+ `examples/compat/curves-lod-labels.html` + `js/e2e/compat-curves-lod-css2d.spec.ts` |
| **compat `LOD`（2026-12-22）**：`addLevel(object, distance, hysteresis)` 按距离排序并挂为子节点、`getCurrentLevel`/`getObjectForDistance`、`update(camera)` 滞回切换、`autoUpdate`、`removeLevel`、`dispose()`；`WebGLRenderer.render()` 在 `bridge.sync()` 前更新所有 LOD，只绘制当前级 | `js/src/compat/LOD.ts` + `js/tests/compat-lod-css2d.test.ts`（4 项）+ `examples/compat/curves-lod-labels.html` + `js/e2e/compat-curves-lod-css2d.spec.ts` |
| **compat CSS2D 标注（2026-12-22）**：`CSS2DObject` + `CSS2DRenderer`；投影世界位置到 DOM、中心偏移、深度 `zIndex`、祖先不可见/相机后方/near-far/已移除标注隐藏、`setSize`、`dispose()` 清理标注并保留外部容器；纯 DOM 对象被桥接层跳过、零引擎对象 | `js/src/compat/css2d.ts` + `js/tests/compat-lod-css2d.test.ts`（4 项）+ `examples/compat/curves-lod-labels.html` + `js/e2e/compat-curves-lod-css2d.spec.ts` |
| **compat 几何体生成与自定义网格（2026-12-22）**：`BufferAttribute` / `BufferGeometry`（position/normal/uv/index、revision、`computeVertexNormals`、包围盒/球、`toUploadData`、`dispose`）；`Shape`（`holes`、`extractPoints`、`Path.absarc`/`absellipse`）；ear-clipping 三角化；`ShapeGeometry`（含孔/多形状）；`ExtrudeGeometry`（`depth`/`steps`/孔洞平头挤出，bevel 字段保留但不生成）；`Curve.computeFrenetFrames`；`LatheGeometry`、`TubeGeometry`；桥接经 Rust `upload_mesh`/`set_object_mesh` 按 revision 上传、共享、同槽位重传、`dispose()`/移除释放、无 API 回退隐藏代理并写 `Mesh.lastError` | `js/src/compat/geometries.ts` + `js/src/compat/bridge.ts` + `js/tests/compat-geometries.test.ts`（12 项）+ `examples/compat/shapes.html` + `js/e2e/compat-shapes.spec.ts` |
| **compat 场景图层/事件/钩子（2026-12-22）**：`Layers`（`set`/`enable`/`disable`/`toggle`/`enableAll`/`disableAll`/`test`）、`Object3D.layers`/`renderOrder`、`Camera.layers` → 引擎 `set_layers`/`set_active_layers`/`set_render_order`（静态帧零调用，环境光累加按相机图层过滤）；`Raycaster.layers` 过滤并在 Rust 拾取时临时放宽/恢复 `active_layers`；`EventDispatcher`（`Object3D`/`Material`/`Texture`/`BufferGeometry` 继承）；`Object3D` 变换/遍历辅助（`getWorldDirection/Scale`、`applyMatrix4/Quaternion`、`rotate*`/`translate*`、`setRotationFrom*`、`attach`、`traverseVisible/Ancestors` 等）与 `onBeforeRender`/`onAfterRender`（`onBeforeRender` 在 `bridge.sync` 前执行，同帧生效） | `js/src/compat/layers.ts` + `events.ts` + `bridge.ts` + `Object3D.ts` + `renderer.ts` + `Raycaster.ts` + `js/tests/compat-scene-layers.test.ts`（12 项）+ `examples/compat/layers-events.html` + `js/e2e/compat-layers-events.spec.ts` |
| **compat 动态纹理与加载器（2026-12-22）**：`CanvasTexture`（重绘 + `needsUpdate` 同槽位重传）、`VideoTexture`（`readyState`/`currentTime` 门控 `update()`，渲染器同步前调用 `material.map.update()`）；`LoadingManager`（`onStart/onProgress/onLoad/onError`、URL modifier、regex handlers、`DefaultLoadingManager`）、`Cache`、`Loader`、`FileLoader`（`arraybuffer/text/json/blob`、流式进度、headers/credentials、`loadAsync`）、`ImageLoader`、`TextureLoader`（继承 `Loader`，manager/path/事件 + 解码缓存） | `js/src/compat/loaders.ts` + `textures.ts` + `renderer.ts` + `js/tests/compat-loaders.test.ts`（9 项）+ `examples/compat/texture-loader.html` + `examples/compat/assets/loader-sample.json` + `js/e2e/compat-texture-loaders.spec.ts` |
| **compat 后处理/AO/滤镜与环境（2026-12-22）**：`renderer.postProcessing`（`hdr`、Bloom intensity/threshold/HDR、SSAO/HDAO mode + strength/radius、DOF focus/range/maxBlur、Outline strength/threshold、Vignette strength、FXAA、五参调色预设、3D LUT `.cube`/RGBA8/8 内置预设、色差、胶片颗粒）转发引擎原生链并保存实际钳制值；`renderer.environment`（`supported/active/enabled/intensity/background`、`loadPreset('studio'\|'sunset'\|'night')`、`loadImage(bytes, filename)`、`clear()`、12 元 `info`、`error`）；引擎缺 API 时本地回退 | `js/src/compat/renderer.ts` + `js/tests/compat-post-environment.test.ts`（4 项）+ `examples/compat/post-environment.html` + `js/e2e/compat-post-environment.spec.ts`（3 项） |
| **AO HDAO 与显示滤镜（2026-12-22，借鉴 BoxUniverse V1014/V966/V601/V739/V766）**：`set_ao_mode`/`ao_mode`（`off`/`ssao`/`hdao`）；HDAO 地平线深度 AO（`hdao_fs.wgsl`，共用 SSAO 绑定/缓冲）；5×5 双边 AO 降噪；独立显示空间 filter pass（`filter_fs.wgsl`）：五参色彩分级（`dawn`/`noon`/`dusk`/`night`/`dungeon`/`flashback` 预设）、`.cube` 3D LUT 解析（2–64，默认域校验/钳制）、内置 17³ LUT 预设（`day`/`dusk`/`night`/`map_verdant`/`map_arid`/`indoor_warm`/`low_hp`/`boss_cold`）、RGBA8 3D 纹理上传（`sampler3D`）、色差与确定性胶片颗粒；全部关闭时帧图不增加 filter pass | `crates/boxengine-shader/src/wgsl/{hdao_fs,ssao_blur_fs,filter_fs}.wgsl` + `crates/boxengine-wasm/src/{lut,grading}.rs` + `webgl2.rs` + `js/tests/compat-post-environment.test.ts` + `js/e2e/compat-post-environment.spec.ts` |
| **glTF 数据/槽位对齐（2026-12-22）**：每个 glTF texture 独立渲染槽与独立 min/mag 采样器；5 个 PBR 材质槽（base/MR/normal/occlusion/emissive）分别记录 `texCoord` + `KHR_texture_transform`（旋转按 glTF 约定取反）+ `normalTexture.scale`/`occlusionTexture.strength` + `doubleSided`；顶点扩展为 stride 20（`POSITION/NORMAL/TEXCOORD_0/COLOR_0/TANGENT(10)/TEXCOORD_1(11)`），`JOINTS_1/WEIGHTS_1` 合并为最强 4 影响；`TRIANGLE_STRIP`/`TRIANGLE_FAN` 转三角列表、线与点跳过；多 primitive 展开为 `${name}_prim_${i}` 子对象并复制 morph 权重轨道；mesh+light 节点生成 `_light` 子对象 | `crates/boxengine-loader/src/gltf.rs` + `gltf_scene.rs` + `object_store.rs` + `webgl2.rs` + `scene_vs*.wgsl` + `scene_fs.wgsl` + `crates/boxengine-loader/tests/test_gltf.rs` + `examples/rust/gltf-pbr-slots.html` + `js/e2e/rust-demos.spec.ts` |
| **compat PBR 次级贴图槽（2026-12-22）**：`normalMap`/`normalScale`、独立 `roughnessMap`/`metalnessMap`、`aoMap`/`aoMapIntensity`、`emissiveMap`/`emissive`/`emissiveIntensity`、`alphaMap`、`side`（`FrontSide`/`BackSide`/`DoubleSide`；DoubleSide 关闭背面剔除）；桥接共享纹理上传、逐贴图 `repeat/offset/rotation/center` 变换并释放未引用上传；引擎新增 `set_material_map`/`clear_material_map`/`set_material_map_transform`/`set_material_normal_scale`/`set_material_occlusion_strength`/`set_material_double_sided`/`material_maps` | `js/src/compat/materials.ts` + `bridge.ts` + `js/tests/compat.test.ts` + `examples/compat/pbr-maps.html` + `js/e2e/compat-demos.spec.ts` + `crates/boxengine-shader/tests/pipeline.rs` |
| **React 适配器（P5-3）**：`@boxuniverse/boxengine/react` 的 `BoxEngineCanvas` 管理 canvas + 引擎生命周期（惰性 wasm、`setup/onReady/onFrame/onError`、`ResizeObserver` + DPR 钳制、rAF 渲染循环、imperative `engine` handle、StrictMode 安全 dispose、可注入 `createEngine` 供测试）；`useId` 生成 SSR 稳定 id | `js/src/react/index.ts` + `js/tests/react.test.ts`（7 项，jsdom） |
| **Vue 适配器（P5-4）**：`@boxuniverse/boxengine/vue` 的 `BoxEngineCanvas` 组件复用同一 `EngineHost`（`js/src/host/engineHost.ts`），提供 `setup/onReady/onFrame/onError` props、`autoResize`/`pixelRatio`/`renderLoop`、`expose({ engine, canvas })`；SSR 用 Vue `useId` 生成稳定 canvas id，服务端不加载 wasm | `js/src/vue/index.ts` + `js/tests/vue.test.ts`（3 项，jsdom） |
| **静态文档站（P5-1）**：`docs/**/*.md` + README/CHANGELOG 渲染为静态站点，内部链接改写到生成页面（其余回退 GitHub）；自动生成可搜索的**能力矩阵**、**demo 清单**与 **API surface** 页面；导航/表格过滤在浏览器内完成，无外部资源 | `tools/build-docs-site.mjs` + `tools/verify-docs-site.mjs`（32 页 / 897 本地链接 / 162 能力 / 212 demo / 1078 API 行）+ `js/e2e/docs-site.spec.ts`（2 项） |
| **对象池零分配稳态（P3-6）**：`ObjectPool`/`Vec3Pool`/`Mat4Pool`/`AutoPool`；渲染侧改用帧级 scratch，不再每帧 `Vec::with_capacity` | `js/tests/object-pool.test.ts`（10 项：10k 循环 **0 次工厂调用**、maxSize 硬上限、双释放免疫、`AutoPool` 超时回收） |
| **GPU frame timer（P3-8）**：`EXT_disjoint_timer_query_webgl2`，查询复用 + disjoint 丢弃 + context 重建复位；不支持时返回 **-1** 而非编造数字 | `webgl2.rs` `GpuTimer` + e2e（本机 headless 无扩展 → `n/a`/`disjoint=0` 断言通过）+ `state-stats.html` 面板 |
| **内存/泄漏探针（P3-9）**：`memory_stats()` 报 wasm 堆、对象、实例容量、LOD、纹理、网格、场景实例 | e2e 压测：340 次创建销毁 → **堆 +0 KB**，实例组 VAO **10 → 50 → 10** |
| **PMREM / IBL / 环境贴图（P3-10）**：程序化 HDR equirect（studio/sunset/night）→ GPU GGX 预过滤 **6 级 cubemap（128→4）** + **32² irradiance** + **128² split-sum BRDF LUT**；Basic 无 IBL、Lambert/Phong 仅漫反射、Standard split-sum；天空背景/强度/开关；RGBA16F 优先、无 `EXT_color_buffer_float` 回退 RGBA8 | `crates/boxengine-wasm/src/environment.rs`（10 项）+ `environment_gpu.rs` + `crates/boxengine-shader/tests/pipeline.rs` + e2e + `examples/rust/ibl.html`（关→开亮度 17.4→54.5、天空/反射随预设变化、与阴影+ACES 组合） |
| **HDR 文件加载（P3-11）**：Rust 解码 **Radiance RGBE**（flat + 新 RLE、±X/±Y 方向归一化）与 **OpenEXR**（scanline、NONE/RLE/ZIPS/ZIP、HALF/FLOAT/UINT、RGB/Y），WASM `load_environment_image(bytes, filename)` 按扩展名/魔数分派并翻转行序后复用 PMREM；失败保留旧环境 | `crates/boxengine-loader/src/hdr.rs`（10 项）+ `exr.rs`（12 项）+ `tests/hdr_fixtures.rs`（4 项）+ e2e + `examples/rust/hdr-env.html`（同辐射 RGBE/EXR 互证天空 Δ0、球阵 Δ0.8；sunset 天空 Δ543） |
| 数学（Vec3/Mat4）、Scene 图操作 | `js/tests/*.test.ts` |
| **玩法包（`gameplay-pkg/`，419 KB，从 BoxUniverse 逐字移植）**：确定性随机流（`SeededRng`）、多语言表（`Localization`）、行为树 / 感知 / EQS / 战术 AI（`BehaviorTree` / `Perception` / `Eqs` / `EnemyAi`）、瓦片地图 / 规则瓦片 / blob 过渡 / 分块流式（`Tilemap` / `ChunkedTilemap`）、2D 物理（`Physics2d`：刚体 / 盒圆碰撞体 / 关节 / 触发器）、导航（`NavGrid` 网格 A* / `FlowField` 流场 / `NavMesh` 三角面烘焙 / `Crowd` 群体）、小队指挥（`Squads`：成员 / 指令 / 队形）、瓦片合批（`TileBatch`：脏矩形 + 视口裁剪）、空间索引（`Bvh`：AABB 重叠 / 最近射线 / 宽相位对）、大地图分瓦片导航网格（`TiledNav`：按 `tile_size` 切块烘焙 + 接缝门户 + 跨瓦片寻路） | host：移植 crate 自带单测 **291 项** + 绑定层 **46 项**；浏览器：`js/e2e/gameplay.spec.ts`（**14 项**，真实 Edge、TypedArray 形状与宿主断言逐项对齐）+ `examples/rust/gameplay.html`（同时画出寻路 / 流场 / 行为树 / 瓦片 / 2D 物理 / 导航网格 / 群体） |
| **BoxEngine MCP（`crates/boxengine-mcp`）**：让 AI 以测试证据为准认识引擎 —— 15 个只读工具（能力矩阵 / 证据 / 边界 / API 面 / demo / 配方 / `.boxscene` 校验 / 移植对照 / 仓库体检 / 自检）+ 11 个资源 + 3 个模板 + 5 个提示词，stdio JSON-RPC 2.0 | `crates/boxengine-mcp`（**53 项**单测：工具注解 100%、返回值形状逐工具实调、live/内嵌双模式、与上游逐行比对）+ `crates/boxengine-mcp/tests/stdio_session.rs`（**3 项**真实子进程握手）+ `tools/mcp-smoke.mjs`（无 SDK 的 Node 客户端） |
| Demo 真实性徽章 + 清单校验（217 页 / 205 demo / 12 aux 全覆盖） | `tools/verify-demos.mjs` |
| 能力矩阵由测试证据推导（169 项，166 real） | `tools/verify-capability-matrix.mjs` |

**当前测试规模**：Rust **903 通过 / 0 failed**（含玩法包移植 crate **291** + 绑定层 **46** + MCP **56**；含 LUT/调色单测 6 项与 glTF 槽位/材质映射测试 5 项）；Vitest **513 通过**（27 文件：含 4 项历史 TS 材质/纹理槽位单测、159 项架构测试、69 项兼容层测试、12 项 compat 数学测试、10 项 compat 控制测试、12 项 compat 动画测试、15 项 compat 曲线测试、8 项 compat LOD/CSS2D 测试、12 项 compat 几何体测试、12 项 compat 场景图层/事件测试、9 项 compat 加载器测试、4 项 compat 后处理/环境/AO/滤镜测试、17 项游戏运行时测试、6 项 Inspector 测试、13 项 CLI 测试、10 项迁移 codemod 测试、3 项 Capture 测试、7 项 React 测试、3 项 Vue 测试、50 项 `.boxscene` 校验测试、14 项贴图加载测试、34 项 Node SDK/资产安全测试、10 项对象池测试、7 项 LoadingManager 测试、5 项 Worker 客户端测试、5 项数学测试、3 项 Scene 测试）；Playwright e2e **178 通过 / 1 skipped**（含双路径对比页 **3 项**、Rust 原生 PBR/阴影像素验证 **3 项**、历史 TS 全槽位 PBR 贴图像素验证 **4 项**、历史 TS 纹理绑定像素验证 **3 项**、历史 TS PBR/阴影像素验证 **3 项**、玩法包 **14 项**、游戏/3D 示例 **2 项**、PHP 样例 **6 项**、compat 控制/动画 **2 项**、compat 曲线/LOD/CSS2D **2 项**、compat 几何体 **2 项**、compat 图层/事件/钩子 **2 项**、compat 纹理/加载器 **2 项**、compat PBR maps **1 项**、compat 后处理/环境 **3 项**、glTF PBR slots **1 项**，真实 Edge；Firefox/WebKit 另跑 3 项浏览器矩阵）；PHP SDK **29 通过**（`php php/tests/run.php`，无 Composer 依赖）。
**WASM 体积**：`boxengine_wasm_bg.wasm` **2412 KB**（2,470,378 bytes；wasm-pack `-O` 后再执行 `wasm-opt -Oz`，两者合计；2.5MB 预算按 2.5 MiB = 2560 KB 计仍有约 148 KB 余量；含 8 个场景源变体（4 着色 × 2 纹理，emissive 改为运行时 `u_emissive` 门控去重）+ 6 个后处理变体 + 4 个环境烘焙/天空着色器 + 3 个 AO 着色器（SSAO/HDAO/5×5 双边 blur）+ 1 个显示 filter 着色器（调色/LUT/色差/胶片颗粒）+ 2 个 Bloom 着色器 + 1 个 FXAA 着色器 + 3 个粒子着色器 + glTF/图片/RGBE/EXR/Draco/Basis/meshopt 解码器 + glTF 五槽 PBR maps + compat roughness/metalness/alpha 槽 + `.boxscene` 校验器 + LUT/调色预设 + 实例化/LOD 顶点路径 + BatchedMesh 静态合批 + 材质/纹理 alpha 透明 + alpha test/cutout + 逐实例 cutoff + per-material UV 变换/旋转 + `.boxscene` 贴图引用 + 透明三角形排序 + XR 纹理/透明/实例组 + GPU timer + 自适应分辨率 + bincode）。

### e2e 像素证据（960×540，真实浏览器）

| demo | 不同颜色数 | 前景占比 | 绘制耗时 |
|---|---|---|---|
| triangle | 25,181（顶点渐变） | 9.5% | <0.1ms |
| lit-cube | 24（平面着色） | 6.4% | <0.1ms |
| textured-cube | 1,013（纹理+光照） | 6.6% | <0.1ms |
| **physics-stack（101 刚体）** | **178** | **50.6%** | **<0.1ms** |
| **physics-character（胶囊角色）** | **151**；楼梯 (2.75, 2.21) / 跳跃峰值 1.70 / 斜坡 y=3.73 | **41.4%** | **0.2ms** |
| **physics-joints（摆锤+滑门）** | **555**；门 x=5.33、射线 `door`@5.94、触发 86 条、断裂 1 次 | **32.9%** | **<0.3ms** |
| **boxscene（Node/PHP SDK 生成）** | **1,998**；12 对象 / 3 灯光 / 阴影开启（含点光/聚光投影）/ 相机 (9,6,13)，两页结果一致 | **46.5%** | **0.2ms** |
| **instances（100k GPU 实例）** | **13,867**；100,000 实例 / **1 次 draw call** / 帧间隔**中位 59.9 fps**（best 60.6）；隐藏一半 → 前景 33.9%→28.2%；相机背向 → drawn 0 / culled 1 | **33.9%** | **0.2ms** |
| **batched-mesh（BatchedMesh 合批）** | 4 批 / 256 个多几何对象 / **6 种图元**：批模式 **5 draw**（地面 + 4 批）vs 独立对象 **243 draw**（**48.6×**）；**5,471 色** / 前景 **56.9%**；静态帧 0 次重建；隐藏/移动触发单批重烘焙，整批隐藏回退 group | **56.9%** | **0.3ms** |
| **lod（距离 LOD）** | 10m `rock_hi` → 60m `rock_lo`；**帧哈希 936,899,560 → 3,776,445,167**、色数 **730 → 72**；未知网格名被拒、清空后 `lod_level = -1** | — | **<1ms** |
| **state-stats（绘制排序）** | 257 次绘制：排序 **9 次切换**（prog 4 + VAO 5）→ 不排序 **384**（prog 192 + VAO 192）；两种顺序画面 distinct 均 3,270；GPU timer `n/a`（本机无扩展）、wasm 堆 4,544 KB | — | **<1ms** |
| **memory（泄漏探针）** | 340 次创建销毁：堆 **4,544 → 4,544 KB（+0）**、对象回 1025、实例组 0、LOD 0；实例组 VAO **10 → peak 50 → 10**、buffer 回基线 | — | — |
| **ibl（PMREM/IBL）** | **HDR=true / 6 级 @128**、源 512×256；IBL 关→开亮度 **17.4 → 54.5**、强度 0→2.5 **17.4 → 93.8**；天空 Δ **39.2**、反射 Δ **76.3**；9,761 色 / 前景 49.9%；天空仅 +1 draw；`clear_environment()` 精确释放 4 纹理 / 1 程序 / 1 VAO | **49.9%** | **<1ms** |
| **hdr-env（.hdr/.exr 文件）** | 源 **256×128**、10,364 B；studio.hdr 与 studio.exr 同辐射场：天空 Δ **0**、球阵 Δ **0.80**；sunset 切换天空 Δ **543.1**；IBL 关→开亮度 **17.4 → 68.5**；失败文件被拒且保留旧环境；clear 精确释放 4 纹理 / 1 程序 / 1 VAO | — | **<1ms** |
| **scene-grid（1025 对象）** | **3,970** / 前景 69.2%；裁剪开 drawn **951** / culled **74** → 关闭 **1025 / 0**，画面 distinct 一致 | **69.2%** | **1.1ms** |
| **hierarchy（嵌套变换）** | **1,386** | **48.3%** | **<0.1ms** |
| **primitives（7 种图元）** | 2,168–6,677（随自转变化） | 51–60% | **<0.1ms** |
| **lights（5 光源）** | 平均亮度 **0.195**（点亮）/ **0.058**（全灭） | — | **<0.1ms** |
| **materials（4 着色模型）** | 程序 **4 个 / 命中 452 / 未命中 4**；三行亮度 0.229/0.210/0.055 | — | **<0.1ms** |
| **shadows（方向光阴影）** | 点亮 **0.216** / 关阴影 **0.223**；1 个 program 变体 | — | **<0.1ms** |
| **post（MSAA+色调映射+sRGB）** | ACES 把过曝 **0.69%→0.00%**；sRGB 亮度 0.385→0.566；MSAA 1↔4 | — | **<0.1ms** |
| **compat orbit（three.js 移植）** | 108–113 色 / 前景 5.2%；拖拽后相机位移 13.85、朝向分量 0.807 | — | **0.1ms** |
| **compat lights（5 灯）** | 13 对象 / 5 灯 / 7 绘制；点亮 **0.1975** → 全灭 **0.0014** | — | **0.1ms** |
| **compat shadows** | 关闭阴影后 3,268 像素变亮、0 像素变暗；平均亮度差 **-0.0019** | — | **0.1ms** |
| **compat materials（4 材质）** | 13 绘制 / **7,713–7,725 色**；改色与 PBR 参数后平均亮度 0.2993→0.3035 | — | **0.1ms** |
| **compat post** | ACES 过曝 **0.00%** / 无色调映射 **4.09%**；曝光 0.35 亮度 0.1009 | — | **0.1ms** |
| **G1 m1-pbr-room** | 23 对象 / 4 灯 / **17 绘制**；中位帧 **16.70ms（59.9 fps）**，P95 16.80ms；7,025–7,041 色 / 前景 94.9% | — | **0.2ms** |
| **compat pick（Raycaster）** | 中心 NDC 命中 `cube_mid` @6.50、左右 NDC 命中对应方块、天空返回 `null`；真实指针点击同样命中 | — | — |
| **compat controls（2026-12-22）** | 34 对象 / 2 灯 / **28 calls**；MapControls 左键平移 target/camera 位移 4.99 且高度不变、右键旋转 target 不动；FlyControls `W` 前飞约 2.80 + 拖拽转向；PointerLockControls 合成 `mousemove` 转向 + `moveForward(1.5)`/`moveRight(0.75)` 位移精确 | **约 73.9%** | **<0.5ms** |
| **compat animation（2026-12-22）** | 9 对象 / 1 灯；hero 关键帧 seek（位置/四元数/材质色/透明度）与 `engine.get_color` alpha 同步；pulse `t=0→1.5` 太阳强度 1.4→3.6、beacon 缩放 1→1.45、亮度 0.1040→0.1527；`loop` 事件触发；**约 800 色** | **44.2%** | **<0.5ms** |
| **compat curves（2026-12-22）** | 闭合 `CatmullRomCurve3` 长度 **46.661**；`getSpacedPoints(8)` 9 点间距 5.519–5.730（max/min **1.038**）；切线长度 **1.0000**；实时 0.65s orb 位移 **2.325**；`applyOrb(0.25)` JS 位置与 `engine.get_position('curve_orb')` 一致；实时 23 色 / 13 calls | — | **<0.5ms** |
| **compat LOD + CSS2D（2026-12-22）** | 距离 2/18/34 → level 0/1/2，中心像素 **amber (255,176,32) / blue (58,123,255) / green (57,255,136)**；仅当前级标签可见；滞后带 26→1、29→2、24.5→2、22.5→1、10→0；`disposeOverlay()` 跟踪标注 5→0，外部容器保留 | **23.2–50.3%** | **<0.5ms** |
| **compat 几何体生成（2026-12-22）** | 5 种生成几何体全部上传并绘制（`ExtrudeGeometry` 60v/108i、`BufferGeometry` 6v/24i、`ShapeGeometry` 28v/84i、`LatheGeometry` 203v/1008i、`TubeGeometry` 715v/3840i）；9 对象 / 2 灯光 / 6 calls；**约 3,604–3,613 色**；隐藏任一网格像素哈希均变化；改属性同槽重传、`dispose()` 上传 5→4、换图元重建继续绘制 | **48.8%** | **<0.5ms** |
| **compat 图层/事件/钩子（2026-12-22）** | 层掩码 1/2/4 与引擎 `layers()` 一致，`active_layers()` 1/2/6/4；像素红 12,071 / 绿 9,906 / 蓝 12,073 / 品红 5,334；交换 `renderOrder` 品红→黄 5,334；运行时改层引擎变 4；hooks 每帧一次且 `hookY`（5.950–6.018）与引擎位置一致；`emitPulse(1.35)` 缩放 2.16/3.51/2.16；`applyHelperStep()` 位移 0.350 / 方向 1.0000 | **—** | **<0.5ms** |
| **compat 动态纹理/加载器（2026-12-22）** | `CanvasTexture` A/B/A 重绘 version 递增、纹理 revision 递增、hash A→B→A 变化并复现（2381380450 / 3522584583 / 2381380450）；A 暖色 7,532 px / B 蓝色 7,506 px；3 纹理 3 槽位；`LoadingManager` 3/3 项、`loads=1`、进度 3、错误 0；FileLoader JSON / ImageLoader 64×64 / TextureLoader 均完成并参与绘制 | **50.8%** | **<0.5ms** |
| **compat 后处理/环境（2026-12-22）** | Bloom 亮像素约 1,095→2,325、intensity 99 读回 4；SSAO/DOF（均值 0.1028→0.1116）/Outline/FXAA 哈希变化；Vignette 角落 0.155→0.030；`resetPost()` 精确恢复基线哈希；环境 studio 均值 0.1027→0.5958、sunset 0.4213、IBL 关 0.3879、关天空 0.1327，`environment_info` 12 元组 background=1/intensity=2000，未知预设/坏 HDR 报错保留旧环境，`clear()` 均值 0.0992，intensity=99→32 | **—** | **<0.5ms** |
| **compat HDAO/滤镜（2026-12-22）** | SSAO/HDAO/基线哈希两两不同，`ssao.mode='hdao'` 时 `ao_mode()='hdao'`，关闭后 `'off'`；`colorGrading.preset('night')` UI/引擎五参一致（−0.28/0.88），temperature=99 钳制 1，帧均值下降；`lut.preset('dusk')`/`.cube` 恒等 LUT 改哈希、损坏/未知 LUT 返回 false 写 error、`clear()` 后 inactive；色差 0.008 / 胶片颗粒 0.6 改像素；重置后精确恢复基线哈希 | **—** | **<0.5ms** |
| **compat PBR maps（2026-12-22）** | 7 张 DataTexture 7 个槽位；`material_maps('pbr_ball') = [0,-1,1,4,5,2,3,-1]`、`alpha = [-1×7,6]`；背面竖面品红 17,958→0（FrontSide）→恢复基线哈希；五次级贴图置空/`alphaTest=0` 均改哈希并精确恢复 | **47%** | **<0.5ms** |
| **glTF PBR slots（2026-12-22）** | `pbr-slots.gltf`：3 对象 / 2 网格 / 5 纹理 / 3 灯；主对象槽 `[0,1,2,3,4,-1,-1,-1]`、子 primitive 全 -1；doubleSided true/false；drawn=2、3 programs、9,402 色 / 前景 2.1% | **—** | — |
| **PHP 样例（动态/静态，2026-12-22）** | `/basic` **8 对象 / 2 灯 / 1,175 色**；`/showcase` **12 对象 / 3 灯 / 2,084–2,104 色** + 内联旋转动画；画廊 `/health`/`/samples.json`/404 与静态模式全部通过 | **44.2–44.3%** | **<0.5ms** |
| **textured-scene（基础色纹理）** | 橙色棋盘格像素 **11,322 → 0**（`clear_material_texture` 后）；program 4 个 / 缓存未命中 4 | — | **<0.1ms** |
| **gltf-box（引擎直载 glTF）** | `BoxTextured.glb`：1 网格 + 1 纹理、`shade=standard`、drawn=1、program 2 个；3,249 色 / 前景 6.0% | — | **<0.1ms** |
| **gltf-animation（节点动画）** | `BoxAnimated.glb`：1 clip / 3.71s；seek 0s→1.25s 帧哈希 **3,583,793,902 → 3,222,738,715** | — | — |
| **rigged-bar（CPU 蒙皮）** | 2 骨骼 / 2 个动作（Bend→Sway）；静止→弯曲帧哈希 **64,882,825 → 4,285,106,753**；切换后 Sway 哈希 **844,486,105**，前景 **26,732 px** | — | — |
| **morph-targets（CPU morph）** | 2 目标（Wave/Pinch）；静止/波形/收窄/混合帧哈希 **197,991,238 / 864,384,829 / 3,257,547,491 / 3,047,543,859**，前景 81,706 / 81,706 / 65,291 / 72,328 px | — | — |
| **draco-model（Draco 压缩）** | 24×12 球体 / 325 顶点 / 1,728 索引；GLB **3.2 KB**（未压缩流约 17.3 KB，7.8×）；解压后前景 **90,816 px**、**3,316 色** | — | — |
| **ktx2-texture（KTX2/Basis）** | ETC1S **128² + 7 mips**，KTX2 **2.3 KB** / GLB **4.6 KB**（原始 RGBA 64 KB）；解码后前景 **41,611 px**、**11,197 色**，暖/冷棋盘 **19,234 / 18,730 px** | — | — |
| **meshopt-model（meshopt 几何）** | 153 顶点 / 768 索引 / 4 个压缩 bufferView；GLB **3.9 KB**（未压缩 6.7 KB，3.1×）；OCTAHEDRAL 法线解码后前景 **80,054 px**、**1,796 色** | — | — |
| **loading-manager（P2-A9）** | 4 个 GLB / **14.9 KB**；进度条 100%；缓存重载 **fetches 4 → 4、cacheHits 4**；取消 4 个在途请求、失败 0 | — | — |
| **worker-decode（P2-A10）** | 4 个 GLB / **14.6 KB** → 预解码包 **116.6 KB**；Worker 解码 **23.2 ms**；主线程 3 次加载合计 **7.5 ms**、最大 **7.1 ms**、**0 个 long task** | — | — |
| **animation-properties（P2-B2）** | 8 个属性桶 / 9 条通道全部接受，4 条非法绑定全部拒绝；t=0→1 帧哈希 **2,786,500,844 → 98,375,666**；emissive **[0.85,0.20,0.05] → [0.05,0.25,0.70]**、灯光 8→1.5、range 20→6 | — | — |
| **animation-blend（P2-B3）** | Bend/Mixed/Sway 姿势哈希 **4,285,106,753 / 87,387,736 / 844,486,105**，前景 26,730 / 26,205 / 23,678 px；crossfade 权重 **1.00/0.00 → 0.50/0.50 → 0.00/1.00**，事件 `bend-peak` 跨越 | — | — |
| **animation-crowd（P2-B4）** | 100 个 CPU 蒙皮角色 / **98,000 顶点** / **182,400 三角形** / 101 draw；中位帧 **16.70ms（59.9 fps）**、同步渲染 **5.4ms**（P95 5.8ms）；100 skins / 200 clips；Bend 骨骼 Z 旋转 **0.90**、Sway Y 旋转 **0.80**；前景 **36,523 px** | — | — |

## 尚未实现（**不要**在生产中依赖）

- ⚠️ **glTF 加载与资源管线（P2-A1~A10 完成）**：解析 + 图片解码 + **引擎直载** + **节点动画、CPU 蒙皮、morph targets、Draco 解压、KTX2/Basis 纹理、meshopt 几何、LoadingManager 与 Worker 预解码**已可用 —— GLB/.gltf、
  外链与 data-URI 缓冲、全部访问器类型（交错 stride / sparse / normalized）、层级、PBR 材质、
  PNG/JPEG/KTX2 → RGBA8、`KHR_lights_punctual`、`KHR_texture_basisu`、`EXT_meshopt_compression`、相机采纳、动画结构与键值，16 个 Khronos 官方样例
  **42 项 loader 集成测试** + **3 项 Draco 单测** + **3 项 KTX2 单测** + **4 项 meshopt 单测** + **3 项 Worker 预解码单测** + **14 项引擎转换测试** + **25 项动画单元测试** + **7 项属性绑定单测** + **12 项加载/Worker 客户端单测** + e2e
  （`gltf-box.html` / `gltf-animation.html` / `rigged-bar.html` / `animation-properties.html` / `animation-blend.html` / `animation-crowd.html` / `morph-targets.html` / `draco-model.html` / `ktx2-texture.html` / `meshopt-model.html` / `loading-manager.html` / `worker-decode.html`）
- **P2-A、P2-B、P2-C、P2-D 全部完成**（B4 100 蒙皮角色 59.9 fps；C6 角色控制器 / C7 触发器射线 / C8 关节；D1 `.boxscene` 双端校验 / D2 PHP SDK / D3 Node SDK / D4 资产安全）；**P3-1~P3-19 已全部交付**（100k 实例 1 draw call、裁剪开关、距离 LOD、绘制排序 384→9、对象池零分配、GPU timer、内存探针、PMREM/IBL/天空、RGBE/EXR HDR 文件加载、方向光+点光/聚光阴影、4 级 CSM、SSAO、Bloom/DOF/Outline/Vignette 后处理链、FXAA、10 万 GPU 粒子、三个旗舰 demo、移动端质量档位/动态分辨率）；**P4-1 后端无关渲染图已落地**（WebGL2 回归通过）、**P4-2 WebGPU 设备/交换链/三角已运行**（Edge `BrowserWebGpu`、960×540、60.7fps）、**P4-3 WebGPU PBR 场景已运行**（顶点/索引 + 深度 + 动态 uniform + Cook-Torrance，4 对象、55.0fps）、**P4-4 WebGPU 纹理/阴影已运行**（256² 程序化 albedo + 1024² 方向光阴影 + PCF 3×3）、**P4-5 WebGPU Bloom 已运行**（RGBA16F 线性 HDR + 亮部提取 + 半分辨率分离高斯 + 合成）、**P4-6 WebGPU compute 粒子已运行**（10 万粒子 ping-pong storage + 1563 dispatch + billboard 加法渲染）、**P4-7 双后端截图一致性已通过**（同一三角 960×540 逐像素 diff 0.09% < 3%）、**P4-8 WebXR VR 会话已运行**（JS 会话/姿态 + Rust `XRWebGLLayer` 逐眼渲染 + 控制器 grip/ray，桌面无 XR 优雅回退）、**P4-9 WebXR AR/hit-test 已运行**（Rust reticle overlay + 透明 AR 清屏 + select 表面放置，桌面无 AR 优雅回退）、**P4-10 能力检测/回退已落地**（Rust `DeviceCapabilities` → `RenderPlan`，MSAA/颜色目标/阴影/粒子/IBL/timer/各向异性统一降级，修正 WebGL2 深度纹理误报）、**P4-11 WebGPU XR 预研报告已交付**（`XRGPUBinding` 流程核对，v1.0 不承诺 WebGPU XR）；后续为 v1.0 收尾（文档/构建/发布检查）
- ⚠️ **玩法包的边界**：`gameplay-pkg/` **只产出数据、不负责绘制**（画面上的一切仍由调用方或核心渲染器画）；与核心 `pkg/` **不共享 Rust 类型**，数值只经 TypedArray / JSON 往来；`boxengine-ecs` 只移植了 `Entity` 与对象池（完整 ECS 依赖 rayon，未移植）；行为树只接受 `Sequence` / `Selector` / `Inverter` / 条件 / 动作（上游内部还有随机节点，但 `DataNode` 里没有，无法从 JSON 使用）；分瓦片导航网格已绑定为 `TiledNav`：瓦片原点按 `tile_size` **向下取整**（96×32 m 地面在 32 m 瓦片下覆盖 4×2 格），`stats()` 的 `tiles_overflow_skipped > 0` 表示该区域顶点饱和、寻路覆盖不完整；`boxengine-physics2d` **修复了上游一处宽阶段缺陷**（原来只扫 +x/+y 邻格，跨格边界的静态体对一侧刚体没有接触对），属登记偏离，见 `crates/boxengine-mcp/src/ports.rs`；`Bvh` 的 `overlap_pairs` 返回调用方 id（上游是项下标），其余逐字移植
- ⚠️ **导航网格**：`NavMesh` 由三角网格体素化烘焙，**缺省 `cell_size` 0.3 时路径可能锯齿**（斜向 24.2 m vs 直线 22.6 m）；要贴近直线请显式传 `{"cell_size":0.25}` 或更小（同时更耗烘焙时间与内存）；wasm32 上遥测 `elapsed_us` **恒为 0**（该目标没有 `Instant`，读数为 0 = 未测量，不是"很快"）；`FlowField::sample` 对墙格 / 不可达格返回零向量、越界返回 `None`；`NavGrid::find_path` 起点或终点不可走时返回 `None`
- ⚠️ **`.boxscene` 的范围**：只描述几何/材质/灯光/相机/资产清单，**不含动画、蒙皮与自定义几何**（那些走 glTF）；贴图仅支持基础色栅格图（`map` + `uvRepeat`/`uvOffset`/`uvRotation`/`uvCenter`）；不渲染 `scene.environment`，`torus` 不进格式，节点级 `receiveShadow` 被忽略（见 `docs/BOXSCENE.md` §6）
- ✅ **Rust 原生路径的 PBR / 阴影（2026-12-22）**：`crates/boxengine-wasm/src/webgl2.rs` + `crates/boxengine-shader/src/wgsl/scene_fs.wgsl` 早已提供 Cook-Torrance GGX PBR（metallic/roughness/emissive、PMREM/IBL split-sum、ACES）与方向光 4 级 CSM + 点光/聚光 4×2 深度图集（3×3 PCF、逐对象 `castShadow`、静态阴影复用）；本次补齐联合演示页 `examples/rust/pbr-shadows.html` 与像素读回 e2e `js/e2e/rust-pbr-shadows.spec.ts`（3 项），使 `render.pbr.rs` / `render.shadows.rs` 具备独立 real 证据，核心 WASM 无需改动；双路径同参数并排对比见 `examples/compare/pbr-shadows.html`（`?embed=1` 嵌入模式、实时像素/管线指标与一键量化基准，e2e `js/e2e/compare-pbr-shadows.spec.ts`）
- ✅ **旧 TS 渲染路径的 PBR / 阴影（2026-12-22）**：`js/src/WebGLRenderer.ts` 已接入 Cook-Torrance GGX PBR（metallic/roughness/emissive/ambient、法线逆 transpose 矩阵、ACES + gamma）与 1024² 方向光深度图（3×3 PCF、斜率偏置 + 法线偏移）；支持最多 8 个直接光源（方向/点/聚光）与 `ambient` 灯，兼容 `setCastShadow`/`setReceiveShadow`/`setShadowsEnabled`/`setPbrEnabled`/`setShadowMapSize`/`setShadowBias`/`getShadowStats`；`examples/wasm/pbr-shadows.html` + `js/e2e/legacy-pbr-shadows.spec.ts` 以像素读回验证开关与材质参数生效。**边界**：仅 1 盏方向光投影（无 CSM/点光或聚光阴影）、无 IBL；纹理绑定见下条，需要完整特性请使用 Rust 引擎或 three.js 兼容层（`js/src/compat`）
- ⚠️ **compat 动画/控制/数学/曲线/LOD/CSS2D 的边界（2026-12-22）**：JS `AnimationMixer` 只驱动 compat 场景属性（Number/Vector/Quaternion/Color 轨道），不处理骨骼蒙皮/morph（仍走 Rust glTF 管线）；`AdditiveAnimationBlendMode`/切线结束常量按 three.js 数值导出但未参与求值，`crossFadeTo(..., warp)` 的 `warp` 被忽略，`stop()` 不恢复动画前原值；相机控制只做 DOM/编程输入到相机变换（FlyControls/PointerLockControls 无碰撞与重力，PointerLock 需要浏览器授权）；数学/曲线对象纯 JS 无 `dispose()`，曲线修改控制点后需手动 `updateArcLengths()`（`CurvePath` 会递归刷新子段）；`LOD` 只做可见性切换，距离按相机世界位置（若相机有正 `zoom` 会除以 `zoom`，当前 compat 相机无 `zoom` 字段），`getObjectForDistance` 忽略滞回，`dispose()` 不递归释放子对象资源；`CSS2DRenderer` 不做视口外 DOM 裁剪，只按相机后方/near-far/可见性/移除隐藏，`CSS2DObject` 被桥接层跳过、不创建引擎对象；`BufferGeometry` 仅支持 `position`/`normal`/`uv` 与单个索引（`groups`/`drawRange` 不转发），`InstancedMesh`/`BatchedMesh` 仍只接受图元字符串；`Shape` 三角化为纯 JS ear clipping + 孔桥接（不修复自交多边形）；`ExtrudeGeometry` 为平头挤出、`bevelEnabled` 默认 `false` 且 bevel 字段不生成倒角；`LatheGeometry` 轮廓需按 Y 递增；`BufferGeometry.dispose()` 仅标记并由桥接在下一次同步释放引擎上传；`Layers` 为逐节点语义（不从父节点继承），`renderOrder` 仅透传为引擎排序键（最终顺序受程序合批与透明通道影响），`Raycaster.layers` 依赖引擎 `active_layers()` getter 才能临时放宽/恢复；`EventDispatcher` 不替换 `AnimationMixer`/控制器自有事件实现；`Object3D.attach`/`add` 不阻止祖先成环，渲染钩子不捕获异常、仅对可见且相机图层匹配的节点调用、非 Mesh 的 geometry/material 为 `null`；`CanvasTexture` 不自动检测画布变化（需 `needsUpdate=true`），`VideoTexture` 依赖浏览器视频解码且 e2e 仅验证 `CanvasTexture` 的真实像素重传；`FileLoader` 不支持 AbortController 取消/并发去重、`resourcePath` 仅保存供未来 loader 使用，`ImageLoader`/`TextureLoader` 依赖 DOM/解码器，`TextureLoader` 实例缓存独立于全局 `Cache`；`renderer.postProcessing`/`renderer.environment` 是 BoxEngine 扩展而非 three.js 核心 API，引擎缺方法时仅本地回退，环境 facade 未暴露原始浮点 equirect 入口，`clear()` 后 PBR 程序变体可能造成轻微像素差；`postProcessing.ssao.mode` 仅 `'ssao'|'hdao'`，`colorGrading` 在显示空间生效且有六内置预设，LUT 仅支持 `.cube` 3D（2–64、默认 0..1 domain）或 RGBA8 上传（不支持 1D/非默认 domain），胶片颗粒为静态屏幕 hash（无时间累积/TAA）；PBR 次级贴图 `alphaMap` 需配合 `alphaTest` 或 `opacity < 1`，`BackSide` 按 `FrontSide` 近似，次级贴图 UV 固定 `uv0`；详见 [`docs/COMPAT.md`](docs/COMPAT.md)
- ⚠️ **兼容层纹理的边界（P1-E5）**：`material.map` 已接入 Rust 基础色纹理槽 —— `DataTexture`（RGBA8）与 `TextureLoader`（`createImageBitmap` + 2D canvas 解码）都可上传；每个纹理版本只上传一次，多个网格共享同一槽；`wrapS`/`wrapT`、`minFilter` 映射到采样器；`texture.repeat` / `texture.offset` / `texture.rotation` + `texture.center` 通过引擎 per-material `u_uv_transform` + `u_uv_rotation` 生效（场景/实例/阴影/XR/深度预通道顶点阶段一致）；`alphaTest` 走 cutout（阴影/SSAO/DOF 同步），`opacity` 走透明混合（`transparent` 字段本身不参与判定）。**次级贴图已接入**：`normalMap`/`normalScale`（vec2）、独立 `roughnessMap`（G）/`metalnessMap`（B）、`aoMap`/`aoMapIntensity`、`emissiveMap`/`emissive`/`emissiveIntensity`、`alphaMap`（G 通道，需配合 `alphaTest > 0` 或 `opacity < 1`；不改变纹理 `has_alpha` 分类）、`side`（`DoubleSide` 关闭背面剔除，`BackSide` 按 `FrontSide` 近似），并有 `set_material_map*`/`material_maps` 引擎 API；次级贴图 UV 缺省用 `uv0`（`TEXCOORD_1` + `KHR_texture_transform` 走 glTF 加载路径）。**未实现**：`flipY` 默认 **false**（引擎几何用 glTF 的 v=0 顶部约定，与 three.js 默认 true 相反）、`anisotropy` 字段未接线、mipmap 由引擎按 `minFilter` 决定；`BackSide` 不单独翻转正面
- ✅ **旧 TS 渲染路径的纹理绑定（2026-12-24）**：`js/src/WebGLRenderer.ts` 的 PBR 通道已接满六个材质贴图槽位 —— 纹理单元 1 = `map`（基础色 sRGB）、2 = `normalMap`（切线空间法线，屏幕导数 TBN + `normalScale`）、3 = `roughnessMap`（G 通道）、4 = `metallicMap`（B 通道）、5 = `emissiveMap`（sRGB × `emissive` × `emissiveIntensity`）、6 = `occlusionMap`（R 通道，只衰减环境光，`occlusionStrength`），单元 0 为方向光阴影贴图；每槽位独立 UV `repeat`/`offset`，无贴图时绑定中性回退（白 / 平面法线 (128,128,255)），`Texture.setFilter('mipmap')` 会生成 mip 链。`engine.createTexture()` 创建 GPU 纹理，`loadFromCanvas`/`loadFromImage`/`loadFromURL`/`createCheckerboard` 上传像素；`getTextureStats()` 报告已绑定槽位。`examples/wasm/texture-pbr.html` + `js/e2e/legacy-texture.spec.ts`（3 项）验证基础色切换/UV/PBR/阴影组合；全六槽位演示 `examples/wasm/pbr-maps.html` + `js/e2e/legacy-pbr-maps.spec.ts`（4 项）逐槽位像素读回验证开关、UV repeat、normalScale、occlusionStrength 与 PBR/阴影组合；`js/tests/legacy-materials.test.ts` 覆盖材质槽位与 mipmap。**边界**：仅 PBR 通道采样贴图（Phong 回退不采样）；无 IBL、无切线顶点属性（法线用导数近似）、无 `alphaMap`/UV 旋转，粗糙度与金属度由贴图通道乘材质标量驱动；完整贴图特性请用 Rust 路径或 `js/src/compat`
- ⚠️ **WebGPU 预览的范围**：三角/PBR/阴影/Bloom/10 万 compute 粒子各自有独立 demo 与 e2e，但仍是 **preview**，未整体接入 BoxEngine 场景/资产管线；详见下方 P4-2~P4-7 边界
- ⚠️ **WebXR 的范围（P4-8 / P4-9）**：VR 进入/退出、`local-floor`、双眼 viewport、控制器 grip/ray，以及 AR `immersive-ar` hit-test/表面放置已可用；**WebGPU XR（P4-11）尚未实现**；本机无头显/AR 设备，验收使用注入的 WebXR shim（fake `navigator.xr` / `XRWebGLLayer` / `XRHitTestSource`），真机/WebXR Emulator 手动验收仍待完成
- ✅ **旧 `loadSceneFromJson` 路径（2026-12-24 修复）**：历史兼容层 `js/create-bundle.js` 的 `loadSceneFromJson()` 现在按导出的 JSON 真正重建网格（位置/旋转/缩放/颜色/粗糙度/金属度/不透明度/可见性）与灯光，配合 `exportSceneToJson()` 形成闭环，见 `examples/wasm/serialization.html`；**边界**：仅支持导出的扁平网格/灯光字段，不含动画、蒙皮、贴图或层级。完整场景格式请使用 `boxscene_load()`（`.boxscene` v1，支持网格/层级/灯光/相机/资产清单），见 `examples/php/boxscene.html` 与 `examples/rust/boxscene.html`
- ❌ **BoxUniverse 旧格式兼容**：已确认**不兼容**（决策 D9），不提供自动转换
- ⚠️ **物理 v1 是受控子集**：**盒体不旋转**（无 OBB/力矩/翻滚）；无角动力学，hinge/ball 只锁锚点平动；圆柱仍用 AABB 近似，无 CCD（见 `docs/spikes/004-physics.md`）
- ⚠️ **GPU 实例化的边界（P3-1）**：实例组**默认不投射阴影**；`set_instance_cast_shadows(name, true)` 可开启，每个可见级联/光源视图多一次 instanced draw，10 万级大组建议保持关闭或在 near cascade 限制；暂无逐实例贴图、非均匀实例缩放会让法线轻微偏斜、单组硬上限 500 000 实例；逐帧全量重算包围体是 O(n)，超大动态组应分组管理
- ⚠️ **BatchedMesh 的边界（P3-3）**：Rust 侧是**静态 CPU 合批**——每个批次共享一个对象材质/颜色，**不支持逐实例颜色/贴图/cutoff**；修改实例矩阵/可见性/注册几何会标脏，下一次 `render()`（或显式 `batch_build()`）把整批重新合并并上传（O(批大小)，不是 GPU 增量更新）；整批只有合并后的一个包围体做视锥剔除，没有逐实例裁剪；内部保留槽前缀 `__batch_mesh__/`，活批对象的 `set_object_mesh`/`clear_object_mesh` 与内部网格 `remove_mesh` 会被拒绝；`batch_add_geometry` 会快照源几何数据（内置 7 图元或已上传网格），之后删除源网格不影响重烘焙，但快照内存保留到批次/对象被移除；兼容层 `addGeometry` 接受图元名字符串或已上传网格名（不接受任意 BufferGeometry 属性），无 batch API 的引擎回退为隐藏代理并设置 `lastError`。海量同几何实例请继续使用 `InstancedMesh`（GPU 实例化），混合几何/中小批次用 `BatchedMesh`。
- ⚠️ **透明度边界**：透明对象默认按**对象包围体中心**到相机的距离排序；`set_transparent_triangle_sort(name, true)` 可进一步对**单个网格内部**按视空间三角形质心远→近排序（动态 EBO，≤20 000 三角；实例组、蒙皮/morph 网格与超预算网格回退到索引顺序，并计入 `state_stats` 的 `triangle_sort_skips`）。基础色纹理的 alpha 已参与混合，但未设置 cutoff 时分类是**对象级**——纹理中任意一个非 255 texel 会让整个对象进入透明通道；设置 `set_alpha_cutoff(name, >0)` 后改为**逐片元 alpha test/cutout**（低于阈值丢弃、幸存片元写深度，阴影/SSAO/DOF 深度 pass 也按同一阈值丢弃），对象回到不透明路径；实例组通过 backing object 的 `set_alpha_cutoff` 获得**组级 cutoff**，并可用 `set_instance_alpha_cutoff` 做**逐实例覆盖**（负值回退组级；整组不能同时混合 cutout 与 blend），阴影 pass 走 instanced cutout shadow；透明对象不写深度、不投射阴影、不参与 SSAO/DOF 深度；XR 专用 pass 已支持基础色纹理、alphaTest 与逐眼 back-to-front 透明排序，但仍跳过阴影/SSAO/Bloom/后处理/IBL/粒子；排序后仍可能出现互相穿插导致的局部错误，复杂场景建议拆小网格
- ⚠️ **LOD 与排序的边界（P3-5 / P3-7）**：LOD 只作用于普通对象（实例组仍是单网格），阈值按相机到**对象原点**的距离（不是包围球）；绘制排序只重排**不透明**物体，透明对象走独立的 back-to-front 混合 pass（见上一条）；`state_stats()` 报告上一帧的 `[程序, VAO, 纹理, draw, 三角形排序, 排序跳过]` 六项（游戏内 HUD 可忽略后两项）
- ⚠️ **GPU timer 与性能读数（P3-8）**：需要 GPU 进程且启用 `EXT_disjoint_timer_query_webgl2`，软件渲染/无头环境返回 `-1`（面板显示 n/a）；`engine.fps()` 是**瞬时**值（1000/上一帧间隔），单次卡顿就会掉——性能断言一律用帧间隔**中位数**（e2e 已按此约定）
- ⚠️ **HDR 文件解码边界（P3-11）**：Radiance 支持 flat RGBE 与新 RLE（拒绝 1991 年前旧 RLE）；EXR 仅单 part **scanline** 的 NONE/RLE/ZIPS/ZIP，通道 HALF/FLOAT/UINT（RGB 或 Y），拒绝 tiled/deep/multipart/PIZ/PXR24/B44/DWA 与子采样通道；尺寸上限 4096×2048。EXR 的 `lineOrder` 任意但块按 `y` 放置；解码结果第 0 行是文件顶部，接入环境时翻转
- ⚠️ **历史 demo**：多数为 UI 模拟或基础渲染，真实性状态见 `demo-manifest.json`（216 页 / 204 demo / 12 aux；`real` 85 个，含 Rust 原生 vs 历史 TS 双路径 PBR/阴影对比页 `examples/compare/pbr-shadows.html`、Rust 原生 PBR/阴影演示页 `examples/rust/pbr-shadows.html`、历史 TS 路径纹理绑定演示页 `examples/wasm/texture-pbr.html` 与 PBR/阴影像素验证页 `examples/wasm/pbr-shadows.html`，含物理、1k 场景、嵌套变换、图元、多光源、材质、阴影、CSM、SSAO、Bloom/DOF/Outline/Vignette、FXAA、10 万 GPU 粒子、三个旗舰 demo、移动端质量、纹理、glTF 直载/alphaMode/动画/蒙皮/morph/Draco/KTX2/meshopt/**PBR 五槽对齐**、运行时属性绑定、动作混合、100 蒙皮角色性能、角色控制器、关节/触发器、`.boxscene`（Node/PHP SDK 与贴图加载）、100k GPU 实例化、BatchedMesh 多几何合批、实例组阴影、透明三角形排序、Inspector 浮层、LoadingManager、Worker 预解码、PMREM/IBL 与 HDR 文件环境、WebGPU 三角/PBR/阴影/Bloom/10 万 compute 粒子、WebXR VR/AR、能力检测与回退、纹理 alpha 与 alpha cutout、玩法包移植、游戏/3D 示例，以及 16 个 three.js 兼容示例（含纹理 `map` 与 UV repeat/offset/rotation/center、**PBR 次级贴图 normal/roughness/metalness/ao/emissive/alphaMap 与 DoubleSide**、相机控制、动画混合、曲线/LOD/CSS2D 标注、BufferGeometry/Shape/Extrude/Lathe/Tube 几何体、Layers/renderOrder/EventDispatcher/渲染钩子、CanvasTexture/VideoTexture/LoadingManager/FileLoader/ImageLoader/TextureLoader、后处理链/环境 IBL）；PHP 样例 `basic`/`boxscene`/`showcase` 3 页为 `real`，`examples/php/index.html` 为 `aux`/`php-gallery`）
- ⚠️ **点光/聚光阴影的受控子集（P3-12）**：每帧最多 1 个点光（6 面立方体图集）+ 1 个聚光（单透视瓦片）投影；多个点光/聚光只给离相机最近的各一个生成阴影，其余仍正常受光但不投影。瓦片固定 512²（设备纹理上限更低时自动降到 256²/128²），聚光外锥角上限按 170° 投影裁切
- ⚠️ **CSM 的边界（P3-13）**：最多 4 级、每级 1024²（设备纹理上限更低时自动降到 512²/256²），默认覆盖相机前向 200 单位，可 `set_shadow_cascades` / `set_shadow_distance` 调整；级联分割后有 **10%（最小 0.5 单位）混合带**，用 `set_shadow_blend(false)` 可恢复硬切换对照；混合带内多一次 PCF 采样，带外无额外成本；超出最后一级或阴影距离的几何正常受光但不投影；实例组仍不投射阴影；级联尺寸用包围球、中心按纹素对齐，避免相机移动闪烁
- ⚠️ **SSAO 的边界（P3-14 / HDAO V1014 适配）**：AO 使用单采样深度预通道（主颜色通道仍可 MSAA），深度预通道只覆盖普通实例，**实例组暂不参与**；SSAO 法线由屏幕空间深度导数重建（无独立法线 G-buffer），在极薄几何/轮廓处可能略有偏差；HDAO 为 8 方向 × 4 步（32 样本，半分辨率）地平线深度差近似，不做显式法线/世界半球采样，天空返回 1.0；AO 结果经 **5×5 线性视深双边模糊**（替代 4×4 box blur），然后乘入最终线性颜色（包括直接光，属屏幕空间 AO 的标准近似）；`set_ao_mode(off|ssao|hdao)` 切换算法，关闭后保留缓冲/程序以便再次开启，`dispose()` 释放
- ⚠️ **显示滤镜的边界（2026-12-22）**：调色/3D LUT/色差/胶片颗粒在 post tone map 与 FXAA 之后的独立显示空间 filter pass 中执行（仅任一滤镜激活时加入帧图）；LUT `.cube` 仅接受 `LUT_3D_SIZE` 2–64、默认 `DOMAIN_MIN/MAX=0..1`、红最快序三浮点行，`LUT_1D_SIZE`/非默认域/尺寸不匹配/非有限值拒绝并写入 `lut_error`，超域值量化钳制；内置 17³ LUT 与五参调色预设为 BoxUniverse 自研结构适配；色差为 RGB 通道 UV 偏移，胶片颗粒为静态确定性 hash（无 TAA/时间抖动）；WebGL2 `sampler3D` 3D 纹理需设备支持（WebGL2 基线）；`dispose()` 释放 LUT/默认 3D 纹理、filter FBO/程序/VAO
- ⚠️ **后处理链的边界（P3-15）**：场景目标优先 **RGBA16F**（需 `EXT_color_buffer_float`），无浮点颜色时回退 **RGBA8**；HDR 高光会保留到 ACES/Reinhard 色调映射，**Bloom 的 half-res ping-pong 也优先 RGBA16F**（回退 RGBA8），阈值/模糊/合成保留超过 1 的能量；可用 `set_hdr_enabled(false)` / `set_bloom_hdr_enabled(false)` 强制 LDR 做对比；Bloom 为半分辨率 5-tap 分离高斯，不是多级 mip bloom；DOF 是共享深度上的 **5 tap CoC 近似**，不是物理散景；Outline 是深度不连续四邻域检测（无独立法线/对象 ID）；DOF/Outline 与 SSAO 共用同一张深度预通道（实例组不参与）；关闭效果保留缓冲，`dispose()` 释放
- ⚠️ **FXAA 的边界（P3-16）**：FXAA 3.11 是**最终显示空间单 pass**，需要全分辨率 LDR 中间目标；它不替代 MSAA（对比 demo 特意关闭 MSAA），与 MSAA 同开时通常先 MSAA 再 FXAA；对极细几何/亚像素细节可能过度模糊；不提供 SMAA 选项；首次开启才分配中间目标，关闭保留缓冲，`dispose()` 释放
- ⚠️ **GPU 粒子的边界（P3-17）**：需要 `EXT_color_buffer_float`（RGBA32F 渲染目标），不支持时 `enable_particles` 返回 0；状态在 **RGBA32F 双缓冲纹理**中（位置+寿命 / 速度+种子），400×⌈count/400⌉ 网格，默认 100k、上限 200k；无碰撞/无排序（加法混合），粒子不写深度、不参与阴影/SSAO/DOF 深度；RGBA8 回退目标会截断粒子颜色，RGBA16F 目标下可超过 1 并参与 tone mapping；CPU 只负责初始状态和参数上传，无逐帧回读
- ⚠️ **旗舰 demo 的边界（P3-18）**：G1 沿用现有 three.js 兼容 `m1-pbr-room`；G2 的“角色”是仓库自带的 980 顶点两骨骼风格化 rig（非写实人物），24 个独立蒙皮副本；G3 的 100k 方块是同一 `box` 图元的单组实例化，街道用逐实例 alpha=0 隐藏，**实例组不参与阴影/SSAO 深度**，只有地标塔/地面进入 CSM/SSAO；三个 demo 都以像素统计 + RAF 中位帧做验收，不依赖外部参考图
- ⚠️ **移动端质量的边界（P3-19）**：本机没有物理手机，验收使用 **390×844 CSS + DPR2 + `isMobile`/`hasTouch`** 的 Edge 移动上下文作为 30fps 代理；`mobile` 档在 546×1182 后备缓冲下实测 59.9fps。质量档位会覆盖用户已设置的 MSAA/CSM/SSAO/DOF/Bloom/FXAA/缩放；关闭的效果仍保留已分配的 GPU 缓冲（便于再开启），不会在切档时立即释放显存。自适应缩放按 RAF 帧间隔工作：20 个慢帧降 0.1、90 个快帧升 0.05，带冷却与滞回；>500ms 的切页恢复帧被忽略
- ⚠️ **渲染图的边界（P4-1）**：`RenderGraph` 目前只描述与校验，**不负责资源分配/复用/别名**，纹理与 FBO 仍由 WebGL2 适配器持有；World（阴影 + 深度预通道 + 几何 + 粒子）仍是**单个复合节点**，尚未拆成独立子 pass；图在每帧按开关重建（成本为几十个节点，未做跨帧缓存）；执行计划是确定性拓扑序，不做自动并行或异步 compute 调度
- ⚠️ **WebGPU 预览的边界（P4-2）**：`webgpu-pkg` 是**独立 wasm 包**（约 1.9 MB，未 wasm-opt，不计入核心 2.5 MiB 预算）；当前只验证 **instance/adapter/device/queue/surface + 清屏 + WGSL 三角**，尚未接入 BoxEngine 场景、材质、阴影、后处理或 WebGPU 粒子；浏览器需支持 `navigator.gpu` 且有可用 adapter，否则页面显示降级提示；WebGPU 仍是 preview，v1.0 验收基线是 WebGL2
- ⚠️ **WebGPU PBR 预览的边界（P4-3）**：场景是 1 个地面盒 + 3 个球，**单方向光 + 常量环境项**，无贴图/IBL/阴影/CSM/SSAO/Bloom，无 MSAA；材质参数按对象存于 256B 对齐的 uniform 动态偏移，未使用 storage buffer；法线用模型矩阵变换（假设无非均匀缩放），球面/盒体暂关闭背面剔除；PBR 为 GGX + Smith + Fresnel-Schlick + Reinhard/gamma 的标准预览实现；WebGPU 仍是 preview，未接入 BoxEngine 场景/材质资产
- ⚠️ **WebGPU 纹理/阴影的边界（P4-4）**：albedo 是 **256² 程序化**棋盘/网格，不是资产管线贴图（无 mip 链、无各向异性、无 KTX2/glTF 贴图）；阴影只有 **1 个方向光**、**1024² 正交深度图**、**3×3 PCF**，无 CSM/级联裁剪、无点光/聚光/软阴影；阴影贴图单独 bind group + 独立 `queue.submit`（WebGPU 禁止同一同步域内同时写/采样同一纹理）；仅地面与球体投射/接收，无透明阴影；仍为 preview，v1.0 基线是 WebGL2
- ⚠️ **WebGPU Bloom 的边界（P4-5）**：场景目标优先 **RGBA16F**（不支持时回退 RGBA8Unorm，HDR 高光会被截断）；Bloom 为**单级半分辨率**亮部提取 + **一次 9-tap 分离高斯**（水平 + 垂直，2.5× 纹素间距），不是多级 mip bloom；阈值/强度运行时可调（默认 0.6 / 1.0），无 DOF/SSAO/Outline/FXAA/CSM/MSAA；每个「写后读」阶段单独 `queue.submit`（WebGPU 同步域限制），每帧 6 次 submit；仍为 preview
- ⚠️ **WebGPU compute 粒子的边界（P4-6）**：固定 **10 万**粒子（`ceil(100000/64)=1563` workgroups），状态为两个 3.2 MB storage buffer 的 ping-pong；compute 与渲染分两次 `queue.submit`（渲染读取 compute 刚写的 buffer）；粒子**不写深度、不参与阴影/SSAO/DOF**，加法混合在密集区会趋向饱和；无排序/碰撞网格，地面仅用 `y=0.05` 平面反弹；初始云与重生用确定性 hash；仍为 preview，v1.0 基线是 WebGL2
- ⚠️ **双后端一致性的边界（P4-7）**：当前只对 **t=0 的三角**做逐像素对比（同一顶点/颜色/旋转/脉冲/背景），不是完整场景；WebGL2 与 WebGPU 的 PBR/阴影/Bloom/粒子实现不同，未做场景级 diff；判定为像素最大通道差 >8，抗锯齿边缘差异计入；门限 3%，实测 0.09%；WebGPU 仍为 preview
- ⚠️ **WebXR 的边界（P4-8）**：XR 路径是**专用 stereo pass**，只画 `scene` 实例/实例组与控制器 grip cube/前向 ray，**跳过阴影/CSM/SSAO/Bloom/后处理/IBL/粒子**（避免在共享 XR framebuffer 上分配额外离屏目标）；基础色纹理、`alphaTest`、透明混合与 GPU 实例组已接入：透明实例/组按**每眼相机距离**统一从远到近绘制（关深度写，绘制后恢复），cutout 对象保持不透明并在片元阶段丢弃低 alpha；实例组每次 instanced draw 提交全部实例，组级 cutoff 生效；**逐眼视锥剔除**在程序/VAO/draw 之前执行，屏外实例与组不产生 draw call；控制器仅支持 grip 姿态与 select（扳机）高亮，**无射线拾取/传送/手部追踪**；本机无真实头显，e2e 通过注入 `navigator.xr`/`XRWebGLLayer` shim 验证进入/退出、双眼 viewport、纹理透明面板每眼 1 次混合、6 实例组每眼 1 draw、屏外对象双眼各剔除 1 次与控制器（`framebuffer=null` 回退默认帧缓冲），**真机或 WebXR Emulator 手动验收仍需执行**；页面「诊断」按钮会复制模式/参考空间/framebuffer/viewport/控制器/输入源/帧数，步骤见 [XR 验收清单](docs/XR-ACCEPTANCE.md)
- ⚠️ **WebXR AR 的边界（P4-9）**：AR 复用 VR 的专用 pass（同样跳过阴影/后处理/IBL/粒子，但支持纹理/alphaTest/透明混合），额外绘制 **1 个 hit-test reticle（圆环 + 中心点）**；只使用首个 `XRHitTestResult` 的 pose，不做平面分类（floor/wall）、**无锚点持久化（`XRAnchor`）**、无遮挡/深度估计、无光照估计；放置只按 hit pose 的平移 + 偏航旋转整组 diorama（不做任意姿态/缩放）；`xrRenderAr` 的透明清屏只影响合成器 alpha 通道，与场景内部的透明混合互不影响；e2e 使用注入的 `immersive-ar`/`XRHitTestSource` shim（单眼、`framebuffer=null`、hit 丢失/重获、select 放置），**真机（Android Chrome / Quest 透视）或 WebXR Emulator 手动验收仍待执行**；「诊断」按钮会输出来源/hit-test/viewport/放置坐标，步骤见 [XR 验收清单](docs/XR-ACCEPTANCE.md)
- ⚠️ **能力检测/回退的边界（P4-10）**：`RenderPlan` 是**建议值**，渲染器仍在使用点再次钳制（MSAA、阴影瓦片、纹理尺寸），两层都保留是为了让直接调用 API 的路径也安全；各向异性已应用到 **mipmapped 纹理**（`texture_anisotropy()` 可读取实际值），但仅限基础色纹理，非 mipmap/其他纹理类型不启用；WebGPU 与 WebXR 的能力由 JS 探测（`navigator.gpu` / `isSessionSupported`），不是 Rust 报告的一部分；e2e 只覆盖 Chromium headless（实测 16384² / RGBA16F / 1024² 阴影 / 8× 各向异性，GPU timer 不可用），**移动 GPU 与 iOS Safari 的扩展组合仍需真机抽验**；context restore 会重新读取扩展并重传纹理，但驱动临时撤销扩展的场景未覆盖
- ❌ **WebGPU XR（P4-11）未实现**：v1.0 的 XR 仅交付 Rust WebGL2（P4-8/P4-9）。WebGPU XR 需要 `XRGPUBinding`/`XRProjectionLayer` 与逐眼 `GPUTexture`，而 JS `GPUTexture` ↔ Rust `wgpu::Texture` 尚无稳定零拷贝导入；原生 WebGPU 还存在 `XRGPUBinding` 未普遍可用、`getPreferredColorFormat()` 与 canvas 格式不一致等风险。预研结论与原型范围见 `docs/spikes/005-webgpu-xr.md`，**不进入默认构建，也不计入能力矩阵 `real`**

## 快速开始

### 构建

前置：Rust（含 `wasm32-unknown-unknown`）、`wasm-pack`、Node.js ≥18。

```powershell
# Windows（不删除已有产物；显式清理请用 clean.bat）
build.bat

# 只跑检查与测试
build.bat --skip-wasm
```

`build.bat` 依次执行：`cargo check` → `wasm-pack build`（核心包 + P4-2 WebGPU
preview 包）→ 核心包 `wasm-opt -Oz` 二次压缩（节省约 22 KB）→
`tools/sync-pkg.mjs`（把根 `pkg/` 镜像到 `js/pkg/`，使 npm 的 `./wasm`
导出可用）→ `tsc` + 浏览器 bundle → 测试。

手动分步：

```powershell
cargo check --workspace
cargo test  --workspace

Push-Location crates\boxengine-wasm
wasm-pack build --target web --out-dir ..\..\pkg --release
Pop-Location
node tools\optimize-wasm.mjs pkg\boxengine_wasm_bg.wasm
node tools\sync-pkg.mjs

npm --prefix js install
npm --prefix js run build:js      # tsc + 浏览器 bundle
npm --prefix js run build:webgpu  # P4-2：独立 wgpu wasm 包 → webgpu-pkg/（preview）
npm --prefix js test              # Vitest 单元测试
npm --prefix js run test:e2e      # Playwright 像素级验证（需先 npx playwright install chromium）
```

### 文档站（P5-1）

```powershell
npm --prefix js run build:docs     # 生成 dist-docs/
npm --prefix js run verify:docs    # 校验页面/本地链接/矩阵/demo/API 行数
node tools/serve.mjs               # 从仓库根启动，打开 /dist-docs/index.html
```

站点把 `docs/**/*.md`、README 与 CHANGELOG 渲染为 HTML，并自动生成能力矩阵、
demo 清单与 API surface 三个可搜索页面；内部 Markdown 链接改写到生成页面，
其余文件链接回退到 GitHub。

### 命令行（P5-5）

构建 JS 后可用打包入口 `js/bin/boxengine.mjs`（发布后为 `npx boxengine`）：

```powershell
node js/bin/boxengine.mjs create my-game
cd my-game
npm install
npm run dev        # boxengine serve .（默认 http://127.0.0.1:4173）
npm run validate   # boxengine validate scene.boxscene（非法场景退出码 2）
```

`create` 默认生成 `package.json` / `index.html` / `main.js` / `scene.boxscene` /
`README.md` 的 `.boxscene` 起步项目；`--template game` 生成可玩收集玩法（compat + 游戏运行时 +
HUD + 暂停/重开 + 最佳分持久化），`--template showcase` 生成 PBR/阴影/ACES/OrbitControls/
`InstancedMesh` 3D 展示页（后两者为 4 文件且不含 `scene.boxscene`）；未知模板名退出码 1。
场景模板通过引擎同一 `.boxscene` 校验器；`--force` 覆盖非空目录中的起步文件。
`serve --port 0` 可选择空闲端口，`validate --json` 输出结构化结果。

迁移现有 three.js 项目（默认 dry-run）：

```powershell
node js/bin/boxengine.mjs migrate ../my-three-app           # 只报告，不改文件
node js/bin/boxengine.mjs migrate ../my-three-app --write   # 应用改写
node js/bin/boxengine.mjs migrate ../my-three-app --strict  # 仍有告警时退出码 2
```

`migrate` 改写 `three` 根导入与 `OrbitControls`，同步处理 side-effect /
动态 import；`GLTFLoader`、未知符号与默认导入会逐条报告并保持原样。

截图与基准（需要可选依赖 Playwright；缺失时命令会提示安装）：

```powershell
node js/bin/boxengine.mjs screenshot examples/rust/triangle.html --out shot.png
node js/bin/boxengine.mjs bench examples/rust/triangle.html --frames 120 --json
```

`bench` 输出 median/p95/min/max/fps；页面暴露 `window.__boxengine` 时还会附带
draws/culled/instances/programs/textures 与同步 draw 耗时。

### React（P5-3）

```tsx
import { BoxEngineCanvas } from '@boxuniverse/boxengine/react';

export function Hero() {
  return (
    <BoxEngineCanvas
      style={{ width: '100%', height: '100%' }}
      setup={(engine) => {
        engine.create_mesh('cube', 'box');
        engine.set_color('cube', 0.4, 0.7, 1, 1);
        engine.create_light('sun', 'directional');
        engine.set_rotation('sun', -0.7, 0.6, 0);
      }}
      onError={(error) => console.error(error)}
    />
  );
}
```

组件负责 canvas、引擎初始化/`dispose()`、`ResizeObserver` 与 rAF 循环；
`autoResize`、`pixelRatio`、`renderLoop` 可关闭，`ref` 暴露 `{ engine, canvas }`。
React 是可选 peer dependency，服务端渲染不会加载 wasm。

### Vue（P5-4）

```vue
<script setup lang="ts">
import { BoxEngineCanvas } from '@boxuniverse/boxengine/vue';

function setup(engine) {
  engine.create_mesh('cube', 'box');
  engine.set_color('cube', 0.4, 0.7, 1, 1);
}
</script>

<template>
  <BoxEngineCanvas style="width: 100%; height: 100%" :setup="setup" />
</template>
```

Vue 组件与 React 版本共享 `EngineHost` 生命周期；模板 ref 暴露
`{ engine, canvas }`，`autoResize` / `pixelRatio` / `renderLoop` 可关闭。
Vue 同样是可选 peer dependency。

### 让 AI 认识引擎（MCP）

```powershell
cargo build -p boxengine-mcp --release
node tools/mcp-smoke.mjs --exe target/release/boxengine-mcp.exe
```

`boxengine-mcp` 是只读的 stdio MCP 服务器：能力状态、证据路径、API 签名与调用点、demo 徽章、
已知边界、`.boxscene` 校验、BoxUniverse 移植对照，全部以仓库里的**测试证据**为准。工作区已注册
（`.zcode/config.json`，会话启动自动连接）；用法、工具清单与排障见 [docs/MCP.md](docs/MCP.md)。
用户级舰队注册（`~/.zcode/cli/config.json` 的 `mcp.servers`）请自行添加，片段在 docs/MCP.md。

### 运行冒烟 demo

```powershell
node tools/serve.mjs
# 打开 http://localhost:4173/gallery.html 浏览全部 demo、筛选真实性徽章
# 打开 http://localhost:4173/examples/rust/triangle.html
#       http://localhost:4173/examples/rust/lit-cube.html
#       http://localhost:4173/examples/rust/textured-cube.html
```

三个页面都由 **Rust/WASM 直接驱动 WebGL2**，JavaScript 侧不持有任何 GL 上下文。

### 用 WASM API

```html
<script type="module">
  import init, { BoxEngineWasm } from './pkg/boxengine_wasm.js';

  const engine = new BoxEngineWasm('stage');
  await init();
  engine.initialize();
  engine.set_demo('lit-cube');          // 'triangle' | 'lit-cube' | 'textured-cube'

  function frame(now) {
    engine.render(now);                 // Rust 内部完成更新与绘制
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
</script>
```

### HDR 环境与 IBL（P3-10 / P3-11）

```js
// 程序化 HDR equirect → PMREM cubemap（GGX 6 级）+ irradiance + BRDF LUT
engine.set_environment_preset('studio', 512, 256); // studio | sunset | night
engine.set_environment_intensity(1.2);             // 运行时标量，无需重烘焙
engine.set_environment_background(true);           // 天空全屏三角形，仅 +1 draw
// engine.set_environment_pixels(w, h, rgbaF32);    // 自定义 equirect

// 文件字节 → Rust 解码 RGBE / EXR → 同一 PMREM 管线（行序自动翻转）
const bytes = new Uint8Array(await (await fetch('/assets/studio.hdr')).arrayBuffer());
engine.load_environment_image(bytes, 'studio.hdr');
engine.environment_error();                        // 失败原因；成功为空串
// engine.clear_environment();                      // 释放 4 纹理 / 1 程序 / 1 VAO
```

### BatchedMesh 多几何合批（P3-3）

```js
// WASM：每个批次共享材质/颜色，1 个批次 = 1 次 draw call
engine.create_batched_mesh('props', 128);
const box = engine.batch_add_geometry('props', 'box');       // 内置图元名或 upload_mesh 名称
const sphere = engine.batch_add_geometry('props', 'sphere');
engine.batch_add_instance('props', box, modelMatrix);         // Float32Array(16)，列主序
engine.batch_add_instance('props', sphere, otherMatrix);
engine.batch_set_instance_visible('props', 0, false);          // 隐藏实例在重烘焙时省略
engine.render(now);                                           // 标脏后自动重烘焙并上传

// 兼容层（three.js 风格）：桥接增量同步几何/实例，静态帧零调用
const batch = new BatchedMesh(material, 128);
batch.addGeometry('box');
const id = batch.addInstance(0, modelMatrix);                 // Matrix4
batch.setVisibleAt(id, true);
scene.add(batch);
```

## 项目结构

```
BoxUniverse-RustWASM/
├── crates/                     # Rust 工作区
│   ├── boxengine-wasm/         # ★ WASM 绑定 + Rust WebGL2 渲染器 + 批量边界
│   │   └── src/webgl2.rs       #   GL 上下文、shader、VAO、绘制（JS 不参与）
│   │   └── src/boundary.rs     #   批量变换提交 + 脏标记场景图
│   │   └── src/instanced.rs    #   GPU 实例化簿记（矩阵/颜色/包围体，P3-1）
│   │   └── src/batched.rs      #   BatchedMesh 静态合批（多几何 CPU 合并，P3-3）
│   │   └── src/lod.rs          #   距离 LOD 阶梯（P3-5）
│   │   └── src/environment.rs  #   程序化 HDR 环境 + half-float（P3-10）
│   │   └── src/environment_gpu.rs # PMREM / irradiance / BRDF 烘焙（P3-10）
│   ├── boxengine-physics/      # 自研物理（受控子集，见 Spike 4）
│   ├── boxengine-core/         # 引擎生命周期、日志、性能
│   ├── boxengine-render/       # 渲染抽象层（骨架，未接入渲染路径）
│   ├── boxengine-{scene,mesh,material,camera,light}/
│   ├── boxengine-{animation,particle,audio}/
│   ├── boxengine-loader/       # glTF 2.0 + Draco/KTX2/meshopt + RGBE/EXR（P2-A/P3-11）
│   ├── boxengine-format/       # ★ .boxscene v1 类型 + Rust/TS 双端校验（P2-D1）
│   └── …
├── js/                         # TypeScript façade + SDK + 测试
│   ├── src/                    # three.js 风格 API（渲染器为 legacy）
│   │   ├── format/boxscene.ts  #   .boxscene 校验器（与 Rust 同码）
│   │   ├── game/               #   游戏运行时（GameLoop/ActionInput/角色/相机/存档/会话，零 GL）
│   │   ├── sdk/                #   Node SDK：SceneBuilder + renderPage
│   │   └── node/               #   Node 入口：资产安全（路径/大小/超时）
│   ├── tests/                  # Vitest 单元测试
│   ├── e2e/                    # Playwright 像素级验证
│   └── dist/                   # tsc 输出 + boxengine-bundle.js
├── php/                        # ★ PHP SDK（Composer 包 + 免 vendor 自动加载）
│   ├── src/                    #   SceneBuilder / Engine / AssetLoader
│   ├── examples/               #   basic / boxscene / showcase / gallery / router
│   ├── tests/run.php           #   29 项（无 PHPUnit 依赖）
│   └── README.md               #   用法、样例与安全策略
├── examples/
│   ├── rust/                   # ★ P0 Rust 渲染冒烟 demo + .boxscene
│   ├── games/                  #   游戏运行时（collect-quest）+ PBR/实例化展示（showcase-3d）
│   ├── compat/                 #   three.js 兼容层示例（含 controls / animation / curves-lod-labels / shapes / layers-events / texture-loader / pbr-maps / post-environment）
│   ├── php/                    #   PHP SDK 生成页面（basic/boxscene/showcase + 画廊）
│   ├── wasm/ standalone/ …     #   历史 demo（真实性状态见清单）
├── testdata/boxscene/          # Rust/TS 共享校验夹具（41 条）
├── tools/                      # 清单/徽章/能力矩阵/夹具/静态服务器脚本
├── docs/
│   ├── BOXSCENE.md             # ★ .boxscene 规范 + 校验码 + 安全策略
│   ├── GAME-RUNTIME.md         # ★ 游戏运行时模块、compat 扩展与 CLI 模板说明
│   ├── COMPAT.md               # ★ compat 数学、相机控制、动画、曲线、LOD、CSS2D、几何体、场景图层、加载器、PBR 次级贴图与后处理/环境 API/边界
│   ├── CAPABILITIES.md         # ★ P4-10 能力检测/回退策略与 API
│   ├── XR-ACCEPTANCE.md        # ★ VR/AR 真机验收清单与诊断
│   ├── plan/  analysis/        # 路线图与差距分析
│   ├── adr/                    # 架构决策记录
│   └── spikes/                 # P0 Spike 报告
├── gallery.html                # 全部 demo 的来源/徽章/筛选画廊
├── demo-manifest.json          # 212 个页面的真实性清单
├── capability-matrix.json      # 由测试证据推导的能力状态（168 项）
├── api-surface.json            # 五个 API 面的符号（wasm / gameplay / js / node / php）
├── build.bat / clean.bat       # 构建与显式清理
└── Cargo.toml                  # Rust 工作区配置
```

## 测试

```powershell
cargo test --workspace              # Rust 单元 + 集成 + doctest
npm --prefix js test                # Vitest
npm --prefix js run test:e2e        # Playwright（真实浏览器 + 像素回读）
npm --prefix js run verify:packages  # npm tarball 真实安装 + 原生 ESM 入口 + PHP/Composer
node tools/verify-demos.mjs         # 清单覆盖校验
node tools/verify-capability-matrix.mjs
```

浏览器矩阵冒烟（可选 Firefox/WebKit；默认 Edge）：

```powershell
cd js
$env:PW_BROWSER='firefox'; npx playwright test e2e/browser-matrix.spec.ts
$env:PW_BROWSER='webkit';  npx playwright test e2e/browser-matrix.spec.ts
```

物理门槛（G2-P）现已作为正式测试运行，可用 release 查看真实性能：

```powershell
cargo test --release -p boxengine-physics --test test_box_stack -- --nocapture
```

## 真实性徽章

`examples/` 下的历史页面**不会被手工修改**。构建时由脚本注入徽章：

```powershell
node tools/build-demos.mjs    # 输出到 dist-demos/，每个页面带状态徽章
```

徽章状态：`Real` / `Partial` / `Canvas2D` / `Broken (P0)` / `UI Mock` / `Legacy`。

## 浏览器支持

- WebGL2：Chrome 56+、Firefox 51+、Safari 15+、Edge 79+
- WebGPU：preview（Chrome/Edge 113+，`navigator.gpu` + 可用 adapter；核心验收仍是 WebGL2）
- WebXR：VR 需支持 `immersive-vr` 的浏览器/头显（Quest、Android Chrome、WebXR Emulator）；AR 需支持 `immersive-ar` + `hit-test`（Android Chrome ARCore、Quest 透视）；无支持时自动回退桌面预览

## 许可

Apache-2.0
