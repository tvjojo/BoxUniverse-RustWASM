# Changelog

All notable changes to BoxUniverse-RustWASM will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

> **真实性说明**：`0.1.0` 的条目是按当时文档宣称记录的，事后审计（2026-12-01）
> 发现其中大量能力并不存在或从未接入渲染路径。从 `0.2.0-p0` 起，
> **只有被自动化测试覆盖的能力才会写入本文件**。逐项差距见
> [docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md](docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)。

## [Unreleased] - 2026-12-18

玩法包（从 BoxUniverse 移植的纯 Rust 游戏能力）、引擎自己的 MCP 服务器，以及后续追加的游戏运行时、compat 扩展、快速起步模板与 3D 示例。

### Added

#### glTF 数据/槽位对齐 + compat PBR 次级材质贴图（2026-12-22）
- **glTF 数据与插槽对齐**（`crates/boxengine-loader/src/gltf.rs` / `gltf_scene.rs` / `object_store.rs` / `webgl2.rs` / `boxengine-shader`）：
  - `GltfTextureInfo` 保存 `index` / `texCoord` / `offset` / `rotation` / `scale`（`KHR_texture_transform`），材质补齐 5 个贴图槽 ref + `normalTexture.scale` / `occlusionTexture.strength`；每个 glTF texture 独立渲染槽，保留独立 min/mag 采样器。
  - 顶点扩展布局 stride 20：`POSITION(0)/NORMAL(1)/UV0(2)/COLOR_0(3)/TANGENT(10)/UV1(11)`；`JOINTS_1/WEIGHTS_1` 合并为每顶点最强 4 影响；`TRIANGLE_STRIP/FAN` 转三角列表，线/点跳过。
  - 多 primitive 各生成独立对象（首个沿用节点名，其余 `${name}_prim_${i}` 子对象），独立 mesh/material/skin/morph binding 并复制多 primitive morph 权重轨道；节点 mesh+light 生成 `_light` 子对象。
  - 新夹具 `crates/boxengine-loader/tests/fixtures/gltf/pbr-slots.gltf` + 新示例 `examples/rust/gltf-pbr-slots.html`。
- **引擎材质贴图 API**（`crates/boxengine-wasm/src/{object_store,webgl2,lib}.rs`）：
  - `MaterialMapSlots` 新增 `roughness`/`metalness`/`alpha` 槽与 7 项 per-map `uv_sets`/`uv_transforms`（shader 8 行 `u_map_uv_a/b`），`normal_scale` 改为 `[f32; 2]`。
  - 新 WASM 导出：`set_material_map`、`clear_material_map`、`set_material_map_transform`、`set_material_normal_scale`、`set_material_occlusion_strength`、`set_material_double_sided`、`material_double_sided`、`material_maps`。
  - `scene_fs.wgsl` / `build.rs`：Standard+textured 变体增加独立 roughness(G)/metalness(B)/alpha(G) 采样、vec2 `u_normal_scale`、`u_extra_map_flags`；贴图单元 7–10 与 11/14/15（共 16 个 fragment texture unit 内）。
- **compat 材质扩展**（`js/src/compat/{materials,bridge,renderer,index}.ts`）：
  - `Material` 新增 `normalMap`/`normalScale`、`roughnessMap`、`metalnessMap`、`aoMap`/`aoMapIntensity`、`emissiveMap`/`emissive`/`emissiveIntensity`、`alphaMap`；导出 `FrontSide`/`BackSide`/`DoubleSide`（`DoubleSide` 关闭背面剔除，`BackSide` 按 `FrontSide` 近似）。
  - 桥接共享纹理上传、逐贴图 `repeat/offset/rotation/center` 变换（center 折算进 offset）、`releaseUnusedTextures()` 统计全部次级槽位；`WebGLRenderer.render()` 对全部贴图调用 `update()`。
  - 新示例 `examples/compat/pbr-maps.html`。
- **测试与真相**：Rust 新增 glTF loader/wasm/object_store/shader pipeline 5 项（**898→903**）；Vitest 新增 compat PBR maps 1 项（`compat.test.ts` 69 项；总 **507**，含架构测试 157 项）；Playwright 新增 compat PBR maps 与 glTF PBR slots 2 项（**137→139**）；能力矩阵 **160→162 项（157→159 real）**，新增 `compat.pbr-maps`、`gltf.material-slots` 并扩充 `compat.materials`/`compat.textures`/`render.textures`；demo 清单 **212 页 / 199 demo / 13 aux / 81 real**（新增 2 页）；API surface wasm **380 members + 1** / js **373 exports**；文档站 **32 页 / 897 本地链接 / 162 能力 / 212 demo / 1078 API 行**；核心 WASM **2412 KB（2,470,378 bytes）**，预算余量约 148 KB。
- **文档**：更新 `docs/COMPAT.md`（新增 §9.3 次级贴图槽与边界、§11 示例/证据、§12 能力 id）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`、`docs/plan/2027-ENGINE-PRODUCT-PLAN.md`。

#### AO 高级算法（HDAO）+ 显示滤镜（调色/LUT/色差/胶片颗粒）（2026-12-22）
- **AO 算法切换与双边降噪**（借鉴 BoxUniverse V1014/V966）：
  - `crates/boxengine-wasm/src/webgl2.rs`：新增 `AoMode`（`Off`/`Ssao`/`Hdao`）与 `set_ao_mode`/`ao_mode`（`set_ssao_enabled` 兼容语义保留，关闭保留上次算法）；`SsaoResources` 增加 HDAO program，与 SSAO 共用深度预通道/AO 缓冲/绑定布局；`renderer_info()` 计入 SSAO/HDAO/blur 3 个 program；resize/context restore/dispose 重建与释放。
  - `crates/boxengine-shader/src/wgsl/hdao_fs.wgsl`：8 方向 × 4 步（32 样本）地平线深度差 AO，深度一阶梯度预测局部平面，天空返回 1.0。
  - `crates/boxengine-shader/src/wgsl/ssao_blur_fs.wgsl`：5×5 空间高斯 × 线性视深双边模糊（`u_depth`/`u_depth_range`，替换原 4×4 box blur）。
- **显示空间滤镜 pass**（借鉴 BoxUniverse V601/V739/V766 结构）：
  - `crates/boxengine-wasm/src/lut.rs`：Adobe `.cube` 3D LUT 解析（`LUT_3D_SIZE` 2–64、默认 0..1 `DOMAIN_MIN/MAX`、红最快序三浮点行、超域钳制、`LUT_1D_SIZE`/非默认域/NaN 拒绝）。
  - `crates/boxengine-wasm/src/grading.rs`：五参调色预设 `dawn`/`noon`/`dusk`/`night`/`dungeon`/`flashback` 与 8 个内置 17³ LUT 预设（`day`/`dusk`/`night`/`map_verdant`/`map_arid`/`indoor_warm`/`low_hp`/`boss_cold`）。
  - `crates/boxengine-shader/src/wgsl/filter_fs.wgsl` + `boxengine-shader` dispatch：色差（RGB 通道 UV 偏移）→ 五参调色（温度/色调/对比/饱和/亮度）→ 3D LUT（`sampler3D`，半纹素校正）→ 确定性胶片颗粒。
  - `crates/boxengine-wasm/src/webgl2.rs`：3D LUT RGBA8 纹理上传/清除/context 恢复、默认 1×1×1 LUT 纹理、`FilterResources` 全分辨率 LDR 目标与独立 FrameGraph `PASS_FILTER`（仅任一滤镜激活时调度，post/FXAA 无滤镜时保持原输出路径）；`dispose()` 释放全部新资源。
  - WASM 导出：`set_ao_mode`/`ao_mode`、`set_color_grading`/`set_color_grading_enabled`/`color_grading_enabled`/`color_grading_info`/`set_color_grading_preset`/`color_grading_presets`、`set_lut_rgba8`/`set_lut_cube`/`set_lut_preset`/`clear_lut`/`set_lut_intensity`/`lut_intensity`/`lut_active`/`lut_error`/`lut_presets`、`set_chromatic_aberration`/`chromatic_aberration`、`set_film_grain`/`film_grain`。
- **compat 扩展**（`js/src/compat/renderer.ts`）：
  - `postProcessing.ssao.mode`（`'ssao'`/`'hdao'`，设置 mode 同时开启 AO）、`colorGrading`（enabled/五参/`preset`）、`lut`（active/intensity/error/presets/`preset`/`loadCube`/`loadRgba8`/`clear`）、`chromaticAberration`、`filmGrain`；缺 API 本地回退。
- **体积优化**：`scene_fs` 的 emissive 改为运行时 `u_emissive` 门控，嵌入场景源变体 16→8（`scene_fragment_source` API 不变，ProgramKey 仍保留 emissive 位），核心 WASM **2484 KB → 2406 KB（2,463,894 bytes）**，2.5 MiB 预算余量约 154 KB。
- **测试与真相**：Rust 新增 `lut` 3 项 + `grading` 3 项（**892→898**）；`boxengine-shader` pipeline 更新 blur/HDAO/filter 断言；Vitest 新增 compat AO/滤镜 1 项（**501→502**）；Playwright e2e 新增 HDAO/滤镜像素 1 项（**136→137**）；能力矩阵 **158→160 项（155→157 real）**，新增 `compat.filters-lut`、`compat.ao-hdao`；demo 清单 **210 页**不变；API surface wasm 372 members+1 / jsExports 370；文档站 **32 页 / 890 本地链接 / 160 能力 / 210 demo / 1067 API 行**。
- **文档**：更新 `docs/COMPAT.md`（§10 扩展 + 边界）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`、`docs/plan/2027-ENGINE-PRODUCT-PLAN.md`。

#### compat 后处理链与环境/IBL 扩展（2026-12-22）

- **`renderer.postProcessing`**（`js/src/compat/renderer.ts`）：
  - 新增 `PostProcessingFacade`：`hdr`、`bloom`（`enabled`/`intensity`/`threshold`/`hdr`）、
    `ssao`（`enabled`/`strength`/`radius`）、`dof`（`enabled`/`focus`/`range`/`maxBlur`）、
    `outline`（`enabled`/`strength`/`threshold`）、`vignette`（`enabled`/`strength`）、
    `fxaa`（`enabled`），逐项转发到现有 Rust 引擎方法/`getter`；构造时读取引擎初始状态，
    setter 保存引擎返回的实际钳制值；引擎缺方法时回退本地状态不抛错。
- **`renderer.environment`**（`js/src/compat/renderer.ts`）：
  - 新增 `EnvironmentFacade`：`supported`/`active`/`enabled`/`intensity`/`background`、
    `loadPreset('studio'|'sunset'|'night', width?, height?)`、`loadImage(bytes, filename)`
    （`.hdr`/`.exr`，支持 `Uint8Array`/`ArrayBuffer`）、`clear()`、`info`（12 元
    `environment_info()`）与 `error`；加载/清除后同步引擎状态与错误。
- **新示例与 e2e**：
  - `examples/compat/post-environment.html`：PBR 金属球/方块/前后景球体场景，键盘 `1–6` 切换
    Bloom/SSAO/DOF/Outline/Vignette/FXAA、`7` 轮换环境预设、`0` 清除环境；`window.__compat`
    暴露 `renderer`/`post`/`environment`/`resetPost`/`setPaused`/`renderFrame`。
  - 新 e2e `js/e2e/compat-post-environment.spec.ts`（**2 项**）：后处理逐项开关均改变真实像素
    （基线亮像素 ~1,095 → Bloom ~2,325；DOF 均值 0.1028→0.1116；Outline 均值 0.1014；Vignette
    角落 0.155→0.030；FXAA/SSAO/HDR 哈希变化；`resetPost()` 完全恢复基线；`bloom.intensity=99`
    读回 4）；环境中 metal 球场景 0.1027→studio 0.5958 / sunset 0.4213 / IBL 关 0.3879 /
    关天空 0.1327，`environment_info` 12 元组含 background=1、intensity×1000=2000，未知预设与
    损坏 HDR 返回 false 并报错且保留旧环境，`clear()` 后 active=false 且均值回到 0.0992
    （与基线差 <0.01），`intensity=99` 钳制读回 32；零 `console.error`。
- **测试与真值**：Vitest **496 → 501**（26 文件：新增 `compat-post-environment.test.ts` 3 项；
  架构测试随新 compat 页面 151 → 153）；Playwright e2e **134 → 136**；PHP **29**、Rust **892**
  不变；核心 WASM **2484 KB** 不变（复用现有引擎后处理/环境 API）。能力矩阵 **156 → 158 项
  （153 → 155 real）**，新增 `compat.post-processing`、`compat.environment-ibl`；demo 清单
  **209 → 210 页 / 196 → 197 demo / 13 aux / 78 → 79 real**；API surface `jsExports 362 → 370`；
  文档站 **32 页 / 885 → 888 本地链接 / 1038 → 1046 API 行**。
- **文档**：更新 `docs/COMPAT.md`（新增 §10 后处理链与环境、§11/§12 重排）、`js/README.md`、
  `README.md`、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`、
  `docs/plan/2027-ENGINE-PRODUCT-PLAN.md`、`tools/build-capability-matrix.mjs` 与
  `tools/demo-manifest-lib.mjs`。

#### compat 动态纹理与加载器（2026-12-22）

- **动态纹理**（`js/src/compat/textures.ts` / `renderer.ts`）：
  - 新增 `CanvasTexture(canvas)`：继承 `Texture`，`isCanvasTexture`、构造时 `needsUpdate=true`；
    画布重绘后设置 `needsUpdate=true` 在下一帧重传同一引擎槽位。
  - 新增 `VideoTexture(video, options?)`：`isVideoTexture`、默认 `LinearFilter`/无 mipmap，
    `update()` 仅在 `readyState >= HAVE_CURRENT_DATA` 且 `currentTime` 前进（或无 `currentTime`）
    时递增 `needsUpdate`；`WebGLRenderer.render()` 在桥接同步前对可见且相机图层匹配的
    `Mesh.material.map` 调用 `update()`。`Texture` 基类新增空实现 `update()`。
- **加载器与加载管理**（`js/src/compat/loaders.ts`）：
  - 新增 `LoadingManager`（`onStart`/`onProgress`/`onLoad`/`onError`、`itemsTotal`/`itemsLoaded`/
    `isLoading`、`setURLModifier`/`resolveURL`、`addHandler`/`getHandler`/`removeHandler`）与
    `DefaultLoadingManager` 单例。
  - 新增 `Cache`（`enabled` 默认 `false`，`files`、`add`/`get`/`remove`/`clear`）。
  - 新增抽象 `Loader`（继承 `EventDispatcher`：`manager`/`path`/`resourcePath`/`requestHeader`/
    `crossOrigin`/`withCredentials`、`loadAsync` 与链式 setter）。
  - 新增 `FileLoader`：`arraybuffer`/`text`/`json`/`blob` 响应类型、URL 解析与 `fetchImpl`
    注入、请求头/credentials、流式读取进度事件、`Cache`、`onError`/`error` 事件与 manager 回调。
  - 新增 `ImageLoader`：`<img>` 加载、`Cache`、`crossOrigin`、manager 回调与 `load`/`error` 事件。
  - `TextureLoader` 改为继承 `Loader`：支持 `LoadingManager`、`path`/URL 改写、`loadAsync`、
    `load`/`error` 事件与 manager 计数，保留实例缓存/`getCached`/`isCached`/`dispose()`。
- **新示例与 e2e**：
  - `examples/compat/texture-loader.html`：左侧动态 `CanvasTexture`（图案 A/B 切换 + 运行时移动
    白条），中间 `TextureLoader` 与右侧 `ImageLoader` 通过 `LoadingManager` 加载棋盘 PNG data URL，
    `FileLoader` 加载 `./assets/loader-sample.json`；`window.__compat` 暴露网格/纹理/manager/统计/
    `setPattern`/`renderFrame`。
  - 新 e2e `js/e2e/compat-texture-loaders.spec.ts`（**2 项**）：CanvasTexture 切换 A/B/A 时
    version 递增、引擎纹理 revision 每次上传递增、帧哈希 A→B 变化且回到 A 复现
    （2381380450 / 3522584583 / 2381380450）；A 暖色 7,532 px / B 蓝色 7,506 px；3 张贴图绑定
    3 个不同槽位；LoadingManager 3/3 项、`loads=1`、`startCalls=1`、进度 3 次、错误 0；
    FileLoader JSON 为 `{name:"compat-loader", size:3, tags:["file","json"]}`；ImageLoader 64×64；
    `texture_count()===3` 且隐藏三个贴图网格哈希均变化；零 `console.error`。
- **测试与真值**：Vitest **485 → 496**（25 文件：新增 `compat-loaders.test.ts` 9 项；架构测试
  随新 compat 页面 149 → 151）；Playwright e2e **132 → 134**；PHP **29**、Rust **892** 不变；
  核心 WASM **2484 KB** 不变（纯 JS 纹理/加载器）。能力矩阵 **153 → 156 项（150 → 153 real）**，
  新增 `compat.canvas-video-textures`、`compat.loading-manager-loader`、`compat.image-texture-loader`；
  demo 清单 **208 → 209 页 / 195 → 196 demo / 13 aux / 77 → 78 real**；API surface
  `jsExports 351 → 362`；文档站 **32 页 / 881 → 885 本地链接 / 1027 → 1038 API 行**。
- **文档**：更新 `docs/COMPAT.md`（新增 §9 动态纹理与加载器、§10/§11 重排）、`js/README.md`、
  `README.md`、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`、
  `docs/plan/2027-ENGINE-PRODUCT-PLAN.md`、`tools/build-capability-matrix.mjs` 与
  `tools/demo-manifest-lib.mjs`。

#### compat 场景图补全：图层、排序键、事件与渲染钩子（2026-12-22）

- **`Layers` 与 `renderOrder`**（`js/src/compat/layers.ts` / `bridge.ts` / `Raycaster.ts`）：
  - 新增 `Layers` 32 位掩码类（`set`/`enable`/`disable`/`toggle`/`enableAll`/`disableAll`/`test`）；
    `Object3D` 新增 `layers`（默认通道 0，`mask = 1`）与 `renderOrder`（默认 0）。
  - `CompatBridge` 按变化调用引擎 `set_layers`、`set_render_order` 与
    `set_active_layers(camera.layers.mask)`（静态帧零调用，对象重建后重新推送）；环境光累加
    也按相机活动图层过滤。Rust 引擎按图层过滤普通网格、`InstancedMesh` 组与灯光，并以
    `renderOrder` 作为稳定排序键。
  - `Raycaster.layers`（默认通道 0）过滤 JS 候选对象；调用 Rust `raycast_scene` 前临时把
    引擎 `active_layers` 设为 `0xffffffff` 并在 `finally` 恢复，避免相机图层影响拾取。
- **`EventDispatcher`**（`js/src/compat/events.ts`）：
  - `addEventListener`/`removeEventListener`/`hasEventListener`/`dispatchEvent`，重复监听忽略、
    按注册顺序调用、`this` 绑定派发者、自动补 `target`。
  - `Object3D`、`Material`、`Texture`、`BufferGeometry` 继承 `EventDispatcher`。
- **`Object3D` 变换/遍历辅助与渲染钩子**（`Object3D.ts` / `renderer.ts`）：
  - 新增 `getWorldDirection`、`getWorldScale`、`applyMatrix4`、`applyQuaternion`、
    `setRotationFromAxisAngle`/`setRotationFromEuler`/`setRotationFromQuaternion`/
    `setRotationFromMatrix`、`rotateOnAxis`/`rotateOnWorldAxis`、`rotateX/Y/Z`、
    `translateOnAxis`/`translateX/Y/Z`、`attach`、`removeFromParent`、`clear`、
    `getObjectByProperty`、`traverseVisible`、`traverseAncestors`。
  - `onBeforeRender`/`onAfterRender`：`WebGLRenderer.render()` 先更新世界矩阵并在 `bridge.sync`
    前调用自定义 `onBeforeRender`（修改同帧生效），在引擎绘制后调用 `onAfterRender`；不可见
    祖先链或相机图层排除的对象跳过调用；非 `Mesh` 节点收到 `geometry/material = null`。
- **新示例与 e2e**：
  - `examples/compat/layers-events.html`：层 0/1/2 的红/绿/蓝方盒、同位置共面黄/品红双盒
    （`renderOrder 0/1`）、带 `onBeforeRender`/`onAfterRender` 的青色球、监听自定义 `pulse`
    事件的 `layer1`；`window.__compat` 暴露相机/网格/统计/`emitPulse`/`swapRenderOrder`/
    `setCameraMask`/`applyHelperStep`/`renderFrame`。
  - 新 e2e `js/e2e/compat-layers-events.spec.ts`（**2 项**）：JS/引擎图层掩码 1/2/4，
    `active_layers()` 依次 1/2/6/4；像素计数层 0 红 12,071 + 品红 5,334、层 1 绿 9,906、
    层 1+2 绿 9,906 + 蓝 12,073、层 2 蓝 12,073；运行时改图层后引擎 `layers()` 变 4 且红蓝同现；
    交换 `renderOrder`（0/1→1/0）后共面胜出由品红 5,334 切到黄 5,334；hooks 每帧各一次且
    `onBeforeRender` 写入的 `hookY`（5.950–6.018）与 `engine.get_position` 一致；自定义事件/材质事件、
    `emitPulse(1.35)` 缩放 2.16/3.51/2.16、`applyHelperStep()` 位移 0.350/方向长度 1.0000/缩放 1.1；
    两页零 `console.error`。
- **测试与真值**：Vitest **471 → 485**（24 文件：新增 `compat-scene-layers.test.ts` 12 项；
  架构测试随新 compat 页面 147 → 149）；Playwright e2e **130 → 132**；PHP **29**、Rust **892**
  不变；核心 WASM **2484 KB** 不变（图层/排序/钩子为纯 JS + 现有引擎 API）。能力矩阵
  **150 → 153 项（147 → 150 real）**，新增 `compat.layers-order`、`compat.event-dispatcher`、
  `compat.object3d-hooks`；demo 清单 **207 → 208 页 / 194 → 195 demo / 13 aux / 76 → 77 real**；
  API surface `jsExports 347 → 351`；文档站 **32 页 / 877 → 881 本地链接 / 1023 → 1027 API 行**。
- **文档**：更新 `docs/COMPAT.md`（新增 §8 场景图补全、§9/§10 重排）、`js/README.md`、`README.md`、
  `docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`、`docs/plan/2027-ENGINE-PRODUCT-PLAN.md`、
  `tools/build-capability-matrix.mjs` 与 `tools/demo-manifest-lib.mjs`。

#### compat 几何体生成与自定义网格扩展（2026-12-22）

- **自定义几何数据**（`js/src/compat/geometries.ts`）：
  - 新增 `BufferAttribute`（`array`/`itemSize`/`count`/`getX/Y/Z/W`/`setX/Y/Z/W`/
    `setXY`/`setXYZ`/`setXYZW`、`needsUpdate` 版本）与 `BufferGeometry`
    （`position`/`normal`/`uv` 属性、`index`、`setAttribute`/`getAttribute`/`deleteAttribute`、
    `setIndex`/`getIndex`、`setFromPoints`、`computeVertexNormals`、`computeBoundingBox`/
    `computeBoundingSphere`、`toUploadData`、`dispose()`、`revision`）。
  - `Mesh.geometry` 接受图元名字符串或 `BufferGeometry`；`Box3.expandByObject` 对自定义几何体
    使用真实包围盒而非单位立方体。
- **形状与挤出**：
  - `Path` 新增 `absarc`/`absellipse`；`curves.ts` 新增 `Shape extends Path`（`holes`、
    `extractPoints(divisions)`、`getPointsHoles(divisions)`）。
  - 新增纯 JS ear clipping + 孔桥接三角化；`ShapeGeometry(shapes, curveSegments)` 输出 XY
    平面 +Z 朝向的平坦形状（支持孔与多形状偏移，UV = `(x, y)`）。
  - 新增 `ExtrudeGeometry(shapes, options)`：沿 +Z 平头挤出，支持前后盖、侧壁、孔洞、
    `depth`/`steps`/`curveSegments`，法线与绕序朝外（体积单测验证）；`bevelEnabled` 默认
    `false`，bevel 字段仅保留、不生成倒角（边界写入 `docs/COMPAT.md`）。
  - `Curve` 新增 `computeFrenetFrames(segments, closed)`（平行输运 + 闭合接缝修正）。
  - 新增 `LatheGeometry(points, segments, phiStart, phiLength)`（轮廓绕 Y 旋转）与
    `TubeGeometry(path, tubularSegments, radius, radialSegments, closed)`（沿 3D 曲线扫管）。
- **桥接上传与生命周期**（`js/src/compat/bridge.ts`）：
  - `CompatBridge` 为 `BufferGeometry` 按 revision 只上传一次（`upload_mesh` 名
    `compat_geom_<id>`）并 `set_object_mesh` 绑定；属性修改 + `needsUpdate = true` 时在同一槽位重传，
    静态帧零上传；多网格共享同一几何体只上传一次；最后一个引用消失或 `geometry.dispose()` 后
    调用 `remove_mesh` 释放上传并隐藏网格；引擎缺少上传 API 时回退隐藏 box 代理并写 `Mesh.lastError`。
  - 新增 `CompatBridge.geometryCount()`，`dispose()` 释放全部上传网格。
- **新示例与 e2e**：
  - `examples/compat/shapes.html`：挤出五角星（`ExtrudeGeometry`）、手写八面体（`BufferGeometry`）、
    带圆孔方板（`Shape` + `Path.absarc` + `ShapeGeometry`）、旋转花瓶（`LatheGeometry`）、
    闭合曲线扭环（`CatmullRomCurve3` + `TubeGeometry`）；PBR 材质 + 方向光阴影/点光；
    `window.__compat` 暴露 `meshes`/`geometries`/`paused`/`renderFrame`。
  - 新 e2e `js/e2e/compat-shapes.spec.ts`（**2 项**）：五种几何体全部上传并绑定
    （`engine.mesh_count() === 5`，`ExtrudeGeometry` 60v/108i、`BufferGeometry` 6v/24i、
    `ShapeGeometry` 28v/84i、`LatheGeometry` 203v/1008i、`TubeGeometry` 715v/3840i），
    9 对象 / 2 灯光 / 6 calls，真实像素约 3,604–3,613 色 / 前景 48.8% / 平均 0.1404 / <0.5ms；
    逐个隐藏五个网格像素哈希均变化；`position` 修改 + `needsUpdate` 同槽位重传（5→5）且像素变化；
    `plate` 几何体 `dispose()` 后 `mesh_count` 5→4、`object_mesh` 变空、对象数不变，
    换回 `'box'` 后重建对象继续绘制；零 `console.error`。
- **测试与真值**：Vitest **457 → 471**（23 文件：新增 `compat-geometries.test.ts` 12 项；架构测试
  随新 compat 页面 145 → 147）；Playwright e2e **128 → 130**；PHP **29**、Rust **892** 不变；
  核心 WASM **2484 KB** 不变（纯 JS 几何体生成 + 复用现有 `upload_mesh`，不新增 WASM 导出）。
  能力矩阵 **147 → 150 项（144 → 147 real）**，新增 `compat.buffer-geometry`、
  `compat.shape-extrude`、`compat.lathe-tube`；demo 清单 **206 → 207 页 / 193 → 194 demo /
  13 aux / 75 → 76 real**；API surface `jsExports 337 → 347`；文档站 **32 页 / 873 → 877 本地链接 /
  1013 → 1023 API 行**。
- **文档**：更新 `docs/COMPAT.md`（新增 §7 几何体生成与自定义网格、§8/§9）、`js/README.md`、
  `README.md`、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`、
  `docs/plan/2027-ENGINE-PRODUCT-PLAN.md`、`tools/build-capability-matrix.mjs` 与
  `tools/demo-manifest-lib.mjs`。

#### compat 曲线/LOD/CSS2D 扩展（2026-12-22）

- **compat 曲线与路径**（`js/src/compat/curves.ts`）：
  - 新增 `Curve` 基类（`getPoint`/`getPointAt`/`getPoints`/`getSpacedPoints`/`getLength`/
    `getLengths`/`getUtoTmapping`/`getTangent`/`getTangentAt`/`updateArcLengths`）与
    `LineCurve`、`QuadraticBezierCurve`、`CubicBezierCurve`、`SplineCurve`、`EllipseCurve`、
    `LineCurve3`、`QuadraticBezierCurve3`、`CubicBezierCurve3`、`CatmullRomCurve3`
    （centripetal/chordal/catmullrom、闭合环）、`CurvePath`、`Path`。
  - 弧长缓存与二分映射；修改控制点后 `updateArcLengths()` 刷新，`CurvePath` 递归刷新子段；
    `Vector2` 补齐 `add`/`sub`/`addVectors`/`subVectors`/`multiplyScalar`/`divideScalar`/
    `negate`/`dot`/`cross`/`length`/`lengthSq`/`normalize`/`distanceTo`/`distanceToSquared`/
    `lerp`/`lerpVectors`，`Vector3` 补 three.js 拼写 `distanceToSquared`。
  - 纯数据对象，无 GPU/DOM 资源、无需 `dispose()`。
- **compat `LOD`**（`js/src/compat/LOD.ts`）：
  - `LOD extends Object3D`：`addLevel(object, distance, hysteresis)`、`levels`、
    `getCurrentLevel()`、`getObjectForDistance(distance)`、`autoUpdate`、`update(camera)`、
    `removeLevel(object)`、`dispose()`。
  - 距离切换带滞回（进入更远级需 `distance >= threshold + hysteresis`，退回更近级需
    `distance < threshold - hysteresis`）；`WebGLRenderer.render()` 在 `bridge.sync()` 前遍历
    并更新所有 LOD，只把当前级可见性下发给 Rust 引擎；`LOD` 本身在桥接层是隐藏变换代理。
- **compat CSS2D 标注**（`js/src/compat/css2d.ts`）：
  - 新增 `CSS2DObject`（`element`、`center`、`dispose()`）与 `CSS2DRenderer`
    （`domElement`、`setSize`/`getSize`、`render(scene, camera)`、`dispose()`、`isDisposed`）。
  - 世界位置经 `projectionMatrix · inverse(camera.matrixWorld)` 投影到 DOM，支持中心偏移
    `%` transform、按 NDC z 排 `zIndex`；节点/祖先不可见、相机后方、near/far 外、已 dispose
    或从场景移除的标注隐藏；`dispose()` 移除已跟踪标注并清理自动创建的容器（外部容器保留）。
  - `CSS2DObject` 是纯 DOM 对象，`CompatBridge` 跳过它、不创建 Rust 引擎对象。
- **新示例与 e2e**：
  - `examples/compat/curves-lod-labels.html`：闭合 `CatmullRomCurve3` 轨道 orb + `getSpacedPoints`
    路标 + `EllipseCurve` 实时相机；三级 `LOD`（近球+环 / 中方块 / 远方块，阈值 12/26、滞回
    1/2）；各级 `CSS2DObject` 标签仅当前级可见，另有 orb 标签与相机后方隐藏标签；
    `window.__compat` 暴露 `setPaused`/`applyOrb`/`setCameraAt`/`renderFrame`/`sampleCurve`/
    `disposeOverlay`。
  - 新 e2e `js/e2e/compat-curves-lod-css2d.spec.ts`（**2 项**）：curves 页实时 orb 位移 2.325、
    曲线长度 46.661、`getSpacedPoints(8)` 9 点间距 5.519–5.730（max/min 1.038）、切线长度
    1.0000、JS 位置与 `engine.get_position('curve_orb')` 一致；LOD/CSS2D 页距离 2/18/34 时
    level 0/1/2 且中心像素分别为 amber (255,176,32) / blue (58,123,255) / green (57,255,136)，
    标签随当前级显隐，滞后带 26→1、29→2、24.5→2、22.5→1、10→0，`disposeOverlay()` 后 5→0 个
    标注且外部 `#labels` 容器保留；两页均零 `console.error`。
- **测试与真值**：Vitest **432 → 457**（22 文件：新增 `compat-curves.test.ts` 15 项、
  `compat-lod-css2d.test.ts` 8 项；架构测试随新 compat 页面 143 → 145）；Playwright e2e
  **126 → 128**；PHP **29**、Rust **892** 不变；核心 WASM **2484 KB** 不变（纯 JS compat，
  不新增 WASM 导出）。能力矩阵 **144 → 147 项（141 → 144 real）**，新增 `compat.curves`、
  `compat.lod`、`compat.css2d`；demo 清单 **205 → 206 页 / 192 → 193 demo / 13 aux / 74 → 75 real**；
  API surface `jsExports 318 → 337`；文档站 **32 页 / 869 → 873 本地链接 / 994 → 1013 API 行**。
- **文档**：更新 `docs/COMPAT.md`（新增曲线、LOD、CSS2D 章节与浏览器证据）、`js/README.md`、
  `README.md`、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`、
  `docs/plan/2027-ENGINE-PRODUCT-PLAN.md`、`tools/build-capability-matrix.mjs` 与
  `tools/demo-manifest-lib.mjs`。

#### compat 数学/控制/动画扩展与 PHP 样例套件（2026-12-22）

- **compat 数学原语**（`js/src/compat/geometry.ts` + `math.ts`）：
  - 新增 `Vector4`、`Matrix3`、`Spherical`、`Box3`、`Sphere`、`Plane`、`Ray`、`Frustum`，
    经 `@boxuniverse/boxengine/compat` 导出；`Raycaster` 复用新 `Ray`。
  - `Matrix4` 新增 `set`/`makeBasis`/`extractBasis`/`getMaxScaleOnAxis`，`Vector3` 新增
    `addVectors`/`subVectors`/`addScaledVector`/`crossVectors`/`applyMatrix3`/`applyNormalMatrix`/
    `negate`/`setScalar`/`min`/`max`/`clamp`/`applyAxisAngle`。
  - 修正 `Matrix4.lookAt` 返回真实视图矩阵 `R^T·T(-eye)`；`applyNormalMatrix` 按列主序 3×3 读取
    并归一化；`Frustum.intersectsBox` 改为逐平面球半径测试（不再误用 straddle 语义）。
- **compat 相机控制**（`js/src/compat/controls.ts`）：
  - `OrbitControls` 支持 `mouseButtons`/`touches` 映射、`screenSpacePanning`、MIDDLE 缩放、
    `connect()`/`disconnect()`、指针捕获与双指缩放/平移。
  - 新增 `MapControls`（左键地面平移、右键旋转，平移在 `update()` 立即应用）、
    `PointerLockControls`（`lock`/`unlock`/`isLocked`/`pointerSpeed`/`getObject`/`getDirection`/
    `moveForward`/`moveRight`，监听 document 的 pointerlock/mousemove）、
    `FlyControls`（WASD/R/F/Q/E/方向键 + 拖拽视角，`update(delta)`，`isMoving()`）。
  - 兼容导出 `MOUSE`、`TOUCH`、`MouseButtons`、`TouchActions`、`ControlEvent`；全部控制类
    可重复调用 `dispose()` 并清理 DOM 监听与输入状态。
- **compat 动画系统**（`js/src/compat/animation.ts`）：
  - 新增 `KeyframeTrack` 与 `NumberKeyframeTrack`/`VectorKeyframeTrack`/`QuaternionKeyframeTrack`/
    `ColorKeyframeTrack`、`AnimationClip`、`AnimationAction`、`AnimationMixer` 及插值/循环/结束/
    混合模式常量。
  - 支持 `node.property` 绑定（含 `material.color`/`material.opacity`/`light.intensity`）、
    权重汇总混合（总权重 ≥1 归一化、<1 与原值快照混合）、四元数半球对齐、`fadeIn`/`fadeOut`/
    `crossFadeFrom`/`crossFadeTo`、`LoopOnce`/`LoopRepeat`/`LoopPingPong`、`finished`/`loop` 事件、
    action 缓存（`uncacheAction`/`uncacheClip`/`uncacheRoot`）与 `AnimationMixer.dispose()`。
- **新示例与 e2e**：
  - `examples/compat/controls.html`：方块城市 + 旋转 beacon；`setMode('map'|'pointerlock'|'fly')`
    或键盘 `1/2/3` 切换控制并 `dispose()` 旧对象；HUD 显示模式/帧率。
  - `examples/compat/animation.html`：`heroClip`（位置/四元数/材质色/透明度，`LoopRepeat`）+
    `pulseClip`（beacon 缩放/颜色 + 太阳强度，`LoopPingPong`），Mixer `loop`/`finished` 计数，
    空格暂停、`R` 重置、action `time` 确定性 seek。
  - 新 e2e `js/e2e/compat-controls-animation.spec.ts`（**2 项**）：controls 34 对象/2 灯/28 calls，
    真实左键平移 4.99、右键旋转、FlyControls `W` 前飞 2.80 + 拖拽转向、PointerLockControls 合成
    `mousemove` 与 `moveForward(1.5)`/`moveRight(0.75)`；animation 9 对象/1 灯/7 calls，seek 到
    t=0/0.5/1.0 校验关键帧并经 `engine.get_color('hero')` 同步材质色与 alpha，pulse t=0→1.5
    强度 1.4→3.6、缩放 1→1.45、平均亮度 0.1040→0.1527，`mixer.update(2.1)` 触发 `loop` 事件；
    两页均零 `console.error`。
- **PHP 样例套件**：
  - `php/examples/basic.php` 重写为 `SceneBuilder` 生成器（6 节点 / 2 灯 / 1 相机）；新增
    `showcase.php`（Group 层级、六种图元、PBR、三灯 + `window.boxengineReady` 内联旋转动画，
    9 节点 / 3 灯 / 1 相机）、`gallery.php`（生成 `examples/php/index.html` 中文暗色画廊，
    含动态/静态启动命令，`meta boxengine-gallery`）、`router.php`（PHP 内置服务器路由：
    `/`、`/basic`、`/boxscene`、`/showcase`、`/health`、`/samples.json`，仅 GET/HEAD，其余返回
    405 + `Allow`，未知路径 `return false` 交静态服务）。
  - 重新生成 `examples/php/{basic,boxscene,showcase}.{html,scene.json}` 与画廊页面；
    `tools/demo-manifest-lib.mjs` 将画廊归为 `aux`/`php-gallery`、PHP 生成页证据更新。
  - `php/tests/run.php` **23 → 29 项**（basic/showcase 生成、画廊、路由 GET/HEAD/405/JSON、
    提交产物漂移、PHP 页面 UTF-8 与无旧导入）；新 e2e `js/e2e/php-samples.spec.ts` **6 项**：
    真实 `php -S` 路由器下动态 `/basic`（8 对象/2 灯/1,175 色/前景 44.2%）、`/boxscene`
    （12 对象/3 灯/1,987 色/46.5%）、`/showcase`（12 对象/3 灯/2,084–2,104 色/44.3% + 动画推进）、
    画廊与 `/health`/`/samples.json`/404、静态画廊 → `boxscene.html` 与静态 showcase 动画。
- **测试与真值**：Vitest **394 → 432**（20 文件：新增 `compat-geometry.test.ts` 12 项、
  `compat-controls.test.ts` 10 项、`compat-animation.test.ts` 12 项；架构测试随 4 个新页面
  139 → 143）；Playwright e2e **118 → 126**（Edge 全量）；PHP **23 → 29**；Rust **892** 不变；
  核心 WASM **2484 KB** 不变（全部新能力在 JS compat / PHP，不新增 WASM 导出）。
  能力矩阵 **141 → 144 项（141 real）**，新增 `compat.math-primitives`、`compat.camera-controls`、
  `compat.animation-mixer`；demo 清单 **201 → 205 页 / 188 → 192 demo / 13 aux / 74 real**；
  API surface `jsExports 280 → 318`；文档站 **31 → 32 页 / 869 本地链接 / 994 API 行**。
- **文档**：新增 `docs/COMPAT.md`；更新 `php/README.md`（样例/路由/启动/测试/浏览器证据）、
  `js/README.md`、`README.md`、`docs/BOXSCENE.md`、`docs/BROWSER-MATRIX.md`、
  `docs/GAME-RUNTIME.md`、`docs/plan/2027-ENGINE-PRODUCT-PLAN.md`。

#### 游戏运行时、compat 扩展与快速起步模板（2026-12-20）

- 新增 `@boxuniverse/boxengine/game`（`js/src/game/`，纯 TS、零 `gl.*`、不依赖 WASM 包）：
  - `GameLoop`：固定步长模拟 + 每帧渲染插值 alpha、帧时间钳制（默认 0.25s）、子步上限（默认 5）、
    `pause()` 冻结模拟但保持渲染、`resume()` 丢弃暂停期间墙钟、`timeScale`、可注入 scheduler、`dispose()`。
  - `ActionInput`：物理键 → 命名动作/轴的映射（`bind`/`bindAxis`），`isDown`/`pressed`/`released` 边沿保持到
    `endFrame()`，共享键计数、`blur` 清理、仅对已绑定键 `preventDefault()`、`attach`/`detach`/`dispose`。
  - `KinematicCharacter`：XZ 加速/阻尼移动、输入归一化、圆/AABB 障碍推出与滑动、世界边界、`teleport()` 脱困、NaN 忽略、`dispose()`。
  - `FollowCamera`：帧率无关指数平滑跟随、`snap()` 立即就位、`damping`/`setOffset`、`update()` 返回是否移动、`dispose()`。
  - `SaveStore`：命名空间化 JSON 存档（`localStorage` 自动探测 / `storage:null` 内存回退 / `createMemoryStorage()`），
    损坏 JSON、配额异常均不抛出并记录 `lastError`，`keys()`/`clear()`/`remove()`/`dispose()`。
  - `GameSession`：`ready`/`running`/`paused`/`over` 状态机、`restart()`/`pause()`/`resume()`/`finish()`/`reset()`、
    `addScore()` 仅接受正有限数并持久化最佳分、共享或自有 store、`dispose()`。
- compat 扩展：新增 `InstancedMesh`（`js/src/compat/InstancedMesh.ts`，经 bridge 映射到 Rust GPU 实例化组：
  逐实例矩阵/颜色/可见性增量同步、`count` 变化整段重发、几何替换重建、`castShadow` 整组同步、缺 API 回退隐藏代理并写
  `lastError`、`dispose()`）；新增 `Clock` 与 `MathUtils`（`js/src/compat/math.ts`）；`Mesh`/`InstancedMesh.castShadow`
  经 `set_cast_shadows` / `set_instance_cast_shadows` 同步（`receiveShadow` 仅保留兼容字段，不调用引擎）。
- CLI `create --template basic|game|showcase`：`js/src/cli/templates.ts`；`basic` 保持原有 5 文件契约与字节不变；
  `game` 生成可玩的收集玩法（compat + 游戏运行时、HUD、`P`/`Escape` 暂停、`R` 重开、最佳分持久化）；`showcase` 生成
  PBR/阴影/ACES/OrbitControls/12 柱 `InstancedMesh` 3D 展示页；未知模板名输出错误并以退出码 `1` 结束且不创建目录。
- 新示例 `examples/games/collect-quest.html`、`examples/games/showcase-3d.html`、`examples/games/common.js`
  （共享启动只经 `setEngineFactory` 注册 Rust 引擎，页面零 `gl.*`）；`tools/demo-manifest-lib.mjs` 将 `examples/games/` 归为
  `real`（`three-compat-wasm`），demo 清单 **201 页 / 188 demo / 69 real**。
- 新 e2e `js/e2e/game-demos.spec.ts`（真实像素回读）：collect-quest 键盘 `D` 移动到球并计分 10、`P` 暂停冻结位置/恢复、
  `R` 重开重置分数/光球且保留最佳分、全部收集触发 +50 与结束状态并持久化 `localStorage`；showcase-3d 验证 PBR/阴影/ACES、
  `OrbitControls` 拖拽改变相机、`InstancedMesh` 隐藏后实例/绘制回落（drawn 13→12、instances 24→12、calls 13→12）、零 `console.error`。
- 测试：Vitest **357 → 394**（新增 `tests/game.test.ts` 17 项，`compat.test.ts` +9 → 68 项，`cli.test.ts` +3 → 13 项，
  架构测试 +8 → 139 项：示例页零 `gl.*`/仅走 compat、模板与 `./game` 入口校验）；Playwright e2e **115 → 118**（Edge 全量
  **118/118**；`game-demos.spec.ts` +2、`cli.spec.ts` +1）；PHP 23 不变；npm tarball **1,589 KB**（原生 ESM 导入 `./game`、
  compat `InstancedMesh`/`Clock` 冒烟通过；Composer path-repository 安装 + `Engine::page` 通过）；核心 WASM 体积不变（2484 KB / 2560 KB）。
- 文档：新增 `docs/GAME-RUNTIME.md`；更新 `js/README.md`（`./game` 入口、compat 新导出与阴影语义、CLI 模板）、
  `README.md`、`docs/plan/2027-ENGINE-PRODUCT-PLAN.md`、`tools/build-capability-matrix.mjs`；能力矩阵新增
  `compat.instanced-mesh`、`compat.clock-math`、`tooling.cli-templates`、`game.loop`、`game.character`、`game.session`
  （**141 项 / 138 real**）；重新生成 `capability-matrix.json`、`demo-manifest.json`、`api-surface.json`（js 280 导出）、
  `dist-demos/` 与 `dist-docs/`（31 页 / 845 本地链接 / 956 API 行）。

#### 玩法包 `gameplay-pkg/`（从 BoxUniverse 逐字移植）

- 新增 7 个纯 Rust crate：`boxengine-ecs`（世代句柄 `Entity` + 对象池子集）、
  `boxengine-random`（SplitMix64 种子流 / 子流 fork）、`boxengine-localization`（多语言表 +
  缺省语言回退 + `{name}` 插值）、`boxengine-ai`（数据驱动行为树 / 感知与记忆 / EQS /
  战术状态机 / 小队）、`boxengine-tilemap`（瓦片 / 规则瓦片 / blob 掩码 / 分块流式）、
  `boxengine-physics2d`（刚体 / 盒圆碰撞体 / 关节 / 触发器）、`boxengine-nav`
  （网格 A* / 流场 / 三角面 NavMesh 烘焙 / 群体）。
- 新增 `boxengine-gameplay-wasm`：把上述能力暴露为 `SeededRng` / `Localization` /
  `BehaviorTree` / `EnemyAi` / `Eqs` / `Perception` / `Tilemap` / `ChunkedTilemap` /
  `Physics2d` / `NavGrid` / `FlowField` / `NavMesh` / `Crowd`，构建为独立 wasm 包
  **`gameplay-pkg/`（334 KB）**，核心 `pkg/` 体积不变（2443 KB / 2560 KB 预算）。
- `js/package.json` 新增导出 `"./gameplay"`；`build.bat` / `build.sh` / `js` 脚本 / CI 接入
  玩法包构建与产物上传；`tools/sync-pkg.mjs` 镜像到 `js/gameplay-pkg/`。
- `examples/rust/gameplay.html`：一页同时跑流场人群、行为树英雄、A* 路径、瓦片 blob 过渡、
  2D 物理与三角面导航网格群体（Canvas2D 只负责显示）。
- 测试：移植 crate 自带 host 单测 **284 项**；绑定层 **35 项**；浏览器 e2e
  `js/e2e/gameplay.spec.ts` **10 项**（真实 Edge，`?fixed` 确定性步进，断言与宿主逐项对齐）。
- 能力矩阵 +6 条 `gameplay.*`（118 项 / 115 real）。

#### BoxEngine MCP（`crates/boxengine-mcp`）

- 只读 stdio MCP 服务器（手写 JSON-RPC 2.0，仅 `serde_json`）：**15 个工具**（能力矩阵 /
  证据 / 边界 / API 面 / demo / 玩法配方 / `.boxscene` 校验 / 移植对照 / 仓库体检 / 自检）、
  **11 个资源**、**3 个资源模板**、**5 个提示词**；工具全部带 `title` + `annotations`。
- 数据 live 优先、编译期内嵌兜底；`self_check` / `repo_status` 如实报告来源与是否过期。
- `reference_ports` 在能定位到参考仓时**逐行比对**已移植 crate，确认"逐字复制"的偏离登记
  与实际一致；参考仓里每个 `boxuniverse-*` crate 都必须归类。
- 测试：**53** 单测（反例：返回形状逐工具实调、注解覆盖、相关项解析）+ **3** stdio
  子进程集成测试；`tools/mcp-smoke.mjs` 无 SDK 的 Node 客户端。
- 注册：`.zcode/config.json`（工作区自动连接）+ `.mcp.json` + `AGENTS.md`；文档 `docs/MCP.md`。
- CI rust 作业增加 `node tools/mcp-smoke.mjs`（真实 stdio 握手）；`build.bat` / `build.sh`
  末尾构建 `boxengine-mcp --release`，注册的 exe 不再变旧。

#### 玩法包补充（2026-12-14）

- 第 8 个移植 crate **`boxengine-bvh`**（SAH BVH，逐字 + 7 项内联测试）；JS 类 `Bvh`：
  AABB 重叠查询、最近射线（`[id, t]`）、自重叠对（按调用方 id 返回；上游是项下标，属登记偏离）。
- 新增 JS 绑定：`Squads`（多小队 / 成员 / 指令 JSON / 队形）、`TileBatch`（脏矩形
  `[min_x, min_y, w, h]` + 视口 / 分块合批）。
- `gameplay-pkg/` 334 KB → **377 KB**；核心 `pkg/` 不变；绑定层测试 35 → **44**，
  e2e 10 → **13**；能力矩阵新增 `gameplay.spatial`（当时 119 项 / 116 real；并发会话随后新增 `compat.textures`，现为 120 项 / 117 real）。

#### 玩法包补充（2026-12-15）

- 新增 JS 绑定 **`TiledNav`**：分瓦片导航网格（`boxengine-nav::tiled`）—— 按 `tile_size` 切块烘焙、
  接缝门户自动发现、跨瓦片寻路；`stats()` 诚实报告 `tiles_overflow_skipped`（顶点饱和）。
  至此 `boxengine-nav` 的网格 A* / 流场 / 三角面 NavMesh / 分瓦片四个模块全部可从 JS 使用。
- `gameplay-pkg/` 377 → **419 KB**；绑定层测试 44 → **46**，e2e 13 → **14**；
  能力矩阵新增 `gameplay.nav.tiled`（131 项 / 128 real）。

#### `.boxscene` 纹理贴图（2026-12-15）

- 材质新增 **`map`**（引用 `assets.files` 的 `png` / `jpg` / `jpeg` asset id）、
  **`uvRepeat`** / **`uvOffset`**（2 个有限数，默认 `[1,1]` / `[0,0]`）；`boxscene_load`
  在贴图已上传时绑定 base-colour 纹理并应用 UV 变换，阴影/cutout/XR 路径共用同一变换。
- 新增错误码 **`invalid_texture`**（非法 asset id / UV / 非图片资产）与
  **`unknown_asset`**（`map` 引用未声明 id）；Rust / TypeScript / PHP 三端一致。
- 新增 WASM 诊断 **`boxscene_missing_textures()`**：返回 load 时引用但尚未上传的贴图 id，
  便于同步加载路径定位漏传；空数组表示全部绑定成功。
- 新增 JS **`loadBoxScene(engine, scene, options)`**（根导出 + Node SDK）：TS 校验 →
  只抓取被引用资产 → 校验 `bytes` / `sha256` → `createImageBitmap`/2D canvas 解码 RGBA8 →
  `upload_texture(assetId, …)` → `boxscene_load()`；支持注入 `fetch` / `decode` / `signal`，
  失败回滚已上传贴图并抛 `BoxSceneLoadError`（`code` + `assetId`）。
- 夹具 34 → **38** 条（`textured-material`、`invalid-texture-uv`、`unknown-texture-asset`、
  `invalid-texture-asset-type`）；Node/PHP builder 同步 `map`/UV 选项与引用校验；
  新增 `examples/rust/boxscene-texture.html` + 确定性 64×64 PNG 夹具
  （`tools/make-boxscene-texture.mjs`）与浏览器 e2e（贴图槽、alpha、UV、cutout、真实像素）。
- 能力矩阵新增 **`format.boxscene-textures`**（198 页 / 185 demo / 66 real）。

#### UV 旋转与中心点（2026-12-17）

- `.boxscene` 材质新增 **`uvRotation`**（弧度，默认 `0`）与 **`uvCenter`**（默认 `[0, 0]`）；
  变换顺序与 three.js `Texture.updateMatrix` 一致：绕 `uvCenter` 旋转 → 乘 `uvRepeat` →
  加 `uvCenter + uvOffset`，场景/实例/阴影/cutout/深度预通道/XR 共用 `u_uv_rotation` uniform。
- 新增 WASM API **`set_uv_rotation(name, rotation, center_x, center_y)`** 与
  **`uv_rotation(name)`**（返回 `[cos, sin, center_x, center_y]`）；`boxscene_load` 应用材质旋转。
- 兼容层 `texture.rotation` / `texture.center` 接入：每帧 diff，仅变化时推送，换贴图重置缓存。
- 校验：`uvRotation` 须为有限数、`uvCenter` 须为 2 个有限数（错误码 `invalid_texture`），
  Rust / TS / PHP 三端一致；夹具 38 → **41** 条（`texture-rotation`、
  `invalid-texture-rotation`、`invalid-texture-center`）。
- `examples/rust/boxscene-texture.*` demo 增加 30° 旋转（中心 `[0.5, 0.5]`）并纳入 e2e 断言。
- 回归：Rust **886**、Vitest **348**、Playwright **111**、PHP **23**；核心 WASM **2470 KB**，文档站 29 页 / 905 API 行。

#### 浏览器兼容矩阵与 UTF-8 修复（P6-3，2026-12-18）

- `js/playwright.config.ts` 新增 `PW_BROWSER=chromium|firefox|webkit`，与默认系统
  Edge / CI `PW_CHANNEL=chromium` 共存；新增 `js/e2e/browser-matrix.spec.ts`（3 项）：
  Rust WebGL2 真实像素回读、BatchedMesh 4 批/256 实例/5 draw、three.js 兼容层
  PBR 场景，全部检查 WebGL2 上下文与零 `console.error`。
- 本机结果：**Edge 159 全量 115/115**；**Firefox 159 矩阵 3/3**（WebGL 2.0 /
  ANGLE Intel HD，triangle 24,594 色 / 前景 9.5%，compat 17 calls）；
  **WebKit 27.2 矩阵 3/3**（WebGL 2.0 / WebKit WebGL，triangle 24,572 色 /
  前景 9.5%，compat 12 calls）。
- 修复 6 个历史 `examples/compat/*.html` 的非法 UTF-8：`initialising…` 的省略号
  被写成 `e2 80 3f`，Firefox 会记录 encoding error；已做纯字节修复为 `e2 80 a6`，
  不改变 demo 逻辑/画面。架构测试新增 **demo 全量 UTF-8** 扫描。
- 文档新增 `docs/BROWSER-MATRIX.md`，明确真实 macOS/iOS Safari、品牌 Chrome
  最近 2 版与 XR 真机验收仍是发布前人工项；WebKit 27.2 不能替代 Apple 真机。
- 测试：Vitest **356 → 357**（架构 +1）；Playwright **112 → 115**（矩阵 +3）；
  能力矩阵新增 `tooling.browser-matrix`（**135 项 / 132 real**）。

#### npm/PHP 包可安装性（P5-8，2026-12-18）

- 修复 npm 包的 ESM 发布缺陷：`js/src` 中 **135 处**相对导入补上显式 `.js`（含目录入口
  `index.js`），`dist/*.js` 现在能被**原生 Node ESM** 直接导入；此前只有 Vitest/Vite
  能解析无扩展名导入，真实消费者会 `ERR_MODULE_NOT_FOUND`。
- 新增 `tools/verify-packages.mjs`：`npm pack` → 临时消费者 `npm install` tarball →
  逐个导入根、`compat`、`format`、`node`、`inspector`、`cli`、`wasm`、`gameplay` →
  运行 `boxengine --version`；同时复制 PHP SDK 到临时目录，走 `autoload.php` 构建场景并
  调用 `Engine::page`，最后校验 `composer.json` 的 PSR-4、依赖与版本。
- `js/README.md` 新增 npm 包入口说明；`js/.npmignore` 不再排除 `pkg/`；
  `tools/sync-pkg.mjs` 移除 wasm-pack 生成的 `.gitignore`（内容为 `*`），避免
  `npm pack` 把整个 `pkg/` 与 `gameplay-pkg/` 丢弃。tarball 实测 **1,547 KB**，
  含 `pkg/`、`gameplay-pkg/`、`bin/`、`dist/` 与 README。
- `php/composer.json` 版本从 `0.1.0` 对齐到 `0.4.0-p2`；Composer **2.11.4** `validate` 通过
  （仅建议发布 Packagist 时移除 `version` 字段），并用临时 path repository 实际安装
  `boxuniverse/boxengine@0.4.0-p2`，通过 `vendor/autoload.php` 构建场景并调用 `Engine::page`。
- 测试：Vitest **354 → 356**（架构测试 +2：相对导入必须带扩展名、npm README/CLI bin）；
  能力矩阵新增 `tooling.package-install`（**134 项 / 131 real**）；
  `build.bat` / `build.sh` / CI 的 `packages` 作业接入安装烟雾。
- 回归：Rust **892**、Vitest **356**、Playwright **115**（含随后新增的 3 项浏览器矩阵）、PHP **23**；核心 WASM
  **2484 KB**；npm tarball **1,547 KB**。

#### BatchedMesh 多几何合批（P3-3，2026-12-17）

- Rust 侧新增 CPU 静态合批模块 `crates/boxengine-wasm/src/batched.rs`（**6 项单测**）与
  WASM API：`create_batched_mesh` / `batch_add_geometry` / `batch_add_instance` /
  `batch_set_instance_matrix` / `batch_set_instance_visible` / `batch_build` /
  `batch_instance_count` / `batch_visible_count` / `batch_geometry_count` /
  `batch_build_count` / `batch_vertex_count` / `batch_triangle_count` /
  `batch_bounds` / `batch_instance_matrix` / `batch_instance_visible` /
  `batch_exists` / `batch_count` / `batch_error`。
- 1 个批次合并为 1 张 `pos(3)+normal(3)+uv(2)` 网格走 `Custom` 自定义网格路径，
  **1 批 = 1 draw call**；整批共享对象材质/颜色，实例矩阵/可见性变化标脏并在下一次
  `render()` / `batch_build()` 重烘焙；全部实例隐藏时移除内部网格回退 `group`
  （不绘制、不递增构建计数）。
- 源几何在 `batch_add_geometry` 时快照（内置 7 图元或已上传网格），删除源上传网格不影响
  批次重烘焙；内部槽保留前缀 `__batch_mesh__/`（`upload_mesh` 拒绝、活批对象禁止
  `set_object_mesh`/`clear_object_mesh`、`remove_mesh` 拒绝内部网格）；同名对象被普通对象
  创建覆盖时清理批记录。
- 兼容层新增 `BatchedMesh`（`js/src/compat/BatchedMesh.ts`）：支持 `(material?, capacity?)`
  与 three.js `(maxInstanceCount, maxVertexCount, maxIndexCount, material?)` 构造、`addGeometry`、
  `addInstance`、`setMatrixAt`/`getMatrixAt`、`setVisibleAt`/`getVisibleAt`、`dispose`；
  `CompatBridge` 仅增量推送几何/实例/矩阵/可见性，静态帧零调用；无 batch API 的旧引擎回退为
  隐藏代理并写入 `lastError`；根导出与 `./compat` 导出同步。
- 新 demo `examples/rust/batched-mesh.html`：16×16 网格 256 个对象分 4 批（单批最多 2 种几何，
  6 种图元注册），支持批/独立对象一键切换与 HUD 统计；e2e 断言 **批模式 5 draw（地面 + 4 批）
  vs 独立对象 243 draw（48.6×）**、两模式前景一致、静态帧 `batch_build_count` 不增、
  隐藏/移动/整批回退恢复、上传网格源快照与错误边界。
- 测试：Rust **886 → 892**（`batched.rs` +6）；Vitest **348 → 354**（`compat.test.ts` +4、
  架构测试 +2）；Playwright **111 → 112**（`batched-mesh` e2e）；WASM 体积
  **2484 KB** / 2560 KB（余量 76 KB）。
- 能力矩阵新增 `render.batched-mesh`（**133 项 / 130 real**）；demo 清单
  **199 页 / 186 demo（67 real）**；API surface wasm **351+1** / js **249**；
  文档站 29 页 / 925 API 行。

#### 其它

- `tools/build-api-surface.mjs` → `api-surface.json`（wasm 331+1 / gameplay 203 / js 247 /
  node 41 / php 80）；CI 增加 `--check`。
- `tools/optimize-wasm.mjs` 支持透传额外 wasm-opt 特性开关。

### Changed

- **修复上游 `boxuniverse-physics2d` 的宽阶段缺陷（登记偏离）**：原来只扫 `+x/+y` 邻格，
  跨格边界的静态体对一侧刚体完全没有接触对（原点左侧的刚体穿过地面）；现扫描八邻域。
  回归测试 `crates/boxengine-physics2d/tests/ported_regressions.rs`。
- `crates/boxengine-tilemap` / `crates/boxengine-nav` / `crates/boxengine-ai` 中指向未移植
  渲染器 / 依赖的上游文案改写为如实说明（逻辑未动）。

### Notes

- 上游遗留的 5 处编译告警按"不改语义"保留（见 `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §8）。
- `NavMesh` 缺省 `cell_size` 0.3 时路径可能锯齿，需贴近直线请传 `{"cell_size":0.25}`；
  wasm32 上 `NavGrid::stats()` 的 `elapsed_us` 恒为 0（未测量）。均已写入 README 边界。

## [0.4.0-p2] - 2026-12-04

P2 启动（资产、动画与物理）。P1（Rust 内核 + three.js 兼容层 + Raycaster）已于同日全部交付。

### Added

#### glTF 2.0 解析（P2-A1）
- 新增 **`crates/boxengine-loader/src/gltf.rs`**：glTF 2.0 核心解析器
  - 容器：`.gltf`（JSON）与 `.glb`（二进制：magic/version/长度校验、JSON+BIN 分块、未知块跳过）
  - 缓冲区：外部文件（相对路径解析）、`data:` URI（base64 与百分号编码自实现，零新依赖）、GLB BIN 块；`byteLength` 校验
  - 访问器：全部 6 种 componentType（含 `normalized` 转换）、`bufferView.byteStride` 交错、`byteOffset`、
    **sparse 稀疏访问器**（indices + values 覆盖）、越界/类型错误均带定位信息
  - 图元：POSITION/NORMAL/TEXCOORD_0/COLOR_0(VEC3|VEC4)/TANGENT 解码、索引与非索引、7 种 primitive mode
  - 结构：scene/node（TRS 与 `matrix` 两种写法、父子链）、mesh、material（PBR 因子、alphaMode、纹理引用）、
    image/texture/sampler、camera（perspective/orthographic）、**`KHR_lights_punctual`**、animation（通道 + 采样器键值** eagerly 解码**）
  - 工具：`node_world_matrix`（父链合成）、`local_matrix`/`local_trs`、`parent_of`、`default_scene_roots`
- **`GltfLoader`**：`load` / `load_document` / `load_document_from_bytes` / `load_from_bytes`；
  `AssetLoader::{load_gltf, load_gltf_document, load_gltf_from_bytes}`
- `LoadedScene` 新增 **`meshes: Vec<LoadedMesh>`**（positions/normals/uvs/indices/material）；
  `LoadedObject` 新增 **`parent`** 字段以保留 glTF 层级；一个图元对应一个对象（多图元节点自动展开）
- 场景转换会烘焙世界变换（父子链 TRS 合成），并把相机/灯光按世界矩阵转成 `LoadedCamera`/`LoadedLight`
- **16 个 Khronos 官方样例**入仓：`crates/boxengine-loader/tests/fixtures/gltf/`（含许可说明 README）
- 测试：`crates/boxengine-loader/tests/test_gltf.rs` **27 项** —— GLB/外链/base64 三种缓冲、交错 stride、
  非索引、sparse 覆盖、顶点色、纹理引用、负缩放世界矩阵、动画键、相机、primitive mode 0–6、
  场景转换（层级/几何/材质）、6 类错误路径

#### glTF 图片与基础色纹理（P2-A2）
- **图片解码**（`boxengine-loader`）：`png` + `jpeg-decoder`（纯 Rust，零 C 依赖）
  - `GltfImage.payload` 在解析期就地解析（bufferView 切片 / `data:` URI / 外链文件），
    文档自包含、随时可解码；`GltfDocument::decode_image(index)` → `DecodedImage{width,height,pixels}`
  - PNG 走 `EXPAND | STRIP_16` 变换（调色板 / 灰度 / tRNS / 16bit 统一到 8bit RGB(A)），
    JPEG 支持 `RGB24` / `L8`；其余格式硬报错，绝不返回半解码像素
  - 测试 +4：`BoxTextured.glb` 的 bufferView PNG（256 色网格 + 全不透明断言）、
    **内存生成 JPEG 往返**（dev-dependency `jpeg-encoder`，避免塞二进制夹具）、
    未知格式报错、无 payload 报错
- **引擎纹理管线**（`boxengine-wasm`）：
  - `upload_texture(name, w, h, rgba, wrap_s, wrap_t, filter)` → 稳定 slot；
    wrap `repeat|clamp|mirror`，filter `nearest|linear|mipmap`（mipmap 自动生成 mip 链）；
    尺寸/字节数/`MAX_TEXTURE_SIZE` 校验；同名重传原地替换
  - `set_material_texture(object, texture)` / `clear_material_texture(object)` /
    `remove_texture` / `texture_slot` / `texture_count`
  - `SceneInstance.texture: Option<u32>` + `ProgramKey::with_texture` → **纹理着色变体**：
    WGSL 新增 `{{TEXTURE_UNIFORMS}}`（binding 16/17）与 `{{TEXTURE_ALBEDO}}`，
    场景变体 16 → **32**（总变体 22 → 38）；naga 把 texture+sampler 折叠成
    `u_base_color_texture`（binding 表已登记）
  - 绑定：纹理走 **unit 2**（避开阴影 unit 1 与 P0 unit 0）；无 slot 时绑定 1×1 白色回退，
    采样永不落空；`dispose` 释放全部纹理，**context restore 用保留的像素原地重传**
- 新 demo：`examples/rust/textured-scene.html`（CPU 生成 64×64 棋盘 + 渐变，JS 零 GL）
- 测试：`webgl2.rs` 纹理单测 **4 项**（wrap/filter/mip 解析、key→变体选择）、
  `boxengine-shader/tests/pipeline.rs` **+1 项**（32 变体可达、纹理变体采样、
  shadow+texture 并存）、e2e **+1 项**（橙色棋盘格 11,322 px → 清除后 0 px）
- WASM 体积 448 → **598 KB**（+16 个场景着色变体，预算 2.5MB 内）

#### glTF 直载与任意网格（P2-A3）
- **场景通道支持任意三角形几何**（`boxengine-wasm`）：
  - `SceneMesh::Custom(slot)` + `SceneMesh::PRIMITIVE_COUNT`：内置 7 图元占槽 0–6，
    上传几何从 7 起；`mesh_binding()` 统一解析 VAO/索引数，**主通道与阴影通道共用**
  - `upload_mesh_data(name, positions, normals, uvs, indices)`：强制 `pos+normal+uv`
    步长 8 布局；**缺法线自动面积加权重算**、缺 UV 补 0；越界索引/空网格/长度不符全部报错
  - `SceneInstance.local_bounds`：自定义网格用自身包围盒做**视锥剔除**（内置仍用单位立方体）
  - **拾取打通**：`PickObject` 携带 CPU 几何引用（`MeshRef` 生命周期），BVH 拾取对
    glTF 网格同样精确；`data_bounds()` 用网格自身局部包围盒
  - 生命周期：`remove_mesh` / `mesh_count` / `object_mesh`，context 恢复时按保留的
    CPU 数据**原地重传 VAO**
- **引擎直载 glTF**（`gltf_scene.rs` + `BoxEngineWasm::load_gltf(bytes)`）：
  - 通过 `GltfTarget` trait 解耦 GL 侧，**转换逻辑可在宿主单测**（FakeTarget）
  - 几何 → 上传网格；材质 → `standard` 着色 + baseColor/metallic/roughness/emissive；
    `baseColorTexture` → 解码纹理 + 采样器参数（wrap/filter，glTF 默认 REPEAT+mipmap）
  - **光**：仅含光的节点直接成为引擎光对象（无隐形代理盒）；带网格的光节点挂子光
  - **层级**：本地 TRS 进场景图（世界由图合成），纯变换/相机节点创建后**置为不可见**
  - **相机**：采纳文档首个相机（世界矩阵求位姿 + yfov）；**每次加载自动加 `gltfN_` 前缀**，
    多文档共存不冲突
  - 错误路径：解析失败/上传失败**不产生半成品对象**
- 测试：`gltf_scene.rs` **7 项**（层级+几何+材质、纹理与采样器默认值、点光、负缩放、
  前缀防冲突、空网格报错、解析期访问器报错）；e2e **+1**
  （`examples/rust/gltf-box.html`：`BoxTextured.glb` → 1 网格 + 1 纹理 + `standard` +
  drawn=1 + program 2 + 3,249 色）
- WASM 体积 598 → **913 KB**（引入 `boxengine-loader`：serde_json + png + jpeg-decoder）

#### glTF 动画与 CPU 蒙皮（P2-A4）
- **动画核心**（`boxengine-core/src/animation.rs`）：
  - `Interpolation`（Step/Linear/CubicSpline）、`TrackPath`（translation/rotation/scale/weights）、
    `KeyframeTrack` 采样（四元数最短弧插值）、`Clip`、`Action`、`AnimationMixer`
  - Mixer：`play/stop/pause/seek/speed/loop/weight`，同名 clip 的整组控制
    （`pause_clip` / `set_clip_speed` / `set_clip_loop` / `seek_clip` / `clip_time`），
    多动作按权重累积，支持 Once/Repeat/PingPong；**14 项单元测试**
- **加载器蒙皮解析**（`boxengine-loader/src/gltf.rs`）：
  - `skins`：`joints`、`skeleton`、`inverseBindMatrices`（缺省单位矩阵，数量/关节越界校验）
  - `JOINTS_0`（u8/u16，禁止 normalized）与 `WEIGHTS_0`（VEC4）成对解码到
    `GltfPrimitive.joints/weights`，顶点数不一致直接报错
  - 测试 **+4**（loader 包累计 35 项集成测试）
- **引擎动画接入**（`boxengine-wasm`）：
  - `gltf_scene.rs` 把动画通道解析为 `LoadedClip{name, tracks}`，
    目标已映射为引擎对象名；不支持的通道/损坏采样器跳过而不是整份加载失败
  - 蒙皮节点在加载时为**每个节点上传独立网格副本**（关节矩阵是逐实例状态），
    并返回 `LoadedSkinBinding{object, joints, inverse_bind}`；关节不在已发射场景中则跳过
  - `ObjectStore` 新增 `SkinBinding`；`WebGl2Renderer` 新增
    `upload_skinned_mesh_data` / `update_skinned_mesh`
  - **CPU 线性混合蒙皮**（`geometry::skin_vertices`）：位置/法线按权重变换，
    UV 取静止姿势；权重和为 0 的顶点保持静止姿势；更新后重算 AABB 并
    `bufferSubData` 回 VBO，视锥剔除/拾取立即使用新包围盒
  - 渲染顺序：`dispatch_before_render` → `mixer.update(dt)` → 写回节点 TRS →
    `update_world_transforms` → `inverse(meshWorld) × jointWorld × inverseBind` →
    蒙皮 VBO 更新 → 重建实例；`dt` 上限 0.25s，避免后台标签页跳帧
  - WASM API：`animation_count/name/duration/time`、`play/pause/stop_animation`、
    `set_animation_time/speed/loop`、`is_animation_playing`、`skin_count`
- **夹具**：`tools/make-rigged-fixture.mjs` 本地生成 `RiggedBar.glb`
  （2 骨骼 / 8 顶点 / 两个 1 秒动作：Bend 绕 Z、Sway 绕 Y），已入仓 loader fixtures 与 `examples/rust/assets/`
- 新 demo：`examples/rust/gltf-animation.html`（`BoxAnimated.glb` 播放/暂停/定位）、
  `examples/rust/rigged-bar.html`（骨骼弯曲，点击/空格切换动作）
- 测试：`gltf_scene.rs` **+2**（蒙皮绑定/动画轨道解析、BoxAnimated 双轨道）、
  `animation.rs` **14 项**、`geometry.rs` 蒙皮 **+3**（权重混合、逆转置法线、越界关节回退）；e2e **+2**：
  节点动画 seek 0s→1.25s 帧哈希变化，蒙皮静止→弯曲→切换 Sway 帧哈希变化（前景 26,732 px）
- WASM 体积 913 → **953 KB**

#### Morph targets（P2-A5）
- **动画核心**（`boxengine-core/src/animation.rs`）：
  - `MAX_COMPONENTS` 4 → **16**，四元数混合/归一化改为只读写前 4 个分量，
    `weights` 轨道可容纳最多 16 个 morph target 的分量
  - 新增 6 分量 weights 轨道采样测试（多目标按分量线性插值）
- **加载器 morph 解析**（`boxengine-loader/src/gltf.rs`）：
  - `GltfPrimitive.morph_targets: Vec<GltfMorphTarget>`：`POSITION`/`NORMAL`/`TANGENT`
    逐顶点 **delta** 解码；缺 `POSITION` 的目标补零，其余属性缺省为空
  - `GltfMesh.weights`（默认权重）与 `GltfNode.weights`（节点覆盖）解析；
    校验同一 mesh 各图元目标数一致、默认/节点权重数量与目标数一致、
    目标数不超过 `MAX_COMPONENTS`
  - 测试 **+2**（目标 delta/默认权重来源、权重数量不匹配报错）
- **引擎 morph 接入**（`boxengine-wasm`）：
  - `gltf_scene.rs`：morph 节点使用**独立网格副本**；`LoadedMorphBinding{object,
    target_count, weights}`；`weights` 动画通道不再跳过，分量数必须等于目标数
  - `ObjectStore` 新增 `MorphBinding` 与权重读写；`WebGl2Renderer` 新增
    `MorphMeshData` / `set_morph_targets` / `update_deformed_mesh`
  - **CPU morph**（`geometry::apply_morph`）：`base + Σ(delta × weight)`，
    法线混合后重新归一化；**先 morph 后蒙皮**，两者共用一次 VBO 子上传
  - WASM API：`morph_count`、`morph_object`、`morph_target_count`、
    `morph_weight`、`set_morph_weight`、`set_morph_weights`
- **夹具**：`tools/make-morph-fixture.mjs` 本地生成 `MorphBar.glb`
  （4×4 网格 / 2 目标 Wave+Pinch / 2 秒权重动画，节点覆盖与 mesh 默认权重各一）
- 新 demo：`examples/rust/morph-targets.html`（播放权重动画；点击/空格冻结并手动扫权重）
- 测试：`gltf_scene.rs` **+1**（目标上传/权重来源/weights 轨道）、
  `geometry.rs` morph **+1**（位置/法线混合、缺省权重、形状校验）、e2e **+1**
  （静止/波形/收窄/混合四种权重帧哈希两两不同，权重 API 边界）
- WASM 体积 953 → **964 KB**

#### Draco 压缩（P2-A6）
- **纯 Rust Draco 解码**（`boxengine-loader/src/draco.rs`）：
  - 新增依赖 `draco-core 2.5`（decoder-only，Apache-2.0，零 C/C++ 依赖）；
    encoder 仅作为 dev-dependency 用于夹具生成与往返测试，**不进入 WASM**
  - 解析 `KHR_draco_mesh_compression.extensions.bufferView/attributes`，
    基元 accessor 仅作占位（无 `bufferView`）
  - 按 Draco unique id 映射 glTF 语义：POSITION/NORMAL/TANGENT/TEXCOORD_0/
    COLOR_0/JOINTS_0/WEIGHTS_0；TANGENT 3 分量补 `w=1`，COLOR 3 分量补 alpha
  - 整数属性按 `normalized` 标志缩放（`read_f32s` 本身只做类型扩宽），
    JOINTS 保持原始整数；索引来自解码后的 face → point
  - 解码上限：4M 点 / 8M 面 / 256MB 属性字节；空流、非三角面、
    缺 POSITION、越界索引、截断流均有明确错误
  - Draco 与 morph targets 组合被明确拒绝；`extensionsUsed` 缺失时自动补记
- **引擎接入**：`GltfPrimitive.draco` 标记来源，`GltfLoadReport.draco` 计数，
  WASM API 新增 **`draco_count()`**；解码后的网格走原有上传/材质/渲染路径
- **夹具**：`crates/boxengine-loader/examples/make_draco_fixture.rs` 生成
  `DracoSphere.glb`（24×12 球体 / 325 顶点 / 1,728 索引；GLB **3.2 KB**，
  未压缩流约 17.3 KB，**7.8×** 压缩）
- 新 demo：`examples/rust/draco-model.html`（纯 Rust 解码，无 JS Draco 模块）
- 测试 **+6**：`draco.rs` **3 项**（全属性语义/normalized、缺映射、截断流）、
  `test_gltf.rs` **+2**（球体全流解码、非三角拒绝）、`gltf_scene.rs` **+1**
  （解码结果上传为引擎网格）；e2e **+1**（3.2KB GLB → 前景 90,816 px / 3,316 色）
- WASM 体积 964 → **1116 KB**（+152 KB，预算 2.5MB 内）

#### KTX2 / Basis Universal（P2-A7）
- **纯 Rust 转码**（`boxengine-loader/src/ktx2.rs`）：
  - 新增依赖 `basisu 0.1`（Apache-2.0，纯 Rust Basis Universal 端口，
    `std + zstd` 特性；无 C/C++ 绑定）
  - 识别 KTX 2.0 magic；ETC1S / UASTC（含 Zstd 超压缩）逐 mip 转码为 RGBA8
  - 仅接受普通 2D 纹理：cubemap / 数组层 / video frame 明确拒绝；
    基尺寸上限 16384、解码总量上限 256MB
  - 校验每级输出长度，错误带 level 编号
- **glTF 接入**：
  - 解析 `KHR_texture_basisu.source`，覆盖核心 `texture.source`；
    缺失 `extensionsUsed` 时自动补记
  - `DecodedImage` 新增 `mips: Vec<Vec<u8>>` 与 `level_count()`；PNG/JPEG 为空，
    KTX2 填充完整 mip 链
- **渲染器 mips**（`webgl2.rs`）：
  - `upload_texture_mips` 校验每级尺寸，逐级 `texImage2D` 上传并设置
    `TEXTURE_MAX_LEVEL`；无内嵌 mip 时仍走原 `generateMipmap`
  - `TextureSlot` 保留 mip 像素，context restore 时整链重传
- **夹具**：`crates/boxengine-loader/examples/make_ktx2_fixture.rs`（imgio 仅作
  dev-dependency 编码 ETC1S）生成 `Ktx2Cube.glb`：128×128 棋盘渐变 +
  **8 级 mip**，KTX2 **2.3 KB**（原始 RGBA 64 KB），GLB **4.6 KB**
- 新 demo：`examples/rust/ktx2-texture.html`（KHR_texture_basisu 立方体）
- 测试 **+6**：`ktx2.rs` **3 项**（UASTC+Zstd、ETC1S、容器 magic）、
  loader **+2**（Basis 转码 + mip 链/两种棋盘色、容器 magic 错误）、
  `gltf_scene.rs` **+1**（KHR_texture_basisu 绑定 + 7 级 mip 上传）；
  e2e **+1**（4.6KB GLB → 前景 41,611 px / 11,197 色，暖冷棋盘各约 1.9 万 px）
- WASM 体积 1116 → **1954 KB**（+838 KB，预算 2.5MB 内）

#### EXT_meshopt_compression（P2-A8）
- **纯 Rust meshopt 解码**（`boxengine-loader/src/meshopt.rs`）：
  - 新增依赖 `meshopt-pure 1.3`（MIT，纯 Rust meshoptimizer 端口，含 wasm SIMD）
  - `ATTRIBUTES`：顶点编解码 + `OCTAHEDRAL` / `QUATERNION` / `EXPONENTIAL` 滤波
  - `TRIANGLES` / `INDICES`：索引编解码与索引序列，支持 u16/u32
  - 单 bufferView 解码上限 512MB；未知 mode/filter、非法 stride 明确报错
- **loader 接入**：
  - `JsonBufferView.buffer/byteLength` 改为可选（扩展为 required 时可省略 fallback）
  - 解析 `EXT_meshopt_compression` 的 `buffer/byteOffset/byteLength/byteStride/
    count/mode/filter`；解析期一次性解码全部压缩 bufferView
  - accessor/sparse 读取统一经 `view_slice`：优先使用解码结果，否则回退原缓冲区
  - `GltfDocument.meshopt_buffer_views` 暴露计数；`extensionsUsed` 缺失时自动补记
- **引擎接入**：`GltfLoadReport.meshopt` + WASM API **`meshopt_count()`**
- **夹具**：`crates/boxengine-loader/examples/make_meshopt_fixture.rs` 生成
  `MeshoptSphere.glb`：153 顶点 / 768 索引 / 4 个压缩 bufferView
  （POSITION、OCTAHEDRAL NORMAL、UV、索引），GLB **3.9 KB**（未压缩 6.7 KB，**3.1×**）
- 新 demo：`examples/rust/meshopt-model.html`
- 测试 **+6**：`meshopt.rs` **4 项**（顶点、OCT 滤波、索引/序列、错误路径）、
  loader **+1**（球体四视图解码 + 法线单位化）、`gltf_scene.rs` **+1**
  （解码结果上传为引擎网格）；e2e **+1**（3.9KB GLB → 前景 80,054 px / 1,796 色）
- WASM 体积 1954 → **1975 KB**（+21 KB，预算 2.5MB 内）

#### LoadingManager（P2-A9）
- **TS 加载管理器**（`js/src/LoadingManager.ts`，从 `js/src/index.ts` 导出）：
  - 流式读取 `Response.body`，按 `Content-Length` 汇报字节级进度；
    `onStart/onProgress/onLoad/onError/onAbort/onComplete`
  - `load` / `loadAll` / `loadText` / `loadJson`
  - **取消**：`abort(url)` / `abortAll()`，支持外部 `AbortSignal`；
    取消与错误分开统计
  - **缓存**：成功后按 URL 缓存 `ArrayBuffer`（`hasCache` / `getCached` /
    `deleteCache` / `clearCache`）；并发同 URL 请求共享同一个 Promise
  - `fetchImpl` 可注入，便于单测与限速 demo；`dispose()` 终止并清空
- **demo**：`examples/rust/loading-manager.html` —— 进度条、文件/字节统计、
  Reload cached、Cancel、Clear cache；加载 4 个既有 GLB（含 KTX2/meshopt/Draco）
- 测试 **+8**：Vitest **7 项**（流式进度与缓存、并发去重、取消统计、HTTP 失败、
  文本/JSON、dispose、驱逐与外部 signal）+ e2e **+1**（4 文件 14.9KB →
  进度 100%；缓存重载 fetches 保持 4 / cacheHits 4；取消 4 个在途请求、0 失败）
- WASM 体积不变（纯 TS 层）

#### Worker 预解码（P2-A10）
- **Rust 预解码入口**（`crates/boxengine-wasm/src/preprocess.rs`）：
  - `preprocess_gltf(bytes)`：无 GL 上下文解析 GLB、解码 Draco/meshopt、
    转码 PNG/JPEG/KTX2 图像，返回 bincode 序列化的 `GltfDocument`
  - `GltfDocument` / `DecodedImage` 等加载结构新增 serde 序列化；
    `decoded_images` 与 `images` 平行，主线程优先使用
  - 新 WASM API **`load_gltf_prepared(bytes)`**：只反序列化 + 上传，不再做资产解码
  - `load_gltf` 与 `load_gltf_prepared` 共享 `adopt_gltf` 路径
- **Worker / 客户端**：
  - `js/gltf-worker.js`：Worker 内 WASM 初始化、fetch、`preprocess_gltf`，
    结果以 Transferable 返回
  - `js/src/GltfWorkerClient.ts`：请求 id 映射、错误透传、`dispose()`；
    `PreparedGltf { bytes, decodeMs, sourceBytes }`
- **demo**：`examples/rust/worker-decode.html` —— Worker 预解码 4 个 GLB
  （KTX2/meshopt/Draco/蒙皮），主线程只调用 `load_gltf_prepared` 并摆放模型
- 测试 **+9**：Rust `preprocess.rs` **3 项**（KTX2 图像、Draco/meshopt 几何、
  坏输入）、`gltf_scene.rs` **+1**（预解码图像跳过 payload 解码）、
  `GltfWorkerClient` **5 项**（成功/错误/未知 id/dispose/不重复 resolve）；
  e2e **+1**（4 文件 14.6KB → 预解码包 116.6KB；Worker 23.2ms；主线程 3 次加载
  合计 7.5ms、最大 7.1ms、**0 个 long task**）
- WASM 体积 1975 → **2026 KB**（+51 KB，预算 2.5MB 内）

#### 动画运行时与 glTF 导入（P2-B1/B5）
- **`AnimationMixer` 运行时 API**：clip 名称/时长查询、播放/暂停/停止/定位、
  速度/循环模式、活动 action 计数；`LoadedClip` 的轨道目标直接映射到引擎对象名
- **glTF 动画导入**：`BoxAnimated` 的节点 TRS 轨道与 `RiggedBar` 的两段骨骼动作
  均可直接播放；两个 e2e 分别验证 seek 帧哈希变化与 Bend/Sway 动作切换
- 核心 `animation.rs` 现 **25 项单测**（新增属性桶、运行时 clip、fade/crossfade、
  事件跨越、seek/反向播放）

#### 运行时属性绑定与动作混合（P2-B2/B3）
- **属性绑定通道**（`crates/boxengine-wasm/src/animation_binding.rs`）：
  - `TrackPath::Property(u16)` 作为不透明混合桶，`position`/`scale` 分量、
    `color`/`emissive` 分量、`intensity`/`range`/`metallic`/`roughness`/
    `shininess`/`visible` 均为独立通道；整通道（`position`/`scale`/`rotation`/
    `weights`）继续复用现有 TRS/weights 路径
  - 属性名大小写不敏感，支持 `translation`/`quaternion`/`colour` 别名与分量
    后缀（`position.y`、`color.r`）；非法名称、值数量不符、对象类型不匹配
    （如给网格绑 `intensity`）全部拒绝
  - 绑定注册表在引擎生命周期内复用 id；图属性（位置/缩放分量、可见性）
    经 `graph_mut` 写回，颜色/材质/灯光经 `ObjectStore` 写回
- **动作混合与事件**（`boxengine-core` + WASM）：
  - `Action` 新增 `fade: Option<Fade>`，`fade_in`/`fade_out`/`cross_fade`
    （含 `cross_fade_clips`）按 mixer 时间推进；淡出归零后 action 死亡，
    显式 `set_animation_weight` 取消淡入淡出
  - `Clip` 新增事件标记（排序、非法时间/空名拒绝）；`update_animation`
    检测 Step/Linear 循环跨越，`Once`/`Repeat`/`PingPong` 均正确触发，
    `dt=0`、seek、反向播放不触发；单次最多 1024 条
  - WASM API：`create_animation_clip`、`add_property_track`、
    `fade_in_animation`、`fade_out_animation`、`cross_fade_animation`、
    `set_animation_weight`/`animation_weight`/`animation_action_count`、
    `add_animation_event`、`drain_animation_events`（JSON）
- **emissive 改为真实自发光颜色**：WGSL `scene_fs` 新增
  `u_emissive`（binding 31），不再复用 albedo；WebGL2 `SceneInstance` 逐实例
  上传 `emissive`，`ProgramKey` 仅在自发光非零时选择对应变体
- **demo**：
  - `examples/rust/animation-properties.html`：运行时 clip 驱动灯光强度/颜色/
    范围、物体颜色/自发光/粗糙度/缩放/位置/可见性，并显示事件计数
  - `examples/rust/animation-blend.html`：`RiggedBar` Bend/Sway 双动作，
    1 秒 crossfade、权重读数与 clip 事件
- **测试**：`animation_binding.rs` **7 项**（解析/别名/注册表/颜色/自发光/
  材质/灯光/非有限值）；`pipeline.rs` **+1**（`u_emissive` 变体）；
  e2e **+2**（属性通道数值与帧哈希、三组姿势两两不同、crossfade 权重
  1→0.5→0、淡出 action 死亡、事件跨越）
- WASM 体积 2026 → **2051 KB**（预算 2.5MB 内）

#### 100 蒙皮角色性能验收（P2-B4）
- **新夹具生成器** `tools/make-rigged-crowd-fixture.mjs`：生成
  `examples/rust/assets/RiggedCrowd.glb` —— **980 顶点 / 1,824 三角形**的两骨骼
  刀片，权重在 y=0.65~1.35 间从根关节平滑过渡到子关节，仍由 Bend/Sway
  两个 1 秒 clip 驱动
- **demo** `examples/rust/animation-crowd.html`：把同一 GLB 独立加载 **100 次**
  （每次拥有独立 mesh slot、skin binding 与两个 clip，不是实例化复用），
  10×10 网格、逐角色颜色/相位，200 个 action 同帧更新；HUD 显示滚动中位
  fps、帧时间、同步渲染耗时与绘制数
- **浏览器实测（960×540，系统 Edge）**：中位帧 **16.70ms（59.9 fps）**，
  同步渲染 **5.4ms**（P95 5.8ms），100 skins / 200 clips / 101 draw calls，
  共 **98,000 顶点 / 182,400 三角形**，初始化 **76ms**
- **e2e +1**：断言 100 个蒙皮副本、200 个 clip、101 次绘制、中位 fps ≥30、
  渲染预算 <33ms、前景 >5,000 px；暂停后分别在 t=0 / 0.5s seek，Bend 的
  Z 旋转与 Sway 的 Y 旋转均 >0.2，两个时间点帧哈希不同（证明 CPU 蒙皮
  确实改变像素）
- WASM 体积不变（**2051 KB**，无新增 Rust 代码）

#### 物理扩展：胶囊 / 角色 / 触发器 / 关节（P2-C1/C6/C7/C8）
- **胶囊窄相（P2-C1）**：新增 `crates/boxengine-physics/src/capsule.rs`
  - Y 轴胶囊 vs 球（最近线段点）、盒（Minkowski 扩展 AABB + 夹取最近点）、
    解析平面、胶囊 vs 胶囊（双线段最近点）；统一返回**指向 A 外部**的法线、
    接触点与穿透深度
  - `contact.rs` 接入胶囊分支，替换“胶囊不支持”的旧测试
  - 测试 **4 项** + 动态胶囊落地（`dynamic_capsule_rests_on_ground`）
- **角色控制器（P2-C6）**：新增 `crates/boxengine-physics/src/character.rs`
  - 水平扫掠 + 最多 6 次滑动；盒体用**扩展 AABB 精确 TOI**，球/胶囊保守推进，
    平面解析求解
  - 台阶抬升（`step_height`，抬升点做重叠检测）、20° 坡面分类与滑动、
    地面吸附（`snap_distance`）、跳跃、天花板阻挡
  - 测试 **5 项**：落地、上楼梯、上斜坡、墙体阻挡、跳跃落地
- **关节（P2-C8）**：重写 `joint.rs` 并接入 `PhysicsWorld`
  - `fixed` / `fixed_at` / `hinge` / `slider` / `ball_socket` / **`distance`**
  - 世界锚点 → 局部锚点；平动顺序冲量 + Baumgarte 偏置 + 3 次位置投影；
    每帧 warm start；slider 单轴限位（单边累积冲量）
  - 反力 = 冲量/dt；`breaking_force` 超限时禁用关节并产生 `JointBreakEvent`
  - 明确边界：v1 无角动力学，hinge/ball 为锚点平动锁定（文档与 demo 均标注）
- **触发器与射线（P2-C7）**
  - 触发器对保留流形、跳过求解；每帧汇总 **Enter / Stay / Exit**（确定性排序）
  - `CollisionEvent` 新增 `started`（首次接触）与 `is_trigger`
  - `raycast` 新增胶囊解析求交，`RaycastHit` 携带 **body id**
- **WASM API**
  - `init_character` / `character_move` / `character_jump` /
    `character_position` / `character_set_position` / `character_grounded`
  - `add_joint` / `remove_joint` / `joint_count` / `joint_reaction_force` /
    `joint_break_event_count` / `get_joint_break_event`
  - `set_physics_trigger` / `trigger_event_count` / `get_trigger_event` /
    `physics_body_name`；`raycast` 末位新增 body id，`raycast_hit_body(_name)`
  - `set_physics_use_gravity`、`add_static_plane`（角色斜坡/解析平面）；
    `inferred_collider` 支持 `capsule` 图元
  - `physics_step_stats` 第 6 位新增关节数；`get_collision_event` 追加
    `started` / `is_trigger`
- **demo**
  - `examples/rust/physics-character.html`：0.35m 台阶 + 20° 解析平面斜坡，
    自动角色走楼梯→跳跃→斜坡；测试钩子可确定性驱动
  - `examples/rust/physics-joints.html`：distance 摆锤 + slider 滑门（±1.4m 限位）
    + 触发器 + 射线 + 断裂/铰链自检
- **测试**：新增 `crates/boxengine-physics/tests/test_physics_extensions.rs`
  **9 项**（动态胶囊、胶囊射线、fixed/hinge/ball/slider/distance、断裂、
  触发器三态、`started`）；e2e **+2**（角色楼梯/跳跃/斜坡、摆锤/滑门/
  触发器/射线/断裂/hinge）
- **浏览器实测**：角色楼梯终点 (2.75, 2.21) 贴地、跳跃峰值 1.70m、
  斜坡 y=3.73；滑门 x=5.33（限位 1.4）、射线 `door`@5.94、触发事件 86 条、
  断裂 1 次；WASM 体积 2051 → **2095 KB**（预算内）

### Changed
- 版本号 `0.3.0-p1` → `0.4.0-p2`

#### `.boxscene` 格式与后端 SDK（P2-D1/D2/D3/D4）
- **格式与双端校验（P2-D1）**：新建 `crates/boxengine-format`
  - `.boxscene` v1 类型模型（`version/meta/engine/scene/assets`、节点层级、
    6 种几何、材质、4 类灯光、透视相机、资产清单）+ **规范序列化**
    （缺省字段跳过、规范化默认值，保证输出可重新通过校验）
  - 结构化校验：`Issue{code,path,message}` + `Validation{errors,warnings}`；
    **31 个错误码 / 5 个警告码**；未知字段只警告；资产 URL 统一安全规则
    （相对路径、无 scheme、无穿越、**百分号解码后复查**）
  - 运行时映射：`geometry_mesh_name` / `geometry_scale`（几何参数 → 单位图元缩放）
  - **共享夹具 `testdata/boxscene/cases.json`（32 条）**：Rust 与 TypeScript
    对每条断言相同的 `ok`、错误码集合、警告码集合
  - `boxengine-format` 测试 **9 项**；TS 校验器 `js/src/format/boxscene.ts` 测试 **41 项**
- **WASM 运行时（P2-D1）**
  - `boxscene_validate(json)` → `{ok,errors,warnings}`（不改状态）
  - `boxscene_load(json)` → 校验 → 清空场景 → 应用节点/层级/灯光/相机/材质/
    背景/阴影；失败抛出同结构 JSON 且**不动场景**
  - `boxscene_warnings()`、`create_group()`（不绘制的层级节点）、
    `set_camera_clip()`、`set_material_emissive()`
  - Group 节点在重建场景实例与拾取时跳过；任一方向光 `castShadow` 开启全局阴影
- **Node SDK（P2-D3）**：`@boxuniverse/boxengine/node`
  - `SceneBuilder`：`addGroup/addBox/addSphere/addPlane/addCylinder/addCone/addCapsule`、
    三类灯光、`setCamera`、资产清单、`parent` 层级；`build()` 幂等、
    `buildValidated()`/`toJSON()` 抛 `BoxSceneError`（带 issues）
  - `renderPage(scene, options)`：自包含 HTML（画布 + 内联 JSON 的 HTML 安全转义 +
    `boxscene_validate`/`boxscene_load` + HUD + `window.__boxscene` 钩子）
  - 主入口导出 `validateBoxScene` / `SceneBuilder` / `renderPage`；
    `package.json` 新增 `./format` 与 `./node` 子路径导出
- **PHP SDK（P2-D2）**：`php/` 重写
  - `SceneBuilder` 输出 `.boxscene` v1，`validate()` 使用与 Rust/TS **相同的错误码**
  - `Engine::page($scene, $options)` **一行生成可交互页面**；`renderPage` /
    `renderCanvas` / `renderInitScript` / `generateSceneScript` 全部改为
    `boxscene_validate` + `boxscene_load` 语义；canvas id 强制 `[A-Za-z0-9_-]+`
  - `php/autoload.php` 免 Composer；`php/README.md` 使用文档
- **资产安全（P2-D4）**
  - `js/src/node/assets.ts`：`resolveAssetPath` / `readLocalAsset` /
    `readSceneAssets` / `fetchAsset` / `isPrivateHost`
    - 路径：穿越、编码穿越、反斜杠、绝对路径、盘符、**符号链接逃逸**（realpath 前缀检查）
    - 大小：`stat` 前置上限 + 读后二次校验 + 清单总量上限
    - 远程：默认 `remote_blocked`；开启需 `allowRemote` + `allowedHosts`；
      私网/回环默认拒绝（SSRF）；`timeoutMs` 经 `AbortController` 中断
  - `php/src/AssetLoader.php`：只读本地（无网络面 → 无超时/SSRF 面）、
    `realpath` 包含检查、扩展名白名单、`filesize` 前后双重上限、清单总量上限
  - 恶意输入测试：`js/tests/node-sdk.test.ts` **32 项**（含本地 HTTP 服务的超时/超大/404 用例与跨语言一致性）、`php/tests/run.php` **21 项**
- **demo**
  - `examples/rust/boxscene.html` + `boxscene.scene.json`：Node SDK 生成
    （`tools/build-boxscene-demos.mjs`，`esm-ext-loader.mjs` 支持直接加载 `js/dist`）
  - `examples/php/boxscene.html` + `boxscene.scene.json`：PHP SDK 生成
    （`php php/examples/boxscene.php`）
  - 两份 `scene`/`assets` **深度相等**（跨语言一致性），并通过 TS 校验器
- **测试**：Rust **+9**（`boxengine-format`）、Vitest **+73**
  （`boxscene.test.ts` 41 + `node-sdk.test.ts` 32）、e2e **+3**
  （`js/e2e/sdk-demos.spec.ts`：两个 SDK 页面 + 提交产物一致性）、
  PHP **21 项**（`php/tests/run.php`，含提交产物漂移检查）
- **工具链**：`build.bat` 在存在 `php` 时执行 PHP 测试套件；
  demo 清单新增 `examples/php/boxscene.html` 的 `php-generated-wasm` 判定
- **文档**：新增 `docs/BOXSCENE.md`（字段表、31+5 个错误码、安全策略、验收记录）、
  `php/README.md`；计划 §P2-D 全部 ✅、G2 退出标准勾选 4 项
- WASM 体积 2095 → **2187 KB**（预算 2.5MB 内）；demo 清单 **167 页 / 154 demo**
  （real 35）；能力矩阵 **74 项（70 real）**

#### GPU 实例化：100k 实例 / 1 次 draw call（P3-1 / P3-2）
- **着色器（WGSL 仍是唯一源码）**
  - 新增 `crates/boxengine-shader/src/wgsl/scene_vs_instanced.wgsl`：实例矩阵以
    **4×vec4 属性（location 4-7）**、颜色+可见性以 **vec4（location 8，divisor 1）** 输入，
    `u_model` 仍是组变换（整组可挂父节点、可整体移动）
  - `scene_vs.wgsl` 同样声明 location 3 并写入中性 `vec4(1)`，使**任一顶点着色器都能与任一片元变体链接**
  - 片元着色器**不新增变体**：用运行时 uniform `u_instanced`（binding 32）门控逐实例着色与
    隐藏实例的 `discard`。**实测对比**：按变体翻倍是 2489 KB，改为 uniform 门控后 **2218 KB**
    （省 271 KB），片元库仍是 32 个变体
- **渲染器（`webgl2.rs`）**
  - `SceneInstanceGroup`：组变换、材质、逐实例矩阵/颜色、`count`、版本号、并集包围体
  - `InstancedBinding`：每组独立 VAO（克隆网格布局 + 追加实例属性）+ 矩阵 VBO + 颜色 VBO，
    `vertex_attrib_divisor(..., 1)`；仅在 `version` 变化时 `bufferSubData`，容量按 2× 增长
  - `draw_scene` 新增第 3 个 pass：**每组一次 `drawElementsInstanced`**；程序变体经
    `ProgramKey::with_instanced(true)` 复用同一片元库；组消失时自动回收 GPU 资源
  - `SceneStats` 新增第 3 项 `instances`（已绘制实例数），`scene_stats()` 返回 `[drawn, culled, instances]`
  - `renderer_info()` 计入实例化 VAO/VBO
- **CPU 簿记（`instanced.rs`，纯 Rust + 8 项单测）**
  - 不变量：`matrices = capacity×16`、`colors = capacity×4`、`count ≤ capacity`；
    `set_matrices` / `set_colors` / `set_count` / `set_transform` / `set_color` / `set_visible`
    全部重算包围体并递增版本号；容量自动增长，硬上限 **500 000 实例 ≈ 40 MB**
  - 包围体 = 每个实例矩阵变换网格 AABB 后取并集（P3-2），直接喂给视锥测试
- **WASM API**：`create_instanced` / `set_instance_matrices` / `set_instance_colors` /
  `set_instance_count` / `set_instance_transform` / `set_instance_color` /
  `set_instance_visible` / `instance_count` / `instance_capacity` / `instance_matrix` /
  `instance_bounds` / `instance_group_count` / `instance_error`（失败原因可读）
  - `remove_object` / `clear_scene` / `destroy` 同步清理实例组
- **demo** `examples/rust/instances.html`：**400×250 = 100 000** 个方块，HSL 渐变逐实例颜色、
  正弦高度起伏、单次批量上传（矩阵 6.4 MB + 颜色 1.6 MB），相机环绕
- **测试**：`boxengine-shader` **+1**（10 项：变体数不翻倍、双顶点着色器链接约定、属性位置）、
  `boxengine-wasm` **+8**（`instanced.rs`：矩阵/颜色/可见性/版本/容量/索引/包围体/回读）；
  e2e **+1**（100k 实例单次绘制、隐藏一半前景 33.9%→28.2%、`set_instance_count`、
  单实例变换回读、相机背向时整组剔除、**59.5 fps**）
- **边界**：实例组**不参与阴影投射**（阴影 pass 仍只吃普通实例）；法线对实例矩阵按线性映射
  后归一化，非均匀实例缩放会轻微偏斜；暂不支持逐实例贴图；硬上限 500k 实例
- Rust 测试 **342 → 351**、e2e **41 → 42**；WASM 体积 2187 → **2218 KB**（预算内）；
  demo 清单 **168 页 / 155 demo**（real 36）；能力矩阵 **76 项（72 real）**

#### 视锥裁剪开关 / 距离 LOD / 绘制排序（P3-4 · P3-5 · P3-7）
- **视锥裁剪接入渲染管线（P3-4）**
  - `WebGl2Renderer::set_frustum_culling(bool)` 全局开关：逐对象 `frustum_culled`
    决定对象**是否参与**裁剪，这个开关决定整趟 pass **是否执行**测试
  - WASM：`set_frustum_culling` / `frustum_culling_enabled`
  - **实测（`scene-grid`，1025 对象）**：开启 drawn **951** / culled **74** →
    关闭 drawn **1025** / culled **0**；两帧 `distinct` 均为 **3970** ——
    画面逐像素一致，省的只是工作量
- **距离 LOD（P3-5）**：新模块 `crates/boxengine-wasm/src/lod.rs`（**6 项单测**）
  - 每对象最多 **8 级**阶梯，按距离升序插入（重复阈值/超上限/未知网格均报错）；
    `active()` 取「距离 ≥ 阈值」的最后一级，阈值**闭区间**
  - 级别引用内置图元或**已上传网格**，切换只是每帧一次 `SceneMesh` 赋值，零缓冲抖动；
    包围体随级别切换，裁剪结果同步正确
  - WASM：`add_lod_level` / `lod_level` / `lod_level_count` / `lod_active_mesh` /
    `clear_lod_levels` / `lod_error`；`remove_object`/`clear_scene`/`destroy` 清理
  - **demo `examples/rust/lod.html`**：JS 生成 32×16 与 8×4 两级 UV 球并上传，
    相机 12–60m 往返；**实测** 10m→`rock_hi`、60m→`rock_lo`，
    **帧哈希 936899560 → 3776445167**、色数 **730 → 72**
- **绘制排序与状态切换统计（P3-7）**
  - `rebuild_scene_instances` 改为按 `(renderOrder, ProgramKey, meshSlot)` 稳定排序
    （不透明 + 深度测试，顺序自由）；`set_draw_sorting(false)` 退回原始顺序用于 A/B
  - `StateStats { program_switches, mesh_switches, texture_binds, draws }` 每帧统计，
    WASM `state_stats()` 返回 `[程序切换, VAO 切换, 纹理绑定, draw call]`
  - **demo `examples/rust/state-stats.html`**：16×16 网格按 `index%4` 交错 4 种着色、
    `index%2` 交错盒/球；**实测** 257 次绘制下 **排序 9 次切换（prog 4 + VAO 5）** vs
    **不排序 384 次（prog 192 + VAO 192）**，画面不变（distinct 3270 一致）
- **测试**：e2e **+2**（LOD 距离切换与错误路径、排序 A/B）+ 扩展裁剪用例（开/关对比）；
  `boxengine-wasm` **+6**（`lod.rs`）
- **边界**：LOD 只作用于普通对象（实例组仍用单网格）；排序只重排不透明绘制；
  LOD 阈值按相机到**对象原点**的距离（非包围球）
- Rust 测试 **351 → 357**、e2e **42 → 44**；WASM 体积 2218 → **2228 KB**（预算内）；
  demo 清单 **170 页 / 157 demo**（real 38）；能力矩阵 **79 项（75 real）**

#### 对象池 / GPU timer / 内存追踪（P3-6 · P3-8 · P3-9）
- **对象池（P3-6）**：`js/tests/object-pool.test.ts` **10 项**
  - 热路径契约：预热后 **10 000 次 acquire/release = 0 次工厂调用**（无分配 → 无 GC 峰值）
  - 溢出按需分配、`maxSize` 硬上限（20 进 4 出）、双释放与外来对象免疫、`releaseAll`、
    `prewarm`/`shrink` 边界、`Vec3Pool` 回收清零、`Mat4Pool` 恒等矩阵、`AutoPool` 立即回收
    与 `cleanup()` 超时回收（`vi.useFakeTimers({ toFake: ['Date'] })`）
  - 渲染侧同步去掉每帧分配：`rebuild_scene_instances` 改用**帧级 scratch**
    （`instance_scratch` 复用，1k 对象不再每帧 `Vec::with_capacity` ≈100 KB）
  - 排序逻辑抽成纯函数 `sort_scene_instances(items, by_state)` 并补 **4 项单测**
    （16 个交错对象折叠到 ≤4 段、renderOrder 优先、关闭排序等价恒等、同键稳定）
- **GPU timer（P3-8）**
  - `GpuTimer`：`EXT_disjoint_timer_query_webgl2`，单查询对象复用、`begin/end` 成对、
    结果异步轮询、**disjoint 结果丢弃并计数**；扩展缺失或 `beginQuery` 被拒时降级为
    `supported=false`
  - context lost/restore 自动复位（句柄作废不释放）；`dispose()` 释放查询
  - WASM：`gpu_timer_supported()` / `gpu_frame_time_ms()`（不支持返回 **-1**，绝不编造）/
    `gpu_timer_disjoint_count()`
  - 面板：`state-stats.html` HUD 显示 `gpu time / disjoint / wasm heap`
  - **实测**：本机 headless Edge 无该扩展 → `n/a`（-1）与 `disjoint=0` 断言通过
- **内存追踪（P3-9）**
  - WASM `memory_stats()` = `[wasm堆字节, 对象数, 实例组数, 实例总容量, LOD梯子数, 纹理数, 上传网格数, 场景实例数]`
    （堆大小取自 `WebAssembly.Memory.buffer.byteLength`）
  - e2e 压测（`scene-grid`）：300 次「建网格 + 挂 LOD + 销毁」+ 40 个实例组（**真实渲染过一次**）
    再全部销毁 → 对象回到 1025、组 0、LOD 0、**堆 +0 KB**、**VAO 10 → peak 50 → 10**、buffer 回到基线
  - 说明：CI 用「短时压测 + 增长预算」代替计划里的 10 分钟人工观察；wasm 线性内存只增不减，
    因此断言的是**上界**而非回落
- **边界**：GPU timer 需要 GPU 进程与扩展（软件渲染/无头环境如实报 n/a）；对象池覆盖 JS 侧与
  渲染 scratch，JS 堆本身仍由 V8 管理
- Rust 测试 **357 → 361**、Vitest **218 → 228**、e2e **44 → 45**；WASM 体积 2228 → **2231 KB**；
  能力矩阵 **79 → 82 项（78 real）**

#### PMREM / IBL / 环境贴图（P3-10）
- **CPU 环境模块**：新 `crates/boxengine-wasm/src/environment.rs`（**10 项单测**）
  - 程序化 **equirect HDR** 预设 `studio` / `sunset` / `night`（512×256，`f32` 线性辐射），
    含太阳盘、地平线渐变与室内亮带；无外网资产
  - `EnvironmentSource` 尺寸/字节/NaN 校验、**bilinear** 采样、FNV-1a 哈希、方向↔UV
    （`u=atan2(z,x)/2π+0.5`，`v=asin(y)/π+0.5`）、`f32→f16`、HDR/LDR 转换与 mip 规划
- **GPU 烘焙**：新 `crates/boxengine-wasm/src/environment_gpu.rs`
  - **GGX 预过滤 cubemap**：128² 基级 + **6 级 mip**（128→4），逐面逐 mip 渲染，
    每级对应一个粗糙度步长；`textureSampleLevel` 按 `roughness × (levels-1)` 取样
  - **irradiance cube 32²**（余弦卷积，Lambert/Phong 漫反射与 Standard 漫反射共用）+
    **split-sum BRDF LUT 128²**（`F0·A+B`，Standard 高光）
  - 优先 `RGBA16F`；缺少 `EXT_color_buffer_float` 时同一套 pass 回退 `RGBA8`（`hdr=false`）；
    源纹理 `generateMipmap` 失败探测后回退 `source_max_lod=0`；烘焙失败用 Guard 回滚全部临时资源
  - **资源定案**：烘焙后立即删除 3 个临时 program 与临时 FBO，`Environment` 只长期持有
    background program；有环境时 `renderer_info()` **+1 program / +4 textures / +1 VAO**
- **着色器**：4 个新 WGSL（`env_prefilter_fs` / `env_irradiance_fs` / `env_brdf_fs` /
  `env_background_fs`），`build.rs` 经 naga 转 GLSL ES 3.00；**不新增片元变体**，
  IBL 用运行时 uniform `u_env_enabled` 门控（binding 33–41，`u_env_intensity` / `u_env_specular_lods`）
  - Basic 无 IBL；Lambert/Phong 只加漫反射 irradiance；Standard 走 split-sum
    （预过滤高光 × BRDF LUT + irradiance × diffuse）
  - 天空背景为全屏三角形：逆视图投影重建世界射线、采样 equirect，深度测试/写入关闭，
    在场景前绘制；空场景也可只显示天空
- **WASM API**：`set_environment_preset` / `set_environment_pixels` / `set_environment_enabled` /
  `set_environment_intensity` / `set_environment_background` / `clear_environment` /
  `environment_supported` / `environment_active` / `environment_enabled` / `environment_intensity` /
  `environment_background` / `environment_info`（12 元）/ `environment_error`
  - `environment_info()` = `[supported, active, enabled, hdr, specular_levels, specular_base,
    irradiance_size, brdf_size, source_width, source_height, background, intensity×1000]`
  - context restore 用 CPU 侧保留的 equirect 重新烘焙；`clear_environment()` 释放全部长期资源
- **Demo**：`examples/rust/ibl.html`（6 粗糙度 × 3 金属度球阵、三预设、IBL/天空开关、
  强度滑杆、HUD、`window.__ibl` 测试钩子、`?static=1` 固定相机）
- **e2e**：`hdr=true levels=6@128 source=512x256`；IBL 关→开亮度 **17.4 → 54.5**、
  强度 0→2.5 **17.4 → 93.8**、天空 Δ **39.2**、反射 Δ **76.3**、9,761 色 / 前景 **49.9%**；
  天空仅 **+1 draw**；与方向光阴影 + ACES 色调映射同帧组合；`clear_environment()`
  精确归还 **4 纹理 / 1 程序 / 1 VAO**，再次烘焙恢复
- **修复**：IBL sampler uniform 若只在有环境时赋值，未赋值时默认 unit 0，会与纹理 demo 的
  unit 0 形成「同单元不同类型 sampler」→ draw 被 WebGL2 拒绝（棋盘贴图整片消失）。
  现于**程序创建时**固定 irradiance/specular/BRDF = unit 3/4/5，并写入关闭态默认值，
  使任何程序在有/无环境时都可绘制
- **边界**：场景 target 仍是 **RGBA8**，HDR 天空与高光在 tone mapping 前被截断到 1.0；
  升级 RGBA16F 会改变既有 e2e 帧哈希，留待后续；环境 cubemap 为运行时生成，不写入 `.boxscene`
- Rust 测试 **361 → 374**、Vitest **228 → 230**、e2e **45 → 46**；WASM 体积 2231 → **2278 KB**；
  能力矩阵 **82 → 84 项（80 real）**；demo 清单 **170 页 / 157 demo**（real 38）→
  **171 页 / 158 demo**（real 39）

#### HDR 文件加载：Radiance RGBE / OpenEXR（P3-11）
- **Radiance 解码器**：新 `crates/boxengine-loader/src/hdr.rs`（**10 项单测**）
  - flat RGBE 与 1991 年后的新式自适应 RLE；`+Y/-Y`、`+X/-X` 四种方向组合统一归一化为
    「第 0 行 = 顶部、列从左到右」；旧式 RLE 与 XYZE 明确拒绝
  - 头部 `FORMAT` / `EXPOSURE` 校验、1 MiB 头部与 4 KiB 行上限、指数查表转线性 RGB，
    截断文件只报错不 panic
- **OpenEXR 解码器**：新 `crates/boxengine-loader/src/exr.rs`（**12 项单测**）
  - 单 part scanline：`NONE` / `RLE` / `ZIPS` / `ZIP`（16 行块），完整实现 ZIP/RLE
    的 delta predictor 与 two-half 字节交织；`dataSize == 原始大小` 时按 writer 回退读原始块
  - `HALF` / `FLOAT` / `UINT` 通道，RGB 或单通道 Y 亮度；`HDRImage` 统一为线性 RGB、
    第 0 行 = 文件顶部；非零 `dataWindow` 原点与任意 `lineOrder` 按块 `y` 放置
  - 明确拒绝 tiled/deep/multipart、PIZ/PXR24/B44/B44A/DWAA/DWAB、子采样通道；
    所有偏移/长度边界检查，zlib 输出按期望块大小封顶
  - 依赖：常规 `miniz_oxide = "0.8"`（与 `png` 去重）；`exr = "1.7"` 仅 dev-dependency，
    用于生成夹具与交叉验证，不进 WASM
- **WASM 接入**：`load_environment_image(bytes, filename)` 按扩展名（`.hdr/.rgbe/.pic/.exr`）
  或魔数分派；解码后上下翻转，复用 `EnvironmentSource::new` + PMREM 烘焙；
  失败写入 `environment_error()` 且**保留上一次环境**
- **本地夹具**：`crates/boxengine-loader/examples/make_hdr_env_fixtures.rs` 生成
  `examples/rust/assets/studio.{hdr,exr}` 与 `sunset.{hdr,exr}`（256×128，同一辐射场的
  两种编码），另有 `tests/hdr_fixtures.rs` **4 项**往返/方向/损坏前缀测试；无外网资产
- **Demo**：`examples/rust/hdr-env.html`（4 文件切换、IBL/天空/强度、clear、HUD、
  `window.__hdrEnv` 测试钩子、`?static=1`）
- **e2e**：源 **256×128 / 10,364 B**；studio HDR 与 EXR 同辐射场 → 天空 Δ **0**、
  球阵 Δ **0.80**；sunset 切换天空 Δ **543.1**；IBL 关→开亮度 **17.4 → 68.5**；
  截断 `.hdr` 与伪造 `.exr` 均被拒且旧环境保持；`clear_environment()` 精确归还
  **4 纹理 / 1 程序 / 1 VAO**；重载恢复
- **边界**：尺寸上限 4096×2048；EXR 不支持 tiled/deep/multipart 及有损压缩；
  Radiance 不支持 1991 年前旧 RLE；夹具为本地生成的小尺寸 HDR，不替代生产级 HDRI
- Rust 测试 **374 → 400**、Vitest **230 → 232**、e2e **46 → 47**；WASM 体积 2278 → **2333 KB**；
  能力矩阵 **84 → 87 项（80 → 83 real）**；demo 清单 **171 页 / 158 demo**（real 39）→
  **172 页 / 159 demo**（real 40）

#### 点光/聚光阴影：深度图集（P3-12）
- **渲染资源**：新增 `ShadowAtlas`（`2048×1024`，`DEPTH_COMPONENT24`，4 列 × 2 行 512² 瓦片）
  - 瓦片 0–5 存点光六个立方体面（`+X,-X,+Y,-Y,+Z,-Z`），瓦片 6 存聚光透视视图；
    设备纹理上限较低时瓦片自动降到 256²/128²
  - 点光面用 90° 透视 + 标准 cubemap up 向量；聚光 FOV = 2 × 外锥角（夹到 1°–170°）；
    near/far 取 `range` 或场景包围球，距离光心更远的几何也不会漏出图集
  - 与方向光阴影共用同一个 depth-only program；`renderer_info()` 在有阴影目标时
    **+1 texture / +1 framebuffer**
- **着色器**（WGSL 仍是唯一源码，build.rs 生成 GLSL ES 3.00）
  - 阴影变体新增 binding 18–24：`u_shadow_atlas`、`u_light_shadow[8]`（每槽 mode/tile）、
    `u_point_shadow_matrix[6]`、`u_spot_shadow_matrix`、`u_dir_shadow_enabled`、
    `u_shadow_atlas_grid`
  - 点光按光照方向的主导轴动态选择面矩阵；聚光直接用上传的 VP 投影，UV/深度与渲染时完全一致
  - 3×3 PCF 在瓦片内夹紧（半 texel 内缩），相邻瓦片不会串边；方向光采样由
    `u_dir_shadow_enabled` 门控，同一 program 可同时服务“仅点光”和“方向光+点光”帧
  - 方向光与点光/聚光的 sampler 单元固定为 1 与 6，避免与纹理 unit 2、IBL unit 3/4/5 冲突
- **选灯规则**：`select_scene_lights()` 统一排序（点/聚光按相机距离优先，方向光补位），
  灯光上传与阴影槽位共享同一列表；每帧最多 1 个点光 + 1 个聚光投影，取各自最近者
- **WASM / 场景**：`.boxscene` 的 `castShadow` 对 directional/point/spot 均触发全局阴影开关；
  未开启阴影时零阴影 pass、零额外变体
- **Demo**：`examples/rust/shadows.html` 新增 `?mode=point|spot|both`（默认仍为 P1 方向光，
  对象数/像素基线不变），提供 `window.__shadows` 测试钩子（开关、强度、范围、锥角、移动光源）
- **测试**：`crates/boxengine-wasm/tests/test_punctual_shadows.rs` **8 项**（6 面中心/深度、
  主导轴选面、cubemap 朝向、聚光轴心/锥边/背面/退化 FOV、8 槽排序、点光/聚光各取一个）；
  `boxengine-shader/tests/pipeline.rs` 断言新绑定与两路深度采样 `.x` 修补；e2e **+1**：
  point/spot/both 三模式均在开关阴影下变暗、阴影像素局部化（17/13/16 个网格单元）、
  移动光源后画面显著变化、聚光缩锥减亮，且无 GL/console 错误
- **边界**：每帧最多一个点光 + 一个聚光投影；点光阴影图集为 8 MB 深度纹理；
  实例组仍不投影；点光阴影不做 CSM，超远/超大场景留给 P3-13
- Rust 测试 **400 → 408**、e2e **47 → 48**；WASM 体积 2333 → **2417 KB**；
  能力矩阵 **87 → 88 项（83 → 84 real）**；demo 清单保持 **172 页 / 159 demo**（real 40）

#### 级联阴影 CSM（P3-13）
- **深度图集**：单张 1024² 方向光阴影替换为 **2×2 级联图集（2048²，每级 1024²）**，
  仍是一张深度纹理 + 一个 FBO，`renderer_info()` 计数不变；设备纹理上限较低时自动降到
  512²/256²
- **级联拟合**（`cascade_shadow_matrices`，纯函数可单测）
  - 分割：70% 对数 + 30% 均匀（practical split），默认 4 级、覆盖相机前向 200 单位；
    `set_shadow_distance` 可改，`splits` 按切片远距离输出给 shader
  - 每级取相机视锥切片的 8 个角点，转到光源空间求包围球；用**方形正交盒**定尺寸
    （平移不变），中心按纹素对齐，消除相机移动时的阴影闪烁
  - 近平面向光源方向扩展 50 单位，包含切片外但会投影到切片里的高物体；每级渲染时
    再用该级视锥剔除实例
- **着色器**：binding 25–29 新增 `u_cascade_matrices[4]`、`u_cascade_splits`、
  `u_cascade_count`、`u_cascade_grid`、`u_cascade_forward`；片元按相机前向深度选级，
  在对应图集瓦片内做 3×3 PCF（半 texel 内夹紧）；`u_dir_shadow_enabled` 继续门控
  “本帧是否渲染了方向光级联”。方向光正交投影改用 `orthographic_rh_gl`，用满
  WebGL2 的完整深度范围
- **WASM API**：`set_shadow_cascades(count)`（1–4，返回实际值）/ `shadow_cascades()` /
  `set_shadow_distance(distance)` / `shadow_distance()`；默认 4 级 / 200 单位
- **Demo**：`examples/rust/csm.html` —— 400 单位地面 + 24 根柱子延伸到 -184 +
  4 座高塔 + 3 块远景宽板 + 俯视相机；`?cascades=1|4` 直接对比，HUD 显示级联数/距离/程序数，
  `window.__csm` 提供运行时切换
- **测试**：`crates/boxengine-wasm/tests/test_cascades.rs` **7 项**（分割单调且止于距离、
  每级覆盖自己的视锥切片、近级纹素密度显著高于远级、单级 vs 四级、亚纹素相机移动
  最多移动 1 texel、退化相机/光源有限、级数夹紧与相机 far 约束）；
  `boxengine-shader/tests/pipeline.rs` 断言新绑定与 `cascade_shadow_factor`；e2e **+1**：
  4 级与 1 级在 64×36 网格上 48 个阴影边缘单元变化（最大 Δ0.061），恢复 4 级
  逐像素稳定，级数 99→4 / 0→1 夹紧，距离 220→80 生效，无 GL/console 错误
- **边界**：最多 4 级；级联间无混合带（硬切换）；超出最后一级/阴影距离的几何不投影；
  实例组仍不投射阴影；每帧方向光最多 4 次 + 点光 6 次 + 聚光 1 次阴影绘制
- Rust 测试 **408 → 415**、e2e **48 → 49**；WASM 体积 2417 → **2436 KB**；
  能力矩阵 **88 → 89 项（84 → 85 real）**；demo 清单 **172 页 / 159 demo**（real 40）→
  **173 页 / 160 demo**（real 41）

#### 屏幕空间环境光遮蔽 SSAO（P3-14）
- **深度预通道**：首次开启 SSAO 时分配一张**全分辨率单采样深度纹理** + FBO，用现有
  depth-only shadow program 以相机 VP 渲染一遍几何；主颜色通道仍可用 MSAA，两者互不影响。
  预通道按相机视锥剔除实例（实例组暂不参与，与阴影通道一致）
- **SSAO 通道**：全屏三角形 + **16 采样半球核**（核在 WGSL 中常量展开），按像素哈希旋转
  TBN 去噪；由屏幕空间深度导数重建法线，`u_radius`（0.05–4）控制采样半径，
  固定 0.03 法线空间 bias；输出 **半分辨率** RGBA8 AO
- **模糊通道**：半分辨率 **4×4 box blur**（16 tap），去掉旋转核噪点而不抹掉接触阴影
- **后处理合成**：post_fs 新增 binding 3（`u_ao`，unit 7）与 binding 5
  （`u_ao_strength`）；在线性空间按 `mix(1, ao, strength)` 乘入后做色调映射/色彩空间。
  SSAO 关闭时绑定 1×1 白色回退纹理并置 strength=0，程序无需重编译
- **WASM API**：`set_ssao_enabled` / `ssao_enabled` / `set_ssao_strength`
  （0–1）/ `ssao_strength` / `set_ssao_radius`（0.05–4）/ `ssao_radius`；
  首次开启才分配资源，关闭保留缓冲，`dispose()` 释放，context restore 自动重建，窗口
  resize 时按新尺寸重建
- **资源计数**：SSAO 存在时 `renderer_info()` **+2 program / +3 textures / +3 FBO /
  +1 VAO**（深度、AO、模糊各一张纹理与一个 FBO）
- **Demo**：`examples/rust/ssao.html` —— 带两面墙的角落、3 个箱子、箱顶小盒、3 个球和
  1 根柱子；`?ssao=0|1` 初始开关，`window.__ssao` 可运行时调开关/强度/半径
- **测试**：`boxengine-shader/tests/pipeline.rs` 新增 SSAO/模糊转译断言（新绑定、
  `u_depth`、`KERNEL`、`dFdx/dFdy`、`u_texel`、post 的 `u_ao_strength`）；e2e **+1**：
  首次开启资源增量精确为 2/3/3/1，开 AO 后平均亮度 0.4328→0.4310、80 个网格单元局部变暗
  （最大 Δ0.034），强度 0.25 变亮到 0.4324，半径 0.15 改变 AO 足迹（Δ0.53），
  强度/半径越界按 0–1 / 0.05–4 夹紧，关闭恢复基线、再次开启逐像素稳定，无 GL/console 错误
- **边界**：深度预通道不含实例组；法线来自深度导数，无独立法线 G-buffer；AO 在半分辨率
  计算后模糊；AO 乘入最终线性颜色（含直接光）；关闭 SSAO 不释放缓冲，`dispose()` 才释放
- Rust 测试 **415 → 416**、e2e **49 → 50**；WASM 体积 2436 → **2450 KB**；
  能力矩阵 **89 → 90 项（85 → 86 real）**；demo 清单 **173 页 / 160 demo**（real 41）→
  **174 页 / 161 demo**（real 42）

#### 后处理链：Bloom / DOF / Outline / Vignette（P3-15）
- **共享深度预通道**：把 P3-14 的 SSAO 深度目标抽成 **`PostDepth`**，由 SSAO、DOF、
  Outline 共用；SSAO 只保留半分辨率 AO/blur 缓冲。资源计数保持 SSAO 首次开启
  **+2 program / +3 texture / +3 FBO / +1 VAO** 不变（深度 +1，AO/blur +2）
- **Bloom**
  - `bloom_extract_fs`：4 tap 下采样到半分辨率 + 亮度阈值亮部提取（阈值 0–4，默认 0.72）
  - `bloom_blur_fs`：半分辨率 **5 tap 分离高斯**（H → V，ping-pong 两张纹理）
  - 最终 post 按 `u_bloom_intensity`（0–4，默认 0.7）加性合成
  - 资源：首次开启 **+2 program / +2 texture / +2 FBO / +1 VAO**
- **DOF**：在共享深度上按 CoC 做 **5 tap 十字模糊**；`focus`（0.1–10000）、`range`
  （0.1–10000）、`max blur`（0–32 px）运行时可调；不额外分配纹理
- **Outline**：四邻域深度差 `max(|dL-dR|, |dU-dD|)` + `smoothstep` 阈值，默认阈值
  **0.0005**（窗口深度单位）、强度 0–1；与 DOF 共用深度目标，零额外资源
- **Vignette**：最终 post 中按归一化半径 `smoothstep(0.45, 1.0)` 乘入，强度 0–1
- **PostProgram**：新增 binding 6/8（bloom）、9/11–15（depth、DOF、DOF depth、outline、
  vignette、resolution）；所有效果由 uniform 门控，**不新增 shader 变体**；采样单元固定
  source 0 / AO 7 / bloom 10 / depth 11，关闭时绑定 1×1 白色回退纹理
- **WASM API**：`set_bloom_enabled` / `bloom_enabled` / `set_bloom_intensity` /
  `bloom_intensity` / `set_bloom_threshold` / `bloom_threshold`；
  `set_dof_enabled` / `dof_enabled` / `set_dof_focus` / `dof_focus` / `set_dof_range` /
  `dof_range` / `set_dof_max_blur` / `dof_max_blur`；
  `set_outline_enabled` / `outline_enabled` / `set_outline_strength` / `outline_strength` /
  `set_outline_threshold` / `outline_threshold`；
  `set_vignette_enabled` / `vignette_enabled` / `set_vignette_strength` / `vignette_strength`
- **生命周期**：Bloom/SSAO/深度目标首次开启才分配；关闭保留缓冲；窗口 resize 按新尺寸
  重建；context lost/restore 重建并保持启用状态；`dispose()` 全部释放
- **Demo**：`examples/rust/post-effects.html` —— 亮部自发光球（Bloom）、远近柱阵
  （DOF）、箱子轮廓（Outline）与暗角；`?effects=none|all|bloom,dof,outline,vignette`
  组合初始状态；`window.__effects` 暴露全部开关/参数
- **测试**：`boxengine-shader/tests/pipeline.rs` 新增 Bloom 两个 pass 与 post 链 uniform
  断言；e2e **+1**：Bloom 首次开启资源精确 +2/+2/+2/+1，亮部光晕最大增益 >0.02；
  强度/阈值生效；DOF 分配 +1 共享深度纹理/FBO，模糊差 8.06、改变对焦再变化；
  Outline 复用深度（0 新增资源）、189 个网格单元变暗；Vignette 角部变暗 0.123、
  中心不变；全链组合后资源 +2 program/+3 texture/+3 FBO/+1 VAO，关闭恢复基线，
  context restore 资源与启用状态完整恢复，无 GL/console 错误
- **边界**：场景目标仍是 RGBA8，Bloom 阈值作用于 0–1 显示参考值；Bloom 为单级
  半分辨率模糊，非多级 mip；DOF 为 5 tap CoC 近似，非物理散景；Outline 为深度不连续
  检测，无对象 ID/法线 G-buffer；深度预通道不含实例组；关闭效果保留缓冲
- Rust 测试 **416 → 417**、e2e **50 → 51**；WASM 体积 2450 → **2481 KB**；
  能力矩阵 **90 → 91 项（86 → 87 real）**；demo 清单 **174 页 / 161 demo**（real 42）→
  **175 页 / 162 demo**（real 43）

#### FXAA 抗锯齿（P3-16）
- **最终显示空间 pass**：新增 `fxaa_fs.wgsl`，实现 **FXAA 3.11**（5 tap luma 十字、
  边缘方向搜索、两档混合）；在 tone mapping/色彩空间之后运行，看到的是最终 LDR 图像
- **目标链**：FXAA 开启时，post pass 先写入全分辨率 LDR 中间 FBO，再由 FXAA 输出到画布；
  关闭时 post 直接写画布，零额外 pass
- **资源**：首次开启 **+1 program / +1 texture / +1 FBO / +1 VAO**；关闭保留缓冲，
  resize 重建，context lost/restore 重建并保持启用状态，`dispose()` 释放
- **WASM API**：`set_fxaa_enabled` / `fxaa_enabled`
- **Demo**：`examples/rust/fxaa.html` —— 旋转箱体/圆柱的高对比轮廓，**显式 `set_msaa(1)`**
  关闭 MSAA，`?fxaa=0|1` 直接对比，`window.__fxaa` 运行时开关
- **测试**：`boxengine-shader/tests/pipeline.rs` 新增 FXAA 转译/绑定断言；e2e **+1**：
  MSAA=1、首次开启资源精确 +1/+1/+1/+1；开启后边缘中间梯度像素 **1460 → 5618**
  （3.85×），平均亮度不变（0.2307），64×36 网格 20 个边缘单元变化；关闭恢复基线、
  再次开启逐像素稳定；context restore 后启用状态与资源计数完整恢复；无 GL/console 错误
- **边界**：FXAA 不替代 MSAA，测试特意关闭 MSAA 以证明其独立效果；极细几何可能过度
  模糊；不提供 SMAA；中间目标为 RGBA8，尺寸随画布/resize 重建
- Rust 测试 **417 → 418**、e2e **51 → 52**；WASM 体积 2481 → **2485 KB**；
  能力矩阵 **91 → 92 项（87 → 88 real）**；demo 清单 **175 页 / 162 demo**（real 43）→
  **176 页 / 163 demo**（real 44）

#### 10 万 GPU 粒子（P3-17）
- **状态纹理**：两对 **RGBA32F** 双缓冲（位置.xyz + 寿命 / 速度.xyz + 种子），
  网格 **400 × ⌈count/400⌉**（100k → 400×250），默认 100k、上限 200k；
  需要 `EXT_color_buffer_float`，不支持时 `enable_particles` 返回 0
- **模拟 pass**：全屏 fragment shader 用 `texelFetch` 读取当前状态，积分位置/速度、
  减去寿命；寿命耗尽时按 texel 哈希在发射器圆盘上重生；两个 color attachment
  （`COLOR_ATTACHMENT0/1`）同时写位置与速度，CPU **零回读**
- **渲染 pass**：`particle_vs` 用 `instance_index` 取状态，4 顶点 triangle strip
  沿相机 right/up 展开成四边形（不依赖 `gl_PointSize`）；`particle_fs` 画圆形衰减，
  **加法混合（ONE, ONE）**，渲染单 draw call（另有 1 个全屏模拟 pass）；颜色随寿命
  从橙红到金黄，透明度固定压低以适配 100k 叠加
- **WASM API**：`enable_particles(count)` / `set_particles_enabled` /
  `particles_enabled` / `particle_count` / `particles_supported` / `particle_info`；
  `set_particle_emitter` / `particle_emitter` / `set_particle_gravity` /
  `set_particle_speed` / `set_particle_spread` / `set_particle_lifetime` /
  `particle_lifetime` / `set_particle_size` / `particle_size`
- **资源**：首次分配 **+2 program / +4 texture / +2 FBO / +1 VAO**；数量变化
  destroy+rebuild 不泄漏；关闭保留状态；context lost/restore 重建；`dispose()` 释放
- **Demo**：`examples/rust/particles.html` —— 暗色舞台 + 4 个盒子 + 中央粒子喷泉；
  `?allocate=0` 可延迟分配用于资源增量测试；HUD 显示 100k 数量、400×250 网格、
  中位帧时间与资源
- **测试**：`boxengine-shader/tests/pipeline.rs` 新增粒子转译/绑定/MRT/`texelFetch`/
  `gl_InstanceID` 断言；e2e **+1**：分配资源精确 +2/+4/+2/+1，粒子亮像素
  **0 → 1960**、平均亮度 0.0836→0.0864、400ms 后画面变化 60.43；数量 50k/200k
  网格正确且资源不泄漏；尺寸/重力/寿命生效；关闭恢复基线；**90 帧 RAF 中位
  16.70ms（59.9 fps）**；context restore 后状态与资源完整恢复；无 GL/console 错误
- **边界**：RGBA32F 状态纹理依赖 `EXT_color_buffer_float`；粒子无碰撞、无排序
  （加法混合）、不写深度、不参与阴影/SSAO/DOF 深度；RGBA8 场景目标会截断亮度；
  CPU 只上传初始状态与参数，不逐帧回读
- Rust 测试 **418 → 419**、e2e **52 → 53**；WASM 体积 2485 → **2499 KB**
  （2.5 MiB = 2560 KB 预算内，余量约 61 KB）；能力矩阵 **92 → 93 项
  （88 → 89 real）**；demo 清单 **176 页 / 163 demo**（real 44）→
  **177 页 / 164 demo**（real 45）

#### 三个旗舰 demo（P3-18）
- **G1 `m1-pbr-room`**：沿用既有 three.js 兼容旗舰（PBR/标准材质、方向光软阴影、
  Orbit、ACES、17 draw calls、59.9 fps），e2e 已在 `compat-demos.spec.ts`
- **G2 `examples/rust/flagship-arena.html`（Aurora Arena）**
  - 24 个独立加载的 `RiggedCrowd` 蒙皮副本（48 clips），两圈环形编排 + 相位错开，
    每帧推进骨骼；中央 emissive core/halo、16 根柱廊、发射信标
  - 夜间 IBL（`night` 512×256，天空背景）+ 4 级 CSM + SSAO + Bloom + DOF + FXAA +
    Vignette；Orbit（拖拽/滚轮/自动旋转）
  - **59.9 fps 中位帧**，25,385 色、前景 70.8%；e2e 验证 skins=24 / clips=48、
    全后处理开关、骨骼确实运动、Orbit 改变构图、无 GL/console 错误
- **G3 `examples/rust/flagship-city.html`（Neon Grid）**
  - **100k 实例单组**（400×250，街道按列/行 alpha=0 隐藏），高度/颜色由哈希与
    市中心聚类生成；8 座地标塔 + 中央 reactor + 20k GPU 粒子能量柱
  - 夜间 IBL、4 级 CSM、SSAO、Bloom、DOF、FXAA、Vignette；Orbit（拖拽/滚轮/自动旋转）
  - **59.9 fps 中位帧**，147,389 色、前景 67.5%；e2e 验证实例 ≥100k、groups=1、
    drawn<24、粒子 20k、全后处理开关、Orbit 改变天际线、无 GL/console 错误
- **文档/清单**：README 新增旗舰行与边界；能力矩阵新增 `demo.flagship-trio`
  （引用 G1/G2/G3 与两套 e2e）
- Rust 测试保持 **419**、e2e **53 → 55**；WASM 体积保持 **2499 KB**；
  能力矩阵 **93 → 94 项（89 → 90 real）**；demo 清单 **177 页 / 164 demo**（real 45）→
  **179 页 / 166 demo**（real 47）

#### 移动端质量与动态分辨率（P3-19）
- **质量档位**：新 `crates/boxengine-wasm/src/performance.rs`
  - `high`：MSAA 4、CSM 4/200、SSAO+DOF+Bloom+FXAA、scale 1.0
  - `balanced`：MSAA 2、CSM 2/120、SSAO+Bloom+FXAA、scale 0.85
  - `mobile`：MSAA 1、CSM 1/80、Bloom+FXAA、scale 0.7
  - `low`：MSAA 1、CSM 1/60、仅 vignette、scale 0.55
  - 每档带 SSAO 强度/半径、Bloom 强度/阈值；`set_quality_preset` 同步重建
    RenderTarget/后处理目标并覆盖用户设置
- **渲染缩放**：`set_render_scale(0.4–1.0)` 只改变画布后备缓冲（CSS 尺寸不变），
  由浏览器上采样；场景/SSAO/Bloom/FXAA 目标随缩放重建
- **自适应分辨率**：`AdaptiveResolution` 纯状态机
  - 目标帧率 24–120；20 个慢帧（>1.12×目标）降 0.1，90 个快帧（<0.82×目标）升 0.05
  - 冷却 45/90 帧、滞回区、0.4–1.0 夹紧；>500ms 的切页恢复帧忽略
  - 渲染循环每帧用真实 RAF 间隔喂入；也可用 `adapt_resolution(ms)` 手动喂入
- **WASM API**：`set_quality_preset` / `quality_preset` / `set_render_scale` /
  `render_scale` / `set_auto_scale` / `auto_scale_enabled` / `set_target_fps` /
  `target_fps` / `adapt_resolution` / `performance_info`
- **Demo**：`examples/rust/mobile.html` —— 2000 实例小城 + 4 塔 + 5000 粒子，
  4 个档位按钮、缩放滑杆、30/60 目标、auto 开关；单指 Orbit、双指 pinch、
  滚轮缩放；`?preset=mobile&target=30&auto=0` 可固定验收
- **测试**：`performance.rs` **8 项**（档位解析/成本排序、慢帧降档、快帧升档、
  滞回、冷却、上下限、禁用/恢复帧、目标帧率夹紧）；e2e **+1**（390×844 CSS +
  DPR2 + isMobile/hasTouch）：mobile 档 546×1182 后备缓冲、**59.9fps 中位帧**、
  21,206 色/前景 71.6%；high 档 MSAA4/CSM4/SSAO/DOF/scale1.0/12k 粒子，
  low 档 scale0.55/效果关闭/3k 粒子；`set_render_scale(0.5)` → 390×844；
  自适应 **0.70 → 0.60 → 0.65**；无 GL/console 错误
- **边界**：本机无物理手机，30fps 验收用 Edge 移动上下文（390×844 CSS、DPR2）
  作为代理；档位会覆盖用户已设置的 MSAA/CSM/SSAO/DOF/Bloom/FXAA/缩放；关闭的效果
  保留已分配缓冲，不在切档时立即释放显存；自适应按 RAF 间隔工作，忽略 >500ms 恢复帧
- Rust 测试 **419 → 427**、e2e **55 → 56**；WASM 体积 2499 → **2503 KB**
  （2.5 MiB = 2560 KB 预算内，余量约 57 KB）；能力矩阵 **94 → 95 项
  （90 → 91 real）**；demo 清单 **179 页 / 166 demo**（real 47）→
  **180 页 / 167 demo**（real 48）

#### 后端无关渲染图（P4-1）
- **`boxengine-render/src/graph.rs`**：新增 `RenderGraph`
  - 资源：`TextureDesc`（RGBA8/RGBA16F/RGBA32F/Depth24、层数、mip、使用位）、
    `Buffer`、`Surface`；`TextureUsage` 为 `SAMPLED`/`COLOR_ATTACHMENT`/`DEPTH_ATTACHMENT` 位掩码
  - Pass：颜色附件（`LoadOp::{Clear,Load,DontCare}` + `StoreOp::{Store,Discard}`）、
    可选深度附件、显式 `reads`/`writes`、`Viewport`、调用方自定义 `tag`
  - `validate()`：检查未知资源、颜色/深度附件使用位、深度必须 `Depth24`、
    读取前必须有生产者（Surface 除外）、写后读/读后写/写后写依赖、环检测
  - 返回确定性 `ExecutionPlan`（稳定拓扑序，低 PassId 优先），不依赖 `wgpu`/`glow` 类型
- **WebGL2 适配器按图执行**：`render_scene_pass` 每帧构建并校验图，
  `World`（阴影+深度预通道+几何+粒子）→ `Resolve` → `SSAO` → `Bloom` → `Post` → `FXAA`；
  无效果时退化为 `World>Post`；新增 `frame_graph_passes()`（WASM）暴露上一帧顺序
- **Demo**：`examples/rust/post-effects.html` 的 HUD/report 增加 `graphPasses`
- **测试**：`graph.rs` **7 项**（线性链顺序、独立效果并行、缺失生产者、颜色使用位、
  深度格式、Surface 免生产者、viewport/tag 往返）；e2e **+1**：无效果
  `World>Resolve>Post`，开 Bloom 后 `Bloom` 在 `Post` 前，再开 SSAO/FXAA 后
  `World>Resolve>SSAO>Bloom>Post>FXAA`，且 pass 不重复、无 GL/console 错误
- **边界**：图只做描述/校验/排序，不负责资源分配、复用或别名，纹理/FBO 仍由
  WebGL2 适配器持有；World 仍是单个复合节点（阴影/深度/几何/粒子未拆子 pass）；
  每帧按开关重建、无跨帧缓存；不自动并行、不含异步 compute 调度
- Rust 测试 **427 → 434**、e2e **56 → 57**；WASM 体积 2503 → **2520 KB**
  （2.5 MiB = 2560 KB 预算内，余量约 40 KB）；能力矩阵 **95 → 96 项
  （91 → 92 real）**；demo 清单保持 **180 页 / 167 demo**（real 48）

#### WebGPU 运行时：设备/交换链/三角（P4-2，preview）
- **`boxengine-wgpu-spike` wasm 导出**：新增 `WebGpuTriangle`
  - `WebGpuTriangle.create(canvas, width, height)` 异步创建 wgpu `Instance` →
    adapter → device/queue → Canvas surface，并配置 `SurfaceConfiguration`
  - `resize(width, height)` / `render()` / `adapterName` / `format`
  - 同一套 WGSL 三角管线与顶点缓冲在原生与 wasm 共用；
    Chrome 隐去 adapter 名称时回退为 `<Backend> adapter`
- **独立预览包**：`webgpu-pkg/`（约 **1.9 MB**，未 wasm-opt，**不计入**核心
  2.5 MiB 预算）；`npm --prefix js run build:webgpu` 构建到仓库根
- **Demo**：`examples/webgpu/triangle.html` —— `navigator.gpu`/adapter 缺失时显示
  降级提示；成功时 HUD 显示 adapter、surface format、后备尺寸、累计帧与 fps
- **测试**：e2e **+1**（Edge WebGPU）：adapter=`BrowserWebGpu adapter`、
  960×540、**60.7fps**、截图 **89,037** 亮像素/174 色、无 console/GL 错误；
  `webgpu.runtime` 能力 **partial → real**
- **边界**：只验证 instance/device/queue/swapchain + 清屏 + 三角，尚未接入
  BoxEngine 场景/材质/阴影/后处理/WebGPU 粒子；浏览器需 `navigator.gpu` 与可用
  adapter；WebGPU 仍是 preview，v1.0 验收基线为 WebGL2
- e2e **57 → 58**；demo 清单 **180 页 / 167 demo**（real 48）→ **181 页 /
  168 demo**（real 49）；能力矩阵保持 **96 项（92 → 93 real，2 partial，1 none）**；
  核心 WASM 体积保持 **2520 KB**

#### WebGPU PBR 场景：管线/绑定/缓冲（P4-3，preview）
- **`boxengine-wgpu-spike/src/pbr.rs`**（后端无关，可宿主测试）
  - `Vertex` 24 B（position3 + normal3）；`box_mesh()` 24 顶点/36 索引；
    `sphere_mesh(rings, segments)` 外法线 UV 球
  - `Globals` 128 B（view_proj/camera/light_dir/light_color/ambient）；
    `ObjectUniform` 96 B（model/base_color/metallic+roughness），动态偏移按 256 B 对齐
  - `PBR_WGSL`：**Cook-Torrance GGX**（GGX NDF + Smith 几何 + Fresnel-Schlick）、
    金属/介电工作流、Reinhard 色调映射 + gamma
  - `scene_objects()`（1 地面 + 金/铜/红介电 3 球）与环绕相机 `globals(time, aspect)`
- **`WebGpuPbr` wasm 导出**：`create(canvas, w, h)` / `resize` / `render(time_ms)` /
  `adapterName` / `format` / `objectCount`
  - 顶点/索引缓冲、`Depth32Float` 深度测试、uniform bind group（binding 1
    为 dynamic offset）、逐对象 `draw_indexed`
- **Demo**：`examples/webgpu/pbr.html` —— HUD 显示 adapter/format/objects/fps；
  `navigator.gpu`/adapter 缺失时显示降级提示
- **测试**：`pbr.rs` **6 项**（顶点/uniform 布局、盒体、球体索引与法线、球面绕序、
  场景对象、相机矩阵有限）；e2e **+1**（Edge WebGPU：4 对象、**55.2fps**、
  **311,666** 亮像素/81 色、无 console 错误）
- **边界**：1 地面 + 3 球，单方向光 + 常量环境项；无贴图/IBL/阴影/CSM/SSAO/
  Bloom/MSAA；材质用 uniform 动态偏移而非 storage buffer；法线按模型矩阵变换
  （假设无非均匀缩放），球/盒暂关闭背面剔除；WebGPU 仍为 preview
- Rust 测试 **434 → 440**（spike 6 → 12）；e2e **58 → 59**；能力矩阵
  **96 → 97 项（93 → 94 real）**；demo 清单 **181 页 / 168 demo**（real 49）→
  **182 页 / 169 demo**（real 50）；WebGPU preview 包 1886 → **1905 KB**
  （核心 WASM 仍 2520 KB）

#### WebGPU 纹理与阴影：阴影场景（P4-4，preview）
- **`pbr.rs`**
  - `Vertex` 从 24 B 扩到 **32 B**（position3 + normal3 + uv2）；盒体逐面 UV、球体经纬 UV
  - `Globals` 扩到 **208 B**：新增 `light_view_proj`（方向光正交矩阵）与
    `flags`（阴影开关/纹素尺寸）
  - `procedural_albedo()`：**256² RGBA8 sRGB** 棋盘 + 网格，repeat/linear 采样
  - `PBR_WGSL`：albedo texture/sampler、`texture_depth_2d` + `sampler_comparison`、
    **3×3 PCF**、斜率相关 bias；地面 UV 平铺 4×、球体 1×
- **`WebGpuPbr`**
  - 创建 albedo 纹理/采样器、**1024² 方向光深度图**与 comparison sampler
  - 新增 `vs_shadow` 深度管线（DepthBias + `cull_mode: None`），每帧先跑阴影 pass，
    再跑主 pass 采样阴影
  - 阴影贴图放在**独立 bind group**，并用**独立 `queue.submit`**：WebGPU 禁止同一
    同步域内同时写/采样同一纹理（否则整个 command buffer 失效）
  - 新 API：`setShadowsEnabled` / `shadowsEnabled` / `shadowSize` / `textureSize`
- **Demo**：`examples/webgpu/shadow.html` —— 阴影开关按钮、HUD 显示
  albedo/shadow 尺寸与开关；`pause`/`renderAt`/`setShadowsEnabled`/`report`
  供确定性 e2e 使用
- **测试**：`pbr.rs` **6 → 7 项**（新增程序化 albedo 不透明/多色校验）；
  e2e **+1**：同帧 `renderAt(1200)` 对比阴影开/关，均值 **0.1979 → 0.1719**
  （阴影变暗 0.026），**59.6fps**、121 色、无 console 错误
- **边界**：albedo 为程序化 256²（无 mip/各向异性/资产贴图）；仅 1 方向光 +
  1024² 正交阴影 + 3×3 PCF，无 CSM/点光/聚光/软阴影；仅地面与球体投射/接收；
  仍为 preview
- Rust 测试 **440 → 441**；e2e **59 → 60**；能力矩阵 **97 → 98 项
  （94 → 95 real）**；demo 清单 **182 页 / 169 demo**（real 50）→
  **183 页 / 170 demo**（real 51）；WebGPU preview 包 1905 → **1911 KB**
  （核心 WASM 仍 2520 KB）

#### WebGPU Bloom：线性 HDR 后处理链（P4-5，preview）
- **PBR 改为线性 HDR**：`fs_main` 去掉 Reinhard/gamma，直接输出 `direct + ambient +
  emissive`；tone mapping 统一移到合成 pass
- **新增三个后处理 WGSL**（独立模块，避免同一 shader 内重复 binding）：
  - `BRIGHT_WGSL`：`max(r,g,b)` 亮部提取，`(brightness - threshold) / brightness`
  - `BLUR_WGSL`：9-tap 分离高斯（方向 + 纹素尺寸 uniform）
  - `COMPOSITE_WGSL`：`scene + bloom × intensity` → Reinhard → gamma
- **`WebGpuPbr` 后处理链**
  - 场景渲染到 **RGBA16F** 离屏目标（adapter 不支持时回退 RGBA8Unorm）
  - 半分辨率 bright/blur_a/blur_b 目标；水平/垂直模糊使用 **2.5× 纹素间距**
  - 新增 `setBloomIntensity(0–4)` / `bloomIntensity` / `setBloomThreshold(0–8)` /
    `bloomThreshold`；默认 1.0 / 0.6
  - 红色球自发光 `params.w = 8.0`，为 Bloom 提供可见 HDR 源
  - 每个「写后读」阶段单独 `queue.submit`：shadow → scene → bright → blur H →
    blur V → composite（每帧 6 次）；`resize` 重建全部后处理目标与 bind group
- **Demo**：`examples/webgpu/bloom.html` —— 强度滑杆、HUD（阈值/强度/管线）、
  `pause`/`renderAt`/`setBloomIntensity`/`setBloomThreshold`/`report`
- **测试**：`pbr.rs` **7 → 8 项**（后处理入口点/括号/尺寸）；e2e **+1**：同帧
  `renderAt(1200)` 对比 Bloom 开/关，均值 **0.2479 → 0.2559**（+0.008）、
  **51.2fps**、173 色、无 console 错误
- **边界**：RGBA16F 不可用时回退 RGBA8Unorm；单级半分辨率 9-tap 分离高斯，
  非多级 mip bloom；无 DOF/SSAO/Outline/FXAA/CSM/MSAA；每帧 6 次 submit；
  仍为 preview
- Rust 测试 **441 → 442**；e2e **60 → 61**；能力矩阵 **98 → 99 项
  （95 → 96 real）**；demo 清单 **183 页 / 170 demo**（real 51）→
  **184 页 / 171 demo**（real 52）；WebGPU preview 包 1911 → **1921 KB**
  （核心 WASM 仍 2520 KB）

#### WebGPU compute 粒子：10 万粒子（P4-6，preview）
- **新增 `crates/boxengine-wgpu-spike/src/particles.rs`**
  - `Particle` 32 B（position.xyz + life / velocity.xyz + seed）、`SimParams` 32 B、
    `ParticleCamera` 96 B；`PARTICLE_COUNT = 100000`、
    `WORKGROUPS = ceil(100000 / 64) = 1563`
  - `initial_particles()` 确定性 hash 云；`sim_params()` 夹紧 dt；
    `particle_camera()` 环绕相机
  - `COMPUTE_WGSL`：重力/阻尼/地面反弹/越界回弹/寿命重生（hash 随机方向）
  - `PARTICLE_RENDER_WGSL`：`instance_index` 读取 storage、6 顶点 billboard、
    按速度/寿命着色
- **`WebGpuParticles` wasm 导出**
  - 两个 **3.2 MB storage buffer** 做 ping-pong；compute bind group A→B / B→A，
    render bind group A / B
  - compute 与 render **分两次 `queue.submit`**（渲染读取 compute 刚写的 buffer）
  - 加法混合、无深度、单 draw call（`draw(0..6, 0..count)`）
  - API：`create` / `resize` / `render(time_ms, dt_ms)` / `reset` / `count` /
    `workgroups` / `adapterName` / `format`
  - 修复 WGSL 保留字：`target` → `destination`（否则 compute pipeline 无效）
- **Demo**：`examples/webgpu/particles.html` —— 10 万粒子、重置按钮、HUD 显示
  count/workgroups/显存；`pause` / `renderAt` / `renderSteps` / `report`
- **测试**：`particles.rs` **5 项**（布局/初始云/参数夹紧/相机/WGSL 入口与保留字）；
  e2e **+1**：100,000 粒子 / 1,563 workgroups、**59.4fps**、固定相机 60 步 compute
  位移 **0.805**、16,838 亮像素/128 色、无 console 错误
- **边界**：固定 10 万粒子、无排序/网格碰撞，地面仅平面反弹；粒子不写深度、
  不参与阴影/SSAO/DOF，加法混合密集处饱和；compute/render 分两次 submit；仍为
  preview
- Rust 测试 **442 → 447**；e2e **61 → 62**；能力矩阵 **99 → 100 项
  （96 → 97 real）**；demo 清单 **184 页 / 171 demo**（real 52）→
  **185 页 / 172 demo**（real 53）；WebGPU preview 包 1921 → **1935 KB**
  （核心 WASM 仍 2520 KB）

#### 双后端截图一致性（P4-7）
- **WebGL2 `triangle.html`**：新增 `?fixed=1` 单帧模式与
  `window.__compareTriangle.renderAt(ms)`，默认 RAF 行为不变
- **WebGPU 三角对齐 WebGL2**
  - `TRIANGLE_WGSL` 增加 uniform：`x / aspect`、按时间旋转、`0.85 + 0.15·sin(2t)`
    脉冲；清屏色保持一致
  - 顶点颜色改为与 WebGL2 相同：顶部蓝、左下红、右下绿
  - `GpuTriangle::render_at(time_secs)` + WASM `renderAt(seconds)`；
    `resize` 更新 aspect
  - `triangle.html` 默认用 `now / 1000` 驱动旋转；`?fixed=1` 在 t=0 渲染一帧
- **e2e**：`compareScreenshots()` 解码两张 PNG 到 2D canvas，逐像素比较
  （最大通道差 >8 计为不同）；两页隐藏 HUD 后各截一帧
- **结果**：960×540、**diff 0.09%**（门限 <3%）、maxΔ 102、meanΔ 0.056
  （差异只出现在三角形边缘），无 console 错误
- **边界**：仅覆盖 t=0 的三角，不是完整场景；PBR/阴影/Bloom/粒子未做跨后端 diff
- e2e **62 → 63**；能力矩阵 **100 → 101 项（97 → 98 real）**；
  demo 清单保持 **185 页 / 172 demo**（real 53）；WebGPU preview 包
  1935 → **1937 KB**；Rust 测试保持 **447**

#### WebXR VR 会话与控制器（P4-8）
- **新增 `crates/boxengine-wasm/src/xr.rs`**（纯 Rust、无 `web-sys`，8 项单测）
  - `XrFrame::from_arrays` 解析 `16×眼` 视图/投影、`4×眼` viewport、`20×控制器`
    记录；拒绝 NaN/Inf、行列式退化、数量不匹配与非法视口
  - `eye_camera` 从视图矩阵逆推眼位置/前向；`stereo_viewports` 左右分割
    （奇数宽度无缝隙）；`controller_overlays` 生成 grip cube + 0.32 m 前向 ray，
    select 时提亮 emissive，左右手蓝/橙
- **`WebGl2Renderer` XR 路径**
  - `gl_object` / `make_xr_compatible`（经 `Reflect` 调用，绕过 web-sys
    unstable gate）/ `create_xr_layer`（`XRWebGLLayer`：alpha/depth、
    antialias=false）
  - `draw_xr`：绑定 `layer.framebuffer`（`null` → 默认帧缓冲）、每眼
    viewport+scissor+clear、复用场景 program（无阴影/无贴图 variant）绘制实例
    与控制器 overlay；跳过阴影/SSAO/Bloom/后处理/IBL/粒子；`finish_xr` 恢复
    默认 framebuffer/viewport
- **WASM API**：`xrMakeCompatible()` / `xrCreateLayer(session, alpha)` /
  `xrRender(layer, fbW, fbH, views, projections, viewports, controllers, t)` /
  `xrEnd()`
- **Demo** `examples/rust/xr.html`：`immersive-vr` 进入/退出、
  `local-floor` → `local` 回退、`session.inputSources` grip + select（扳机使
  场景核心发光）、HUD、无 XR 降级提示；`window.__xrDemo.report()`
- **e2e**：注入 `navigator.xr` / `XRWebGLLayer` shim（framebuffer=null、
  双眼 480×540、左右 grip）
  - 进入：2 眼、38 draws、2 控制器；左右眼各 **115,684 / 114,138** 亮像素、
    >10 色；扳机按下/松开改变核心自发光；退出后桌面预览恢复；无 console 错误
  - 越界 viewport 在任何 GL 绘制前被拒绝；无 XR：进入按钮禁用 + 原因提示 +
    桌面预览仍渲染
- **边界**：XR 专用 stereo pass，无阴影/SSAO/Bloom/后处理/IBL/粒子；场景中
  的贴图材质在头显内显示为纯色；控制器仅 grip + select，无射线拾取/传送/手部
  追踪；本机无头显，真机或 WebXR Emulator 手动验收待执行
- Rust 测试 **447 → 455**；e2e **63 → 65**；能力矩阵 **101 → 102 项
  （98 → 99 real）**；demo 清单 **185 页 / 172 demo**（real 53）→
  **186 页 / 173 demo**（real 54）；核心 WASM 2520 → **2531 KB**
  （预算 2560 KB）

#### WebXR AR / hit-test（P4-9）
- **`crates/boxengine-wasm/src/xr.rs` 新增 reticle 模型**（3 项单测）
  - `XrReticle::from_array(&[f32])`：空数组表示本帧无命中；16 个列主序浮点
    解析 hit pose；拒绝长度错误、NaN/Inf 与奇异矩阵
  - `reticle_overlays`：命中点上方 12 mm 处绘制 **torus 圆环**（0.4 缩放，
    22 cm 直径）+ **球心点**（2 cm），青色自发光；圆环本身位于 XZ 平面，
    与地面命中姿态自然对齐
- **`WebGl2Renderer::draw_xr` 扩展**
  - 新参数 `reticle: Option<&XrReticle>` 与 `transparent: bool`；
    `transparent` 时以 `(0,0,0,0)` 清屏，让 `XRWebGLLayer` 的 alpha 通道
    透出摄像头透视；帧末与 `finish_xr` 恢复引擎的 `clear_color`
  - 控制器 overlay 之后绘制 reticle（每眼 2 draw）；XR 仍跳过阴影/SSAO/
    Bloom/后处理/IBL/粒子
- **WASM API**：新增 `xrRenderAr(layer, fbW, fbH, views, projections,
  viewports, controllers, reticle, t)`；`xrRender` 保持原签名并委托到同一
  内部帧函数（`reticle=[]`、`transparent=false`）
- **Demo** `examples/rust/xr-ar.html`
  - `immersive-ar` + `requiredFeatures:['hit-test']`；`local` 参考空间、
    独立 `viewer` 空间、`session.requestHitTestSource`；`dom-overlay`
    承载 HUD/按钮
  - 每帧把首个 `XRHitTestResult.getPose(local)` 的矩阵传给 `xrRenderAr`；
    `select` 按 hit pose 的平移 + 偏航放置整组 diorama（11 个节点），
    放置时核心短暂发光
  - 无 hit 时 reticle 消失；无 AR 支持时按钮禁用 + 降级提示，桌面预览
    继续渲染并旋转道具
- **e2e**：注入 `immersive-ar` / `XRHitTestSource` shim（单眼全屏
  viewport、`framebuffer=null`、30° 俯视、hit pose `0.20/0.00/-2.20`）
  - 进入：1 眼、**13 draws / 13 instances**（11 场景 + 圆环 + 点）、
    reticle=hit、透明清屏（空背景格亮度 >0.12，显示页面背景而非不透明
    clear colour）
  - 丢失跟踪：13 → **11 draws**；重获：11 → **13**
  - `select`：placement=1、`placedAt=0.20,0.00,-2.20`，`core` 从
    `(0,0.34,-3.0)` 移到 `(0.2,0.34,-2.2)`；退出后桌面预览恢复
  - 无 AR：进入按钮禁用 + 原因提示 + 桌面预览仍渲染
- **边界**：只使用首个 hit result，不做平面分类/锚点持久化/遮挡/光照估计；
  放置仅平移 + 偏航，不支持任意姿态/缩放；透明清屏只影响 alpha，透明物体
  排序/混合仍未接入；AR pass 与 VR 一样无阴影/后处理/IBL/粒子；本机无 AR
  设备，真机（Android Chrome ARCore、Quest 透视）或 WebXR Emulator 手动
  验收待执行
- Rust 测试 **455 → 458**；e2e **65 → 67**；能力矩阵 **102 → 103 项
  （99 → 100 real）**；demo 清单 **186 页 / 173 demo**（real 54）→
  **187 页 / 174 demo**（real 55）；核心 WASM 2531 → **2533 KB**
  （预算 2560 KB）

#### 能力检测与回退计划（P4-10）
- **新增 `crates/boxengine-wasm/src/capabilities.rs`**（纯 Rust，7 项单测）
  - `DeviceCapabilities`：纹理/样本上限、深度纹理、浮点颜色、GPU timer、
    各向异性上限
  - `RenderPlan`：`msaaSamples`（请求 4×，按设备钳制）、`colorTarget`
    （RGBA16F/RGBA8）、`shadowMapSize`（1024/512/0）、`particles`、
    `hdrEnvironment`、`gpuTimer`、`anisotropy`（请求 8×，按设备钳制）
  - `report()` 生成 8 行 `{feature, status(on/fallback/off), detail}`；
    `capability_json()` 输出 `{device, plan, rows}`
- **`WebGl2Renderer`**
  - `query_device_capabilities` 读取 `EXT_color_buffer_float`、
    `EXT_disjoint_timer_query_webgl2`、`EXT_texture_filter_anisotropic`
    （`MAX_TEXTURE_MAX_ANISOTROPY_EXT`）
  - 设备事实在构造时缓存，context restore 后重新查询
  - **修正深度纹理探测**：WebGL2 中深度纹理是核心能力，旧代码查 WebGL1 的
    `WEBGL_depth_texture` 扩展名导致 headless 误报“无深度纹理”（阴影被
    plan 关闭）；现在报告 1024² 阴影
- **WASM API**：`capabilityReport()`（当前设备 JSON）、
  `capabilityPlan(maxTexture, maxSamples, depth, floatColor, timer, maxAniso)`
  （给定事实生成计划，供文档/模拟器）
- **Demo** `examples/rust/capabilities.html`：实时报告 + 本机/低端/中端/高端
  预设；逐项状态徽章、设备事实、WebGPU/WebXR 浏览器探测；`?preset=low`
  可直接打开低端方案
- **文档** `docs/CAPABILITIES.md`：数据流、回退策略表、API、预设、验收证据
  与边界
- **e2e**：真实报告与回退公式逐项一致（MSAA/颜色目标/阴影/粒子/HDR/timer/
  各向异性）；低端预设 RGBA8 + 512² 阴影 + 粒子/HDR/timer 关闭；高端预设
  全部 `on`；UI 行数/选中按钮同步
- **边界**：plan 是建议值，渲染器仍在使用点再次钳制；各向异性在该轮仅
  报告，随后已在性能/完善轮次接入 mipmapped 纹理；WebGPU/XR 能力由 JS
  探测；仅 Chromium headless 验证，移动 GPU / iOS Safari 待真机抽验
- Rust 测试 **458 → 465**；e2e **67 → 68**；Vitest **252 → 254**
  （架构测试 **104 → 106**）；能力矩阵 **103 → 104 项（100 → 101 real）**；
  demo 清单 **187 页 / 174 demo**（real 55）→ **188 页 / 175 demo**
  （real 56）；核心 WASM 2533 → **2538 KB**（预算 2560 KB）

#### WebGPU XR 预研（P4-11，仅报告）
- **新增 `docs/spikes/005-webgpu-xr.md`**
  - 核对官方 WebXR WebGPU 样例：`navigator.gpu.requestAdapter({xrCompatible:true})`
    → `requestSession('immersive-vr', {requiredFeatures:['webgpu']})` →
    `new XRGPUBinding(session, device)` → `getPreferredColorFormat()` →
    `createProjectionLayer()` → `updateRenderState({layers})` → 每眼
    `getViewSubImage()` / `sub.viewport` / `sub.getViewDescriptor()`
  - 架构映射：`xr.rs` 的视图/控制器/reticle 数学与会话桥接可复用；
    `XRWebGLLayer.framebuffer` 路径不可复用；P4-3 的 256B uniform 偏移可复用
  - 核心障碍：JS `GPUTexture` ↔ Rust `wgpu::Texture` 没有稳定的零拷贝导入；
    列出四条候选路径（Rust 原生导入 / JS 主导提交 / WebGL2 桥 / 等待生态）
  - 结论：v1.0 **不交付 WebGPU XR**，G4 的 XR 由 WebGL2（P4-8/P4-9）满足；
    预研不进入默认构建，也不计入能力矩阵 `real`
  - 若 v1.1 立项：能力门 + 单/双眼 PBR + 共用 `XrFrame` + 真机验收，明确不做
    XR 阴影/后处理/IBL/粒子
- **G4 回退证据**：新增 e2e「WebGPU demos show a fallback instead of a blank
  canvas」模拟 `navigator.gpu` 缺失，逐页（三角/PBR/阴影/Bloom/粒子）断言
  fallback 可见、HUD 为 `unavailable`、原因包含 `navigator.gpu`，且无 console
  错误
- 测试规模：Rust **465**、Vitest **254**；e2e **68 → 69**（G4 回退检查）；
  核心 WASM **2538 KB** 不变

### Performance
- **实例世界矩阵/AABB 每帧缓存**：`SceneInstance` 新增 `world_matrix` /
  `world_bounds` 与 `with_cached_world()`；`model_matrix()` / `bounds()` 优先读缓存。
  主通道、深度预通道和 4 级阴影不再对同一对象重复构建矩阵与变换 8 个角点。
  1k 场景（1025 对象、951 绘制 + 74 剔除）`last_draw_ms` 从 **1.10ms** 降到
  **0.60–0.70ms**（同一 e2e 场景，三次采样 0.7/0.7/0.6）。
- **初始 MSAA 跟随能力计划**：渲染器构造时使用
  `DeviceCapabilities::plan().msaa_samples`（请求 4×，按 `MAX_SAMPLES` 钳制），
  不再硬编码 4× 后再依赖 framebuffer 创建时兜底。
- **各向异性过滤真正生效**：mipmapped 基础色纹理上传后按计划写入
  `TEXTURE_MAX_ANISOTROPY_EXT`，实际值读回缓存；新增
  `texture_anisotropy(name)`。context restore 会重新应用。无扩展/非 mipmap
  纹理保持 0（关闭）。
- `capabilities.html` 上传 2×2 探针纹理并在面板显示实际各向异性；
  `textured-scene` e2e 断言 `texture_anisotropy('checker')` 与计划一致
  （本机 headless 8×）。
- **WebGL2 场景目标升级 RGBA16F**：`build_scene_target` 优先创建
  **RGBA16F 线性 HDR** 颜色附件（需 `EXT_color_buffer_float`），MSAA 解析与
  resize 保持同一格式；失败自动回退 **RGBA8**。新增
  `set_hdr_enabled(bool)` / `hdr_enabled()`，可在运行时切换做对比。
  HDR 高光不再在进入后处理前被截断，ACES/Reinhard 获得真实高光余量。
- **Bloom 缓冲同步 RGBA16F**：half-res ping-pong 目标优先 RGBA16F
  （`set_bloom_hdr_enabled(bool)` / `bloom_hdr_enabled()`），亮部提取、模糊与
  合成保留超过 1 的能量；无浮点颜色或强制关闭时回退 RGBA8。
- `capabilities.html` 显示实际场景目标格式；`post-effects.html` e2e 新增
  LDR/HDR 对比（emissive 6.0 下场景近白像素 3011→3096；Bloom HDR
  3810 vs LDR 3273 近白像素）。
- **静态帧实例快路径**：`SceneGraph` / `ObjectStore` 各维护 revision，渲染器缓存
  `scene_instances` 快照；revision、`active_layers`、`draw_sorting` 均未变且
  没有 LOD 时，跳过 `update_world_transforms`、实例收集、排序与 AABB 计算。
  变换/颜色/材质/可见性/LOD/实例组变更都会使缓存失效。1k 场景重建
  **0.9ms → 0ms/帧**（e2e 同步验证静态帧不重建、变换/颜色/隐藏各触发一次）。
  新增诊断 `scene_rebuild_count()` / `last_rebuild_ms()`。
- **自动质量档位**：`QualityPreset::auto(device, mobile_hint)` 按能力选择
  `low` / `mobile` / `balanced`，**从不自动选 `high`**；新增
  `auto_quality_preset()`（只预测）与 `apply_auto_quality()`（应用）。
  `capabilities.html` 显示推荐档位并提供“应用自动档位”按钮。
- **构建期 `wasm-opt -Oz`**：新增 `tools/optimize-wasm.mjs`，在 wasm-pack 的
  `-O` 之后再做 `-Oz`；自动定位 wasm-pack 缓存中的 wasm-opt，缺失时保留原产物
  并警告，不阻塞构建。核心 WASM **2543 → 2521 KB（-22 KB）**，预算余量
  17 → 39 KB。已接入 `npm run build:wasm`、`build.bat`、`build.sh`。
  WebGPU preview 的 wasm 含当前 wasm-opt 不支持的特性，保持未二次优化。
- **静态阴影复用**：`WebGl2Renderer` 缓存阴影视图输入（场景 revision、相机、
  选中灯光、级联数/距离、宽高比、开关）；全部未变时保留上一帧的 CSM/点光/聚光
  深度图，跳过 `render_shadow_views`。蒙皮/morph 通过 `deform_revision` 失效，
  相机/灯光/投射者/设置变化同样失效。新增 `shadow_update_count()` 诊断。
  e2e：静态帧 1→1、移动相机 1→2、新增投射者 2→3。
- **CSM 级联混合**：`cascade_shadow_factor` 拆出单级采样函数；分割后
  **10%（最小 0.5 单位）** 区间内混合相邻级联，`u_cascade_blend` 控制；
  新增 `set_shadow_blend(bool)` / `shadow_blend()`。混合带外无额外采样，
  带内多一次 3×3 PCF。e2e：关闭/开启混合在接缝处产生 3 个网格差异，
  重新开启后与默认帧一致。
- **Demo 画廊**：新增根目录 `gallery.html`，直接读取 `demo-manifest.json`，
  渲染全部 188 个页面卡片；支持状态/渲染器筛选、搜索、真实性优先/名称/体积
  排序、URL 状态同步与 `/` 快捷聚焦。卡片链接到 `examples/` 原页面，不修改
  demo 清单、不增加 WASM 体积。
- **实例组可选阴影**：新增 `shadow_vs_instanced.wgsl`（复用实例 VAO 的
  location 4-8，隐藏实例折叠到裁剪外）；`set_instance_cast_shadows(name, bool)`
  / `instance_cast_shadows(name)`，默认关闭。阴影 pass 每视图对 `cast_shadows`
  组做包围体剔除并一次 instanced draw；组 id/version/count/visible/
  cast_shadows/model 进入阴影缓存签名。新增
  `examples/rust/instanced-shadows.html`（64 实例，可切换）。
- **透明混合**：场景片元把 `u_material.w` 作为 alpha 输出（无新增 shader 变体）。
  绘制改为**先不透明、后透明**：透明普通实例与透明实例组各自按包围体中心到
  相机的距离**从远到近**排序，开启 `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`（alpha
  目标 `ONE / ONE_MINUS_SRC_ALPHA`）并关闭深度写入；透明对象不投射阴影、不进入
  SSAO/DOF 深度预通道。新增 `set_opacity(name, alpha)` / `opacity(name)`
  （与 `set_color` 的第四分量同源，实例组支持组级 alpha）与
  `transparent_draws()` 诊断。新增
  `examples/rust/transparency.html`（3 块重叠玻璃，滑杆调 alpha、可隐藏）。
  e2e：3 块玻璃进入混合、alpha=0 回到 clear、重叠区蓝（近）102,128,216 压过
  红（远）、隐藏后透明计数归零；单测覆盖排序与 alpha 分类/钳制。
- **基础色纹理 alpha 参与透明混合**：场景片元把纹理采样的 alpha 乘进
  `u_material.w`；上传时扫描 RGBA 基级像素并记录 `has_alpha`（任一 texel
  非 255），使用该纹理的材质自动进入 back-to-front 混合通道。透明分类统一为
  「材质 alpha 或非不透明纹理」，阴影 pass、SSAO/DOF 深度预通道同步跳过；
  纹理重传/删除会递增 `textures_revision`，立即重分类并使阴影缓存失效。
  新增 `texture_has_alpha(name)` / `textures_revision()` 诊断。
  新增 `examples/rust/texture-alpha.html`（前后两层半透明纹理面板，滑杆调
  alpha、可隐藏）。e2e：alpha 0/0.5/1 的纹理分别产生零贡献、混合、完全不透明
  遮挡；两层都透明时回到 clear；单测覆盖 RGBA alpha 扫描。纹理 alpha 按对象级
  分类（任一非 255 即整对象混合），不做逐像素 alpha test/cutout；XR 仍忽略纹理。
  核心 WASM **2424 → 2427 KB（+3 KB）**。
- **逐对象阴影开关（castShadow）**：`ObjectData` / `SceneInstance` 新增
  `cast_shadows`（默认 `true`）；新增 `set_cast_shadows(name, bool)` /
  `cast_shadows(name)`。阴影 pass 逐实例跳过关闭的投射者，主通道照常绘制；
  setter 走对象 revision，重建实例并让阴影缓存自动失效。
  e2e：默认四个投射者均为 `true`，关闭 pillar 后亮度 0.2159 → 0.2181、
  全部关闭 0.2233、恢复单开 0.2211，`shadow_update_count` 1 → 2；
  未知对象返回 `false`。核心 WASM 保持 **2427 KB**。
- **Alpha test / cutout（`material.alphaTest`）**：新增
  `set_alpha_cutoff(name, cutoff)` / `alpha_cutoff(name)`。场景片元在纹理
  采样后按阈值 `discard`，幸存片元 alpha 强制为 1 并写深度，对象保持
  **不透明**路径；`cutoff = 0` 回到混合路径。阴影/SSAO/DOF 深度 pass 共用
  同一阈值：`shadow_fs.wgsl` 新增基础色纹理、`u_alpha_cutoff` 与
  `u_material_alpha`，仅当 cutoff > 0 时采样（普通投射者无额外纹理读取），
  因此镂空对象投射同样镂空的阴影；顶点阶段转发 UV。新增
  `examples/rust/alpha-cutout.html`（水平 alpha 渐变 + 红色背板）。e2e：
  cutoff 0.6 左半丢弃/右半不透明、cutoff 0 回到混合、cutoff 1 丢弃全部、
  隐藏后只剩背板；实例组通过 backing object 的 `set_alpha_cutoff` 获得
  组级 cutoff，`?cutout=0.6` 的 64 实例组在 cutoff 0↔0.6 间切换时
  transparent 1↔0、cutout 阴影恢复；单测覆盖 shadow cutout
  uniform/discard。核心 WASM **2427 → 2434 KB（+7 KB）**。
- **glTF alphaMode 导入**：`gltf_scene` 把 `OPAQUE` / `MASK` / `BLEND`
  映射到运行时透明管线：
  - `OPAQUE`：内部 `alpha_cutoff = -1` 哨兵，片元强制 alpha=1，忽略
    baseColor/texture alpha；
  - `MASK`：`alphaCutoff`（默认 0.5）映射为逐片元 cutout，对象走不透明
    路径，阴影/SSAO/DOF 深度同步丢弃；
  - `BLEND`：保留 baseColor/texture alpha，进入透明排序。
  新增夹具 `alpha-modes.gltf`（三个节点共享几何，分别 OPAQUE/MASK/BLEND）
  与 `examples/rust/gltf-alpha.html`。单测覆盖 store 映射与文档导入；
  e2e：Masked cutoff 0.25/opacity 0.8、Blended cutoff 0/opacity 0.6、
  Solid cutoff 0/opacity 1，drawn=3、transparent=1。公开
  `alpha_cutoff()` 对 OPAQUE 报告 0（负哨兵仅内部使用）。
  核心 WASM **2441 → 2443 KB（+2 KB）**。
- **XR 纹理与透明/cutout**：`xr_instance_key` 不再剥离纹理位；XR 场景绘制复用
  `set_scene_draw_uniforms` / `bind_scene_texture`（unit 2），因此基础色纹理、
  材质 alpha 与 `alphaTest` 在头显中与桌面一致。透明实例按**每眼相机**距离
  back-to-front 排序，开 `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`、关深度写，绘制后
  恢复状态再画控制器/reticle；cutout 对象保持不透明并由片元 `discard`。
  `XrStats` 新增 `transparent`，`xrRender` 返回第 4 个计数，
  `SceneStats.transparent` 同步；`?transparent=1` 给 `xr.html` 加一块带
  alpha 渐变纹理的玻璃面板。**GPU 实例组也已接入 XR**：`draw_xr` 新增
  `groups` 参数，先同步/清理 instanced VAO，再逐眼以一次 instanced draw
  绘制；组纹理、组级 cutoff、材质 alpha 与透明排序均生效，透明实例与组
  统一按每眼距离交错排序。`?group=1` 增加 6 实例的纹理 cutout 组。
  e2e：双眼场景绘制、每眼 1 次透明混合（`transparent = 2`）、6 实例组
  每眼 1 draw（draws 42 / instances 52）、诊断字段与外层 130k 亮像素保持
  不变。XR 仍跳过阴影/SSAO/Bloom/IBL/粒子。核心 WASM **2434 → 2441 KB**。
- **XR 真机验收工具包**：`xr.html` / `xr-ar.html` 新增「诊断」按钮与
  `diagnostics()` / `diagnosticsText()`：模式、参考空间、layer framebuffer、
  每眼 viewport、控制器/输入源、hit-test/reticle、放置坐标、帧数、错误；
  剪贴板复制 + console 输出。新增 `docs/XR-ACCEPTANCE.md`（VR/AR 手动步骤、
  排障表、结果模板、已知边界）。e2e 扩展断言诊断字段（VR 2×480×540 +
  `local-floor`；AR 1×960×540 + `local`/`viewer`/`hit-test`）。
- **场景着色变体合并（体积优化）**：阴影采样不再作为编译期维度，所有场景
  变体都携带阴影 uniform/函数，由 `u_dir_shadow_enabled` / `u_light_shadow`
  在运行时门控；场景变体 **32 → 16**，核心 WASM **2556 → 2424 KB（-132 KB）**，
  预算余量 **4 → 136 KB**。`scene_fragment_source` 保留 `shadow` 参数以兼容
  调用方，但 `s0`/`s1` 返回同一份源码；XR 仍使用独立 program key，避免常规
  帧遗留的阴影 gate uniform 泄漏到 XR 绘制。单测改为断言两种标志源码一致、
  且每个变体都包含完整阴影 uniform 与函数；e2e 的阴影/CSM 程序数断言由
  「默认 + 阴影」2 个改为 1 个（切换阴影不再编译新程序）。
- **XR 逐眼视锥剔除**：`draw_xr` 为每只眼睛构造 `Frustum::from_view_projection`，
  在程序查找/VAO 绑定/draw 之前跳过 `frustum_culled` 且包围体不相交的实例与
  组；透明列表构建时同样剔除。`XrStats` 新增 `culled`，`xrRender` 返回
  第 5 个计数，HUD/诊断文本显示 `culled`。`xr.html?cull=1` 放置一个屏外
  盒子；e2e 断言双眼各剔除 1 次（`culled = 2`），draws 保持 42、实例数
  保持 52。WASM 体积不变（**2443 KB**）。
- **兼容层纹理 `map` + `opacity` + `alphaTest`**：新增 `js/src/compat/textures.ts`
  （`Texture` / `DataTexture` / `TextureLoader`，`wrapS/T` 与 `minFilter`
  映射到 Rust 采样器，可选 `flipY` 行翻转）。`CompatBridge` 把 RGBA8 像素经
  `upload_texture` 上传为 `compat_tex_<id>`：同一纹理版本只传一次、多个网格
  共享同一槽位，`needsUpdate` 递增版本触发重传，`map` 移除或 `dispose()`
  后清空槽位，每帧按存活网格引用计数回收未使用纹理；`material.opacity`
  写入颜色 alpha 走透明混合，`material.alphaTest` 写入 `set_alpha_cutoff`
  复用 cutout 路径（阴影/SSAO/DOF 同步丢弃）。新增
  `examples/compat/texture.html`（程序化棋盘 / 渐变 / 镂空 alpha 纹理 +
  半透明玻璃球）。单测 7 项覆盖像素与翻转、wrap/filter 映射、共享上传去重、
  版本重传、map 置空清理、坏像素不重试、opacity/cutoff 下发；e2e 断言 3 个
  纹理 / 3 个独立槽位、revision 3→4→7、移除全部 map 后 `texture_count=0`、
  cutoff 0.5→0.8、opacity 0.35→0.2，去掉贴图后画面 distinct 约 4.8k→0.8k。
  `package.json` 新增 `./compat` 导出（`@boxuniverse/boxengine/compat`）。
  核心 WASM 仍为 **2443 KB**（本轮为纯 JS 改动）。
- **兼容层 UV 变换（per-material）**：新增
  `set_uv_transform(name, repeat_x, repeat_y, offset_x, offset_y)` /
  `uv_transform(name)`，引擎把 `repeat.xy + offset.zw` 作为
  `u_uv_transform` 逐材质上传；场景/实例/阴影/XR 顶点阶段统一计算
  `uv * repeat + offset`，因此 cutout 阴影与颜色通道的纹理位置一致。
  `SceneInstance` / `SceneInstanceGroup` / `ObjectData` 默认 `[1,1,0,0]`，
  非有限值回退默认。兼容层新增可变 `Vector2`，`Texture.repeat` /
  `Texture.offset` 变为可 `.set()` 的向量；`CompatBridge` 在纹理绑定成功后
  按值 diff 下发（重复帧不重复调用），换图/清空时重置缓存。`texture.html`
  的棋盘 2×2 平铺与渐变滚动改由该通道驱动；e2e 断言
  `[2,2,0,0]`、滚动 `offset.x`、运行中改为 `[3,1,0.25,0.5]` 且不触发纹素重传。
- **逐实例 alpha cutoff**：`SceneInstanceGroup` 新增 `cutoffs`（每实例 1 个
  float，`-1` = 继承组级），实例 VAO 增加 location 9（divisor 1）；
  `scene_vs_instanced` / `shadow_vs_instanced` 以 `flat` varying 转发，
  `scene_fs` / `shadow_fs` 用实例值覆盖 `u_alpha_cutoff`。新增
  `set_instance_alpha_cutoff(name, index, cutoff)` /
  `set_instance_alpha_cutoffs(name, &[f32])` / `instance_alpha_cutoff`；
  负值/NaN 清除覆盖，`>1` 钳制为 1。任实例阈值 > 0 时整组保持不透明
  cutout 路径，阴影 pass 也会绑定纹理（组级阈值为 0 时仍可逐实例镂空）。
  e2e 用 64 实例交替 0/1：半数组出现镂空，全部切到 1 时像素差异 > 52k，
  切到 -1 回退组级并整体回到混合，恢复 0.6 后阴影缓存刷新。
- **透明对象内部三角形排序（opt-in）**：新增
  `set_transparent_triangle_sort(name, bool)` / `transparent_triangle_sort`。
  透明 draw 前按 `view * model` 下的三角形质心 z 值远→近排序，索引写入共享
  动态 EBO 后立即绘制并把原 EBO 还给网格 VAO；≤20 000 三角，超出预算、
  蒙皮/morph 自定义网格或实例组回退索引顺序（`state_stats()[4..6]` 报告
  `triangle_sorts` / `triangle_sort_skips`）。新增
  `examples/rust/triangle-sort.html`：同一网格内三张半透明彩色面片，
  排序开/关中心色 `147,106,91` ↔ `83,124,158`，重新开启逐通道误差 < 2。
- **Inspector 浮层（P5-6）**：新增 `js/src/inspector/index.ts`，零依赖、
  不调用 GL，只读 Rust 诊断：FPS/帧耗时、draws/culled/instances、对象/实例组/
  透明绘制、程序/纹理数、状态切换（含三角形排序/跳过）、堆字节/实例容量/
  LOD/上传网格、GPU timer 与质量档位。`Inspector` 提供 `mount()` /
  `update()` / `setVisible()` / `toggle()` / `snapshot()` / `dispose()`；
  `F2` 切换、面板关闭按钮隐藏、隐藏时暂停定时器，`dispose()` 移除热键监听、
  定时器与 DOM。纯函数 `collectInspector` / `formatInspectorLines` /
  `formatBytes` 可单测；`package.json` 新增 `./inspector` 导出。新增
  `examples/rust/inspector.html`（地面 + 3 立方体 + 透明球 + 16 实例组 +
  阴影）与 e2e（真实诊断、F2 两次、关闭按钮、dispose 后 F2 不再复现）。
- **CLI（P5-5）**：新增 `js/src/cli/index.ts` 与可执行入口
  `js/bin/boxengine.mjs`（`package.json` 增加 `bin` 与 `./cli` 导出，
  `files` 包含 `bin`）：
  - `create <dir> [--force]`：生成 5 个文件的起步项目
    （`package.json` / `index.html` / `main.js` / `scene.boxscene` / `README.md`），
    场景由同一 `.boxscene` 校验器验证；非空目录默认拒绝，`--force` 覆盖。
  - `validate <file> [--json]`：复用运行时校验器，打印错误/警告的
    `code` + `path` + `message`；非法场景退出码 **2**，读取失败 **1**，合法 **0**。
  - `serve [dir] [--port] [--host]`：静态服务器，MIME 覆盖
    html/js/css/json/wasm/boxscene/glb/ktx2/hdr 等，拒绝编码路径穿越与写方法，
    `--port 0` 选择空闲端口。
  - `version` / `help`。`dist/` 写入 `package.json` (`"type": "module"`)
    以便 Node ESM 直接加载。
  单测 10 项覆盖参数解析、脚手架+校验、覆盖保护、命令层退出码、
  静态服务器 MIME/穿越/HEAD；e2e 3 项直接 spawn 打包后的 bin 验证
  帮助/版本、create→validate、非法与缺失文件的退出码。
- **three.js 迁移 codemod（P5-7）**：CLI 新增 `migrate <dir> [--write] [--strict] [--json]`：
  - 把根 `'three'` 与 `three/(examples/jsm|addons)/controls/OrbitControls` 的
    静态、side-effect、动态 import 改写为 `@boxuniverse/boxengine/compat`；
  - 命名导入逐个对照 compat 运行时导出（`SUPPORTED_COMPAT_SYMBOLS`，单测与
    compat barrel 对齐），未知符号报告 `unsupported_symbol`；
  - 无兼容实现的 loader / addon 模块保持原样并报告 `unsupported_module`；
    默认导入报告 `default_import`（compat 无 default export）；
  - 默认 **dry-run**，`--write` 才落盘；`--strict` 在仍有告警时退出 **2**，
    可用于迁移 CI 门禁；`--json` 输出文件/导入/告警统计；
  - 扫描跳过 `node_modules` / `dist` / `.git` / `target` 等目录，幂等可重复运行。
  单测 10 项覆盖符号对齐、命名/多行/默认/类型导入、OrbitControls、
  loader 子路径、side-effect/动态 import、幂等、目录扫描、dry-run/write/strict；
  e2e 1 项直接 spawn 打包后的 bin 验证 dry-run→write→再次 strict。
- **CLI `screenshot` / `bench`（P5-5 补全）**：新增 `js/src/cli/capture.ts`：
  - 目标可为远程 URL 或本地 HTML 文件/目录；本地目标自动起临时静态服务器；
  - Playwright 作为**可选依赖**按需加载（先 `playwright`，再
    `@playwright/test`），缺失时只报安装提示，不影响其它命令；
  - `screenshot` 支持 `--out/--width/--height/--wait/--selector/--channel`，
    写出 PNG 并打印尺寸/字节；
  - `bench` 用页面内 rAF 采样计算 median/p95/min/max/fps（`--frames/--warmup`），
    若页面暴露 `window.__boxengine` 则附带 renderer/draws/culled/instances/
    objects/programs/textures/drawMs；`--json` 输出结构化结果；
  - 浏览器 channel 默认读 `PW_CHANNEL`，失败自动回退到 Playwright 自带
    Chromium。单测 3 项（帧统计、参数、无浏览器前的错误）；e2e 1 项真实
    spawn bin 截图 + bench。
- **透明三角形排序优化**：排序键不再做完整 `view * model * centroid`，
  只取矩阵第三行计算视空间 z（每顶点 4 次乘加、三个顶点求和后除以 3），
  保持远→近顺序与像素结果不变；`triangle-sort` e2e 复跑一致，核心 WASM
  仍为 **2459 KB**。
- **React 适配器（P5-3）**：新增 `js/src/react/index.ts` 与包导出
  `@boxuniverse/boxengine/react`（React 作为可选 peer dependency）：
  - `BoxEngineCanvas` 管理一个 `<canvas>` + `BoxEngineWasm` 生命周期：
    惰性 `import('@boxuniverse/boxengine/wasm')`，`setup` / `onReady` /
    `onFrame` / `onError` 回调，卸载时 `dispose()`；
  - `autoResize` 用 `ResizeObserver` 跟随 CSS 尺寸，`pixelRatio` 钳制到
    0.5–3，`renderLoop` 用 rAF 调 `engine.render(now)`；
  - `ref` 暴露 `{ engine, canvas }`，`createEngine` 可注入预启动/测试引擎；
  - `useId()` 生成 SSR 稳定 canvas id，服务端渲染不加载 wasm；
  - StrictMode 双挂载安全（首次 cleanup 释放引擎，第二次重建）。
  测试 7 项（jsdom）：像素比/尺寸纯函数、SSR 输出、初始化/setup/resize/dispose、
  工厂失败 `onError`、rAF 渲染循环、ResizeObserver + DPR。
- **Vue 3 适配器（P5-4）**：新增 `js/src/vue/index.ts` 与包导出
  `@boxuniverse/boxengine/vue`（Vue ≥3.5 可选 peer dependency）：
  - 抽出框架无关的 `js/src/host/engineHost.ts`（`EngineHost`），统一
    引擎工厂、`initialize/setup/onReady`、DPR + `ResizeObserver`、rAF 循环、
    `configure()` 与幂等 `dispose()`；React 适配器同步改为复用该 host；
  - `BoxEngineCanvas` 组件提供 `setup/onReady/onFrame/onError` props、
    `autoResize` / `pixelRatio` / `renderLoop`，`expose({ engine, canvas })`；
  - Vue `useId` 生成 SSR 稳定 canvas id，服务端渲染不加载 wasm；
  - `configure()` 只在比例/自动缩放/循环开关真正变化时重建 observer/loop，
    避免挂载后重复 resize。
  测试 3 项（jsdom）：SSR 输出、初始化/setup/resize/dispose、工厂失败
  `onError`；React 7 项继续通过。
- **实例缓冲按需上传**：`SceneInstanceGroup` 新增 `matrix_version` /
  `tint_version` / `cutoff_version` 与每缓冲脏区间，`InstancedBinding`
  分别跟踪已上传版本/范围；
  - 单实例颜色/可见性只传 **16 B**、变换 **64 B**、cutoff **4 B**；
    同一帧多处修改按 `(min,max)` 合并；静态帧 **0 字节**；
  - 容量增长或 count 变化仍强制全量上传；
  - 新增 `instance_upload_bytes()` 诊断（渲染器每帧清零并累计实际
    `bufferSubData` 字节），`examples/rust/instances.html` 报告该值；
  - e2e（10 万实例）：静态 0、颜色 **16 B**、矩阵 **64 B**、cutoff **4 B**。
- **静态文档站（P5-1）**：新增 `tools/build-docs-site.mjs` 与
  `tools/verify-docs-site.mjs`：
  - 用 `marked` 渲染 README、CHANGELOG 与 `docs/**/*.md`，自动生成锚点、
    右侧目录、导航过滤与响应式暗色主题；
  - 内部 `.md` 链接改写到生成页面（相对路径按输出目录计算），非文档文件
    回退 GitHub blob/raw，避免站点内的死链；
  - 数据驱动页面：**能力矩阵**（状态/证据/搜索）、**demo 清单**（状态/
    渲染器/大小/搜索）、**API surface**（wasm/gameplay/js/node/php 全部符号，
    文件:行号回链 GitHub），另有全文档索引页；
  - `verify-docs-site.mjs` 校验 29 个页面、802 条本地链接、129 个能力、
    197 个 demo、864 行 API，并拒绝未改写的 `.md` 链接；
  - e2e 2 项：Markdown 渲染 + 导航 + 矩阵状态过滤（129 → real 126）；
    API 过滤到 `instance_upload_bytes`、demo 过滤 flagship 并打开真实 demo；
  - `build.bat` / `build.sh` / CI demos 作业接入构建与校验；Playwright
    `webServer` 先构建 docs，再启动静态服务器。
- **`.boxscene` 节点阴影与材质 cutout**：`Node` 新增 `castShadow`、`Material`
  新增 `alphaTest`（0..1）：
  - 校验器（Rust/TS/PHP）接受并校验类型/范围；`castShadow` 不再触发
    忽略告警，只有 `receiveShadow` 继续警告 `shadow_flags_ignored`；
  - `boxscene_load` 对 `castShadow: false` 调 `set_cast_shadows`，对
    `alphaTest > 0` 调 `set_alpha_cutoff`（阴影/SSAO/DOF 同步镂空）；
  - Node SDK `SceneBuilder` / PHP `SceneBuilder` 支持同样字段；
  - 夹具 +2（34 条）：合法 `cast-shadow-alpha-test` 与非法
    `invalid-alpha-test`；Rust 反序列化单测、Node/PHP 生成器单测与浏览器
    e2e 验证加载后的 `cast_shadows` / `alpha_cutoff`；
  - `docs/BOXSCENE.md` 更新节点/材质表与警告说明。
- Rust 测试 **878**；Vitest **323**（架构 **124**、兼容层 **54**、Inspector **6**、
  CLI **10**、迁移 **10**、Capture **3**、React **7**、Vue **3**）；e2e **109**；
  PHP **22**；能力矩阵 **130 项（127 real）**；demo **197 页 / 184 demo（real 65）**；
  核心 WASM **2460 KB**（预算 2560 KB，余量 100 KB）

### Fixed
- **glam `to_scale_rotation_translation()` 返回 `(scale, rotation, translation)`**，
  glTF 侧两处按 `(translation, rotation, scale)` 解构导致**平移/缩放互换**
  （`BoxTextured` 的矩阵节点被读成 position=(1,1,1) scale=0，进而整只网格被视锥剔除）；
  已在 `boxengine-loader::gltf_loader` 与 `boxengine-wasm::gltf_scene` 修正为显式重标注，
  并把 `GltfNode::local_trs` / `GltfDocument::decompose` 的契约写成**平移在前**的直觉顺序

## [0.3.0-p1] - 2026-12-02

物理 v1（方案 A：自研受控子集，提前于 P2 交付）。用户已确认不切换 Rapier。

### Added

#### WGSL 材质库 + naga 转译管线（P1-D9）
- 新 crate **`boxengine-shader`**：6 个 WGSL 阶段文件（scene vs/fs、shadow
  vs/fs、post vs/fs）是**唯一源码**；`build.rs` 用 naga 在构建期转译出
  **22 个 GLSL ES 3.00 变体**（16 场景 = 4 着色 × emissive × 阴影，6 后处理
  = 3 色调映射 × 2 色彩空间）并 `include_str!` 内嵌
- **naga 只是构建依赖**：WASM 二进制不携带 shader 编译器（体积仅增加内嵌字符串）
- **错误可定位**：WGSL 解析/校验失败 = 构建失败，消息带 `行:列`
- `deblock()` 后处理：naga 把每个 uniform 包进自动生成名字的 uniform block，
  该步骤压平成普通 uniform 并改回渲染器按名查找的名字（有断言兜底）；
  同时修掉 naga 深度纹理的两处不一致（`sampler2DShadow` 声明却发 `texture(s,vec2)` 调用、
  `f32` 接收 `vec4` 返回值）
- 变体分发表由 `build.rs` 生成（`concat!` 只接受字面量）
- 引擎侧：`build_scene_program` / `build_shadow_program` / `build_post_program`
  全部改用 `boxengine_shader::*`；删除手写的 6 个 shader 常量（315 行）
- 修复：光照数组改 `vec4[8]`（WGSL 16 字节步长）后必须用 `uniform4fv/4iv`
  上传，`uniform3fv` 是类型不匹配且 WebGL 静默忽略 → 全场景只剩 ambient
- 测试：`boxengine-shader/tests/pipeline.rs` **7 项**（版本头、无 block 残留、
  阴影 uniform 命名、变体两两不同、emissive/色调映射变体不同、WGSL 入口、
  错误行号）
- 16 项 e2e 全绿，亮度数值与替换前逐位一致

#### 能力检测与降级（P1-D10）
- `GlCapabilities`：构造时一次性查询 `MAX_TEXTURE_SIZE` /
  `MAX_RENDERBUFFER_SIZE` / `MAX_TEXTURE_IMAGE_UNITS` / `MAX_VERTEX_ATTRIBS` /
  `MAX_SAMPLES` / `WEBGL_depth_texture`；单个查询失败只回落该字段
- 阴影贴图尺寸按 `max_texture_size` 钳制；MSAA 按 `MAX_SAMPLES` 钳制
  （e2e 实测：请求 64 → 生效 16）
- 新 API：`gl_capabilities()`
- 测试：`test_geometry_utils.rs` 能力下限（场景着色器至少要 3 个属性、
  512² 阴影图、2 个纹理单元）+ e2e 钳制断言

#### 资源生命周期（P1-D7/D8）
- `build_resources()` 抽出全部 GPU 分配，启动与 context 恢复共用同一条路径
- **context lost/restore**：canvas 上注册 `webglcontextlost`（`preventDefault()`
  是 restore 能触发的前提）与 `webglcontextrestored`；丢失期间 `render()`
  静默跳过（不产生 `INVALID_OPERATION` 刷屏），恢复后整体重建资源
- **`dispose()`**：释放全部程序/纹理/缓冲/VAO/FBO/渲染缓冲并注销事件监听；
  `renderer_info()` 归零；dispose 后的 `render()` 是静默 no-op
  （pending rAF 循环不会抛未捕获异常），`is_disposed()` 可查询
- **DPR**：`resolve_size` 用 CSS 尺寸 × `devicePixelRatio`，resize 自动重建
  离屏目标
- `upload_mesh` 现在返回 `UploadedMesh`（VAO+VBO+EBO+索引数），否则 WebGL
  无法反查 VAO 持有的 buffer，dispose 会漏释放
- 新 API：`renderer_info`、`dispose`、`is_disposed`、`is_context_lost`
- e2e：`resource lifecycle` —— 基线句柄数、DPR 尺寸、丢失/恢复前后一致、
  dispose 归零

#### 架构测试：JS 零 GL 调用（P1-D11 / G1 门槛）
- `js/tests/architecture.test.ts` **27 项**：
  - `examples/rust/*.html`（11 个）逐个断言**不含任何 WebGL 调用**，
    且必须通过 `BoxEngineWasm` + `.render()` 驱动
  - `js/src` 中使用 GL 的文件必须落在显式白名单内（当前 11 个遗留渲染器文件），
    新增 GL 调用直接失败
  - 白名单**反向校验**：文件一旦迁移/删除就必须从白名单移除，保证该集合只减不增
  - 包装 `BoxEngineWasm` 的文件本身不得触碰 WebGL（防止上下文泄漏回 JS）

#### 阴影与后处理（P1-D5/D6）
- **方向光阴影**：1024² 深度贴图 + 离屏 FBO（无颜色附件），正面剔除降低
  peter-panning；场景包围球拟合正交光照矩阵；3×3 PCF + 斜率缩放偏置；
  `set_shadows_enabled` 开关（关闭时既不跑阴影通道也不编译采样变体）
- **RenderTarget + MSAA**：离屏 RGBA8 + 深度目标，4× 多采样 renderbuffer
  经 `blitFramebuffer` 解析；设备不支持时自动降级为 1×；`resize` 自动重建
- **色调映射**：`none` / `reinhard` / `aces`（Narkowicz 拟合），曝光前置乘子；
  非法名称与 NaN 曝光都被拒绝/回落
- **输出色彩空间**：`linear`（不转换，保持 P0 行为）/ `srgb`（IEC 61966-2-1）
- 后处理按 (色调映射, 色彩空间) 键缓存 program；场景通道同理按
  `ProgramKey` + 阴影位缓存
- 新 API：`set_tone_mapping`、`tone_mapping`、`set_output_color_space`、
  `output_color_space`、`set_exposure`、`exposure`、`set_msaa`、`msaa_samples`
- 测试：`test_geometry_utils.rs` 新增 4 项（光照矩阵覆盖包围球、退化方向、
  包围盒求并、色调映射/色彩空间解析）
- `examples/rust/shadows.html`、`examples/rust/post.html`

#### 材质系统（P1-C5/C6）+ 逆转置法线
- `material.rs`：`ShadeModel`（Basic/Lambert/Phong/Standard）、`ProgramKey`
  （位标志变体身份）、`ProgramCache<T>`（命中/未命中计数、失败不缓存）、
  `MaterialSoA`（结构体数组批量上传）、`MaterialParams`（金属度/粗糙度/高光指数，入队即夹取）
- 场景通道按 `ProgramKey` 编译并缓存 program：属性 location 显式固定，
  一套 VAO 服务所有变体；`shader_program_count()` / `shader_cache_stats()` 暴露统计
- `SCENE_FS` 支持 4 种着色：Basic（无光照）、Lambert、Phong（Blinn 高光）、
  **Standard（Cook-Torrance GGX：D/G/F 三项 + 能量守恒漫反射权重）**
- **非法线矩阵**：`normal_matrix()` = 线性部分的逆转置，奇异缩放回退单位阵；
  `SCENE_VS`/`CUBE_VS` 都改用 `u_normal_matrix`
- 新 API：`set_material`、`material`、`set_material_roughness/metallic/shininess`、
  `shader_program_count`、`shader_cache_stats`
- 测试：`material.rs` **13 项**、`test_geometry_utils.rs` 新增 4 项法线矩阵
- `examples/rust/materials.html`：4 着色模型 × 3 参数档同屏

#### 多光源场景通道（P1-D4）+ 几何工具（P1-C3）
- `geometry.rs`：`local_bounds`（局部包围盒）、`recompute_normals`（面积加权重算，
  按网格尺度的相对退化阈值，避免球极噪声翻转法线）、`compute_tangents`
  （Lengyel 切线 + Gram-Schmidt + 手性 `±1`，UV 塌陷时回退到正交向量）
- `webgl2.rs`：场景通道改用 `SCENE_VS`/`SCENE_FS` —— ambient + hemisphere +
  最多 **8 个** directional/point/spot（距离平方衰减 + range 窗口 + 聚光
  smoothstep 锥形 + Blinn-Phong 高光）；点光/聚光按到相机距离优先占槽，
  无光源时回落到 P0 的默认方向光
- `SceneLight` / `SceneLightKind` / `MAX_SCENE_LIGHTS` 公开导出
- 引擎绑定：`create_light`、`set_light_intensity/range/cone_degrees/direction/ground`、
  `light_intensity`、`is_light`、`light_count`；光源方向跟随节点世界旋转
  （three.js 约定：沿局部 -Z 照射）；光源不产生 draw call、不参与物理
- 测试：`test_geometry_utils.rs` 8 项、`lib.rs` 光照 6 项（方向随旋转、
  强度乘色、锥角 cos、半球天空/地面、kind 解析、默认值）
- `examples/rust/lights.html`：平行光 + 2 点光 + 聚光 + 半球光同屏

#### 几何图元（P1-C2）
- `geometry.rs`：`plane_mesh` / `cylinder_mesh` / `cone_mesh` / `torus_mesh` /
  `capsule_mesh`，全部共享 `pos(3)+normal(3)+uv(2)` 场景布局
- `SceneMesh` 扩展为 7 种（Cube/Sphere/Plane/Cylinder/Cone/Torus/Capsule），
  `SceneProgram` 改为按槽位存放 VAO；`create_mesh(name, type)` 直接接受新类型
- `SceneInstance.frustum_culled`：单个对象可关闭视锥剔除
- 物理碰撞体推导：曲线图元（cylinder/cone/torus/capsule）在 v1 中近似为 AABB（文档已注明）
- 测试：`tests/test_primitives.rs` **8 项** —— 拓扑、单位法线、外向绕序、
  包围盒、极小分段数、共享布局
- `examples/rust/primitives.html`：7 种图元同屏自转，e2e 像素回读

#### Rust 场景图内核（P1-A/P1-B）
- `boxengine-core::handle`：代际 `Handle<T>` + 槽位 `Arena<T>`（跨 Arena 别名拒绝、
  10k churn 零增长、`clear` 复用槽池）
- `boxengine-core::math`：`Radians`/`Degrees` 类型化角度单位，全库内部角度统一为弧度
- `boxengine-core::scene_graph`：`SceneGraph` ——
  - 父子层级 + 代际节点句柄（失效句柄报错、环检测、删除时子节点自动挂到祖父）
  - 脏传播：两阶段线性 pass（迭代 DFS 求父先序 + 单遍矩阵重建），
    **10k 节点 clean pass 0.9ms**，根变更传播 3.5ms
  - 组件：`MeshComponent`/`LightComponent`/`CameraComponent`
  - 渲染标志：`visible`/`layers`/`renderOrder`/`frustumCulled`
  - 事件：`added`/`removed`/`beforeRender`，**仅注册节点派发**
- 引擎绑定：`ObjectStore` 改为「Arena 对象 + 场景图节点」双结构，transform 单一数据源；
  新增 `set_parent`、`get_world_position`；物理同步与碰撞体推导读取场景图
- 渲染标志（P1-B3）：`set_layers` / `set_active_layers` / `set_render_order` /
  `set_frustum_culled`；`rebuild_scene_instances` 按图层过滤并按 renderOrder 稳定排序，
  `SceneInstance.frustum_culled = false` 的对象视锥外也绘制
- 节点事件（P1-B4）：`set_node_listeners` / `node_listeners` / `drain_node_events`
  （返回 `"added:父:子"` / `"removed:名"` / `"beforeRender:名"`），
  每帧 `render()` 派发 beforeRender；事件队列上限 4096 防止不 drain 时膨胀
- `set_parent` 现在也会对注册了 `added` 的父节点派发事件（JS 唯一的挂载路径）
- 测试：`test_handle.rs` 9 项、`test_scene_graph.rs` 11 项、`object_store` 6 项
- `examples/rust/hierarchy.html`：父级旋转 + 子级公转 + 孙级继承的可视化 demo；
  e2e 断言局部坐标不变、世界坐标随父级运动、父隐藏子可见

#### Rust 场景渲染器（P1）
- `webgl2.rs`：`SceneInstance`（网格/位置/欧拉旋转/缩放/颜色）与 `SceneCamera`
  （位置/目标/上方向/FOV/near/far），`WebGl2Renderer::draw_scene` 支持任意实例列表
- `sphere_mesh(segments, rings)`：与立方体共享 `pos(3)+normal(3)+uv(2)` 布局的 UV 球
- `BoxEngineWasm` 新增 `set_demo("scene")`、`set_camera`、`camera_position`、`set_camera_fov`
- 引擎物理绑定：`add_physics_body` / `add_static_physics_body` 按网格类型与缩放
  **推导碰撞体**（box/sphere/plane），不再固定球体；新增 `set_physics_material`、
  `physics_body_count`、`physics_sleeping_count`、`physics_step_stats`
- `examples/rust/physics-stack.html`：真实 100 盒 + 地面堆叠 demo，HUD 显示睡眠数/流形数/FPS
- `Frustum`（Gribb/Hartmann 六平面提取）与 `SceneInstance::bounds()`：
  `draw_scene` 自动跳过视锥外实例，返回 `SceneStats { drawn, culled }`
- `examples/rust/scene-grid.html`：1024 盒 + 地面，验证 1k 对象绘制与剔除
- 测试（P1 累计 **+89 项 Rust / +11 项 e2e**）：
  - `test_webgl2_geometry.rs` +8（球体拓扑/法线/半径、模型矩阵、相机投影、AABB、视锥剔除）
  - `test_primitives.rs` 8（7 种图元拓扑/法线/绕序/包围盒）
  - `test_geometry_utils.rs` 17（几何工具、逆转置法线、阴影矩阵、后处理解析、能力下限）
  - `material.rs` 13、`lib.rs` 光照 6、`object_store` 6、`test_handle` 9、
    `test_scene_graph` 11、`boxengine-shader/tests/pipeline` 7
  - e2e +11：101 刚体物理、1025 对象场景、嵌套变换、WASM 内存增长 P1-A5、
    渲染标志与节点事件 P1-B3/B4、7 种图元、多光源 P1-D4、材质与 program 缓存
    P1-C5/C6、方向光阴影 P1-D5、RenderTarget/色调映射/色彩空间 P1-D6、
    资源生命周期 P1-D7/D8
- `BoxEngineWasm::debug_grow_memory`：e2e 用它强制 64MiB 线性内存增长，
  验证跨边界数组（`.slice()` 拷贝）在旧 `ArrayBuffer` detach 后仍有效

#### 物理 v1（重写 `boxengine-physics`）
- `broadphase.rs`：sweep-and-prune 宽相，输出排序去重的候选对
- `contact.rs`：窄相流形 —— 球-球、**盒-盒（AABB）**、球-盒、平面-球、平面-盒
- `physics_world.rs`：
  - 顺序冲量求解器，10 次迭代，交替正/反扫描
  - 接触热启动（跨帧缓存法向/双切向冲量）
  - 库仑摩擦（双切向）与恢复系数阈值（<1 m/s 不反弹）
  - **split impulse** 位置求解（伪速度），不把位置修正变成弹跳
  - 睡眠/唤醒（0.08 m/s 持续 0.5s）
  - 固定步长累积器（`max_sub_steps` 限制时间债）
  - `StepStats`（宽相对数、流形数、接触点数、睡眠数）
  - `raycast` 支持球/盒/平面；`set_collider` / `body_count` / `wake_body` / `wake_all`
- 测试：`crates/boxengine-physics/tests/test_box_stack.rs` **12 项**，
  含 100 盒 60s 堆叠、1k 盒性能预算、摩擦、反弹、确定性、句柄失效

#### three.js 兼容层（P1-E）
- `js/src/compat/`：**纯 JS 场景图 + Rust 渲染**。`Object3D`/`Group`/`Scene`/`Mesh`/
  `PerspectiveCamera`/`OrthographicCamera`、`Color`、四种材质、五种灯光、
  `OrbitControls`、`WebGLRenderer` 门面- **零 GL 依赖**：兼容层自身不创建 GL 上下文；`WebGLRenderer` 必须通过
  `{ engine }` 或 `WebGLRenderer.setEngineFactory()` 注入 Rust WASM 引擎
- **增量桥 `CompatBridge`**：本地场景图只在变化时推送到 WASM；普通字段赋值
  （`mesh.position.x = 1`）也能被数值比较捕获；四元数为旋转权威、提交时转 XYZ 欧拉；
  `Euler`/`Quaternion` 属性访问器 + `onChange` 双向同步
- **组节点**：用隐藏 box 代理承载父子层级，可见性按祖先链折叠（引擎可见性不继承）
- **材质**：`MeshBasicMaterial`/`MeshLambertMaterial`/`MeshPhongMaterial`/
  `MeshStandardMaterial` → Basic/Lambert/Phong/Standard(GGX)；默认 `Mesh` 材质对齐
  three.js 的 `MeshBasicMaterial`；粗糙度/金属度/高光指数/颜色实时同步
- **灯光**：AmbientLight 汇总为单一 `u_ambient`；HemisphereLight 的 `groundColor`
  走 `set_light_ground`；Directional/Point/Spot 的方向由 `light.target` 世界位置推导，
  SpotLight `penumbra` 映射为内外锥角
- **渲染器状态**：构造时输出色彩空间设为 `srgb`（three.js 默认）；
  `shadowMap.enabled`、`toneMapping`、`toneMappingExposure`、`setClearColor`
  直达 Rust；`renderer.info.render.calls/frame` 由引擎统计回填
- **Rust 新增 API**：`set_clear_color`、`set_ambient_color`（context restore 后重放）
- **6 个移植示例**：`examples/compat/{orbit,lights,shadows,materials,post,pbr-room}.html`
- **G1 m1-pbr-room**：23 对象 / 4 灯 / 17 draw calls；中位帧 **16.70ms（59.9 fps）**，
  P95 16.80ms；PBR + 方向光软阴影 + ACES
- **Raycaster（P1-E4）**：`crates/boxengine-wasm/src/raycast.rs` —— 每次查询按当前
  世界变换重建 **BVH**（最长轴中位数切分、叶节点 4 个对象），只对射线穿过的
  AABB 做 Möller–Trumbore 三角形测试（双面、min/max 距离窗口、逆转置法线）；
  `BoxEngineWasm::raycast_scene` 返回 `[distance, point, normal, face]`，
  `raycast_hit_name()` 给出对象名；`js/src/compat/Raycaster.ts` 提供
  `setFromCamera`（透视/正交反投影）与 `intersectObjects`（子树过滤、
  near/far、按距离排序，越界命中通过推进 `min_distance` 跳过）
- 测试：`js/tests/compat.test.ts` **45 项**（含 Raycaster 7 项）；
  `js/e2e/compat-demos.spec.ts` **7 项**
  （像素回读：轨道拖拽、五灯开关、阴影开关像素差、四种材质、ACES 裁剪率、
  房间帧率、Raycaster NDC + 真实指针点击拾取）
- 示例：`examples/compat/pick.html` —— 点击方块高亮并回显命中对象与距离

### Changed
- 物理求解不再依赖 HashMap 迭代顺序；宽相对与求解顺序均确定性排序
- `RigidBody` 新增 `take_force`、`linear_damping`、`wake_up`、睡眠计时 API
- `Collider` 实现 `Debug`；`PhysicsWorld` 改用槽位存储 + 稳定 ID
- 版本号 `0.2.0-p0` → `0.3.0-p1`

### Fixed
- **多体堆叠穿地**：P0 单次 50% 位置修正导致下方体被压进地面；已由 split impulse 修复
- **盒体无窄相**：盒-盒/球-盒/平面-盒现已产生接触
- **摩擦/恢复系数未接线**：`RigidBody::friction/restitution` 现已参与求解
- **无睡眠**：静止堆叠会永久消耗求解迭代；现已休眠

### Performance
- 100 盒堆叠 60s：100/100 睡眠，最大速度 0，最低盒 y=0.4936
- 浏览器（Edge/WebKit WebGL）100 盒 demo：100/100 睡眠，底盒 y=0.495，绘制 <0.1ms
- 浏览器 1025 对象场景：951 绘制 / 74 视锥剔除，CPU 提交 **0.5ms**（30fps 预算 33ms）
- 1k 盒密集接触（2623 流形，强制全清醒）：**release 3.888 ms/步**（预算 16ms）
- debug 23.253 ms/步（CI 预算 33ms）

### Known gaps（物理 v1 的受控子集边界）
- **盒体不旋转**：无 OBB、惯性张量、力矩/翻滚；多点流形待旋转版本恢复
- **胶囊/圆柱无窄相**；**无 CCD**；**关节未接入求解**；**无角色控制器**
- 1k 盒数据来自宿主机 release，浏览器/WASM 基准页待 P2 复测

---

## [0.2.0-p0] - 2026-12-02

P0「真实性重置 + 工程基线 + 架构 Spike」。本版本不新增对外功能，
只做三件事：**让构建可复现、让测试存在、让宣称与实现一致**。

### Added

#### Rust WebGL2 渲染器（新，JS 不参与 GL）
- `crates/boxengine-wasm/src/webgl2.rs`：Rust 持有 `WebGl2RenderingContext`、
  shader program、VAO、纹理与绘制状态
- 三个冒烟 demo：`examples/rust/{triangle,lit-cube,textured-cube}.html`
- 能力：深度测试、法线、方向光、透视矩阵、索引绘制、UV、程序化棋盘纹理
- `BoxEngineWasm::{set_demo, last_draw_ms, renderer_name}` 新增 API

#### 批量边界（Spike 1）
- `crates/boxengine-wasm/src/boundary.rs`：脏标记场景图 + 每帧单次批量提交
- 10k 节点提交 + 世界矩阵更新 **release 0.208ms**（门槛 1.5ms）

#### wgpu Spike（Spike 2/3）
- `crates/boxengine-wgpu-spike/`：wgpu 23 三角形渲染器，宿主与 wasm32 均可编译
- 为 ADR-006 的后端选型提供编译层证据

#### 测试
- Vitest 单元测试：`js/tests/{math,scene}.test.ts`（8 项）
- Rust 几何测试：`crates/boxengine-wasm/tests/test_webgl2_geometry.rs`（8 项，
  含三角形/立方体绕序断言）
- Rust 边界测试：`crates/boxengine-wasm/tests/test_boundary.rs`（7 项）
- 物理测试：`crates/boxengine-physics/tests/test_box_stack.rs`（5 通过 + 2 项门槛 `#[ignore]`）
- Playwright e2e：`js/e2e/rust-demos.spec.ts`（5 项，**回读 framebuffer 像素**验证）

#### 工程基线
- CI 重写为 5 个可绿任务：Rust（Linux+Windows）、JS、demo 清单、WASM、e2e
- `tools/build-demo-manifest.mjs` / `verify-demos.mjs`：135 个 HTML 全覆盖清单
- `tools/build-demos.mjs`：构建期注入真实性徽章（不修改 `examples/` 源文件）
- `tools/build-capability-matrix.mjs` / `verify-capability-matrix.mjs`：
  能力状态由测试证据推导，无手工 `real`
- `tools/serve.mjs`：可复现的静态服务器
- `build.bat` 改为非破坏式；新增 `clean.bat` 显式清理
- `js/package.json` 修正构建路径与产物名；生成 `package-lock.json`

#### 文档
- ADR-001 ~ ADR-007（全内核、Rust 双渲染器、批量边界、自研物理、
  WebGPU/XR 并行、WebGL2 后端选型、**放弃 BoxUniverse 旧格式兼容**）
- Spike 报告 4 篇 + 索引（`docs/spikes/`）
- README 重写为「已验证可用 / 尚未实现」两节

### Fixed
- `cargo check --workspace` 失败：`ObjectData` 初始化缺 `physics_body_id`
- `boxengine-wasm` 依赖 7 个未使用 crate，其中 `boxengine-render` 拉入 wgpu、
  `boxengine-particle` 拉入 `rand → getrandom` 导致 wasm 编译失败
- `boxengine-core` 在 wasm32 目标引用 `web_sys` 却未声明依赖
- `js/create-bundle.js` 硬编码 `E:/C/boxrust-universe/...` 绝对路径
- `build.bat` 构建前无条件删除 `dist`/`pkg`/`target`
- `js/package.json` 的 `build:wasm` 路径错误、`module` 指向不存在的产物
- GLSL fragment/vertex 精度不匹配导致程序链接失败
- canvas 尺寸取属性值（300×150）而非 CSS 盒 × devicePixelRatio

### Changed
- **D9：不再兼容 BoxUniverse 旧格式**，相关宣称从 README/文档移除
- WebGL2 渲染器由 TypeScript 改为 **Rust**（ADR-002）
- 版本号 `0.1.0` → `0.2.0-p0`

### Deprecated
- `js/src/WebGLRenderer.ts`、`Scene.renderWebGL`：标记 legacy，
  Rust 路径通过 P1 验收后删除
- `js/dist/boxengine-browser.js`（Canvas2D 独立引擎）：仅服务 legacy demo

### Known gaps（有测试证明未达标）
- **glTF 未实现**：loader 返回 `InvalidFormat("glTF loading not implemented yet")`
- **PBR / 阴影 / 实例化 / 后处理未实现**
- **物理多体堆叠穿地**，box-box 窄相缺失（G2-P 门槛 `#[ignore]`）
- **WebGPU / WebXR 无浏览器端运行实现**
- 119 个历史 demo 中 `real` 仅 3 个（新增的 Rust 冒烟 demo）

---

## [0.1.0] - 2026-09-01

> ⚠️ **历史条目，宣称未经验证**。下列入项为当时文档所声称的内容；
> 2026-12-01 审计确认其中多数为骨架或未接入渲染路径。保留原文仅作历史记录，
> **不代表当前可用**。当前真实能力见 `0.2.0-p0` 与 `capability-matrix.json`。

### Added

#### Core Engine
- Engine initialization and lifecycle management
- Event system with typed events
- Time management with FPS tracking
- Configuration system with JSON support

#### Rendering
- WebGL2 renderer implementation
- WebGPU renderer abstraction
- Renderer trait for backend abstraction
- Clear, present, and resize operations

#### Scene Management
- Scene graph with parent-child relationships
- SceneObject with transform system
- Transform component (position, rotation, scale)
- Camera system (perspective and orthographic)
- Light system (directional, point, spot)
- Material system (standard, basic)

#### Geometry
- Box geometry generation
- Sphere geometry generation
- Plane geometry generation
- Cylinder geometry generation
- Cone geometry generation
- Torus geometry generation

#### Physics Engine
- PhysicsWorld with gravity simulation
- RigidBody (static, dynamic, kinematic)
- Collider shapes (sphere, box, capsule, cylinder, plane)
- Collision detection (sphere-sphere)
- Collision response with impulse resolution
- Raycast support
- PhysicsMaterial with presets (ice, rubber, metal, wood)
- Joint system (fixed, hinge, slider, ball socket)

#### Animation System
- AnimationClip with keyframes
- Keyframe interpolation (linear, step, smooth)
- Animation playback with looping
- Animation state machine (play, pause, stop)
- Animator with multiple animation support
- Skeleton and Bone system

#### Particle System
- ParticleSystem with emitter management
- ParticleEmitter with configurable emission
- Particle shapes (point, circle, sphere, cone, box)
- Particle lifetime and color interpolation
- Gravity modifier
- Configurable particle properties

#### Asset Loading
- AssetLoader with format detection
- .boxgame file loader (BoxUniverse binary format)
- .boxscene file loader (BoxUniverse JSON format)
- JSON scene loading
- Load options for textures, animations, audio

#### WASM Bindings
- BoxEngineWasm JavaScript API
- Canvas initialization and management
- Object creation and manipulation
- Scene loading from JSON
- Resize handling
- Error handling with JsValue

#### JavaScript/TypeScript API
- BoxEngine class with full API
- Scene, Camera, Mesh, Material, Light classes
- Geometry generation utilities
- Math utilities (Vec3, Mat4, Color)
- TypeScript type definitions

#### PHP SDK
- Engine class for PHP integration
- SceneBuilder with fluent interface
- HTML/JS code generation
- JSON scene export
- Vec3 and Color math classes

#### Examples
- Basic 3D scene example
- PHP integration example
- Complete application example with UI controls

#### Build System
- Cargo workspace configuration
- wasm-pack build integration
- npm package configuration
- Composer package configuration
- Windows and Linux build scripts
- Development server script
- WASM optimization settings

#### Documentation
- Comprehensive README with examples
- API reference documentation
- PHP SDK documentation
- Build instructions
- Project structure overview

### Changed

- None (initial release)

### Deprecated

- None (initial release)

### Removed

- None (initial release)

### Fixed

- None (initial release)

### Security

- None (initial release)

## [Unreleased]

### Planned

- glTF model loading
- Audio system integration
- Post-processing effects
- Shadow mapping
- Environment mapping
- Skeletal animation rendering
- GPU particle simulation
- WebGPU backend implementation
- Performance benchmarks
- VS Code extension
- WordPress plugin

---

## Release Notes

### v0.1.0 - Initial Release

This is the first public release of BoxUniverse-RustWASM, a high-performance 3D engine for web built with Rust and WebAssembly.

**Key Features:**
- Complete 3D engine with rendering, physics, animation, and particles
- Rust + WASM for superior performance
- WebGL2 with WebGPU abstraction
- PHP integration via JavaScript bridge
- BoxUniverse IDE compatible
- TypeScript support with full type definitions

**Getting Started:**
```bash
# Build the project
./build.sh  # Linux/macOS
build.bat   # Windows

# Run examples
cd examples/basic
npx serve
```

**Known Limitations:**
- WebGPU backend not yet implemented (WebGL2 only)
- glTF loading not yet implemented
- Audio system placeholder only
- No shadow mapping yet

**Feedback:**
Please report issues and feature requests on GitHub.
