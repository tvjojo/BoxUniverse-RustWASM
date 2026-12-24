# BoxEngine 与 three.js r187 全面差距分析
## 兼：可被引用的通用 Web 3D 引擎能力研究方案

> 审计日期：2026-12-01  
> 审计对象：`E:\C\BoxUniverse-RustWASM`（当前工作区）  
> 对标版本：three.js **r187**（2026-10-30 发布，npm `three@0.187.0`）  
> 文档性质：**现状审计 + 差距研究 + 升级依据**，不包含代码变更  
> 结论状态：**方向已于 2026-12-01 确认；实施计划见 v2.2，待启动 P0**

---

## 0. 一页结论（Executive Summary）

### 0.1 一句话判断

当前项目与 three.js 的差距，**不是"少几个高级特性"，而是核心渲染管线尚未真正成立、四套实现彼此割裂、演示与引擎能力严重脱节**。  
现阶段应优先做"真实性重置 + 核心管线重建"，而不是在现有结构上继续堆功能。

### 0.2 五个必须正视的事实（均有代码证据）

| # | 事实 | 证据 | 影响 |
|---|------|------|------|
| 1 | WebGL 主路径对**所有网格使用无光照 Basic Shader**，灯光从不参与渲染 | `js/src/Scene.ts:254` → `WebGLRenderer.renderMesh()`；`js/src/WebGLRenderer.ts:200` 固定 `basicShader`；`renderMeshPhong()` 从未被调用 | 场景没有真实光照、阴影、PBR；视觉上限是纯色三角面 |
| 2 | 材质上的纹理槽位**从未被绑定或采样** | `js/src/Material.ts:21-25` 有 5 个纹理字段；`WebGLRenderer.ts` 中无 `bindTexture`、无 `sampler2D` | 纹理、法线贴图、PBR 贴图全部无效 |
| 3 | Rust/WASM **没有参与渲染**，且工作区**编译失败** | `crates/boxengine-wasm/src/lib.rs:130` 的 `render()` 只更新 FPS；同文件 `:175` 缺少 `physics_body_id` 字段，`cargo check --workspace` 报 E0063 | WASM 叙事与产品实际不符；CI 不可能通过 |
| 4 | 存在**四套互不连通**的逻辑实现：Rust crates、TypeScript 引擎、Canvas2D 单文件引擎、PHP 生成器（`boxengine-bundle.js` 是 TS 的打包副本，但 API 已漂移，单独计为风险） | `js/src`（TS）、`js/dist/boxengine-browser.js`（Canvas2D）、`js/dist/boxengine-bundle.js`（另一套打包）、`php/src/Engine.php` 指向不存在的 `boxengine_wasm.js` | 修一个功能要改四处；用户看到的能力取决于打开哪个 demo |
| 5 | **0 个自动化测试、0 个性能基准**，构建脚本会先删 `dist` 再失败 | `tests/` 为空；无 `package-lock.json`；`build.bat` 先 `rmdir js\dist`，随后 WASM 构建失败 | 无法证明"升级完成"；任何重构都没有安全网 |

### 0.3 能力评分（0–5，粗粒度）

> 评分标准：0 = 无；1 = 有演示/骨架；2 = 有可运行子集；3 = 可用于小型生产；4 = 覆盖主流需求；5 = 行业标杆/生态完整。  
> three.js 分数按"核心 + 官方 addons"计，不含第三方生态。

| 能力域 | three.js r187 | BoxEngine 现状 | 差距 | 结论 |
|---|---:|---:|---:|---|
| 渲染管线 | 5.0 | 1.0 | -4.0 | 仅有清屏 + 无光照三角形 |
| 场景图 / 对象模型 | 5.0 | 1.5 | -3.5 | 扁平 Map，无父子变换 |
| 数学库 | 5.0 | 2.0 | -3.0 | 仅 Vec3/Mat4/Color |
| 几何体 / BufferGeometry | 5.0 | 1.5 | -3.5 | TS 仅 3 种图元，无属性抽象 |
| 材质 / Shader | 5.0 | 1.0 | -4.0 | 2 个固定 Shader，无 permutation |
| 纹理 / 颜色管理 | 5.0 | 1.0 | -4.0 | 有封装，主路径不采样 |
| 光照 / 阴影 | 5.0 | 0.5 | -4.5 | 灯光被忽略，阴影仅字段 |
| 资产 / glTF | 5.0 | 0.5 | -4.5 | glTF loader 返回 not implemented |
| 动画 / 骨骼 | 5.0 | 1.0 | -4.0 | Tween 骨架，未接渲染 |
| 后处理 | 5.0 | 1.0 | -4.0 | 有 5 个 Pass，未接主循环 |
| 性能 / 规模化 | 5.0 | 1.0 | -4.0 | 无实例化/合批/裁剪接入 |
| 工程化 / 测试 | 5.0 | 0.5 | -4.5 | 0 测试，构建不可复现 |
| 文档 / 演示可信度 | 5.0 | 1.0 | -4.0 | 大量"演示能力"未接入引擎 |
| 生态 / 社区 | 5.0 | 0.0 | -5.0 | 无 npm 发布、无 wrappers、无插件 |

**综合判断：当前处于"原型拼装期"，尚未进入"引擎产品期"。**

### 0.4 战略（已于 2026-12-01 确认）

不要正面复制 three.js 的全部功能。确认后的定位是：

> **以 three.js 兼容核心 API 降低迁移成本，以 PHP/Node 后端可编排场景形成差异化，以 Rust/WASM 全内核（场景图、几何、动画、裁剪、物理、渲染后端）承载状态、计算与绘制，做"可信、可测、可被后端引用"的 Web 3D 引擎。**

三条主线：

1. **兼容线**：实现 three.js 常用子集（Object3D / BufferGeometry / PBR / glTF / OrbitControls），让 60–70% 的常见 three.js 代码可迁移。
2. **差异线**：PHP/Node 场景 DSL、`.boxscene` 确定性格式、服务端生成 + 客户端流式加载。
3. **内核线**：场景图、动画、裁剪、物理、WebGL2/WebGPU 渲染后端的权威实现都放在 Rust；但必须通过"JS 本地镜像 + 每帧批量提交 + 渲染包留在 Rust"控制边界成本，禁止逐属性 WASM 调用与 JS `gl.*` 调用。

> 全内核、Rust 双渲染器、自研物理、WebGPU/XR 并行、5 人 6 个月是高风险组合，计划中已设置 G0–G6 阶段决策门与降级路径。

---

## 1. 研究方法与证据边界

### 1.1 本轮做了什么

| 方法 | 内容 | 产出 |
|------|------|------|
| 静态代码审计 | 逐个读取 14 个 Rust crate、41 个 TS 源文件、构建脚本、PHP SDK | 能力与接线关系 |
| 构建验证 | `cargo check --workspace`、`tsc --noEmit -p js/tsconfig.json` | Rust 失败、TS 通过 |
| 资产盘点 | 统计源文件、行数、demo 数量、测试数量 | 量化基线 |
| 演示抽样 | 抽查 `basic/webgpu/shadows/fps-game` 等 demo 的脚本入口 | 演示与引擎脱节 |
| 对标研究 | three.js r187 GitHub tree、npm 版本、release notes | 功能面与前沿方向 |
| 架构推演 | 基于现状设计目标架构、阶段与验收标准 | 产品计划 |

### 1.2 本轮没有做什么（必须说明）

- **没有做浏览器实机渲染对比**：当前 WebGL 路径本身不具备可比性，先修复再基准更有意义。
- **没有做 GPU 性能采样**：暂无稳定的基准场景与统一硬件基线。
- **没有做用户访谈**：PHP 开发者需求将在 Phase 0 的研究任务中补齐。
- **没有评估 BoxUniverse 外部仓库**：`Cargo.toml` 曾引用 `../BoxUniverse/*`，但该目录不存在；当前 crate 实际未使用这些依赖。

### 1.3 量化基线

| 指标 | 数值 | 说明 |
|---|---:|---|
| TypeScript 源文件 | 41 | `js/src/**/*.ts` |
| TypeScript 代码行 | 9,622 | 含注释/空行 |
| Rust 源文件 | 49 | `crates/**/*.rs` |
| Rust 代码行 | 6,047 | 含注释/空行 |
| 示例 HTML | 119（含测试页） | `examples/wasm/*.html` |
| 自动化测试文件 | **0** | `tests/` 为空 |
| 性能基准 | **0** | 无 benchmark harness |
| 已构建 WASM 产物 | **0** | 无 `pkg/` |
| `package-lock.json` | **0** | CI `npm ci` 会失败 |
| three.js 核心源文件（r187） | 757 个 `.js` | `src/` |
| three.js 核心 loader 文件（r187） | 19 个 `.js` | `src/loaders/`（不含 nodes） |
| three.js addons（r187） | 570 个文件 | `examples/jsm/` |
| three.js 官方示例页（r187） | 622 个 HTML | `examples/` |
| three.js 几何类 / 后处理文件 / 控制器 | 21 / 30 / 9 | 文件数 |

> 说明：文件数不等于质量，但能反映"能力面宽度"。three.js 自 2010 年持续迭代 15 年以上，当前 119k+ GitHub stars；本项目 2026-09 才开始成型，差距是时间与工程体系的复合结果，不应期待短期全面追平。

---

## 2. 现状全景：四套引擎与断开的链路

### 2.1 架构实况

```mermaid
flowchart TB
    subgraph A["① Rust Crates（6,047 行，cargo check 失败）"]
      A1[boxengine-render<br/>只有抽象与类型]
      A2[boxengine-scene<br/>局部变换/无父子矩阵]
      A3[boxengine-physics<br/>球-球玩具物理]
      A4[boxengine-animation<br/>关键帧骨架]
      A5[boxengine-loader<br/>glTF 未实现]
    end

    subgraph B["② TypeScript 引擎（9,622 行，tsc 通过）"]
      B1[BoxEngine/Scene/Mesh]
      B2[WebGLRenderer<br/>Basic Shader 固定路径]
      B3[Texture/Material<br/>纹理槽位未接线]
      B4[Raycaster/LOD/Instancing<br/>独立类，未接主循环]
    end

    subgraph C["③ Canvas2D 单文件引擎"]
      C1[boxengine-browser.js<br/>canvas.getContext('2d')]
      C2[20 个 demo 直接使用]
    end

    subgraph D["④ Bundle 版 WebGL 引擎"]
      D1[boxengine-bundle.js<br/>与 TS 同源代码拷贝]
      D2[99 个 demo 使用]
    end

    subgraph E["⑤ PHP SDK"]
      E1[SceneBuilder → JSON/HTML]
      E2[引用不存在的 boxengine_wasm.js]
    end

    A -. "无 wasm 绑定/无产物" .-> B
    B -. "构建脚本硬编码路径" .-> D
    C -. "完全独立实现" .-> D
    E -. "产物缺失" .-> B
```

### 2.2 四套实现的差异

| 实现 | 入口 | 渲染方式 | 使用它的 demo | 问题 |
|---|---|---|---|---|
| Rust crates | `crates/*` | 无实际 GPU 绘制（`WebRenderer` 仅抽象） | 0 | 编译失败；无 wasm 产物 |
| TypeScript 引擎 | `js/src/index.ts` | WebGL2，Basic Shader | 约 99 个（经 bundle） | 未接光照/纹理/阴影/后处理 |
| Canvas2D 引擎 | `js/dist/boxengine-browser.js` | Canvas 2D 多边形绘制 | 20 个 | 与 TS 引擎 API 不完全一致 |
| PHP SDK | `php/src` | 生成 HTML + JSON | 1 个示例 | 依赖不存在的 WASM 模块 |

### 2.3 构建链路实况

| 环节 | 状态 | 证据 |
|---|---|---|
| `tsc --noEmit` | ✅ 通过 | 本轮实测 |
| `cargo check --workspace` | ❌ 失败 | `boxengine-wasm/src/lib.rs:175` E0063 |
| `wasm-pack build` | ❌ 无法成功（依赖编译失败） | 无 `pkg/` 产物 |
| `npm run build` | ❌ 路径错误 | `js/package.json:24` 为 `cd crates/boxengine-wasm`（相对 `js/` 错误） |
| `build.bat` | ❌ 破坏性失败 | 先删除 `pkg`/`js/dist`/`target`，再执行失败 |
| `create-bundle.js` | ❌ 不可移植 | 硬编码 `E:/C/boxrust-universe/...` |
| CI | ❌ 不可绿 | `cargo test` 失败；`npm ci` 无 lockfile |
| 测试 | ❌ 0 个 | `tests/` 为空 |

---

## 3. 逐域差距分析

> 每节结构：**three.js 基线 → 我们现状 → 关键差距 → 影响 → 优先级**。  
> 优先级：P0 = 不补就无法称为可用引擎；P1 = 主流项目需要；P2 = 增强/差异化。

### 3.1 渲染器与渲染管线

**three.js r187 基线**

- `WebGLRenderer` + `WebGPURenderer` 双后端；WebGL2 为基线。
- 完整的渲染列表：不透明/透明分组、按材质/深度/`renderOrder` 排序、状态缓存、VAO、UBO。
- RenderTarget（2D/Cube/Array/Multiple）、MSAA、depth texture、stencil、scissor、viewport。
- 色彩管理（Linear-sRGB 工作流）、输出色彩空间、ToneMapping（ACES/AgX/Neutral/Reinhard/Cineon…）。
- 阴影贴图、裁剪平面、对数深度、反向深度、alphaToCoverage、premultiplied alpha。
- 上下文丢失/恢复、`dispose()` 资源回收、`info.render` 统计、`compileAsync`。
- WebGPU 路径使用 TSL 节点材质，支持 compute、storage buffer、indirect draw。

**我们的现状**

- 仅 WebGL2；`Renderer` 构造时创建上下文，失败则整体抛错（BoxEngine 有 Canvas2D 回退，但 TS 的 `Renderer` 没有真正回退）。
- 固定两个 Shader：`meshBasic`、`meshPhong`；主路径固定使用 `meshBasic`。
- 每个 Mesh 一个 VAO/VBO/EBO，逐对象 `drawElements`；无排序、无状态缓存、无合批。
- 无 RenderTarget、无 MSAA 控制、无 depth texture、无 HDR、无色调映射、无色彩空间。
- 无阴影、无裁剪、无 context lost 处理、无资源统计。
- `normalMatrix` 硬编码为单位矩阵（`WebGLRenderer.ts:246`），法线变换错误。
- 索引固定 `UNSIGNED_INT`，未按顶点数选择 `UNSIGNED_SHORT`（移动端带宽浪费）。
- `resize()` 同时改 canvas 尺寸与 viewport，但没有处理 `devicePixelRatio` 变化、CSS 尺寸与绘制缓冲的分离。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 光照着色路径 | 内建 | Basic 固定路径 | 致命 |
| 状态排序/缓存 | 有 | 无 | 高 |
| RenderTarget | 完整 | 无 | 高 |
| 色彩管理/色调映射 | 完整 | 无 | 高 |
| 阴影 | 完整 | 字段级 | 致命 |
| 裁剪/深度/模板 | 完整 | 无 | 中 |
| 资源释放/上下文恢复 | 完整 | 部分 | 高 |
| 统计/调试 | `info` | 无 | 中 |

**影响**：无法渲染任何真实光照场景；所有"阴影/材质/后处理"演示只能是 UI 伪装。

**优先级**：P0（管线重建）、P1（RenderTarget/后处理）、P2（WebGPU）。

---

### 3.2 场景图与对象模型

**three.js 基线**

- `Object3D` 是所有节点基类：`parent/children`、`matrix/matrixWorld`、`position/quaternion/scale`、`visible`、`layers`、`renderOrder`、`frustumCulled`、`castShadow/receiveShadow`、`userData`。
- `Scene`、`Group`、`Mesh`、`SkinnedMesh`、`Points`、`Line`、`Sprite`、`Camera`、`Light` 均继承自 `Object3D`。
- `traverse()`、`getWorldPosition()`、`attach()`、`removeFromParent()`、`updateMatrixWorld()`。
- 事件：`onBeforeRender/onAfterRender`、`added/removed`。

**我们的现状**

- `Scene` 内部是四个扁平 `Map`：cameras/lights/meshes；`createMesh(name)` 直接进 Map。
- `Mesh` 只有 position/rotation/scale 与局部矩阵；没有 parent/children。
- `SceneNode` 有一套独立树结构，但**没有与 Mesh 绑定**；`Scene.createNode()` 创建的节点不参与渲染。
- 没有 `Object3D` 基类，没有 `Group`，没有 `matrixWorld`，没有 `layers/renderOrder`。
- 没有世界坐标/局部坐标转换 API，没有 `traverse()`。
- 对象只能按字符串名字查找；重名即覆盖。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 父子层级 | 核心 | 分离的 SceneNode | 致命 |
| 世界矩阵 | 自动更新 | 无 | 致命 |
| Group/嵌套 | 有 | 无 | 高 |
| 层级开关/层 | 有 | 无 | 中 |
| renderOrder | 有 | 无 | 中 |
| 事件钩子 | 有 | 无 | 中 |
| 对象查找 | `getObjectByName` | 字符串 Map | 低 |

**影响**：无法做角色挂点、相机跟随、嵌套装配、场景分组、层级动画；也不支持 glTF 节点树。

**优先级**：P0。

---

### 3.3 数学库

**three.js 基线**

- `Vector2/3/4`、`Matrix3/4`、`Quaternion`、`Euler`、`Color`、`Spherical`、`Cylinder`、`Plane`、`Frustum`、`Box2/3`、`Sphere`、`Ray`、`Line3`、`Triangle`、`OBB`。
- 曲线：`Curve`、`CatmullRomCurve3`、`CubicBezierCurve3`、`QuadraticBezierCurve3`、`LineCurve3`、`SplineCurve`、`Shape`、`Path`。
- `MathUtils`（clamp/lerp/damp/degToRad/randFloat…）、`ConvexHull`、`Earcut`。
- 全部经过多年测试；矩阵/四元数约定稳定。

**我们的现状**

- 只有 `Vec3`、`Mat4`、`Color`。
- 没有 `Quaternion`、`Euler`（Mesh 直接用欧拉角拼矩阵）、`Matrix3`、`Box3`、`Sphere`、`Ray`、`Plane`、`Frustum` 独立类（FrustumCulling 内部自建平面）。
- 没有包围体，没有射线-三角形相交的通用实现（Raycaster 自建）。
- 单位不统一：Mesh 旋转用**角度**，`Mat4.rotationX` 用**弧度**，Camera fov 用角度；API 容易出错。
- 不可变/可变语义不一致：`Vec3.add` 返回新对象，`set` 原地修改；性能与预期都受影响。
- 没有 epsilon 常量，没有数值稳定性策略。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 四元数/欧拉 | 有 | 无 | 高 |
| 包围体/射线 | 完整 | 零散 | 高 |
| 矩阵求逆/法线矩阵 | 完整 | 部分 | 高 |
| 曲线/路径 | 完整 | 无 | 中 |
| 单位/约定一致性 | 严格 | 混乱 | 高 |
| 测试 | 充分 | 0 | 致命 |

**影响**：gimbal lock、法线错误、拾取不准、无法做骨骼/IK/相机平滑。

**优先级**：P0。

---

### 3.4 几何体与 BufferGeometry

**three.js 基线**

- `BufferGeometry`：任意 `BufferAttribute`（position/normal/uv/tangent/color/skinIndex/skinWeight）、index、groups、drawRange、morphAttributes、boundingBox/boundingSphere。
- 21 个几何类文件（含 Edges/Wireframe/Shape，纯图元约 18 种）：Box/Capsule/Circle/Cone/Cylinder/Dodecahedron/Edges/Extrude/Icosahedron/Lathe/Octahedron/Plane/Polyhedron/Ring/Shape/Sphere/Tetrahedron/Torus/TorusKnot/Tube/Wireframe。
- `mergeGeometries`、`mergeVertices`、`computeVertexNormals`、`computeTangents`、`toNonIndexed`、`applyMatrix4`。
- `InstancedBufferGeometry`、`BatchedMesh`（多几何合批）、`LineSegments`、`Points`。

**我们的现状**

- TS `Geometry` 是四个平行数组：positions、indices、normals、uvs；构造时一次性传入。
- 仅 `box/sphere/plane` 三种；无 capsule/cylinder/cone/torus（Rust 有 6 种，但未接到 JS）。
- 没有 `BufferAttribute` 抽象，不能在 GPU 侧更新单个属性；没有 `boundingBox/Sphere`。
- 没有 groups（多材质子网格）、没有 drawRange、没有 morph/skin 属性。
- 没有法线/切线计算工具；没有合并/简化；没有线/点图元。
- 顶点属性固定 location 0/1/2，不能扩展。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 通用 BufferGeometry | 核心 | 固定结构 | 致命 |
| 图元数量 | 21 | 3（TS）/6（Rust 未接） | 高 |
| 属性增删/更新 | 有 | 无 | 高 |
| 包围体 | 自动 | 无 | 高 |
| 多材质 groups | 有 | 无 | 中 |
| 法线/切线工具 | 有 | 无 | 中 |
| 合批/实例几何 | 有 | 数据类无绘制 | 高 |

**影响**：无法加载 glTF 网格（glTF 是任意属性组合），无法做自定义几何、地形、粒子、蒙皮。

**优先级**：P0。

---

### 3.5 材质与 Shader 系统

**three.js 基线**

- 材质：Basic/Lambert/Phong/Standard/Physical/Toon/Matcap/Depth/Distance/Normal/Shader/RawShader/Points/Line/LineDashed/Shadow/Sprite。
- 节点材质（WebGPU）：`MeshStandardNodeMaterial`、`NodeMaterial`、TSL。
- `ShaderChunks` + `defines` + `programCacheKey`；`onBeforeCompile`；`customProgramCacheKey`。
- 完整的 PBR：metallic-roughness、clearcoat、sheen、transmission、iridescence、anisotropy、SSS。
- 材质状态：side、blending、depthTest/depthWrite、transparent、alphaTest、polygonOffset、premultipliedAlpha、toneMapped。
- 环境贴图、光照贴图、AO 贴图、位移贴图、法线贴图、切线空间。

**我们的现状**

- 仅一个 `Material` 类：color、roughness、metallic、emissive、opacity、transparent、wireframe + 5 个纹理字段。
- 另有一个 `StandardMaterial` 类，字段类似，但**与 `Material` 不互通，也未接渲染器**。
- 只有 2 个固定 Shader；没有 define/permutation/缓存键；没有 shader chunk。
- 没有 side/blending/depth/alphaTest/polygonOffset；没有顶点色；没有 envMap/AO/lightMap。
- `wireframe` 字段存在但渲染器从未使用。
- 纹理字段存在但渲染器从未绑定（见 3.6）。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| PBR 材质 | 完整 | 字段级 | 致命 |
| 材质类型 | 17+ | 1（重复 2 套） | 高 |
| Shader 组合 | chunks+defines | 2 个固定 | 致命 |
| 状态控制 | 完整 | 极少 | 高 |
| 自定义 Shader | ShaderMaterial | 需改源码 | 高 |
| 环境/IBL | PMREM | 无 | 高 |

**影响**：材料表现力接近零；不能做产品配置器、建筑可视化、角色渲染。

**优先级**：P0。

---

### 3.6 纹理与颜色管理

**three.js 基线**

- `Texture`、`CanvasTexture`、`VideoTexture`、`DataTexture`、`CompressedTexture`、`CubeTexture`、`CubeUVTexture`、`DataArrayTexture`、`Data3DTexture`、`FramebufferTexture`、`DepthTexture`、`ExternalTexture`。
- 色彩空间（SRGB/Linear/NoColorSpace）、`flipY`、`premultiplyAlpha`、`unpackAlignment`。
- mipmap 生成、各向异性、wrap/filter、LOD bias、UV transform（offset/repeat/rotation/center）。
- KTX2/Basis、DDS、RGBE/HDR、EXR、压缩纹理。
- `PMREMGenerator` 生成 IBL 环境贴图（r187 改为 cube render targets）。
- 工作色彩空间 Linear-sRGB，输出 sRGB；`ColorManagement` 全局开关。

**我们的现状**

- `Texture` 封装 `WebGLTexture`；支持 URL/Image/Canvas/纯色/棋盘格。
- 有 wrap/filter/flipY 字段；`applySettings()` 是否生成 mipmap 需按代码路径确认（当前仅 `texImage2D` + 参数）。
- 没有 sRGB/线性色彩空间概念；没有 anisotropy；没有 cube/3D/array；没有压缩纹理；没有 render target texture。
- 最关键：**渲染器从不绑定纹理，也不在 shader 中采样**。所有 `Material.map` 都是死数据。
- 没有 `ColorManagement`，颜色按 0–1 直接进 shader，光照计算不在线性空间。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 2D 纹理采样 | 核心 | 无（未接线） | 致命 |
| sRGB/线性 | 完整 | 无 | 高 |
| Cube/3D/Array | 有 | 无 | 中 |
| 压缩纹理 | KTX2/Basis | 无 | 高 |
| RenderTarget 纹理 | 有 | 无 | 高 |
| UV 变换 | 有 | 无 | 中 |
| 各向异性 | 有 | 无 | 中 |

**影响**：无法使用任何贴图资产；PBR/法线/环境反射全部不可能。

**优先级**：P0。

---

### 3.7 光照与阴影

**three.js 基线**

- Ambient、Hemisphere、Directional、Point、Spot、RectArea、LightProbe。
- 阴影：PCF、PCFSoft、VSM；shadow map 尺寸/偏置/法线偏置；相机 helper；CSM（addon）。
- 光照贴图、光照探针、IBL、PMREM。
- 物理正确单位（ candela/lux 可选）与 `renderer.useLegacyLights` 迁移策略。
- 光的层级、layer、阴影开关、shadow camera。

**我们的现状**

- `LightType = 'directional' | 'point' | 'spot'`；**没有 ambient/hemisphere/rectArea**。
- Demo 中大量 `scene.createLight('ambient', 'ambient')`，类型不在联合类型内；运行时被当作 spot（`u_lightTypes` 映射为 2），但 Phong shader 只处理 0/1。
- `castShadow` 只是布尔字段，渲染器完全没有阴影贴图。
- 灯光位置/方向是局部值，不随场景图更新。
- 渲染器主路径根本不传灯光（Basic Shader 没有 light uniform）。
- 没有 IBL/环境贴图/光照探针。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 环境光/半球光 | 有 | 无 | 高 |
| 方向/点/聚光 | 有 | 有字段 | 中 |
| 阴影贴图 | 完整 | 无 | 致命 |
| CSM | addon | 无 | 中 |
| IBL/探针 | 完整 | 无 | 高 |
| 物理单位 | 有 | 无 | 低 |

**影响**：画面没有明暗、没有接触阴影、没有环境反射；空间感不成立。

**优先级**：P0（基础光照 + 方向光阴影）、P1（点光/聚光阴影、CSM、IBL）。

---

### 3.8 相机与控制

**three.js 基线**

- Perspective/Orthographic/Cube/Array/Stereo Camera；quaternion 朝向；`getWorldDirection`、`updateProjectionMatrix`。
- 9 个官方 controls：Orbit/Map/Trackball/Fly/FirstPerson/PointerLock/Drag/Arcball/Transform。
- 阻尼、触摸、键盘、指针锁定、缩放限制、平移限制、自动旋转、目标点。

**我们的现状**

- 单一 `Camera` 类，用 `position + target + up` 计算 lookAt；没有 quaternion。
- 支持透视/正交；`updateProjection(aspect)` 每帧调用。
- 三个 controls：Orbit/PointerLock/Fly；实现长度 264–275 行，功能覆盖未验证。
- 没有 Map/Trackball/FirstPerson/Drag/TransformControls。
- 没有相机 layer、没有 cube camera、没有 array camera。
- `Camera.lookAt` 返回 void，不支持链式；`getCameraUp` 命名不一致。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 四元数朝向 | 有 | 无 | 高 |
| 控制器数量 | 9 | 3 | 中 |
| Cube/Array Camera | 有 | 无 | 中 |
| 阻尼/触摸细节 | 成熟 | 基础 | 中 |
| TransformControls | 有 | 无 | 中 |

**影响**：相机运动不平滑，无法做编辑器 Gizmo、多视图、反射探针。

**优先级**：P1。

---

### 3.9 资产加载与 glTF

**three.js 基线**

- 核心 loader 19 个文件：Animation/Audio/BufferGeometry/Cache/CompressedTexture/CubeTexture/DataTexture/File/ImageBitmap/Image/Loader/LoadingManager/Material/Object/Texture/Node…
- addons：GLTFLoader（含 Draco/KTX2/meshopt）、FBX、OBJ/MTL、STL、PLY、USDZ、Collada、3MF、AMF、VOX、VTK、LDraw、PDB、NRRD、RGBE、EXR、TGA、TIFF、SVG…
- `LoadingManager`：进度、错误、URL 重写、缓存。
- 纹理/几何在 worker 解码（KTX2/Draco）。

**我们的现状**

- JS：只有 `TextureLoader`（101 行）。
- Rust：`gltf_loader.rs` 23 行，`load()` 直接返回 `"glTF loading not implemented yet"`。
- `BoxSceneLoader` 148 行，能读自定义 JSON，但未接主渲染。
- 没有 OBJ/FBX/STL/PLY/Draco/KTX2/meshopt。
- 没有 LoadingManager、缓存、进度、取消、worker。
- 没有资源释放/引用计数。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| glTF 2.0 | 完整 | 未实现 | 致命 |
| glTF 扩展 | 完整 | 无 | 高 |
| 压缩几何/纹理 | Draco/KTX2/meshopt | 无 | 高 |
| 其它格式 | 20+ | 0 | 中 |
| 加载管理 | 完整 | 无 | 高 |
| Worker 解码 | 有 | 无 | 中 |

**影响**：无法使用任何 DCC 导出的资产；"通用 3D 引擎"不成立。glTF 是事实标准，必须 P0。

**优先级**：P0。

---

### 3.10 动画

**three.js 基线**

- `AnimationMixer`、`AnimationClip`、`AnimationAction`、`PropertyBinding`、`KeyframeTrack`（Number/Vector/Quaternion/Color/String/Bool）。
- 混合、加法、权重、淡入淡出、循环、时间缩放、事件、裁剪。
- `SkinnedMesh`、`Skeleton`、`Bone`、morph targets、`AnimationObjectGroup`。
- glTF 动画直接导入。

**我们的现状**

- TS `Animation.ts` 388 行：TweenManager/TweenController/AnimationClip/AnimationMixer；具体能力需逐行验证。
- Rust `boxengine-animation`：AnimationClip 83 行、Animator 110 行、Skeleton 128 行、Keyframe 41 行。
- 渲染器没有骨骼属性（bone index/weight），没有蒙皮 shader，没有 morph。
- 动画没有和 Mesh/Scene 的变换系统打通（没有 property binding）。
- 没有动画事件、没有状态机混合（Rust Animator 是简化版）。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| 骨骼蒙皮 | 完整 | 无渲染支持 | 致命 |
| Morph targets | 完整 | 无 | 高 |
| 动画混合/事件 | 完整 | 基础 | 高 |
| PropertyBinding | 有 | 无 | 高 |
| glTF 动画 | 有 | 无 | 高 |

**影响**：角色、机械、UI 动效都受限；只能做简单 Tween。

**优先级**：P0（骨骼蒙皮 + glTF 动画）、P1（混合/状态机）。

---

### 3.11 物理

> 注意：three.js 核心**不含物理**。这一项不是 three.js 的优势，而是"生态可选件"。

**three.js 生态**

- Cannon-es、Rapier、Ammo.js、Oimo.js；社区封装与示例成熟。
- 角色控制器、车辆、布料、绳索等 addons 示例。

**我们的现状**

- `boxengine-physics` 约 1,000 行：PhysicsWorld、RigidBody、Collider、Joint、PhysicsMaterial。
- 碰撞检测以球-球为主（代码中可见），缺少 box-box、capsule、convex、trimesh、连续碰撞。
- 没有 broadphase（或极简）、没有 sleeping、没有约束求解器稳定性保证。
- WASM 绑定存在，但渲染/场景未接入；编译失败。
- 没有角色控制器、没有射线拾取物理、没有触发器。

**关键差距**

| 能力 | 生产级需求 | BoxEngine | 差距级别 |
|---|---|---|---|
| 碰撞形状 | Box/Sphere/Capsule/Convex/Trimesh | 球/盒为主 | 高 |
| 求解器稳定性 | 成熟 | 玩具级 | 高 |
| Broadphase | 有 | 无/极简 | 高 |
| 角色控制器 | 有 | 无 | 高 |
| 关节 | 有 | 骨架 | 中 |
| JS 集成 | 有 | 未接 | 高 |

**建议（2026-12-01 决策：继续自研）**：只做**受控子集**——sphere/box/capsule/convex/trimesh、Broadphase、顺序冲量求解器、角色控制器、基础关节；软体/布料/流体/车辆明确排除。保留 `PhysicsWorld` 抽象层，**W10 稳定性门不达标即切换 Rapier**，API 不变。

**优先级**：P1。

---

### 3.12 音频

**three.js 基线**

- `AudioListener`、`Audio`（positional/HRTF/panner）、`AudioAnalyser`、`PositionalAudio`。
- 与场景图/相机自动同步。

**我们的现状**

- `AudioManager` 398 行：Web Audio、音量/速率/循环/淡入淡出、3D 空间音频（需验证 PannerNode 参数）。
- 未与 Scene/Camera 图绑定；没有 listener 自动更新。
- 没有 AudioAnalyser/可视化数据接口（demo 可能自建）。

**优先级**：P2。

---

### 3.13 粒子与特效

**three.js 基线**

- `Points`、`PointsMaterial`、`Sprite`、`SpriteMaterial`。
- addons：GPUComputationRenderer、粒子示例、后处理 Bloom。
- WebGPU：compute shader 粒子。

**我们的现状**

- `ParticleSystem` 314 行 + Rust `boxengine-particle` 464 行；CPU 粒子，独立类，未接主渲染。
- 没有 GPU 粒子、没有软粒子、没有排序、没有纹理动画。
- 没有拖尾、Decal、体积雾、光束等 addon。

**优先级**：P1（GPU 粒子）、P2（高级特效）。

---

### 3.14 后处理

**three.js 基线**

- 30 个官方后处理文件（约 22 个效果 + Composer/Pass 基类）：Render/Shader/UnrealBloom/FXAA/SMAA/SSAA/TAA/GTAO/SAO/SSAO/SSR/Bokeh/Outline/Afterimage/Film/Glitch/Halftone/Pixel/DotScreen/LUT/Output/Mask/Clear/Texture/CubeTexture/RenderTransition/Save…
- RenderTarget 链、深度纹理、MSAA、色调映射/输出 pass。
- WebGPU 节点后处理（Bloom/DOF/SSAO/TAA/SMAA/FXAA/MotionBlur）。

**我们的现状**

- 5 个 Pass：EffectComposer、Bloom、FXAA、Vignette、Outline。
- `EffectComposer` 独立构造，需要外部传 `gl`；`BoxEngine` 主循环从未创建它。
- 没有 RenderPass/OutputPass；没有深度纹理；没有 MSAA；没有色调映射。
- Pass 之间的状态恢复、分辨率变化、sRGB 处理未验证。

**关键差距**：有"零件"，没有"流水线"。必须把后处理纳入渲染图，而不是独立类。

**优先级**：P1。

---

### 3.15 拾取与交互

**three.js 基线**

- `Raycaster`：Mesh/SkinnedMesh/InstancedMesh/Points/Line/LOD/BatchedMesh；递归、layers、阈值。
- `intersectObjects` 返回 point/normal/uv/faceIndex/instanceId。
- BVH 加速（three-mesh-bvh addon）。
- 指针事件通常由应用层或 addon 实现。

**我们的现状**

- `Raycaster` 185 行：从相机生成射线、AABB、球、三角形相交（需逐行验证）。
- 没有与 Scene/EventSystem 集成；没有 `intersectObjects` 的完整对象类型支持。
- 没有 instanced/skinned/morph 拾取；没有 BVH。
- `EventSystem` 与 Mesh 事件未打通。

**优先级**：P1。

---

### 3.16 性能与规模化

**three.js 基线**

- `InstancedMesh`（真实 `drawElementsInstanced` + 实例矩阵/颜色）。
- `BatchedMesh`（多几何合批、per-instance visibility、排序、阴影）。
- 渲染列表排序、状态缓存、VAO、UBO。
- 视锥裁剪、遮挡查询（r187 保留 per-camera occlusion query）。
- LOD、对象池、几何合并、纹理压缩、worker 解码。
- `renderer.info`（draw calls/triangles/textures/geometries）。
- `WebGLRenderer.compileAsync`、`compile`。

**我们的现状**

- `InstancedMesh` 362 行：只维护矩阵/颜色数组，**没有 `drawElementsInstanced`**，也没有实例属性 divisor。
- `FrustumCulling` 256 行：独立类，`Scene.renderWebGL` 不调用。
- `LOD` 295 行：独立类，不参与渲染。
- `ObjectPool`、`GeometryMerger`、`ShaderCache`：独立工具，主路径未使用。
- 主路径逐 Mesh 一次 draw call；没有排序/状态缓存；每帧 `shader.use()` 且 uniform 重新设置。
- 没有 `renderer.info`、没有 GPU timer、没有内存统计、没有基准。

**关键差距**

| 能力 | three.js | BoxEngine | 差距级别 |
|---|---|---|---|
| GPU 实例化 | 有 | 仅数据 | 致命 |
| 多几何合批 | BatchedMesh | 无 | 高 |
| 视锥裁剪 | 内建 | 独立类 | 高 |
| 遮挡查询 | 有 | 无 | 中 |
| LOD | 内建 | 独立类 | 中 |
| 状态排序 | 有 | 无 | 高 |
| 统计/计时 | 有 | 无 | 中 |

**影响**：1,000 个对象就是 1,000 次 draw call + 反复切换 program；移动端会直接崩。

**优先级**：P0（实例化 + 裁剪 + 排序接入）、P1（合批/LOD/计时）。

---

### 3.17 WebGPU、WebXR 与计算

**three.js 基线**

- `three/webgpu`：WebGPURenderer、TSL 节点材质、compute、storage buffer、indirect draw。
- WebXR：VR/AR、控制器、手部追踪、锚点、hit-test。
- WebGPU 后端已能跑大量官方示例；r187 持续修 BatchedMesh/PMREM/节点材质。

**我们的现状**

- 没有 WebGPU 实现；`webgpu.html` 只做 `navigator.gpu.requestAdapter()` 检测，随后仍用 WebGL2。
- `EngineOptions.backend` 接受 `'webgpu'`，但没有对应 renderer。
- 没有 WebXR、没有 compute、没有 storage buffer。
- Rust `boxengine-render` 有 `wgpu` 依赖声明，但没有实际 GPU 初始化/绘制。

**建议（2026-12-01 决策：并行开发）**：WebGPU 与 WebXR 作为独立工作流并行推进，但**WebGL2 仍是 v1.0 验收基线**；WebGPU 允许以 preview/flag 发布，功能覆盖 <60% 时不宣称生产可用。WebXR 先基于 WebGL2（`XRWebGLLayer`），WebGPU XR 仅预研。用后端无关的渲染图抽象，避免把 WebGL 状态机泄漏到上层。

**优先级**：P1（并行预研）/ P0（WebGL2 核心）。

---

### 3.18 API 人体工学与兼容性

**three.js 基线**

```js
import * as THREE from 'three';

const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(50, w / h, 0.1, 1000);
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
const mesh = new THREE.Mesh(
  new THREE.BoxGeometry(1, 1, 1),
  new THREE.MeshStandardMaterial({ color: 0x44aa88, roughness: 0.4 })
);
scene.add(mesh);
camera.position.set(0, 2, 5);
camera.lookAt(0, 0, 0);
renderer.setAnimationLoop(() => renderer.render(scene, camera));
```

**我们的现状**

```js
const engine = new BoxEngine('canvas');
await engine.initialize();
const scene = engine.createScene();
const camera = scene.createCamera('main');
camera.setPosition(5, 5, 5);
camera.setTarget(0, 0, 0);

const mesh = scene.createMesh('cube');   // 名字即身份，自动塞 box
mesh.setPosition(0, 1, 0);
const mat = new BoxEngine.Material('mat');
mat.setColor(new BoxEngine.Color(0, 1, 0));
mesh.setMaterial(mat);
```

**差距**

| 维度 | three.js | BoxEngine |
|---|---|---|
| 对象构造 | `new Mesh(geometry, material)` | `scene.createMesh(name)` + setter |
| 场景挂载 | `scene.add(obj)` | 隐式进 Map |
| 变换 | `mesh.position.set()` / quaternion | setter + 欧拉角 |
| 单位 | 弧度/统一 | 角度/弧度混用 |
| 命名 | 一致 | `getCamera_`、`isCastShadow` 等不一致 |
| 事件 | `onBeforeRender` 等 | 无 |
| 序列化 | `toJSON/parse` | 部分 `toJson` |
| 类型 | 完整 d.ts | 有 d.ts，但 API 不稳 |
| 可组合性 | 任意 Object3D | 仅 Map 中的 Mesh |

**影响**：迁移成本高；示例无法直接复用；生态工具（react-three-fiber、drei）无法接入。

**建议**：定义 **BoxEngine API v1**，采用 three.js 风格构造器 + `scene.add()` + 属性访问；保留 `scene.createMesh()` 作为语法糖；统一弧度；提供 `@boxuniverse/boxengine/compat` 兼容层。

**优先级**：P0（API 冻结）、P1（兼容层）。

---

### 3.19 工程化、测试与构建

**three.js 基线**

- monorepo；Rollup 构建；`src/Three.js` 聚合导出；tree-shaking。
- 单元测试（node test）+ e2e（Puppeteer 截图对比）+ CI。
- `docs/` 手动 + JSDoc；示例即回归；迁移指南；版本发布节奏。
- 代码风格/ lint / commit 规范。

**我们的现状**

- Rust 编译失败；TS 通过但无测试。
- CI 写了 `cargo test`/`npm ci`，但无 lockfile、无 pkg，必然失败。
- `build.bat` 破坏性 clean；`create-bundle.js` 硬编码绝对路径；`package.json` 的 `build:wasm` 路径错误。
- 源码中文注释存在乱码（GBK/UTF-8 混用，部分字符变为替换符）；影响可维护性。
- 没有 lint 配置、没有格式化、没有 commit hook。
- 文档与实现不一致（见 3.20）。

**优先级**：P0（可信工程基线）。

---

### 3.20 文档与演示真实性（最需要修复的软性差距）

**声称 vs 实际**

| 文档/演示声称 | 实际 | 证据 |
|---|---|---|
| "WebGL2 完整渲染管线" | 仅 Basic Shader；Phong 未接 | `Scene.ts:254` |
| "Phong 光照" | 主路径不调用 | `WebGLRenderer.ts:232` 未被引用 |
| "纹理系统" | 纹理从不绑定/采样 | `Material.ts:21` + 渲染器无 `bindTexture` |
| "阴影" | 仅 `castShadow` 字段 | `Light.ts:25`，无 shadow map |
| "WebGPU 后端" | 仅检测 API | `examples/wasm/webgpu.html:147` |
| "WASM 渲染" | `render()` 只算 FPS | `boxengine-wasm/src/lib.rs:130` |
| "glTF 加载" | 返回 not implemented | `gltf_loader.rs:20` |
| "物理系统" | 玩具级球-球 | `physics_world.rs` |
| "99 个 WebGL demo" | 99 个引用 bundle，但引擎无光照/纹理 | `examples/wasm/*.html` |
| "20 个 Canvas2D demo" | 另一套引擎 | `boxengine-browser.js:458` |

**影响**：这是产品可信度的根问题。外部开发者第一次运行就会发现"灯光没用/贴图不显示/阴影没有"，之后不会再相信路线图。

**修复原则（P0 必做）**

1. 所有 demo 增加"能力徽章"：`真实渲染` / `部分实现` / `UI 模拟` / `Canvas2D` / `Legacy`，由 `demo-manifest.json` 统一管理。
2. 不能真实工作的参数（阴影类型、PBR、后处理开关）必须标注"模拟/未实现"，且不得把模拟截图用于能力宣传；能安全禁用的控件优先禁用。
3. README/CHANGELOG/对比表按实测重写；"完成"必须有测试或截图证据。
4. 建立 **Capability Matrix**（功能 × 状态 × 证据链接），随 CI 自动更新。

**优先级**：P0（信任是引擎的第一功能）。

---

### 3.21 生态与社区

**three.js 基线**

- npm 周下载量百万级；CDN；`three` 官方包 + `three/addons`。
- react-three-fiber / drei / three-stdlib / postprocessing / troika-three-text / three-mesh-bvh / gltf-transform / model-viewer 等生态。
- 官方 editor、examples、docs、discord、论坛。
- 商业公司/社区长期维护；版本迁移指南。

**我们的现状**

- 未发布 npm；无 CDN；无 wrappers；无插件 API；无编辑器；无社区。
- PHP 包未发布；无 Composer 配置验证。
- 没有贡献指南的可执行流程（CI 不绿）。

**优先级**：P2（先把核心做好，再谈生态）。

---

## 4. 细化差距矩阵（可作为开发 backlog）

> 状态：✅ 可用（已接入主路径）｜🟡 半成品（有代码未接入/不完整）｜❌ 缺失｜⚠️ 有实现但正确性存疑  
> 优先级：P0 必须｜P1 重要｜P2 增强  
> 目标：`P0` 真实性重置与 Spike｜`P1` 内核 + WebGL2｜`P2` 资产/动画/物理｜`P3` 性能/高级渲染｜`P4` WebGPU/XR｜`P5` 生态｜`P6` 发布  
> 说明：下表部分行仍沿用 v2.0 的 `M0`–`M6` 编号，便于与历史版本对照；排期以 v2.2 的 `P0`–`P6` 为准，功能优先级不变。

### 4.1 核心与数学

| # | 能力 | three.js r187 | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 1 | Vec2/Vec3/Vec4 | 完整 | 仅 Vec3 | 🟡 | P1 | M1 |
| 2 | Mat3/Mat4 | 完整 | 仅 Mat4 | 🟡 | P1 | M1 |
| 3 | Quaternion | 完整 | 无 | ❌ | P0 | M1 |
| 4 | Euler（弧度/顺序） | 完整 | 无（Mesh 自拼） | ❌ | P0 | M1 |
| 5 | Color（sRGB/线性） | 完整 | 基础 RGB | 🟡 | P1 | M1 |
| 6 | Box3/Sphere/Plane/Ray | 完整 | 零散 | ❌ | P0 | M1 |
| 7 | Frustum | 完整 | CullingSystem 内部 | 🟡 | P0 | M1 |
| 8 | Matrix 求逆/法线矩阵 | 完整 | 部分 | ⚠️ | P0 | M1 |
| 9 | 曲线/路径 | 完整 | 无 | ❌ | P2 | M4 |
| 10 | MathUtils | 完整 | 无 | ❌ | P1 | M1 |
| 11 | 单位一致性 | 弧度 | 角度/弧度混用 | ⚠️ | P0 | M0 |
| 12 | 数学单元测试 | 充分 | 0 | ❌ | P0 | M0 |

### 4.2 场景图与对象

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 13 | Object3D 基类 | 核心 | 无 | ❌ | P0 | M1 |
| 14 | parent/children | 有 | SceneNode 独立 | 🟡 | P0 | M1 |
| 15 | matrixWorld 自动更新 | 有 | 无 | ❌ | P0 | M1 |
| 16 | Group | 有 | 无 | ❌ | P1 | M1 |
| 17 | layers | 有 | 无 | ❌ | P1 | M2 |
| 18 | renderOrder | 有 | 无 | ❌ | P1 | M2 |
| 19 | castShadow/receiveShadow | 有 | 仅 Light 字段 | ❌ | P0 | M1 |
| 20 | userData | 有 | 无 | ❌ | P1 | M1 |
| 21 | traverse/getObjectByName | 有 | 字符串 Map | 🟡 | P0 | M1 |
| 22 | onBeforeRender 事件 | 有 | 无 | ❌ | P2 | M2 |
| 23 | Scene.background/environment | 有 | 无 | ❌ | P1 | M4 |
| 24 | 对象 dispose 注册 | 有 | 部分 | ⚠️ | P0 | M1 |

### 4.3 几何

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 25 | BufferAttribute | 核心 | 无 | ❌ | P0 | M1 |
| 26 | 任意属性布局 | 有 | 固定 0/1/2 | ❌ | P0 | M1 |
| 27 | 索引类型自适应 | 有 | 固定 U32 | ⚠️ | P1 | M1 |
| 28 | 图元：Box/Sphere/Plane | 有 | 有 | ✅ | - | - |
| 29 | 图元：Cylinder/Cone/Torus/Capsule | 有 | Rust 有，TS 无 | 🟡 | P1 | M1 |
| 30 | 其它图元（Extrude/Lathe/Tube…） | 14+ | 无 | ❌ | P2 | M4 |
| 31 | 包围盒/球 | 自动 | 无 | ❌ | P0 | M1 |
| 32 | groups/多材质 | 有 | 无 | ❌ | P1 | M2 |
| 33 | drawRange | 有 | 无 | ❌ | P2 | M3 |
| 34 | 法线/切线计算 | 有 | 无 | ❌ | P0 | M1 |
| 35 | 几何合并/简化 | 有 | 独立工具 | 🟡 | P1 | M3 |
| 36 | morph attributes | 有 | 无 | ❌ | P1 | M2 |
| 37 | skin attributes | 有 | 无 | ❌ | P0 | M2 |
| 38 | InstancedBufferGeometry | 有 | 无 | ❌ | P1 | M3 |
| 39 | Points/Line 几何 | 有 | 无 | ❌ | P1 | M3 |

### 4.4 材质与 Shader

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 40 | MeshBasicMaterial | 有 | 唯一实际路径 | ✅ | - | - |
| 41 | MeshPhong/Lambert | 有 | Shader 有，未接 | 🟡 | P0 | M1 |
| 42 | MeshStandard（PBR） | 有 | 字段级 | ❌ | P0 | M1 |
| 43 | MeshPhysical（clearcoat/transmission） | 有 | 无 | ❌ | P2 | M4 |
| 44 | Toon/Matcap/Normal/Depth | 有 | 无 | ❌ | P2 | M4 |
| 45 | ShaderMaterial | 有 | 需改源码 | ❌ | P1 | M2 |
| 46 | ShaderChunks | 有 | 无 | ❌ | P1 | M2 |
| 47 | defines/permutation | 有 | 无 | ❌ | P0 | M1 |
| 48 | program cache | 有 | 部分（uniform） | 🟡 | P0 | M1 |
| 49 | side/blending/depth/alphaTest | 有 | 无 | ❌ | P0 | M1 |
| 50 | vertex colors | 有 | 无 | ❌ | P1 | M2 |
| 51 | envMap/IBL | 有 | 无 | ❌ | P1 | M4 |
| 52 | normal/roughness/metalness map | 有 | 字段无采样 | ❌ | P0 | M1 |
| 53 | AO/lightMap/displacement | 有 | 无 | ❌ | P2 | M4 |
| 54 | 材质序列化 | 有 | 部分 | 🟡 | P2 | M3 |

### 4.5 纹理与颜色

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 55 | 2D Texture | 核心 | 有封装 | 🟡 | P0 | M1 |
| 56 | 采样接入 | 核心 | 无 | ❌ | P0 | M1 |
| 57 | sRGB/线性工作流 | 完整 | 无 | ❌ | P0 | M1 |
| 58 | mipmap/各向异性 | 有 | 部分 | 🟡 | P1 | M1 |
| 59 | Cube/Equirect | 有 | 无 | ❌ | P1 | M4 |
| 60 | 3D/Array Texture | 有 | 无 | ❌ | P2 | M4 |
| 61 | 压缩纹理 KTX2/Basis | 有 | 无 | ❌ | P1 | M2 |
| 62 | RenderTarget 纹理 | 有 | 无 | ❌ | P0 | M2 |
| 63 | Video/Canvas 纹理 | 有 | Canvas 有 | 🟡 | P1 | M2 |
| 64 | UV transform | 有 | 无 | ❌ | P2 | M2 |
| 65 | 纹理释放/复用 | 有 | 部分 | ⚠️ | P0 | M1 |

### 4.6 光照与阴影

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 66 | Ambient/Hemisphere | 有 | 无（demo 误用） | ❌ | P1 | M1 |
| 67 | Directional/Point/Spot | 有 | 字段有 | 🟡 | P0 | M1 |
| 68 | RectArea | 有 | 无 | ❌ | P2 | M4 |
| 69 | LightProbe | 有 | 无 | ❌ | P2 | M4 |
| 70 | 方向光阴影 | 有 | 无 | ❌ | P0 | M1 |
| 71 | 点光/聚光阴影 | 有 | 无 | ❌ | P1 | M4 |
| 72 | PCF/PCFSoft/VSM | 有 | 无 | ❌ | P1 | M1 |
| 73 | CSM | addon | 无 | ❌ | P2 | M4 |
| 74 | IBL/PMREM | 有 | 无 | ❌ | P1 | M4 |
| 75 | 光照单位/衰减 | 有 | 简化 | ⚠️ | P2 | M4 |

### 4.7 渲染器与管线

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 76 | WebGL2 上下文 | 有 | 有 | ✅ | - | - |
| 77 | WebGPU | 有 | 无（假检测） | ❌ | P2 | M5 |
| 78 | 渲染列表排序 | 有 | 无 | ❌ | P0 | M1 |
| 79 | 状态缓存 | 有 | 无 | ❌ | P0 | M1 |
| 80 | RenderTarget | 有 | 无 | ❌ | P1 | M2 |
| 81 | MSAA | 有 | 仅上下文 | 🟡 | P1 | M2 |
| 82 | 色调映射 | 有 | 无 | ❌ | P0 | M1 |
| 83 | 输出色彩空间 | 有 | 无 | ❌ | P0 | M1 |
| 84 | 裁剪平面 | 有 | 无 | ❌ | P2 | M4 |
| 85 | 深度/模板控制 | 有 | 部分 | 🟡 | P1 | M2 |
| 86 | 对数/反向深度 | 有 | 无 | ❌ | P2 | M4 |
| 87 | context lost 恢复 | 有 | 无 | ❌ | P1 | M2 |
| 88 | info/统计 | 有 | 无 | ❌ | P1 | M3 |
| 89 | dispose 资源回收 | 有 | 部分 | ⚠️ | P0 | M1 |
| 90 | 多视图/多相机 | 有 | 多相机 Map | 🟡 | P2 | M4 |

### 4.8 资产与加载

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 91 | glTF 2.0 核心 | 有 | 未实现 | ❌ | P0 | M2 |
| 92 | glTF 材质/纹理 | 有 | 无 | ❌ | P0 | M2 |
| 93 | glTF 动画/蒙皮 | 有 | 无 | ❌ | P0 | M2 |
| 94 | glTF 扩展（KHR_*） | 有 | 无 | ❌ | P1 | M2 |
| 95 | Draco | 有 | 无 | ❌ | P1 | M2 |
| 96 | KTX2/Basis | 有 | 无 | ❌ | P1 | M2 |
| 97 | meshopt | 有 | 无 | ❌ | P1 | M2 |
| 98 | OBJ/FBX/STL/PLY | 有 | 无 | ❌ | P2 | M3 |
| 99 | LoadingManager/进度 | 有 | 无 | ❌ | P1 | M2 |
| 100 | Worker 解码 | 有 | 无 | ❌ | P1 | M3 |
| 101 | 缓存/取消/重试 | 有 | 无 | ❌ | P1 | M2 |
| 102 | .boxscene | 无 | 有 loader | 🟡 | P1 | M2 |

### 4.9 动画、物理、音频、粒子

| # | 能力 | three.js/生态 | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 103 | Tween | addon | 有 | 🟡 | P1 | M2 |
| 104 | AnimationMixer | 有 | 有骨架 | 🟡 | P0 | M2 |
| 105 | PropertyBinding | 有 | 无 | ❌ | P0 | M2 |
| 106 | 骨骼蒙皮渲染 | 有 | 无 | ❌ | P0 | M2 |
| 107 | Morph targets | 有 | 无 | ❌ | P1 | M2 |
| 108 | 动画混合/事件 | 有 | 基础 | 🟡 | P1 | M2 |
| 109 | 物理：球/盒 | 生态 | 有 | 🟡 | P1 | M3 |
| 110 | 物理：Capsule/Convex/Trimesh | 生态 | 无 | ❌ | P1 | M3 |
| 111 | 角色控制器 | 生态 | 无 | ❌ | P1 | M3 |
| 112 | 物理与场景同步 | 生态 | 无 | ❌ | P1 | M3 |
| 113 | 3D 音频 | 有 | 有基础 | 🟡 | P2 | M3 |
| 114 | 音频分析 | 有 | 无 | ❌ | P2 | M4 |
| 115 | CPU 粒子 | 有 | 有独立类 | 🟡 | P2 | M3 |
| 116 | GPU 粒子 | 有（WebGPU） | 无 | ❌ | P2 | M5 |

### 4.10 后处理、交互、性能

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 117 | EffectComposer 接入 | 有 | 独立 | 🟡 | P1 | M2 |
| 118 | Bloom | 有 | 有 Pass | 🟡 | P1 | M4 |
| 119 | FXAA/SMAA | 有 | FXAA | 🟡 | P1 | M4 |
| 120 | SSAO/GTAO | 有 | 无 | ❌ | P2 | M4 |
| 121 | TAA | 有 | 无 | ❌ | P2 | M5 |
| 122 | Outline | 有 | 有 Pass | 🟡 | P1 | M4 |
| 123 | 色调映射/OutputPass | 有 | 无 | ❌ | P0 | M1 |
| 124 | Raycaster 全对象 | 有 | 部分 | 🟡 | P1 | M2 |
| 125 | Instanced 拾取 | 有 | 无 | ❌ | P2 | M3 |
| 126 | BVH 加速 | addon | 无 | ❌ | P2 | M4 |
| 127 | 对象事件/指针 | addon | 无 | ❌ | P2 | M3 |
| 128 | GPU 实例化 | 有 | 仅数据 | ❌ | P0 | M3 |
| 129 | BatchedMesh | 有 | 无 | ❌ | P1 | M3 |
| 130 | 视锥裁剪接入 | 有 | 独立 | 🟡 | P0 | M1 |
| 131 | 遮挡查询 | 有 | 无 | ❌ | P2 | M5 |
| 132 | LOD 接入 | 有 | 独立 | 🟡 | P1 | M3 |
| 133 | 状态排序 | 有 | 无 | ❌ | P0 | M1 |
| 134 | 对象池接入 | 有（工具） | 独立 | 🟡 | P1 | M3 |
| 135 | 性能基准 | 有 | 0 | ❌ | P0 | M0 |
| 136 | 内存统计 | 有 | 无 | ❌ | P1 | M3 |

### 4.11 工程、文档、生态

| # | 能力 | three.js | 现状 | 状态 | 优先级 | 目标 |
|---|---|---|---|---|---|---|
| 137 | Rust 构建 | - | 失败 | ❌ | P0 | M0 |
| 138 | TS 构建 | - | 通过 | ✅ | - | - |
| 139 | WASM 产物 | - | 无 | ❌ | P0 | M1 |
| 140 | 单元测试 | 有 | 0 | ❌ | P0 | M0 |
| 141 | 集成/视觉测试 | 有 | 0 | ❌ | P0 | M1 |
| 142 | 性能回归 | 有 | 0 | ❌ | P0 | M3 |
| 143 | CI 可绿 | 有 | 否 | ❌ | P0 | M0 |
| 144 | lockfile | 有 | 无 | ❌ | P0 | M0 |
| 145 | 构建可复现 | 有 | 否（硬编码路径） | ❌ | P0 | M0 |
| 146 | 编码统一 | 有 | 中文乱码 | ⚠️ | P1 | M0 |
| 147 | API 文档 | 完整 | 分散 | 🟡 | P1 | M2 |
| 148 | 迁移指南 | 有 | 无 | ❌ | P1 | M6 |
| 149 | 示例可信 | 有 | 大量 UI 模拟 | ❌ | P0 | M0 |
| 150 | npm 发布 | 有 | 无 | ❌ | P1 | M6 |
| 151 | CDN | 有 | 无 | ❌ | P2 | M6 |
| 152 | 框架 wrappers | 生态 | 无 | ❌ | P2 | M6 |
| 153 | 编辑器/Inspector | 有 | 无 | ❌ | P2 | M6 |
| 154 | 插件 API | 有 | 无 | ❌ | P2 | M6 |

> 这张矩阵建议直接转成 GitHub Issues/Projects，每行一个可验收任务；状态列由测试/脚本自动生成，避免再次"文档先行"。

---

## 5. three.js 值得借鉴的 10 个架构决策

1. **Object3D 作为唯一节点抽象**：Mesh/Light/Camera/Group 都是节点，场景图、变换、可见性、层、序列化只实现一次。
2. **BufferGeometry = 属性容器 + 包围体**：不预设顶点布局，glTF/自定义几何天然适配。
3. **材质由"参数 + defines + shader chunks"组合**：用缓存键生成 program，避免材质类爆炸。
4. **渲染列表与状态排序**：把"画什么"和"怎么画"分开，排序/合批/裁剪都能插入。
5. **色彩管理是一等公民**：Linear 工作空间 + sRGB 输出 + ToneMapping，否则 PBR 永远不对。
6. **glTF 作为资产总线**：不追求自有格式赢，先把事实标准吃透；自有格式作为增强。
7. **动画用 PropertyBinding 解耦**：动画轨道绑定到任意对象属性，不绑死 Mesh。
8. **WebGL2 为基线，WebGPU 独立节点材质**：不把 WebGPU 的 bind group 泄漏到 WebGL 抽象；用渲染图统一。
9. **示例即集成测试**：每个 demo 可自动截图对比；功能声明有可执行证据。
10. **渐进弃用策略**：大版本保留 deprecation 周期与迁移指南，生态才敢跟。

---

## 6. 我们的差异化机会（不要只做"更快的 three.js"）

### 6.1 后端可编排（PHP/Node -first）

three.js 的世界是"前端写代码"。大量 PHP 网站/后台/电商/教育系统需要的是：

- 服务端根据数据生成 3D 场景（商品、户型、图表、教学模型）。
- 输出可缓存的 HTML/JSON，不需要前端构建链。
- 权限、签名、资源版本、A/B 场景由后端控制。

**产品化**：

- `composer require boxuniverse/boxengine`。
- `SceneBuilder` DSL（已有雏形）→ 稳定 schema → SSR HTML + JSON。
- `.boxscene` 格式：确定性、可 diff、可签名、可 CDN 缓存。
- Node/Python SDK 同 schema。

### 6.2 Rust 全内核 + 批量边界（已确认架构）

**决策**：场景图、变换、几何、动画、裁剪、物理、资产解析，以及 **WebGL2/WebGPU 渲染后端**的权威实现全部在 Rust。  
**约束**：JS 侧保留 `Object3D` 本地镜像；属性写入只标脏，每帧批量提交，禁止逐属性调用 WASM；TS 代码中不允许出现 `gl.*` 或 `WebGL2RenderingContext`。

| 放在 Rust 内核 | 放在 JS/TS |
|---|---|
| 场景图、层级、世界矩阵 | three.js 兼容 API / 属性镜像 |
| 几何属性、包围体、图元 | DOM/Canvas/事件/控制器 |
| 动画采样、蒙皮、Morph | 应用状态、UI、路由 |
| 视锥裁剪、LOD、渲染列表排序 | XR 会话/参考空间/控制器姿态桥接 |
| 物理、碰撞查询、角色控制器 | 资源加载 UI/进度展示 |
| glTF/Draco/KTX2/meshopt 解析 | PHP/Node SDK 的 HTTP 层 |
| `.boxscene` 编解码 | 构建期资源清单与部署脚本 |
| WebGL2/WebGPU 后端、材质、Shader、后处理 | 统计展示与调试面板 |

**边界规则**：

- 一次跨边界处理一批数据；用 `Float32Array`/`Uint32Array` 视图传递，避免复制。
- 每帧跨边界调用目标 < 20 次；10k 节点变换提交 + 更新 ≤1.5ms。
- 句柄带 generation；失效句柄明确报错，不静默复用。
- 事件只对注册节点派发；内核产生事件列表，JS 批量分发。

**反模式**：`mesh.position.x = 1` 直接触发 WASM 调用；每帧为每个对象创建 JS 包装；在 JS 维护第二套权威场景图。

### 6.3 可信工程

在一个"AI 生成 demo 很容易、真引擎很难"的时代，**可验证性**是差异化：

- 每个功能有测试 + 截图 + 性能数据。
- 每个 demo 标注真实/模拟。
- 每个版本有可复现 benchmark。
- 每个 API 有类型、示例、迁移说明。

### 6.4 中文/亚洲市场

- 中文文档、教程、案例、社区。
- 与国内 CMS/商城/教育平台集成。
- 更轻量的 runtime、更简单的部署（无构建、CDN/本地均可）。

### 6.5 AI 友好

- 场景 JSON Schema + 校验器 + 错误信息。
- MCP/CLI：`boxengine validate scene.boxscene`、`boxengine screenshot`。
- 让 LLM 能稳定生成"可运行"的场景，而不是幻觉 API。

---

## 7. 研究/验证方案（下一步 2–3 周）

> 目的：把"差距判断"变成"可复现的数据"，避免拍脑袋定优先级。

### R1. 能力清单自动化

- 从 three.js `src/Three.js` 导出表 + docs 生成能力清单。
- 与本项目 `js/src/index.ts` 导出表做 diff。
- 产出：`capability-diff.json` + 可读表格。

### R2. 10 个移植实验（API 兼容性）

选取 three.js 官方示例：

1. webgl_geometry_cube
2. webgl_lights_hemisphere
3. webgl_shadowmap
4. webgl_materials_texture_anisotropy
5. webgl_loader_gltf
6. webgl_animation_skinning_blending
7. webgl_instancing_dynamic
8. webgl_postprocessing_unreal_bloom
9. webgl_raycaster
10. webgl_geometry_terrain

对每个示例记录：移植行数、需要改的 API、缺失能力、运行结果。  
**目标**：v1.0 时 7/10 可在 30 分钟内移植。

### R3. 性能基准（先建 harness，再谈数字）

- 场景：1k 独立 Mesh；10k InstancedMesh；1M 三角 glTF；50 个材质切换；1080p/移动端。
- 指标：CPU frame time、GPU time、draw calls、triangles、JS heap、WASM heap、首帧时间、加载时间。
- 工具：`performance.now()`、`EXT_disjoint_timer_query_webgl2`、Chrome tracing、`renderer.info`。
- 产出：基线报告 + 回归阈值。

### R4. WASM 边界实验

- 对比：JS 变换 10k 对象 vs WASM 批量变换 10k 对象。
- 对比：JS glTF 解析 vs Rust glTF 解析（同一文件）。
- 对比：JS 蒙皮 vs WASM 蒙皮。
- 结论决定哪些模块进 Rust，哪些留在 JS。

### R5. 用户研究（5 个 PHP 开发者）

- 他们现在怎么做 3D？为什么不用 three.js？
- 最需要的 5 个场景（商品配置/数据可视化/虚拟展厅/教学/游戏）。
- 可接受的首屏体积、加载时间、价格。
- 产出：需求排序，校正产品定位。

### R6. 架构 Spike

- wgpu WebGL2 全链路 spike（1 周）：设备/表面 + RenderTarget + 阴影 + 纹理 + 实例化 + Bloom/FXAA 冒烟，给出"wgpu 主方案 or Rust web-sys 后备"结论。
- glTF 最小闭环 spike（1 周）：加载一个带动画模型并显示（作为 P2 前置研究，不阻塞 P0）。
- WebGPU 最小三角 spike（3 天）：已升级为 P0 正式 Spike（见计划 §6）。
- Rust 全内核边界 Spike（3 天）：10k 节点批量提交 + 世界矩阵更新。

### 研究退出标准（Decision Gate）

- [ ] 10 个移植实验中至少 5 个能明确列出"差什么"。
- [ ] 性能基线可重复（同机同场景 ±5%）。
- [ ] WASM 边界实验给出"值得/不值得"的明确结论。
- [ ] 5 个用户访谈完成，需求排序。
- [ ] 架构 Spike 通过：Rust 渲染器能显示"带阴影 + 纹理 + 实例化"的场景；glTF 在 P2 闭环。

---

## 8. 风险清单（分析阶段）

| 风险 | 概率 | 影响 | 说明 | 缓解 |
|---|---|---|---|---|
| 范围蔓延（对标 three.js 全部） | 高 | 致命 | 永远做不完 | 明确 P0 子集 + 非目标 + 裁剪梯 |
| 全内核边界性能反噬 | 高 | 致命 | 逐属性跨边界或同步开销 | 本地镜像 + 批量提交 + 零拷贝 + W2 门槛 |
| WebGPU/XR 并行稀释核心投入 | 高 | 高 | WebGL2 尚未闭环 | WebGL2 为验收基线；WebGPU 允许 preview |
| 演示继续"造假" | 高 | 致命 | 信任崩塌 | Demo Integrity + manifest 徽章 |
| 5 人并行集成成本 | 高 | 高 | 接口漂移/合并冲突 | 接口冻结、每日集成、ADR |
| glTF 兼容性长尾 | 高 | 中 | 各种扩展/坏资产 | 官方 sample 套件 + 容错 |
| 浏览器差异 | 中 | 中 | Safari/iOS | 真机矩阵 |
| 物理自研陷阱 | 高 | 高 | 稳定性/性能 | 受控子集 + W10 Rapier 后备 |
| 文档再次漂移 | 高 | 中 | 声明>实现 | 自动能力矩阵 |
| 许可/资产 | 中 | 中 | demo 模型版权 | 只用 CC0/自制 |

---

## 9. 结论与建议

### 9.1 三句话

1. **现状不是"落后"，而是"未成立"**：核心渲染、资产、动画、测试四条主线都没有闭环。
2. **不要用更多 demo 掩盖引擎空心化**：先把一个"带纹理、带阴影、能加载 glTF、有测试"的场景跑通，比 100 个 UI 模拟更有价值。
3. **战略上做"兼容 + 差异"**：兼容 three.js 的常用 API 降低迁移成本；差异化做后端编排与 Rust 全内核（以批量边界控制成本）；不要在三年内试图全面超越 three.js。

### 9.2 建议的下一步

1. 决策已于 2026-12-01 确认（见第 10 节），计划已同步为 v2.2。
2. 启动 P0（2 周）"真实性重置 + 工程基线 + 架构 Spike"。
3. 按《2027 产品与工程升级计划 v2.2》启动 P1 内核与 Rust 渲染。
4. 每 2 周一次 Demo/指标评审；没有证据的功能不算完成。
5. 按计划 §16 的 G0–G6 阶段门执行；未达标即按预设降级路径收缩范围。

---

## 10. 已确认决策（2026-12-01）

> 以下决策由产品负责人确认，已同步到《2027 产品与工程升级计划 v2.2》与 `ENGINE-UPGRADE-2027.md`。  
> 标记"推导"的条目是依据已确认决策得出的默认值，仍可在 P0 评审时调整。

| # | 决策 | 确认结果 | 关键影响 / 应对 |
|---|---|---|---|
| D1 | 产品定位 | **D. 双主线：后端驱动 + three.js 兼容** | 功能取舍以"内容型应用"为准；不追求全面替代 three.js |
| D2 | API 策略 | **C. 双 API（three.js 兼容子集 + 自有语法糖）**（由 D1 推导） | 需要 JS façade 与兼容层；内核句柄对上层隐藏 |
| D3 | WASM 角色 | **A. 全内核：场景图、动画、裁剪、物理均在 Rust** | 需要句柄化对象模型、批量命令缓冲、零拷贝渲染包；边界设计成为头号风险 |
| D4 | 团队 / 周期 | **C. 5 人 / 6 个月到 v1.0** | 路线图压缩为 26 周，5 条并行工作流；必须设置决策门与降级路径 |
| D5 | WebGPU / XR | **A. 现在并行开发** | WebGPU 与 WebXR 各设独立工作流；WebGL2 仍是 v1.0 交付基线 |
| D6 | 旧 demo | **B. 全部保留，加真实性徽章** | 通过 `demo-manifest.json` + 构建注入徽章，避免手工改 119 个文件；维护成本上升 |
| D7 | 物理 | **A. 继续自研** | 需补齐 broadphase、GJK/EPA、顺序冲量求解器、角色控制器、关节；W10 设稳定性门 |
| D8 | PHP 优先级 | **A. 一等公民**（由 D1 推导） | PHP SDK 与 `.boxscene` 进入 v1.0 必做清单 |
| D9 | 兼容 BoxUniverse 格式 | **不兼容旧格式（已确认）** | 旧格式不进入 v1.0；不承诺自动转换，仅提供手动迁移说明 |
| D10 | 目标平台 | **B + XR：桌面 + 移动优先，XR 并行预研** | 性能预算以中端移动 GPU 为下限；XR 不阻塞 v1.0 发布 |

### 10.1 组合风险提示（必须写入项目风险登记册）

以下五项选择单独看都合理，但组合在一起属于**高难度方案**：

1. **全 Rust 内核**：JS 属性读写与 Rust 场景图之间存在边界成本，若设计不当会比纯 JS 更慢。
2. **Rust 双渲染后端**：WebGL2 依赖 wgpu 的 GLES 后端或自研 web-sys 后端，工具链与调试成本高于 TS 直写 GL。
3. **自研物理**：成熟求解器通常需要数年打磨；6 个月内只能交付"受控子集"。
4. **WebGPU/XR 并行**：在核心渲染尚未闭环时双线作战，容易稀释最关键的 PBR/glTF/测试投入。
5. **5 人 6 个月**：并行度高，但接口冻结、评审、集成成本也最高。

**应对原则**：

- 全内核采用"**JS 本地镜像 + 每帧批量提交**"，禁止逐属性跨边界调用。
- WebGL2 以 wgpu GLES 为主方案，P0 全链路验证；不达标即切 Rust `web-sys` 后备，**不回退到 TS 渲染**。
- 物理先交付"盒/球/胶囊/凸包 + 角色控制器"，软体/布料/车辆明确排除。
- WebGPU 允许以 **preview/flag** 形式发布；v1.0 的验收基线始终是 WebGL2。
- G0–G6 阶段决策门，未达标即按预设路径降级（详见计划 §16）。

---

## 附录 A：证据索引（文件:行）

| 证据 | 位置 |
|---|---|
| 主路径固定 Basic Shader | `js/src/WebGLRenderer.ts:200` |
| Phong 路径存在但未调用 | `js/src/WebGLRenderer.ts:232`；`js/src/Scene.ts:254` |
| 法线矩阵为单位矩阵 | `js/src/WebGLRenderer.ts:246` |
| 材质纹理槽位 | `js/src/Material.ts:21-25` |
| 场景扁平 Map | `js/src/Scene.ts:19-23`；`Scene.ts:143-152` |
| SceneNode 未接 Mesh | `js/src/SceneNode.ts`；`js/src/Scene.ts:192` |
| 相机无四元数 | `js/src/Camera.ts:13-33` |
| 灯光类型无 ambient | `js/src/Light.ts:11` |
| 阴影仅字段 | `js/src/Light.ts:25`、`:163-173` |
| 实例化无绘制 | `js/src/InstancedMesh.ts`（无 `drawElementsInstanced`） |
| 裁剪未接入 | `js/src/FrustumCulling.ts`；`Scene.ts:234` |
| 后处理未接入 | `js/src/postprocessing/EffectComposer.ts`；`BoxEngine.ts:187` |
| WASM render 只算 FPS | `crates/boxengine-wasm/src/lib.rs:130-146` |
| WASM 编译错误 | `crates/boxengine-wasm/src/lib.rs:175`（E0063） |
| glTF 未实现 | `crates/boxengine-loader/src/gltf_loader.rs:20-22` |
| Canvas2D 引擎 | `js/dist/boxengine-browser.js:455-458` |
| 硬编码路径 | `js/create-bundle.js:4-5` |
| package 脚本路径错误 | `js/package.json:24` |
| 构建脚本破坏性 | `build.bat`（clean 后构建） |
| 0 测试 | `tests/` 空 |
| 无 lockfile | `js/package-lock.json` 不存在 |
| PHP 指向不存在模块 | `php/src/Engine.php:77` |
| 中文注释乱码 | `crates/boxengine-loader/src/gltf_loader.rs:1` 等 |

## 附录 B：three.js r187 对标数据来源

- GitHub `mrdoob/three.js`，tag `r187`，release 2026-10-30。
- GitHub tree 统计：`src/` 757 个 `.js`；`examples/jsm/` 570 个文件；`examples/` 622 个 HTML；`src/geometries/` 21 个几何类文件；`examples/jsm/postprocessing/` 30 个后处理文件；`examples/jsm/controls/` 9 个控制器。
- npm registry：`three@0.187.0`。
- r187 release notes 关注点：BatchedMesh 修复、Backend occlusion query（每相机保留结果）、PMREM cube render target、MeshPhysicalMaterial EON BRDF/iridescence、ColorManagement 修正。
- 星标数：约 119,960（2026-12-01 查询，仅作量级参考）。

---

> **本文档是决策输入，不是完成声明。**  
> 未经确认不进行大规模代码改造；Phase 0 的具体改动将在产品计划批准后执行。
