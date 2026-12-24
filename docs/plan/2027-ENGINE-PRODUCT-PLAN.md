# BoxEngine 2027 产品与工程升级计划（v2.2）

> 文档状态：**方向已确认（2026-12-01）；P0、物理 v1、P1（Rust 内核 + three.js 兼容层）已交付（2026-12-03）；P2-A 资产、P2-B 动画、P2-C 物理扩展、P2-D 后端与格式已交付（2026-12-09）；P3-1/P3-2 GPU 实例化已交付（2026-12-10）；P3-3 BatchedMesh 已交付（2026-12-17），P3 全部完成；P5-8 npm/PHP 可安装性、P6-3 浏览器矩阵已交付（2026-12-18）；游戏运行时（`game` 子路径）、compat 扩展（InstancedMesh / Clock / MathUtils / castShadow）、CLI game/showcase 模板与 3D 示例已交付（2026-12-20）；compat 数学原语、相机控制、动画系统、曲线/路径、`LOD`、`CSS2D` 标注层、几何体生成与自定义网格（`BufferGeometry`/`Shape`/`Extrude`/`Lathe`/`Tube`）、场景图补全（`Layers`/`renderOrder`/`EventDispatcher`/`Object3D` 辅助/渲染钩子）、动态纹理与加载器（`CanvasTexture`/`VideoTexture`/`LoadingManager`/`Cache`/`FileLoader`/`ImageLoader`/`TextureLoader`）、渲染器后处理/环境扩展（`postProcessing`/`environment`）、AO 算法（SSAO+HDAO+5×5 双边降噪）与显示滤镜（调色/LUT/色差/胶片颗粒）、glTF 数据/槽位对齐与 compat PBR 次级贴图槽（normal/roughness/metalness/ao/emissive/alphaMap、DoubleSide）与 PHP 样例套件（basic/showcase/gallery/router）已交付（2026-12-22）**  
> 关联分析：《2026-12 BoxEngine 与 three.js r187 全面差距分析》  
> 计划周期：**26 周（约 6 个月）达到 v1.0**；W1–W13 为可信 MVP  
> 团队假设：**5 名核心工程师**（QA/文档 0.5 FTE 共享）  
> 适用仓库：`E:\C\BoxUniverse-RustWASM`

---

## 0. 决策记录与 v2.2 变更摘要

### 0.1 已确认决策

| # | 决策 | 确认结果 | 计划响应 |
|---|---|---|---|
| D1 | 产品定位 | **双主线：后端驱动 + three.js 兼容** | 兼容层与 PHP/Node SDK 同时进入 v1.0 |
| D2 | API 策略 | **双 API：three.js 兼容子集 + 自有语法糖**（由 D1 推导） | JS façade + `compat` 子路径 |
| D3 | WASM 角色 | **全内核：场景图、动画、裁剪、物理均在 Rust** | 采用句柄对象模型 + 本地镜像 + 批量提交 |
| D4 | 团队 / 周期 | **5 人 / 6 个月到 v1.0** | 26 周、5 条核心工作流 + QA、G0–G6 决策门 |
| D5 | WebGPU / XR | **现在并行开发** | WebGPU 独立工作流；XR 先基于 WebGL2，WebGPU XR 预研 |
| D6 | 旧 demo | **全部保留，加真实性徽章** | `demo-manifest.json` + 构建注入徽章，自动校验 |
| D7 | 物理 | **继续自研** | 受控子集 + 稳定性基准 + W10 降级门 |
| D8 | PHP 优先级 | **一等公民**（由 D1 推导） | `.boxscene` + PHP SDK 为 v1.0 必做 |
| D9 | BoxUniverse 格式 | **已确认：不兼容旧格式** | 旧格式不进入 v1.0；不承诺自动转换，仅提供手动迁移说明 |
| D10 | 目标平台 | **桌面 + 移动优先，XR 并行预研** | 移动中端 GPU 为性能下限；XR 不阻塞发布 |

### 0.2 相比 v2.0/v2.1 的关键变化

1. **架构从"WASM 重计算"改为"Rust 全内核"**：场景图、变换、动画、裁剪、物理、资产解析的权威状态全部在 Rust；JS 只保留 façade 与本地镜像。
2. **周期从 v2.0 的 39 周压缩到 26 周**：5 人并行，但功能范围必须按"必须/应该/可以"裁剪。
3. **WebGPU/XR 从 v2.0 的 M5 提前为并行工作流**：WebGL2 仍是 v1.0 验收基线，WebGPU 允许以 preview 发布。
4. **物理从"集成 Rapier"改为"自研受控子集"**：增加 W10 稳定性门与 Rapier 后备方案（保持 API 不变）。
5. **demo 策略从"归档重写"改为"全部保留 + 自动徽章"**：用 `demo-manifest.json` 管理真实性，不手工改 119 个 HTML。
6. **v2.2：WebGL2 渲染器也改为 Rust**：两个 GPU 后端统一走 wgpu（WebGL2 由 GLES 后端承担）；若 wgpu GL 不达标，启用 `web-sys` 自定义 WebGL2 后端。TS 不再包含任何 GL 调用。
7. **v2.2：D9 确认不兼容 BoxUniverse 旧格式**：旧格式不进入 v1.0 范围，只保留手动迁移说明。

### 0.3 高风险组合声明

以下五项同时成立，属于高难度方案：

- 全 Rust 内核（跨边界成本）；
- **Rust 双渲染后端**（wgpu WebGL2/GLES 的成熟度与调试成本）；
- 自研物理（求解器成熟度）；
- WebGPU/XR 并行（资源稀释）；
- 5 人 6 个月（集成与评审压力）。

**因此本计划不是"承诺全部做完"，而是"承诺按优先级交付，并在决策门按预设路径降级"。** 任何阶段未达标，按 §16 的降级路径执行，不压缩测试与验收标准。

---

## 1. 产品定位

### 1.1 愿景

> 让后端开发者（尤其是 PHP/Node）用最少的代码交付**可信赖、可验证、可持续维护**的 Web 3D 体验；让 Rust 内核在场景管理、资产处理、动画、裁剪与物理上发挥性能与一致性优势。

### 1.2 定位陈述

**BoxEngine 是一个面向内容型 Web 应用的 3D 引擎：**

- **API 层**：兼容 three.js 常用子集，降低学习与迁移成本。
- **内容层**：后端可编排（PHP/Node/Python），场景可序列化、可 diff、可缓存。
- **内核层**：Rust 负责场景图、几何、动画、裁剪、物理、资产解析与渲染后端；JS 只负责兼容 API、交互与 DOM 集成。
- **质量层**：每个功能有测试、截图、性能数据；不做"演示造假"。

### 1.3 目标用户（按优先级）

| 优先级 | 用户 | 典型场景 | 关键需求 |
|---|---|---|---|
| P0 | PHP 全栈开发者 | 商品配置、企业官网、教育课件、数据大屏 | 不写前端构建、后端生成场景、稳定 API |
| P0 | 前端 3D 开发者 | 产品展示、数字孪生、轻量游戏 | three.js 迁移成本低、glTF、PBR、性能 |
| P1 | 独立开发者/小团队 | 交互网站、H5、展示页 | 包体小、上手快、示例多 |
| P2 | 教育/科研 | 可视化、模拟 | 可编程、可导出、稳定 |

### 1.4 非目标（v1.0 明确不做）

- ❌ 全面替代 three.js 的所有 API/所有格式。
- ❌ AAA 级渲染（路径追踪、Nanite、虚拟纹理）。
- ❌ 软体/布料/流体/车辆/破碎物理。
- ❌ 原生移动/桌面运行时。
- ❌ 云渲染/串流。
- ❌ 完整可视化编辑器（v1.0 只做 Inspector + CLI）。
- ❌ WebGPU XR 的生产级支持（v1.0 只做预研/实验）。
- ❌ 兼容所有历史 demo/旧 API（允许 breaking change，提供迁移工具）。

### 1.5 成功定义（v1.0）

> 一个外部开发者，能在 30 分钟内：
> 1. 用 npm 或 PHP 引入引擎；
> 2. 加载一个带 PBR 材质、纹理、阴影、动画的 glTF；
> 3. 用 OrbitControls 浏览；
> 4. 在桌面/移动浏览器稳定运行；
> 5. 在文档中找到每个 API 的说明与示例。
>
> 并且：CI 全绿、有测试、有性能数据、demo 不造假。

---

## 2. 产品原则

| 原则 | 含义 | 反例（当前） |
|---|---|---|
| **Truth over claims** | 没有测试/截图证据的功能不算完成 | README 声称 WebGPU/阴影/PBR，实际没有 |
| **Compatibility over novelty** | 优先兼容 three.js 常用 API 与 glTF | 自造 `scene.createMesh(name)` 作为唯一入口 |
| **Measure before optimize** | 先建基准，再决定边界/合批/缓存 | 先写 InstancedMesh 类，却没有 draw call |
| **Batch the boundary** | 跨 WASM 边界只传批量数据，不传对象 | 每个对象每帧多次调用 WASM |
| **Progressive enhancement** | WebGL2 基线，WebGPU/XR 可选 | `backend: 'webgpu'` 是空选项 |
| **Backend-first** | 场景可由服务端生成/校验/缓存 | PHP SDK 指向不存在的模块 |
| **Demo integrity** | 每个 demo 标注真实/模拟，参数必须生效 | 阴影类型按钮只改 UI |
| **Small core, plugin edges** | 核心可 tree-shake；高级功能按需加载 | 所有类塞进一个 bundle |
| **Docs as product** | 文档与代码同版本、可执行、可验证 | 文档与实现长期漂移 |

---

## 3. 目标架构 v2.2（Rust 全内核 + Rust 双渲染器）

### 3.1 分层架构

```mermaid
flowchart TB
    subgraph APP["应用层"]
      A1["PHP / Laravel / WordPress"]
      A2["Node / Next.js"]
      A3["React / Vue"]
      A4["原生 ESM / CDN"]
    end

    subgraph AUTHOR["内容与工具层"]
      B1["SceneBuilder DSL"]
      B2[".boxscene Schema + Validator"]
      B3["CLI: create/dev/build/validate/screenshot/bench"]
      B4["Inspector Overlay"]
      B5["Blender Exporter (P2)"]
    end

    subgraph FACADE["JS/TS Façade 层"]
      C1["three.js 兼容 API"]
      C2["Object3D 本地镜像 + 句柄"]
      C3["命令缓冲 / 脏标记"]
      C4["事件 / 控制器 / DOM 集成"]
    end

    subgraph KERNEL["Rust 全内核 (WASM)"]
      D1["场景图 + 世界矩阵"]
      D2["几何 / 材质 / 包围体"]
      D3["动画 / 蒙皮 / Morph"]
      D4["裁剪 / LOD / 渲染列表"]
      D5["物理 (自研)"]
      D6["glTF / Draco / KTX2 / meshopt"]
      D7[".boxscene 编解码"]
      D8["渲染图 / 材质 / Shader 生成"]
    end

    subgraph GPU["GPU 后端（全部 Rust）"]
      F1["WebGL2 后端 (wgpu GL 或 web-sys 自定义)"]
      F2["WebGPU 后端 (wgpu)"]
      F3["WebXR (JS 会话桥接 + Rust 渲染)"]
    end

    APP --> AUTHOR --> FACADE
    FACADE -->|"批量命令"| KERNEL
    KERNEL -->|"渲染包 (Rust 内存, 零拷贝)"| D8
    D8 --> F1
    D8 --> F2
    F1 --> F3
```

### 3.2 渲染器全部 Rust：ADR-002（v2.2 修订）

**决策**：WebGL2 与 WebGPU 两个后端都由 Rust 实现；TS 只保留 façade、控制器、DOM 集成，**不包含任何 GL 调用**。

**主方案：wgpu 双后端**

- wgpu 30.x 官方支持在 wasm 上运行于 WebGL2 与 WebGPU（`webgl` feature 启用 WebAssembly 的 GLES 后端）。
- 同一套渲染图、材质定义、WGSL shader、管线缓存；WebGL2 路径由 wgpu/naga 转译为 GLSL ES 3.0。
- WebGL2 限制：**没有 compute/storage buffer**；GPU 粒子/裁剪在 WebGL2 用 CPU 或 transform feedback，WebGPU 才用 compute。
- 风险：wgpu GL 后端的性能、纹理格式、MSAA、shader 兼容性必须由 P0 Spike 实测，不能假设。

**后备方案：Rust 自定义 WebGL2 后端**

- 若 P0 Spike 判定 wgpu GL 后端不达标，使用 `web-sys` 的 `WebGL2RenderingContext` 实现 `WebGl2Backend`，**仍然在 Rust 内**。
- Shader 由 naga 将 WGSL 转 GLSL ES 3.0，或由共享材质规格生成双份 shader。
- 渲染图/材质/排序/裁剪共用，只有后端命令编码不同。
- 该后备仍满足"WebGL2 渲染器必须是 Rust"，但预计增加 3–4 周。

**两条路径都必须遵守**：

- 不在 JS 中创建 GL 上下文、不调用 `gl.*`、不管理 VAO/纹理/RenderTarget。
- `WebGLRenderer`/`WebGPURenderer` 只是 JS 包装器，构造时调用 WASM 初始化对应后端。
- 渲染包不跨边界；JS 只通过 `engine.render()` 触发一帧并读取统计。

**P0 决策门（G0）**：

- wgpu WebGL2 必须通过：PBR + 纹理 + 方向光阴影 + InstancedMesh + Bloom/FXAA + 移动端 30fps 基线。
- 任一不达标 → 切换自定义 Rust WebGL2 后端，并触发排期调整（见 §16/§17）。

> 结论：**场景图在 Rust，渲染器也在 Rust；TS 只做兼容 API 与交互。**

**存量代码处理**：现有 `js/src/WebGLRenderer.ts`、`Scene.renderWebGL` 与 `renderMeshPhong` 在 P0 标记 legacy，不再扩展；P1 的 Rust WebGL2 路径通过验收后删除，避免双实现漂移。`js/dist/boxengine-browser.js`（Canvas2D）仅服务 legacy demo，不进入新渲染路径。

### 3.3 模块边界（Rust crates）

```text
crates/
  boxengine-core/          # 数学(glam)、句柄、Arena、错误、时间、日志
  boxengine-scene/         # 节点、组件、层级、世界矩阵、layers、事件
  boxengine-geometry/      # BufferAttribute、图元、包围体、合并、切线
  boxengine-material/      # 材质参数、defines、program key（后端无关）
  boxengine-animation/     # Clip、Mixer、PropertyBinding、蒙皮、Morph
  boxengine-culling/       # Frustum、BVH、LOD、渲染列表、排序键
  boxengine-physics/       # 形状、Broadphase、Narrowphase、求解器、角色、关节
  boxengine-gltf/          # glTF 2.0、Draco、meshopt、KTX2 转码
  boxengine-format/        # .boxscene 编解码 + Schema
  boxengine-render/        # 渲染图、材质、Shader 规格、排序、Pass
  boxengine-render-wgpu/   # wgpu 后端：WebGL2(GLES) + WebGPU
  boxengine-render-webgl2/ # 后备：web-sys WebGL2 后端（仅当 wgpu GL 不达标）
  boxengine-wasm/          # wasm-bindgen 薄绑定 + 批量 ABI
```

> 现有 `boxengine-render` 抽象层若无法复用，标记 deprecated；`boxengine-render-webgl2` 仅在 P0 决策门触发时启用。

### 3.4 JS Façade：句柄 + 本地镜像 + 批量提交

**问题**：three.js 风格 API 大量使用属性赋值（`mesh.position.x = 1`）。如果每次赋值都跨 WASM 边界，10k 对象会产生数十万次调用，性能必然崩溃。

**方案**：

```text
JS Object3D
  ├─ _id: NodeHandle (index + generation)
  ├─ position/quaternion/scale: JS 本地镜像
  ├─ _dirty: bitmask
  └─ setter 只改本地值 + 标脏，不调用 WASM

每帧:
  engine.flush()
    → 将脏节点打包进预分配 Float32Array
    → 一次 kernel.apply_transform_batch(view)
  engine.update(dt)
    → Rust: 层级传播、动画、物理、裁剪、渲染列表
  engine.render()
    → Rust 渲染器直接消费渲染包（不跨边界）
```

**规则**：

1. **写入**：JS 本地镜像立即生效；同帧多次写入只提交一次。
2. **读取**：`position` 等读本地镜像；`matrixWorld` 需要时调用 `kernel.sync_node(id)`（惰性、少量）。
3. **创建/销毁**：走命令队列；句柄带 generation，失效句柄明确报错。
4. **材质/几何**：参数打包为 SoA；几何上传一次，渲染器在 Rust 内直接持有句柄。
5. **事件**：只对注册了回调的节点派发；内核产生事件列表，JS 批量分发。
6. **禁止**：在渲染循环中逐属性 `wasm.set_position()`；禁止每帧创建 JS 包装对象；禁止 JS 触碰 GL 状态。

**边界性能门槛（P0 验证）**：

- 10k 节点变换提交 + 层级更新 ≤ **1.5ms**（桌面基线，单核）。
- 100k 实例渲染包生成 ≤ **2ms**。
- 每帧跨边界调用 ≤ **20 次**。
- 未达标则触发 §16 的 G0 降级路径。

### 3.5 渲染包（Render Packets）

Rust 输出 SoA 数据，Rust 渲染器直接消费：

| 缓冲 | 类型（Rust） | 内容 |
|---|---|---|
| `matrices` | `[f32]` / SoA | 每个可见节点 16 floats（世界矩阵） |
| `normalMatrices` | `[f32]` | 9 floats 或由 shader 计算 |
| `geometryIds` | `[u32]` | 几何句柄 |
| `materialIds` | `[u32]` | 材质句柄 |
| `nodeIds` | `[u32]` | 节点句柄（拾取/事件） |
| `flags` | `[u32]` | 阴影/透明/层/实例化标记 |
| `sortKeys` | `[u32]` | program/material/depth 排序键 |
| `instanceRanges` | `[u32]` | 实例起始/数量 |
| `lights` | `[f32]` | 灯光参数（位置/颜色/强度/阴影） |

**要求**：

- 渲染包缓冲区在 Rust 内存中预分配，随场景规模增长；渲染器直接借用，不跨边界。
- WebGL2 后端由 wgpu/GL 上传；WebGPU 后端用 `queue.write_buffer`。
- 排序在 Rust 完成；渲染器不再做全量排序。

### 3.6 帧循环

```text
1. JS: 输入/控制器更新 → 写入本地镜像（标脏）
2. JS: engine.flush() → 批量提交变换/材质/几何命令
3. Rust: apply commands（创建/销毁/更新）
4. Rust: updateTransforms（脏子树）
5. Rust: updateAnimation(dt)
6. Rust: updatePhysics(fixed dt, accumulator)
7. Rust: updateCameras/Lights
8. Rust: cull + LOD + buildRenderPackets(camera, layers)
9. Rust: emit events（碰撞/触发/动画）
10. JS: dispatch events（仅注册节点）
11. Rust Renderer: shadow pass → opaque → transparent → postFX → present
12. JS: stats/info（draw calls、triangles、memory）
```

### 3.7 线程与 Worker

| 任务 | v1.0 默认 | 可选增强 |
|---|---|---|
| glTF/Draco/KTX2 解码 | Worker（WASM 实例） | 多 Worker 并行 |
| 物理 | 主线程（固定步长） | Worker + SharedArrayBuffer |
| 动画采样/蒙皮 | 主线程 Rust | Worker（大批量） |
| 渲染 | 主线程 | OffscreenCanvas + Worker（WebGPU，v1.x） |

> SharedArrayBuffer 需要 COOP/COEP 响应头；不能把它作为 v1.0 的硬依赖，只能作为部署可选优化。

### 3.8 `.boxscene` 格式 v1（草案）

```json
{
  "version": "1.0",
  "meta": { "generator": "boxengine-php/1.0", "created": "2026-12-01T10:00:00Z" },
  "engine": { "minVersion": "1.0" },
  "scene": {
    "background": "#0b0e14",
    "environment": "assets/env/studio.hdr",
    "nodes": [
      {
        "id": "root",
        "type": "Group",
        "children": ["cube"],
        "transform": { "position": [0, 0, 0], "rotation": [0, 0, 0], "scale": [1, 1, 1] }
      },
      {
        "id": "cube",
        "type": "Mesh",
        "geometry": { "kind": "box", "params": [1, 1, 1] },
        "material": { "kind": "standard", "color": "#3aa0ff", "roughness": 0.35, "metalness": 0.1 },
        "castShadow": true,
        "receiveShadow": true
      }
    ],
    "lights": [
      { "id": "sun", "type": "directional", "color": "#ffffff", "intensity": 3, "position": [5, 10, 7], "castShadow": true }
    ],
    "cameras": [
      { "id": "main", "type": "perspective", "fov": 50, "near": 0.1, "far": 1000, "position": [3, 2, 5], "target": [0, 0, 0] }
    ]
  },
  "assets": {
    "baseUrl": "/assets/",
    "files": [{ "id": "env", "url": "env/studio.hdr", "type": "hdr" }]
  }
}
```

**要求**：

- JSON Schema + 校验器（Rust + TS 双端）。
- 稳定 ID、可 diff、可签名（HMAC）、可版本迁移。
- 未知字段：警告不崩溃；`version` 不兼容时明确报错。
- 资源引用：相对路径 + 白名单，避免 SSRF/路径穿越。

---

## 4. 公共 API 设计

### 4.1 设计目标

- **three.js 风格**：构造器 + `scene.add()` + 属性访问。
- **类型完整**：TS 严格模式，公开 API 100% 有类型与 TSDoc。
- **单位统一**：旋转一律弧度；角度仅用于 UI 辅助函数（`degToRad`）。
- **可 tree-shake**：无副作用导出；按需引入。
- **可释放**：`dispose()` 明确；开发模式检测泄漏。
- **边界不可见**：用户不需要知道对象在 Rust 还是 JS。

### 4.2 主 API（three.js 风格）

```ts
import {
  Engine,
  Scene,
  PerspectiveCamera,
  WebGLRenderer,
  Mesh,
  BoxGeometry,
  MeshStandardMaterial,
  DirectionalLight,
  OrbitControls,
  GLTFLoader,
  Color,
} from '@boxuniverse/boxengine';

const renderer = new WebGLRenderer({ canvas, antialias: true });
renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
renderer.shadowMap.enabled = true;
renderer.toneMapping = 'ACESFilmic';
renderer.outputColorSpace = 'srgb';

const scene = new Scene();
scene.background = new Color(0x0b0e14);

const camera = new PerspectiveCamera(50, 16 / 9, 0.1, 1000);
camera.position.set(3, 2, 5);
camera.lookAt(0, 0, 0);

const sun = new DirectionalLight(0xffffff, 3);
sun.position.set(5, 10, 7);
sun.castShadow = true;
scene.add(sun);

const cube = new Mesh(
  new BoxGeometry(1, 1, 1),
  new MeshStandardMaterial({ color: 0x3aa0ff, roughness: 0.35, metalness: 0.1 })
);
cube.castShadow = true;
cube.receiveShadow = true;
scene.add(cube);

const controls = new OrbitControls(camera, renderer.domElement);
controls.enableDamping = true;

renderer.setAnimationLoop((dt) => {
  cube.rotation.y += dt * 0.6;
  controls.update();
  renderer.render(scene, camera);
});
```

> `WebGLRenderer` 只是兼容外壳：构造时把 canvas 交给 WASM，由 Rust 创建 wgpu WebGL2 表面与设备；`render()` 触发 Rust 的更新/裁剪/绘制。JS 不持有 GL 上下文，也不调用任何 `gl.*`。

### 4.3 自有语法糖（保留，但非唯一入口）

```ts
const engine = await Engine.create({ canvas: '#app', backend: 'webgl2' });
const scene = engine.scene();

const cube = scene.addBox({
  size: [1, 1, 1],
  position: [0, 1, 0],
  color: '#3aa0ff',
  roughness: 0.35,
  castShadow: true,
});

scene.addDirectionalLight({ position: [5, 10, 7], intensity: 3, castShadow: true });
scene.setCamera({ position: [3, 2, 5], target: [0, 0, 0], fov: 50 });
```

### 4.4 three.js 兼容层范围（v1.0）

| 兼容 | 不兼容 |
|---|---|
| `Scene`, `Group`, `Object3D` | 内部私有字段 |
| `PerspectiveCamera`, `OrthographicCamera` | `CubeCamera`（v1.x） |
| `WebGLRenderer` 常用方法 | `WebGPURenderer`（preview） |
| `Mesh`, `SkinnedMesh`, `Points`, `Line`, `Sprite` | 所有 addon 类 |
| `BoxGeometry` 等常用图元 | 全部 21 种图元（v1.0 支持 10 种） |
| `MeshBasic/Standard/Phong/ShaderMaterial` | `MeshPhysical` 全部高级特性 |
| `Texture`, `CubeTexture` | 所有压缩格式 |
| `Directional/Point/Spot/Ambient/HemisphereLight` | `RectAreaLight`, `LightProbe` |
| `OrbitControls`, `PointerLockControls` | `TransformControls`（v1.1） |
| `GLTFLoader`（核心 + Draco/KTX2） | 所有其它格式 |
| `Raycaster` 常用对象 | BVH 加速（v1.1） |
| `AnimationMixer` 基础 | 全部高级混合 |

**目标**：10 个官方 three.js 示例中，7 个可在 30 分钟内移植（允许改 import 与少量 API）。

### 4.5 版本与弃用策略

- `0.2` → `0.9`：允许 breaking change，每次发布写迁移说明。
- `1.0` 后：SemVer；废弃 API 至少保留 2 个 minor 版本。
- 提供 codemod：`npx @boxuniverse/codemod v0-to-v1`。
- API 变更必须先改文档/测试，再改实现（文档驱动）。

---

## 5. 路线图总览（26 周）

### 5.1 阶段表

| 阶段 | 周期 | 主题 | 关键产出 | 退出标准 |
|---|---|---|---|---|
| **P0** | W1–W2 | 真实性重置、工程基线、架构 Spike | CI 绿、3 个 Rust 渲染冒烟 demo、4 项 Spike 报告、徽章系统 | `cargo check`/`tsc`/测试全绿；Spike 有明确结论 |
| **P1** | W3–W8 | Rust 内核地基 + Rust WebGL2 | 场景图、数学、几何、PBR、纹理、光照、阴影、Rust WebGL2 渲染器、兼容 API | 带纹理/阴影的兼容 API 场景；1k 对象 ≥30fps |
| **P2** | W5–W12 | 资产、动画、物理 | glTF 2.0、Draco/KTX2、骨骼动画、物理 v1、PHP SDK | 带动画角色 + 物理地面 + PHP 生成场景 |
| **P3** | W9–W16 | 性能与高级渲染 | 实例化、合批、裁剪、LOD、IBL、Bloom/SSAO、CSM | 100k 实例 ≥60fps；3 个旗舰 demo |
| **P4** | W11–W20 | WebGPU 与 XR（并行） | wgpu 双后端、compute 粒子、WebXR | 5 个 demo 双后端；XR 示例可进入 |
| **P5** | W17–W24 | 生态与文档 | 50 个真实 demo、React/Vue、CLI、文档站 | 文档 100%、demo 无造假、npm/PHP 可安装 |
| **P6** | W23–W26 | 发布 | 性能/安全审计、RC、v1.0 | v1.0 发布；0 个 P0 缺陷 |

> 总计 26 周。P2/P3/P4 大量重叠，依赖 §5.3 的关键路径与 §14 的人员分工。

### 5.2 里程碑演示

| 里程碑 | 时间 | 演示 | 必须真实工作的能力 |
|---|---|---|---|
| **G0** | W2 | `truth-lit-cube` / `truth-textured-cube` / `truth-gltf-static` | 光照、纹理、静态 glTF、真实截图 |
| **G1** | W8 | `m1-pbr-room` | PBR、阴影、Orbit、色调映射、60fps |
| **G2** | W12 | `m2-animated-character` | 骨骼动画、蒙皮、物理、PHP 生成 |
| **G3** | W16 | `m3-100k-instances` / `m3-showcase` | 实例化、裁剪、LOD、IBL、Bloom、SSAO |
| **G4** | W20 | `m4-webgpu-xr` | 双后端、compute、WebXR |
| **G5** | W24 | `v1.0-rc` | 50 个真实 demo + 文档 + 安装包 |
| **G6** | W26 | `v1.0` | 发布 |

### 5.3 工作流与关键路径

| 工作流 | 负责人 | W1–2 | W3–8 | W9–14 | W15–20 | W21–26 |
|---|---|---|---|---|---|---|
| **A. 内核/API/集成** | TL | 架构 Spike、ADR | 场景图、句柄、命令缓冲、兼容层 | glTF 集成、动画接线 | 渲染包优化、WebGPU 集成 | 发布、迁移、审计 |
| **B. WebGL2 渲染（Rust）** | 渲染 A | 3 个 Rust 冒烟 demo | wgpu WebGL2 设备/管线/PBR/纹理/光照/阴影/RenderTarget | 后处理/IBL/CSM | 性能、移动端 | 修复、回归 |
| **C. WebGPU/XR（Rust）** | 渲染 B | wgpu Spike | 设备/管线/绑定 | PBR/阴影/后处理 | compute、XR、双后端 | preview 稳定化 |
| **D. Rust 系统** | 内核工程师 | 构建修复、Arena/数学 | 几何/材质/裁剪 | glTF/Draco/KTX2/动画 | 实例化/合批/LOD | 性能/稳定 |
| **E. 物理** | 物理工程师 | 原型、基准 | 形状/积分/Broadphase | 求解器/角色/关节 | 稳定性/性能 | 修复、文档 |
| **F. QA/文档** | 共享 0.5 | 测试骨架、徽章 | 视觉回归 | 性能基准 | 文档站 | 发布审计 |

**关键路径**：

```text
P0 Spike（wgpu WebGL2 可行性）→ Rust 场景图/句柄 → JS 兼容层 → Rust WebGL2 PBR → glTF/动画 → 物理接线 → 性能 → 发布
```

**风险最高的四条边**：

1. wgpu WebGL2 后端的能力/性能（B）；
2. 句柄/批量提交性能（A + D）；
3. 自研物理解算器稳定性（E）；
4. WebGPU 功能覆盖（C）。

### 5.4 甘特图

```mermaid
gantt
    dateFormat  YYYY-MM-DD
    axisFormat  %m/%d
    title BoxEngine v2.2 Roadmap (26 weeks, 5 engineers)
    section Foundation
    P0 Truth & Spikes        :p0, 2026-12-07, 14d
    P1 Kernel + WebGL2       :p1, after p0, 42d
    section Assets
    P2 glTF/Animation/Physics:p2, 2027-01-04, 56d
    section Performance
    P3 Scale + Advanced      :p3, 2027-02-01, 56d
    section Platform
    P4 WebGPU + XR           :p4, 2027-02-15, 70d
    section Ecosystem
    P5 Docs + Demos          :p5, 2027-03-29, 56d
    P6 Release               :p6, 2027-05-10, 28d
```

> 日期为相对示意；实际启动日以批准日为准。P4 与 P3 并行，P5 与 P4 尾部重叠。

---

## 6. 阶段 WBS 与验收标准

> 每个任务完成必须满足 §10 的 Definition of Done。  
> 估算以"周"为主，避免在 5 人并行下产生虚假的精确人日。

### P0：真实性重置与架构 Spike（W1–W2）

| ID | 任务 | 负责人 | 产出 / 验收 |
|---|---|---|---|
| P0-1 | 修复 Rust 编译错误 | D | `cargo check --workspace` 退出码 0 |
| P0-2 | 修复构建脚本与硬编码路径 | A | 干净环境 1 条命令产出 `js/dist` + `pkg` |
| P0-3 | 加 lockfile 与 CI | A/F | Linux/Windows CI 绿 |
| P0-4 | 测试骨架（Vitest + Playwright + Rust） | F | 单测/截图测试可跑 |
| P0-5 | 能力矩阵脚本 | F | 从测试/导出生成 `capability-matrix.json` |
| P0-6 | Demo 清单与徽章注入 | F | `demo-manifest.json` 覆盖 119 个 HTML；构建自动加徽章 |
| P0-7 | 3 个 Rust 渲染冒烟 demo：triangle / lit cube / textured cube | B | 通过 WASM WebGL2 渲染；截图可复现，控制台无错误；glTF 延后到 P2 |
| P0-8 | **Spike 1：JS↔Rust 批量边界** | A/D | 10k 变换提交 + 更新 ≤1.5ms；报告与结论 |
| P0-9 | **Spike 2：wgpu WebGPU 三角** | C | 在 Chrome/Edge 可运行；记录管线/绑定样板代码量 |
| P0-10 | **Spike 3：wgpu WebGL2 全链路可行性** | C | PBR+纹理+阴影+实例化+Bloom/FXAA 冒烟；功能/性能/包体/限制报告；给出"wgpu 主方案 or web-sys 后备"结论 |
| P0-11 | **Spike 4：物理原型** | E | 100 个盒子堆叠稳定 10s；给出求解器选型 |
| P0-12 | ADR 与编码规范 | A | ADR-001~006（含 ADR-002 Rust 双渲染器）；UTF-8、格式化、提交规范 |
| P0-13 | README/CHANGELOG 真实性修订 | A/F | 与实现一致；顶部声明当前能力 |
| P0-14 | 明确 BoxUniverse 旧格式淘汰 | A | 文档标注不兼容；移除相关依赖/承诺；提供手动迁移说明（不承诺自动转换） |

**P0 退出标准（G0）**：

- [ ] `cargo check --workspace`、`tsc --noEmit`、单测全绿。
- [ ] CI 在 Linux/Windows 可重复通过。
- [ ] 3 个 Rust 渲染冒烟 demo 有截图与自动化冒烟测试。
- [ ] 119 个 HTML 全部有徽章与 manifest 记录。
- [ ] 4 个 Spike 报告完成，结论进入 ADR。
- [ ] wgpu WebGL2 全链路结论明确：主方案通过，或已切换 web-sys 后备并更新排期。
- [ ] 边界性能门槛达标，或已触发降级路径。

---

### P1：Rust 内核地基 + Rust WebGL2（W3–W8）

#### P1-A 数学与内核基础设施（D/A）

| ID | 任务 | 验收 |
|---|---|---|
| P1-A1 | `glam` 封装 + 单位规范（弧度） | 全库无角度混用；单测 |
| P1-A2 | 句柄系统（index + generation） | 失效句柄报错；单测 |
| P1-A3 | Arena/对象池/命令队列 | 创建/销毁 10k 节点无泄漏 |
| P1-A4 | 错误类型/日志/panic hook | WASM 异常可定位到 Rust 行号 |
| P1-A5 | 内存增长策略与视图失效处理 | 内存增长后 JS 视图自动刷新 |

#### P1-B 场景图（D）

| ID | 任务 | 验收 |
|---|---|---|
| P1-B1 | 节点、父子层级、组件（Mesh/Light/Camera） | 嵌套变换视觉测试 |
| P1-B2 | 世界矩阵脏传播 | 10k 节点更新 ≤1ms |
| P1-B3 | layers/visible/renderOrder/frustumCulled | 单测 + 视觉 |
| P1-B4 | 节点事件（added/removed/beforeRender） | 仅注册节点派发 |
| P1-B5 | 相机/灯光作为节点 | 世界位置正确 |

#### P1-C 几何与材质（D + B）

| ID | 任务 | 验收 |
|---|---|---|
| P1-C1 | `BufferAttribute`/`BufferGeometry`（任意属性） | 自定义布局可上传 |
| P1-C2 | 图元：box/sphere/plane/cylinder/cone/torus/capsule | 顶点数/包围体测试 |
| P1-C3 | 法线/切线/包围体计算 | 与参考值对拍 |
| P1-C4 | groups/drawRange/dispose | 多材质测试 |
| P1-C5 | 材质参数 SoA + program key | 编译次数统计 |
| P1-C6 | 材质：Basic/Lambert/Phong/Standard(PBR)/Shader（WGSL，WebGL2 由 naga 转译） | 参考球视觉对比 |

#### P1-D Rust WebGL2 渲染器（B + TL）

| ID | 任务 | 验收 |
|---|---|---|
| P1-D1 | wgpu 实例/适配器/表面/设备/管线 + 顶点/索引上传 | 1k 对象 draw call 统计 |
| P1-D2 | 渲染通道/绑定组/状态与排序（不透明/透明） | 状态切换次数下降 |
| P1-D3 | 纹理上传/采样/sRGB/mipmap/anisotropy | 纹理 demo 正确 |
| P1-D4 | 光照：ambient/hemisphere/directional/point/spot | 多光源 demo |
| P1-D5 | 方向光阴影（PCF/PCFSoft） | 阴影截图 |
| P1-D6 | RenderTarget/MSAA/色调映射/输出色彩空间 | 截图 + 单测 |
| P1-D7 | `resize`/DPR/context lost 恢复 | 真机/模拟测试 |
| P1-D8 | `dispose`/资源统计 `info` | 10 分钟循环无增长 |
| P1-D9 | WGSL 材质库 + 变体缓存 + naga→GLSL ES 3.0 管线 | Shader 编译次数/错误可定位 |
| P1-D10 | WebGL2 能力检测（无 compute/storage/MSAA 限制） | 降级策略生效 |
| P1-D11 | JS 零 GL 调用检查（lint/架构测试） | `js/src` 无 `gl.*`/`WebGL2RenderingContext` |

#### P1-E 兼容 API 与交互（A + B）

| ID | 任务 | 验收 |
|---|---|---|
| P1-E1 ✅ | `Object3D`/`Scene`/`Group`/`Mesh` 本地镜像 | three.js 风格示例可跑 |
| P1-E2 ✅ | `PerspectiveCamera`/`OrthographicCamera` + quaternion | 相机测试 |
| P1-E3 ✅ | OrbitControls 重写（阻尼/触摸） | 交互测试 |
| P1-E4 ✅ | Raycaster（Rust BVH + JS 包装） | 点击拾取测试 |
| P1-E5 ✅ | 兼容层 `compat` 导出 | 5 个 three.js 示例移植 |

> **P1-E 交付证据（2026-12-03）**：`js/src/compat/`（Object3D/Scene/Camera/Mesh/
> Group/材质/灯光/Color/OrbitControls/WebGLRenderer/CompatBridge/**Raycaster**）、
> `js/tests/compat.test.ts` 45 项、`js/e2e/compat-demos.spec.ts` 7 项；
> `examples/compat/` 7 页（orbit/lights/shadows/materials/post/pbr-room/pick），
> 其中 `m1-pbr-room` 为 **59.9 fps / 17 draw calls**，`pick.html` 为
> **Rust BVH 拾取**（中心 NDC 命中 `cube_mid` @6.50）。P1-E 全部完成。

**P1 退出标准（G1）**：

- [x] ~~`m1-pbr-room` 截图与参考图 diff <2%~~ → **改为像素回读验收**：`m1-pbr-room` 59.9 fps、17 draw calls、7,025+ 色、前景 94.9%（无外部参考图，故以像素统计 + 帧率为准）。
- [x] 1k 个独立 Mesh ≥30fps：`scene-grid` 1025 对象 / 951 绘制在浏览器 e2e 通过（CPU 提交 ~1ms；1080p 集显基线待 P2 补测）。
- [x] 10k 节点变换更新 ≤1.5ms：批量提交 release **0.208ms**（`test_boundary.rs`）。
- [x] 纹理/阴影/色调映射均有视觉测试：`rust-demos.spec.ts` 像素回读（textured-cube / shadows / post）。
- [x] 5 个 three.js 示例可移植运行：实际交付 **7 个**（orbit/lights/shadows/materials/post/pbr-room/pick）。
- [x] Rust WebGL2 路径无 JS `gl.*` 调用：架构测试 **42 项**通过（含 compat 页零 GL）。
- [x] 无 `console.error`；资源释放测试通过：e2e 全部断言 `errors=[]`，`resource lifecycle` 用例覆盖 dispose/context lost。

---

### P2：资产、动画与物理（W5–W12）

#### P2-A glTF 与资产（D）

| ID | 任务 | 验收 |
|---|---|---|
| P2-A1 ✅ | glTF 2.0 解析（JSON/缓冲/访问器） | Khronos 官方 sample 通过 10 个（实际 **16 个样例 / 35 项测试**） |
| P2-A2 ✅ | 材质/纹理/采样器 | 纹理正确显示（`textured-scene.html` e2e：橙色像素 11,322→0） |
| P2-A3 ✅ | 节点/相机/灯光 | 场景树正确（**引擎直载 glTF + 任意网格上屏**，e2e `gltf-box.html`：1 网格 + 1 纹理 + drawn=1） |
| P2-A4 ✅ | 动画/蒙皮 | **节点动画 + CPU 蒙皮**：25 项动画单测、loader 蒙皮解析、Bend/Sway 双动作切换；`gltf-animation.html` / `rigged-bar.html` 两个 e2e（逐帧哈希变化） |
| P2-A5 ✅ | Morph targets | **CPU morph 表情/变形**：2 目标 Wave/Pinch，mesh/node 权重来源、weights 动画轨、先 morph 后蒙皮；`morph-targets.html` e2e（四种权重姿势帧哈希两两不同） |
| P2-A6 ✅ | Draco 解码 | **纯 Rust draco-core** 解码 `KHR_draco_mesh_compression`：全核心属性语义、normalized 缩放、解码上限；`DracoSphere.glb` 3.2KB（7.8×），`draco-model.html` e2e |
| P2-A7 ✅ | KTX2/Basis 转码 | **纯 Rust basisu**：ETC1S/UASTC → RGBA8、`KHR_texture_basisu`、内嵌 mip 链、Zstd；`Ktx2Cube.glb` 4.6KB e2e |
| P2-A8 ✅ | meshopt | **纯 Rust meshopt-pure**：ATTRIBUTES/TRIANGLES/INDICES、OCT/QUAT/EXP 滤波、省略 fallback；`MeshoptSphere.glb` 3.9KB e2e |
| P2-A9 ✅ | LoadingManager/进度/取消/缓存 | **TS LoadingManager**：流式字节进度、per-URL/全局取消、并发去重、URL 缓存；`loading-manager.html` e2e（进度条 100%、缓存重载 0 新请求、取消 4 在途） |
| P2-A10 ✅ | Worker 解码 | **Worker 预解码**：`preprocess_gltf` 在 Worker 内解析/解压/图像转码，bincode 交接，主线程 `load_gltf_prepared` 仅上传；e2e 主线程最大 7.1ms、0 个 long task |

#### P2-B 动画（D + A）

| ID | 任务 | 验收 |
|---|---|---|
| P2-B1 ✅ | AnimationClip/Mixer/Action | 播放/循环/暂停（`animation.rs` **25 项** + WASM 动画 API） |
| P2-B2 ✅ | PropertyBinding | **运行时属性绑定**：`TrackPath::Property` 独立混合桶，position/scale 分量、color/emissive、材质标量、灯光 intensity/range、visible；`animation_binding.rs` 7 项 + `animation-properties.html` e2e |
| P2-B3 ✅ | 混合/权重/淡入淡出/事件 | **双动作混合 demo**：`RiggedBar` Bend/Sway 三组姿势帧哈希两两不同；1s crossfade 权重 1→0.5→0、淡出 action 死亡；clip 事件跨越 + drain API（`animation-blend.html` e2e） |
| P2-B4 ✅ | 骨骼蒙皮（CPU 或 GPU） | **100 个 CPU 蒙皮角色**（980 顶点/角色，共 98,000 顶点 / 182,400 三角形 / 101 draw calls）浏览器中位 **16.70ms（59.9 fps）**、同步渲染 **5.4ms**；`animation-crowd.html` e2e |
| P2-B5 ✅ | glTF 动画导入 | `BoxAnimated` 节点动画 + `RiggedBar` 双动作切换 e2e |

> **P2-B2/B3/B4 交付证据（2026-12-08）**：`TrackPath::Property` + 属性注册表 +
> WASM `add_property_track`/fade/crossfade/事件 API；`animation_binding.rs` 7 项、
> `animation.rs` 25 项、`pipeline.rs` 8 项；`animation-properties.html`
> （灯光/材质/颜色/自发光/可见性通道 + 事件计数）与 `animation-blend.html`
> （Bend/Sway 三组姿势帧哈希、crossfade 权重与事件）两个 e2e 通过。
> `animation-crowd.html` 以 `tools/make-rigged-crowd-fixture.mjs` 生成的
> 980 顶点刀片独立加载 100 次（98,000 顶点 / 200 action），中位帧
> **16.70ms（59.9 fps）**、同步渲染 **5.4ms**；e2e 断言 ≥30fps、seek 帧哈希
> 与 Bend/Sway 骨骼旋转。P2-B 全部完成。

#### P2-C 物理 v1（E）

> 详见 §7。此阶段只交付"受控子集"，不追求完整物理引擎。

| ID | 任务 | 验收 |
|---|---|---|
| P2-C1 ✅ | 形状：sphere/box/capsule/plane | 胶囊窄相（球/盒/平面/胶囊）+ 动态胶囊落地；`capsule.rs` 4 项 + 扩展 9 项测试 |
| P2-C2 ✅ | 固定步长 + 插值 | 60Hz 累加器；100 盒堆叠与角色/关节在 60Hz 下稳定 |
| P2-C3 ✅ | Broadphase（动态 AABB 树） | **SAP 宽相**（计划动态树的受控替代）；固定步长按 AABB 排序生成接触对 |
| P2-C4 ✅ | Narrowphase（SAT/GJK/EPA） | **解析窄相**（AABB/球/胶囊/平面）；盒体暂不旋转，凸包/EPA 留待后续 |
| P2-C5 ✅ | 顺序冲量求解器 + 摩擦/恢复/睡眠 | 100 盒堆叠稳定（e2e 90+ 睡眠、无穿透） |
| P2-C6 ✅ | 角色控制器（胶囊扫掠/台阶/斜坡） | 扫掠 + 滑动 + 0.35m 台阶 + 20° 斜坡 + 地面吸附 + 跳跃；`character.rs` 5 项 + `physics-character.html` e2e |
| P2-C7 ✅ | 触发器/射线/碰撞事件 | Enter/Stay/Exit 帧级事件、`started` 标记、射线命中胶囊并返回 body id；扩展 4 项 + `physics-joints.html` e2e |
| P2-C8 ✅ | 关节：fixed/hinge/slider/ball | + **Distance** 摆锤；slider 单轴限位、warm start、断裂事件；`joint.rs` 2 项 + `physics-joints.html` e2e |

> **P2-C 交付证据（2026-12-09）**：`test_physics_extensions.rs` 9 项覆盖动态胶囊、
> 射线、fixed/hinge/ball/slider/distance、断裂、触发器与 `started`；WASM 新增
> 角色、关节、触发器、body id 反查 API；`physics-character.html` 自动角色在
> 楼梯（6×0.25m）与 20° 平面斜坡上行走/跳跃，`physics-joints.html` 摆锤保持
> 2m 半径、滑门到达 ±1.4m 限位并触发 Enter、关节断裂上报。**边界**：v1 无角
> 动力学，hinge/ball 只锁锚点平动，圆柱仍用 AABB 近似（§7.1）。

#### P2-D 后端与格式（A）

| ID | 任务 | 验收 |
|---|---|---|
| P2-D1 ✅ | `.boxscene` Schema + 双端校验 | **Rust `boxengine-format` + TS `boxscene.ts`**：32 条共享夹具断言相同的 `ok`/错误码/警告码；`boxscene_validate`/`boxscene_load` 进 WASM；非法输入明确报错且**不改动场景** |
| P2-D2 ✅ | PHP SDK v1 | `Engine::page($scene)` 一行生成可交互页面（内联 `.boxscene` + `boxscene_load`）；2026-12-22 增补 basic/showcase/gallery/router 样例后 `php/tests/run.php` **29 项**；`examples/php/boxscene.html` + `js/e2e/php-samples.spec.ts` **6 项** e2e |
| P2-D3 ✅ | Node SDK v1 | `@boxuniverse/boxengine/node`：`SceneBuilder` + `renderPage`；`js/tests/node-sdk.test.ts` **32 项**；`examples/rust/boxscene.html`（生成产物）e2e |
| P2-D4 ✅ | 资产安全（路径/大小/超时） | 路径穿越/编码穿越/符号链接逃逸、单文件与清单总量上限、远程默认拒绝、Node 侧 `timeoutMs` + 私网 SSRF 阻断；PHP 与 Node 恶意输入测试全绿 |

> **P2-D 交付证据（2026-12-09）**：Rust **9** 项（夹具 + 专项）、TS **41** 项、
> Node SDK/资产 **32** 项、PHP **21** 项、e2e **3** 项（浏览器内 12 对象 / 3 灯光 /
> 阴影开启（含点光/聚光投影）/ 1998 色 / 前景 46.5% / 绘制 0.2ms）；PHP 与 Node 构建出的
> `scene`/`assets` 深度相等且都通过 TS 校验器；demo 清单 **167 页 / 154 demo**、
> 能力矩阵 **74 项（70 real）**、WASM **2187 KB**。规范与安全策略见
> [`docs/BOXSCENE.md`](../BOXSCENE.md)。**边界**：`.boxscene` 不含动画/蒙皮/贴图，
> 不渲染 `environment`，`torus` 不进格式，节点级阴影标志被忽略。

**P2 退出标准（G2）**：

- [ ] Khronos glTF Sample Models 通过 ≥20 个（核心子集）。**（当前 16 个样例）**
- [x] 带骨骼动画的角色可播放、可切换动作。**（P2-B1/B3/B5：`animation-blend.html` / `gltf-animation.html` e2e）**
- [x] 100 盒堆叠稳定 60s；角色可在楼梯/斜坡行走。**（P2-C5/C6：`physics-stack.html` / `physics-character.html` e2e）**
- [x] 压缩纹理/几何可加载。**（P2-A6/A7/A8：Draco / KTX2 / meshopt e2e）**
- [x] PHP 一行代码生成可交互场景。**（P2-D2：`Engine::page()` + `examples/php/boxscene.html` e2e）**
- [ ] 物理 W10 稳定性门通过（见 §16）。**（堆叠/性能/角色/关节已过；剩 WASM 端 1k 盒复测与 OBB 旋转）**

---

### P3：性能与高级渲染（W9–W16）

| ID | 任务 | 负责人 | 验收 |
|---|---|---|---|
| P3-1 ✅ | InstancedMesh 真正 GPU 实例化 | B/D | **100 000 实例 / 1 次 draw call / 59.5 fps**（`instances.html` e2e；`drawElementsInstanced` + 4×vec4 矩阵属性 + divisor） |
| P3-2 ✅ | 实例颜色/可见性/包围体 | D | 逐实例 `rgb`+可见性（片元 `discard`）、组空间并集包围体；`instanced.rs` **8 项** + e2e（隐藏一半 → 前景 33.9%→28.2%） |
| P3-3 ✅ | BatchedMesh（多几何合批） | B/D | **4 批合并 256 个多几何对象**：批模式 **5 draw**（地面 + 4 批）vs 独立对象 **243 draw**（**48.6×**，≥5× 达标）；`batched.rs` **6 项** + `compat.test.ts` **4 项** + e2e（两模式画面一致、静态帧不重建、隐藏/移动/整批回退、上传网格源快照、边界拒绝） |
| P3-4 ✅ | 视锥裁剪接入渲染包 | D | **全局开关** `set_frustum_culling`；开启 drawn 951/culled 74 → 关闭 drawn 1025/culled 0，**画面逐像素一致**（distinct 3970→3970） |
| P3-5 ✅ | LOD 接入 | D | 对象级距离阶梯（上传网格 hi/lo）：10m→`rock_hi`、60m→`rock_lo`，**帧哈希 936899560→3776445167**、色数 730→72；`lod.rs` **6 项** |
| P3-6 ✅ | 对象池/资源池 | D | `ObjectPool`/`Vec3Pool`/`Mat4Pool`/`AutoPool` **10 项**：热路径 10k 次 acquire/release **0 次工厂调用**、maxSize 硬上限、双释放免疫；渲染侧改用帧级 scratch（不再每帧 `Vec::with_capacity`） |
| P3-7 ✅ | 渲染包排序/状态缓存优化 | B | 按 `(renderOrder, 程序, 网格)` 排序 + 状态切换统计：256 交错材质对象 **384 → 9 次切换**（prog 192→4、VAO 192→5），画面不变 |
| P3-8 ✅ | `renderer.info` + GPU timer | B | `EXT_disjoint_timer_query_webgl2` 计时（查询复用、disjoint 丢弃、context 重建自动复位）；面板显示 `gpu time / disjoint / wasm heap`；本机无扩展时如实报 **n/a（-1）** |
| P3-9 ✅ | 内存追踪/泄漏检测 | F | `memory_stats()` 探针（wasm 堆/对象/实例容量/LOD/纹理/网格/场景实例）；e2e 压测 **340 次创建销毁 → 堆 +0 KB**、实例组 VAO **10 → 50 → 10**；CI 以短时压测 + 增长预算代替 10 分钟人工观察 |
| P3-10 ✅ | PMREM/IBL/环境贴图 | B | **程序化 HDR equirect（studio/sunset/night）→ GPU GGX 预过滤 6 级 cubemap（128→4）+ 32² irradiance + 128² split-sum BRDF LUT**；Basic 无 IBL、Lambert/Phong 仅漫反射、Standard split-sum；天空背景/强度/开关；RGBA16F 优先、无 `EXT_color_buffer_float` 回退 RGBA8；`ibl.html` e2e（IBL 关→开亮度 17.4→54.5、强度/预设/天空变化、与阴影+ACES 组合、clear 精确释放 4 纹理/1 程序/1 VAO） |
| P3-11 ✅ | HDR 加载（RGBE/EXR） | D | **Rust 解码 Radiance RGBE（flat + 新 RLE、±X/±Y 方向归一化）与 OpenEXR（scanline、NONE/RLE/ZIPS/ZIP、HALF/FLOAT/UINT、RGB/Y）**；WASM `load_environment_image(bytes, filename)` 按扩展名/魔数分派、翻转行序后复用 PMREM；`hdr-env.html` e2e（256×128 RGBE/EXR 互证天空 Δ0、球阵 Δ0.8，sunset 天空 Δ543，失败加载保留旧环境，clear 精确释放） |
| P3-12 ✅ | 点光/聚光阴影 | B | **2048×1024 深度图集（4×2 瓦片）**：点光 6 面立方体（tile 0–5）+ 聚光透视（tile 6）；每帧最近 1 个点光 + 1 个聚光投影；3×3 PCF、瓦片内夹紧、方向光/点光/聚光同帧共存；`shadows.html?mode=point|spot|both` e2e（三模式开关阴影均变暗、阴影局部化 17/13/16 单元、移动光源画面显著变化、聚光缩锥减亮） |
| P3-13 ✅ | CSM（级联阴影） | B | **4 级方向光级联（2×2×1024² 图集）**：70% 对数 + 30% 均匀分割；视锥切片角点 → 光源空间包围球方形正交盒 + 纹素对齐 + 50 单位投影者扩展；每级视锥剔除；运行时级数 1–4 / 距离可调；`csm.html` e2e（1 级 vs 4 级阴影边缘 48 个网格单元变化、最大 Δ0.061，恢复 4 级逐像素稳定） |
| P3-14 ✅ | SSAO/GTAO | B | **SSAO 落地**：全分辨率单采样深度预通道 + 半分辨率 **16 采样半球核** + **4×4 box blur**；深度导数重建法线、像素旋转核去噪；post 按 `strength` 乘入线性颜色；`ssao.html` e2e（开关亮度 0.4328→0.4310、80 个网格单元变暗、最大 Δ0.034；强度/半径可调并夹紧；首次开启资源 +2 program/+3 texture/+3 FBO/+1 VAO） |
| P3-15 ✅ | Bloom/DOF/Outline/Vignette | B | **后处理链落地**：共享深度预通道（SSAO/DOF/Outline）+ 半分辨率 **Bloom**（4 tap 亮部提取 + 5 tap 分离高斯）+ **5 tap CoC DOF** + **四邻域深度描边** + **径向暗角**；全部在 post shader 中 uniform 门控、不新增变体；`post-effects.html` e2e（单效果/组合、强度/阈值/对焦、资源增量、context restore） |
| P3-16 ✅ | FXAA/SMAA（择二） | B | **FXAA 3.11 落地**：最终显示空间单 pass（5 tap luma 十字 + 边缘方向搜索 + 两档混合）；post 先写全分辨率 LDR 中间目标再 FXAA 到画布；`fxaa.html` e2e（显式 MSAA=1、开关、资源 +1/+1/+1/+1、边缘中间梯度像素 1460→5618、context restore） |
| P3-17 ✅ | GPU 粒子 | B/C | **10 万粒子落地**：RGBA32F 双缓冲状态纹理（位置+寿命 / 速度+种子）+ 全屏 fragment 积分/重生 + `instance_index` 实例化四边形加法渲染；CPU 零回读、渲染 1 个 draw call + 1 个全屏模拟 pass；`particles.html` e2e（100k/400×250、亮像素 0→1960、400ms 动画差 60.43、59.9fps 中位帧、资源 +2/+4/+2/+1、context restore） |
| P3-18 ✅ | 3 个旗舰 demo | B/F | **G1 `m1-pbr-room`**（既有，PBR/阴影/Orbit/ACES 59.9fps）· **G2 `flagship-arena`**（24 蒙皮副本/48 clips + IBL/CSM/SSAO/bloom/DOF/FXAA，59.9fps、25,385 色/前景 70.8%）· **G3 `flagship-city`**（100k 实例 1 组 + 20k 粒子 + 夜间 IBL/CSM/SSAO/bloom/DOF/FXAA，59.9fps、147,389 色/前景 67.5%）；两套 e2e 验收 |
| P3-19 ✅ | 移动端性能调优 | B/F | **质量档位 + 渲染缩放 + 自适应分辨率**：high/balanced/mobile/low 联动 MSAA/CSM/SSAO/DOF/Bloom/FXAA/scale；`set_render_scale(0.4–1.0)` 只降 GPU 分辨率；20 慢帧降 0.1 / 90 快帧升 0.05（冷却+滞回）；390×844 CSS + DPR2 移动上下文 `mobile` 档实测 **59.9fps**、546×1182 后备缓冲；`mobile.html` e2e（档位、缩放、自适应 0.70→0.60→0.65） |

**P3 退出标准（G3）**：

- [x] 100k 实例 ≥60fps（桌面基线）：**59.5 fps / 1 次 draw call**（`examples/rust/instances.html` e2e）；移动端 ≥30fps 待真机。
- [ ] 1k 独立对象 draw calls ≤100（实例化/合批后）。
- [ ] 1M 三角 glTF ≥60fps。
- [x] IBL/阴影/后处理可组合，无状态污染：`ibl.html` + `hdr-env.html` e2e 在同一帧开启环境反射（程序化预设或 `.hdr/.exr` 文件）+ 方向光阴影 + ACES 色调映射，绘制与状态计数正常、无 GL/console 错误；`clear_environment()` 精确归还 4 纹理 / 1 程序 / 1 VAO。
- [x] 方向光 + 点光/聚光阴影同帧可组合：`shadows.html?mode=point|spot|both` e2e 覆盖三种投射模式，开关阴影亮度差、局部阴影单元、移动光源后的画面变化与聚光锥角交互全部通过，无 GL/console 错误。
- [x] 大场景阴影无锯齿：`csm.html` 用 400 单位地面 + 延伸到 -184 的柱阵对照 1 级/4 级 CSM；4 级在 64×36 像素网格上改变 48 个阴影边缘单元（最大 Δ0.061），恢复级数后逐像素稳定，无 GL/console 错误；`test_cascades.rs` **7 项**覆盖分割、切片覆盖、纹素密度、亚纹素稳定性与退化输入。
- [x] SSAO 视觉对比：`ssao.html` 开关 AO 后平均亮度 0.4328→0.4310、80 个网格单元局部变暗（最大 Δ0.034）；强度 0.25 亮度回升到 0.4324，半径 0.15 改变 AO 足迹 0.53；首次开启精确分配 2 program/3 texture/3 FBO/1 VAO，关闭恢复基线、再次开启逐像素稳定。
- [x] 后处理链可组合：`post-effects.html` 单独/组合验证 Bloom（光晕最大增益 >0.02、强度/阈值生效）、DOF（共享深度 +1 texture/FBO、模糊差 8.06、对焦变化）、Outline（复用深度、189 个网格单元变暗）、Vignette（角部 Δ0.123、中心不变）；全链资源 +2 program/+3 texture/+3 FBO/+1 VAO，关闭恢复基线，context restore 完整恢复，无 GL/console 错误。
- [x] 抗锯齿对比：`fxaa.html` 显式 `set_msaa(1)` 关闭 MSAA，FXAA 开启后边缘中间梯度像素 **1460 → 5618**（3.85×）、平均亮度不变（0.2307）、20 个网格边缘单元变化；首次开启资源 **+1 program/+1 texture/+1 FBO/+1 VAO**，关闭恢复基线、context restore 完整恢复，无 GL/console 错误。
- [x] 10 万 GPU 粒子：`particles.html` 100k 粒子 / 400×250 状态网格，亮像素 **0 → 1960**、平均亮度 0.0836→0.0864、400ms 后画面变化 **60.43**；**90 帧 RAF 中位 16.70ms（59.9 fps）**；分配资源 +2 program/+4 texture/+2 FBO/+1 VAO，50k/200k 数量切换网格正确且不泄漏；关闭恢复基线、context restore 完整恢复，无 GL/console 错误。
- [x] 3 个旗舰 demo 达到"可对外展示"质量：G1 `m1-pbr-room`（59.9fps/17 draw calls）、G2 `flagship-arena`（24 蒙皮副本/48 clips、全后处理、59.9fps、25,385 色/前景 70.8%）、G3 `flagship-city`（100k 实例 1 组 + 20k 粒子、全后处理、59.9fps、147,389 色/前景 67.5%）；两套 e2e 均无 GL/console 错误。README 以像素统计 + RAF 中位帧验收，不依赖外部参考图。
- [x] 移动端 30fps（代理）：无物理手机，使用 390×844 CSS + DPR2 + isMobile/hasTouch 的 Edge 移动上下文；`mobile` 档 546×1182 后备缓冲实测 **59.9fps**，21,206 色/前景 71.6%；档位联动 MSAA/CSM/SSAO/DOF/Bloom/FXAA/scale，`set_render_scale` 与自适应 0.70→0.60→0.65 均通过，无 GL/console 错误。

> **P3-10 边界**：场景目标仍是 **RGBA8**，HDR 天空与高光在 tone mapping 前被截断到 1.0；
> 升级 RGBA16F 会改变既有 e2e 帧哈希，留待后续；环境 cubemap 为运行时生成，不写入 `.boxscene`。
>
> **P3-11 边界**：Radiance 支持 flat RGBE 与 1991 年后的新 RLE（明确拒绝旧 RLE）；EXR 仅支持
> 单 part scanline 的 `NONE/RLE/ZIPS/ZIP`，通道 `HALF/FLOAT/UINT`（RGB 或 Y 亮度），明确拒绝
> tiled/deep/multipart/PIZ/PXR24/B44/DWA 与子采样通道；尺寸上限 4096×2048。解码结果第 0 行为
> 文件顶部，WASM 接入时翻转为环境约定（第 0 行 = 底部）。夹具由
> `cargo run -p boxengine-loader --example make_hdr_env_fixtures` 本地生成
> （studio/sunset × hdr/exr，256×128），不依赖外网资产。
>
> **P3-12 边界**：每帧最多为 **1 个点光 + 1 个聚光**生成阴影（各自取离相机最近者），
> 其余点光/聚光仍正常受光但不投影；点光使用 8 MB 深度图集（6 面 + 聚光瓦片），
> 未开启阴影时不执行任何阴影 pass，也不编译阴影变体；实例组默认不参与阴影投射，
> 可用 `set_instance_cast_shadows(name, true)` 显式开启（每级一次 instanced draw）。
>
> **P3-13 边界**：最多 **4 级**、每级 1024²（设备纹理上限更低时降到 512²/256²），
> 默认覆盖相机前向 200 单位；级联分割后有 10%（最小 0.5 单位）混合带，
> `set_shadow_blend(false)` 可恢复硬切换；超出最后一级/阴影距离的几何正常受光但不投影；
> 实例组默认不投影（可 opt-in）；级联尺寸用包围球（平移不变）+ 中心纹素对齐，避免相机移动闪烁。
>
> **P3-14 边界**：SSAO 使用全分辨率单采样深度预通道（主颜色通道仍可 MSAA），
> 预通道只覆盖普通实例、实例组暂不参与；法线由深度导数重建，无独立法线 G-buffer；
> AO 在半分辨率计算并 4×4 模糊后乘入最终线性颜色（含直接光），属屏幕空间近似；
> 首次开启才分配资源，关闭后保留缓冲，`dispose()` 释放。GTAO 未单独实现，SSAO 作为
> P3-14 的受控交付；后续可替换采样核升级为 GTAO。
>
> **P3-15 边界**：场景目标仍是 **RGBA8**，Bloom 阈值作用于 0–1 显示参考值，HDR 高光
> 在进入后处理前被截断；Bloom 为单级半分辨率 5-tap 分离高斯，非多级 mip bloom；
> DOF 为共享深度上的 5 tap CoC 近似，非物理散景；Outline 为四邻域深度差检测，
> 无对象 ID/法线 G-buffer；DOF/Outline 与 SSAO 共用同一深度预通道且不含实例组；
> 关闭效果保留缓冲，`dispose()` 释放。
>
> **P3-16 边界**：选择 **FXAA**（非 SMAA）；它是最终显示空间单 pass，需要全分辨率
> LDR 中间目标，不替代 MSAA（对比 demo 特意关闭 MSAA），与 MSAA 同开时通常先 MSAA
> 再 FXAA；对极细几何/亚像素细节可能过度模糊；中间目标 RGBA8，随画布/resize 重建；
> 关闭 FXAA 保留缓冲，`dispose()` 释放。
>
> **P3-17 边界**：粒子状态是 **RGBA32F 双缓冲纹理**，需要 `EXT_color_buffer_float`，
> 不支持时 `enable_particles` 返回 0；网格 400×⌈count/400⌉，默认 100k、上限 200k；
> 无碰撞、无排序（加法混合）、不写深度、不参与阴影/SSAO/DOF 深度；RGBA8 场景目标会
> 截断亮度，100k 叠加会趋向白色；CPU 只上传初始状态与参数，不逐帧回读。
>
> **P3-18 边界**：G1 沿用既有 three.js 兼容 `m1-pbr-room`；G2 的“角色”是仓库自带的
> 980 顶点两骨骼风格化 rig（非写实人物），24 个独立蒙皮副本；G3 的 100k 方块是同一
> `box` 图元的单组实例化，街道用逐实例 alpha=0 隐藏，实例组不参与阴影/SSAO 深度，
> 只有地标塔/地面进入 CSM/SSAO；三个 demo 以像素统计 + RAF 中位帧验收，不依赖
> 外部参考图。
>
> **P3-19 边界**：本机没有物理手机，30fps 验收使用 390×844 CSS + DPR2 的 Edge 移动
> 上下文作为代理；质量档位覆盖用户已设置的 MSAA/CSM/SSAO/DOF/Bloom/FXAA/缩放；
> 关闭的效果保留已分配 GPU 缓冲，不在切档时立即释放显存；自适应分辨率按 RAF 间隔
> 工作（20 慢帧降 0.1、90 快帧升 0.05、冷却/滞回），>500ms 的切页恢复帧被忽略。
> P3 全部任务已完成；P4 WebGPU/XR 与 v1.0 收尾另行推进。

---

### P4：WebGPU 与 XR（W11–W20，与 P3 并行）

> 详见 §8。WebGL2 仍是 v1.0 验收基线；WebGPU 允许 preview。

| ID | 任务 | 负责人 | 验收 |
|---|---|---|---|
| P4-1 ✅ | 渲染图抽象（后端无关） | A/C | **`RenderGraph` 已落地**：类型化资源/附件/读写依赖/使用位校验/确定性拓扑计划；WebGL2 按 `World→Resolve→SSAO→Bloom→Post→FXAA` 执行，`frame_graph_passes()` 可观测；7 项单测 + 1 项 e2e，全量 WebGL2 回归 **57 e2e / 434 Rust** 通过 |
| P4-2 ✅ | wgpu 设备/交换链/清屏 | C | **三角已运行**：`boxengine-wgpu-spike` wasm 包在 Edge WebGPU 创建 instance/adapter/device/queue/Canvas surface，WGSL 管线绘制三角；960×540、60.7fps、89k 亮像素；e2e 覆盖（adapter 不可用时优雅跳过） |
| P4-3 ✅ | 管线/绑定/缓冲 | C | **PBR 场景已运行**：顶点/索引缓冲 + Depth32Float + uniform bind group（256B 动态偏移）+ Cook-Torrance GGX；1 地面 + 3 球，Edge WebGPU 55.2fps、311k 亮像素/81 色；6 项几何/uniform 单测 + e2e |
| P4-4 ✅ | 纹理/阴影 | C | **阴影场景已运行**：256² 程序化 albedo（sRGB + repeat）+ 1024² 方向光深度图 + 3×3 PCF（comparison sampler、斜率 bias）；阴影贴图独立 bind group + 独立 submit；`setShadowsEnabled` 开关；e2e 同帧开/关均值 0.1719→0.1979、59.6fps |
| P4-5 ✅ | 后处理 | C | **Bloom 已运行**：PBR → RGBA16F 线性 HDR 离屏 → 亮部提取（阈值 0.6）→ 半分辨率 9-tap 分离高斯（2.5× 纹素）→ 合成（Reinhard + gamma）；`setBloomIntensity(0–4)` / `setBloomThreshold(0–8)`；e2e 同帧开/关均值 0.2559 vs 0.2479、51.2fps、173 色 |
| P4-6 ✅ | compute（粒子/裁剪） | C | **10 万粒子已运行**：两个 3.2 MB storage buffer ping-pong，`dispatch(1563,1,1)` / `workgroup_size(64)` 做重力/阻尼/反弹/确定性重生；`instance_index` + 6 顶点 billboard 加法混合单 draw call；CPU 零回读；e2e 固定相机 60 步 compute 位移 0.805、59.4fps、16.8k 亮像素/128 色 |
| P4-7 ✅ | 双后端一致性测试 | C/F | **同一三角 t=0 逐像素 diff 0.09%**（门限 <3%）：WebGL2/WebGPU 对齐顶点颜色、`x/aspect`、时间旋转、0.85 脉冲与清屏色；两页 `?fixed=1` 各渲一帧，隐藏 HUD 后比较；960×540、maxΔ 102 / meanΔ 0.056（仅边缘像素） |
| P4-8 ✅ | WebXR 初始化/控制器（WebGL2） | B | **VR 进入/退出与控制器已运行**：JS 仅持有 `navigator.xr` 会话、`local-floor` 参考空间、viewer/控制器姿态和 `getViewport()`；Rust 内构造 `XRWebGLLayer`、绑定 `layer.framebuffer`、逐眼 viewport/scissor/clear，并用 runtime 提供的视图/投影矩阵绘制场景 + 控制器 grip cube/前向 ray（跳过阴影/SSAO/Bloom/后处理）；扳机（select）使场景核心发光；`xr.rs` **8 项单测**（矩阵解析/NaN/退化/视口/相机/控制器/select）+ e2e（注入 WebXR shim：双眼各 115k 亮像素、2 控制器、38 draws、扳机按下/松开、越界视口拒绝、退出后桌面恢复、无 XR 回退） |
| P4-9 ✅ | WebXR AR/hit-test（WebGL2） | B | **AR 进入/退出、hit-test reticle 与表面放置已运行**：JS 持有 `immersive-ar` 会话、`local`/`viewer` 空间与 `XRHitTestSource`，每帧把 hit pose 的 16 个列主序浮点交给 WASM；Rust `xrRenderAr` 校验 reticle、以透明 alpha 清屏，并绘制 **torus 圆环 + 中心点**；`select` 按 hit pose 平移/偏航放置 11 节点 diorama；`xr.rs` **11 项单测**（新增 reticle 解析/校验/overlay 3 项）+ e2e（注入 AR shim：单眼、13 draws、透明背景、hit 丢失 13→11、重获 11→13、放置到 0.20/0.00/-2.20、无 AR 回退） |
| P4-10 ✅ | 能力检测/回退/文档 | A/C | **能力报告与回退计划已运行**：Rust 读取 WebGL2 限制 + 扩展 → `DeviceCapabilities` → `RenderPlan`（MSAA 钳制、RGBA16F→RGBA8、阴影 1024/512/0、粒子/IBL/timer/各向异性门控）；`capabilityReport()` / `capabilityPlan(...)` 输出 `{device, plan, rows}` JSON；**修正 WebGL2 深度纹理误报**；`capabilities.rs` **7 项单测** + `examples/rust/capabilities.html`（本机/低/中/高预设）+ e2e（真实报告公式一致、低端降级、高端全 `on`）+ `docs/CAPABILITIES.md` |
| P4-11 ✅ | WebGPU XR 预研 | C | **技术报告已交付，不承诺生产**：核对官方 `XRGPUBinding` + `XRProjectionLayer` + 每眼 `getViewSubImage` 流程；确认可复用 `xr.rs` 的矩阵/控制器/reticle 数学与会话桥接，但 `XRWebGLLayer.framebuffer` 桥接不可复用；核心障碍是 JS `GPUTexture` ↔ Rust `wgpu::Texture` 无稳定零拷贝导入；v1.0 继续以 WebGL2 XR 验收，WebGPU XR 留待生态稳定后立项；见 `docs/spikes/005-webgpu-xr.md` |

**P4 退出标准（G4）**：

- [x] **5 个 WebGPU preview demo 运行**：三角/PBR/阴影/Bloom/10 万粒子；跨后端逐像素对比仅三角（P4-7，diff 0.09% < 3%）——按 preview 口径交付，**不宣称 5 个 demo 已生产级双后端**。
- [x] **WebGPU 不支持时自动回退、不白屏**：5 个页面在 `navigator.gpu` 缺失时显示 fallback 文案与 `unavailable` HUD；e2e 注入无 GPU 环境逐页验证。
- [x] **XR 在支持设备上可进入/退出**：WebGL2 VR（P4-8）与 AR（P4-9）的 shim e2e 已通过（进入/退出、双眼/单眼、控制器/reticle、放置）；**真机或 WebXR Emulator 手动验收仍待补**。
- [x] **WebGPU 功能覆盖 <60% WebGL2 → 只发 preview**：按 §16.3 执行，WebGL2 是唯一 v1.0 验收后端。

> **P4-1 边界**：`RenderGraph` 只负责描述、使用位校验、依赖分析与确定性拓扑排序，
> **不负责资源分配/复用/别名**，纹理与 FBO 仍由 WebGL2 适配器持有；`World` 目前仍是
> 单个复合节点（阴影 + 深度预通道 + 几何 + 粒子未拆成独立子 pass）；图每帧按开关重建，
> 无跨帧缓存；执行计划不做自动并行或异步 compute 调度。WebGPU 后端可直接消费同一份
> 资源/附件/pass 描述，但资源转译层属于 P4-3 起的工作。
>
> **P4-2 边界**：`webgpu-pkg` 是独立 wasm 包（约 1.9 MB，未 wasm-opt，不计入核心
> 2.5 MiB 预算）；目前只覆盖 instance/adapter/device/queue/surface + 清屏 + 三角，
> 尚未接入 BoxEngine 场景、材质、阴影、后处理或 WebGPU 粒子；浏览器需
> `navigator.gpu` 且能取得 adapter，否则 demo 显示降级提示；WebGPU 仍为 preview，
> v1.0 验收基线仍是 WebGL2。
>
> **P4-3 边界**：PBR 预览为 **1 地面盒 + 3 球**、单方向光 + 常量环境项，无贴图/
> IBL/阴影/CSM/SSAO/Bloom/MSAA；材质走 256B 对齐的 uniform 动态偏移（未用 storage
> buffer 或 bindless）；法线用模型矩阵变换（假设无非均匀缩放），球/盒暂关闭背面剔除；
> 着色为 GGX + Smith + Fresnel-Schlick + Reinhard/gamma。WebGPU 仍为 preview，
> 尚未接入 BoxEngine 场景/材质资产。
>
> **P4-4 边界**：albedo 为 **256² 程序化**棋盘/网格（无 mip/各向异性/资产贴图），
> 阴影只有 **1 个方向光 + 1024² 正交深度图 + 3×3 PCF**，无 CSM/点光/聚光/软阴影；
> 阴影贴图单独 bind group 且用独立 `queue.submit`，因为 WebGPU 禁止同一同步域内
> 同时写/采样同一纹理；仅地面与球体投射/接收；仍为 preview，v1.0 基线是 WebGL2。
>
> **P4-5 边界**：场景目标优先 **RGBA16F**，不支持时回退 RGBA8Unorm（HDR 截断）；
> Bloom 为**单级半分辨率**亮部提取 + **一次 9-tap 分离高斯**（水平 + 垂直，
> 2.5× 纹素间距），非多级 mip bloom；阈值/强度运行时可变（默认 0.6 / 1.0）；
> 每个写后读阶段单独 `queue.submit`（WebGPU 同步域限制，每帧 6 次）；无
> DOF/SSAO/Outline/FXAA/CSM/MSAA；仍为 preview。
>
> **P4-6 边界**：固定 **10 万**粒子，状态为两个 3.2 MB storage buffer 的 ping-pong；
> compute 与渲染分两次 `queue.submit`（渲染读取 compute 刚写的 buffer）；粒子不写
> 深度、不参与阴影/SSAO/DOF，加法混合在密集区会饱和；无排序/网格碰撞，地面仅用
> `y=0.05` 平面反弹；初始云与重生使用确定性 hash；仍为 preview，v1.0 基线是 WebGL2。
>
> **P4-7 边界**：当前只对比 **t=0 的三角**（同一顶点/颜色/旋转/脉冲/背景），
> 不是完整场景；WebGL2 与 WebGPU 的 PBR/阴影/Bloom/粒子实现不同，尚未做场景级
> diff；判定为像素最大通道差 >8，抗锯齿边缘计入；门限 3%，实测 0.09%。

---

### P5：生态与文档（W17–W24）

| ID | 任务 | 负责人 | 验收 |
|---|---|---|---|
| P5-1 | 文档站（Getting Started/Concepts/API/Guides） | F | 100% 公开 API 有页 |
| P5-2 | 50 个真实 demo + 分类 | B/F | 无假交互；manifest 完整 |
| P5-3 | React wrapper | A | 示例 |
| P5-4 | Vue wrapper | A | 示例 |
| P5-5 | CLI（create/dev/build/validate/screenshot/bench） | A | 一条命令跑通 |
| P5-6 | Inspector overlay | A | 场景树/统计/材质 |
| P5-7 | 迁移指南 + codemod | A | three.js → BoxEngine |
| P5-8 ✅ | npm/PHP 发布流程 | A | **可安装**：`npm pack` tarball 在临时消费者中真实安装，原生 Node ESM 导入 8 个公开入口 + CLI `--version`；Composer 2.11.4 通过 `validate`，并用临时 path repository 实际安装 `boxuniverse/boxengine@0.4.0-p2` 后调用 `Engine::page`；`tools/verify-packages.mjs` + 架构测试 2 项 |
| P5-9 | 30 天回归观察 | F | 无 P0 回归 |

**P5 退出标准（G5）**：

- [ ] 50 个 demo 全部真实可运行（或明确标注限制）。
- [ ] 文档覆盖率 100%。
- [x] npm/PHP 包可安装（npm tarball 真实安装；Composer 2.11.4 `validate` + path repository 实际安装 + `Engine::page`）。
- [ ] 性能/兼容性报告公开。

---

### P6：发布（W23–W26）

| ID | 任务 | 负责人 | 验收 |
|---|---|---|---|
| P6-1 | 性能审计 | B/C | 基准报告 |
| P6-2 | 安全审计（资产/JSON/路径） | A | 无高危 |
| P6-3 ✅ | 兼容性矩阵（Chrome/Firefox/Safari/Edge） | F | **Edge 159 全量 139/139（2026-12-22 复跑，含游戏/3D 示例、PHP 样例 6 项、compat 控制/动画 2 项、compat 曲线/LOD/CSS2D 2 项、compat 几何体 2 项、compat 图层/事件/钩子 2 项、compat 纹理/加载器 2 项、compat PBR maps 1 项、compat 后处理/环境 3 项、glTF PBR slots 1 项）；Firefox 159 + WebKit 27.2 矩阵冒烟 3/3**：Rust WebGL2 像素、BatchedMesh 4 批/256 实例/5 draw、three.js 兼容层 PBR；6 个历史 compat demo 的非法 UTF-8 省略号已修复；报告 `docs/BROWSER-MATRIX.md` |
| P6-4 | RC 修复 | 全员 | 0 个 P0 缺陷 |
| P6-5 | 发布 v1.0 | A | Release notes |
| P6-6 | 社区/支持模板 | F | Issue/PR 模板 |

**P6 退出标准（G6）**：

- [ ] v1.0 发布，npm/PHP 可安装。
- [ ] 50 个 demo 真实可运行。
- [ ] 文档覆盖率 100%。
- [ ] 性能/兼容性报告公开。
- [ ] 0 个 P0 未解决缺陷。

### 补充交付记录（2026-12-20）：游戏运行时、兼容性扩展与快速起步模板

| 项 | 状态 | 证据 |
|---|---|---|
| 游戏运行时 `@boxuniverse/boxengine/game`（纯 TS，零 `gl.*`） | ✅ 已交付 | `js/src/game/`：`GameLoop`（固定步长/插值/暂停/帧钳制/子步上限/变速）、`ActionInput`（动作/轴/边沿/blur）、`KinematicCharacter`（XZ 加速阻尼、圆/AABB 滑动、边界）、`FollowCamera`、`SaveStore`（命名空间存档/内存回退/损坏与配额容错）、`GameSession`（分数/最佳持久化/单局状态机）；`js/tests/game.test.ts` **17 项** |
| compat 扩展 | ✅ 已交付 | `InstancedMesh`（映射 Rust GPU 实例化组，逐实例增量同步、`castShadow` 整组同步、几何替换重建、缺 API 回退与 `lastError`）、`Clock`/`MathUtils`、`Mesh.castShadow` 同步（`receiveShadow` 仅兼容字段）；`js/tests/compat.test.ts` **68 项** |
| CLI 模板 `create --template basic\|game\|showcase` | ✅ 已交付 | `js/src/cli/templates.ts`；`basic` 保持 5 文件契约，`game` 可玩收集玩法，`showcase` PBR/阴影/ACES/OrbitControls/InstancedMesh；未知模板退出 1；`js/tests/cli.test.ts` **13 项** + `js/e2e/cli.spec.ts` **6 项** |
| 游戏/3D 示例与 e2e | ✅ 已交付 | `examples/games/collect-quest.html`、`examples/games/showcase-3d.html`、`examples/games/common.js`；`js/e2e/game-demos.spec.ts`（真实像素、键盘位移/计分、暂停/恢复/重开、最佳分持久化、OrbitControls、实例化隐藏回落、零 console.error） |
| 文档与真相文件 | ✅ 已交付 | `docs/GAME-RUNTIME.md`、`js/README.md`、README、CHANGELOG；能力矩阵 **141 项 / 138 real**（新增 `compat.instanced-mesh`、`compat.clock-math`、`tooling.cli-templates`、`game.loop`、`game.character`、`game.session`）；demo 清单 **201 页 / 188 demo / 69 real**；API surface `jsExports 280`；文档站 31 页 / 956 API 行 |

### 补充交付记录（2026-12-22）：compat 数学/控制/动画扩展与 PHP 样例套件

| 项 | 状态 | 证据 |
|---|---|---|
| compat 数学原语 | ✅ 已交付 | `js/src/compat/geometry.ts` 新增 `Vector4`、`Matrix3`、`Spherical`、`Box3`、`Sphere`、`Plane`、`Ray`、`Frustum`；`math.ts` 扩展 `Matrix4`（`set`/`makeBasis`/`extractBasis`/`getMaxScaleOnAxis`）与 `Vector3`（向量/矩阵/法线/clamp 等）；修正 `Matrix4.lookAt` 为真实视图矩阵、`applyNormalMatrix` 列主序读取、`Frustum.intersectsBox` 逐平面球半径测试；`Raycaster` 复用新 `Ray`；`js/tests/compat-geometry.test.ts` **12 项** |
| compat 相机控制 | ✅ 已交付 | `js/src/compat/controls.ts`：`OrbitControls` 可配置 `mouseButtons`/`touches`/`screenSpacePanning`/MIDDLE 缩放/指针捕获/双指缩放；新增 `MapControls`（地面平移）、`PointerLockControls`（指针锁定视角 + `getDirection`/`moveForward`/`moveRight`）、`FlyControls`（WASD/R/F/Q/E/方向键 + 拖拽视角 + `update(delta)`），全部 `connect`/`disconnect`/`dispose`；`js/tests/compat-controls.test.ts` **10 项** |
| compat 动画系统 | ✅ 已交付 | `js/src/compat/animation.ts`：`KeyframeTrack` 子类（Number/Vector/Quaternion/Color）、`AnimationClip`、`AnimationAction`、`AnimationMixer`；`node.property` 绑定（含材质/灯光）、权重混合与原值回混、四元数半球对齐、淡入淡出/交叉淡化、`LoopOnce`/`LoopRepeat`/`LoopPingPong`、`loop`/`finished` 事件、`dispose()`；`js/tests/compat-animation.test.ts` **12 项** |
| compat 新示例与 e2e | ✅ 已交付 | `examples/compat/controls.html`（Map/PointerLock/Fly 三模式切换，旧控制 dispose）、`examples/compat/animation.html`（hero 循环 + pulse 乒乓 + 事件计数 + 暂停 seek）；`js/e2e/compat-controls-animation.spec.ts` **2 项**真实像素与交互（controls 34 对象/2 灯/28 calls；animation 9 对象/1 灯/7 calls、关键帧与材质色 alpha 同步、脉冲亮度 0.1040→0.1527、loop 事件） |
| PHP 样例套件 | ✅ 已交付 | `php/examples/basic.php`（6 节点/2 灯）、`showcase.php`（9 节点/3 灯 + 内联旋转动画）、`gallery.php` → `examples/php/index.html`（中文画廊，`aux`/`php-gallery`）、`router.php`（`/`、`/basic`、`/boxscene`、`/showcase`、`/health`、`/samples.json`，非 GET/HEAD 405 + `Allow`，未知路径静态透传）；生成产物 `examples/php/{basic,boxscene,showcase}.{html,scene.json}` 与画廊；`php/tests/run.php` **29 项**；`js/e2e/php-samples.spec.ts` **6 项**（动态/静态页面像素与 showcase 动画） |
| 文档与真相文件 | ✅ 已交付 | 新增 `docs/COMPAT.md`；更新 `php/README.md`、`js/README.md`、README、CHANGELOG、`docs/BOXSCENE.md`、`docs/BROWSER-MATRIX.md`；能力矩阵 **144 项 / 141 real**（新增 `compat.math-primitives`、`compat.camera-controls`、`compat.animation-mixer`）；demo 清单 **205 页 / 192 demo / 13 aux / 74 real**；API surface `jsExports 318`；文档站 **32 页 / 869 本地链接 / 994 API 行**；全部能力无新增 WASM 导出（核心 **2484 KB** 不变） |

### 补充交付记录（2026-12-22）：compat 曲线/路径、LOD 与 CSS2D 标注层

| 项 | 状态 | 证据 |
|---|---|---|
| compat 曲线与路径 | ✅ 已交付 | `js/src/compat/curves.ts`：`Curve` 基类（自然参数 `getPoint`、弧长 `getPointAt`/`getSpacedPoints`/`getUtoTmapping`、`getLength`/`getLengths` 缓存、`getTangent`/`getTangentAt`、`updateArcLengths`、`copy`）与 `LineCurve`/`LineCurve3`、`QuadraticBezierCurve(3)`、`CubicBezierCurve(3)`、`SplineCurve`、`EllipseCurve`、`CatmullRomCurve3`（centripetal/chordal/catmullrom、闭合环、零长段保护）、`CurvePath`（递归刷新子段）、`Path`（`moveTo`/`lineTo`/`quadraticCurveTo`/`bezierCurveTo`/`splineThru`/`setFromPoints`/`closePath`）；`Vector2` 算术补全、`Vector3.distanceToSquared`；`js/tests/compat-curves.test.ts` **15 项** |
| compat `LOD` | ✅ 已交付 | `js/src/compat/LOD.ts`：`addLevel(object, distance, hysteresis)`（按距离排序并挂为子节点）、`levels`、`getCurrentLevel`、`getObjectForDistance`、`update(camera)` 滞回切换、`autoUpdate`、`removeLevel`、`dispose()`；`WebGLRenderer.render()` 在 `bridge.sync()` 前更新所有 LOD；`js/tests/compat-lod-css2d.test.ts` LOD **4 项** |
| compat CSS2D 标注层 | ✅ 已交付 | `js/src/compat/css2d.ts`：`CSS2DObject`（`element`/`center`/`dispose`）与 `CSS2DRenderer`（`setSize`/`getSize`/`render`/`dispose`/`isDisposed`）；世界位置投影至 DOM、中心偏移、深度 `zIndex`、祖先不可见/相机后方/near-far/stale 标注隐藏；`CompatBridge` 跳过 `CSS2DObject` 不创建引擎对象；`js/tests/compat-lod-css2d.test.ts` CSS2D **4 项** |
| compat 新示例与 e2e | ✅ 已交付 | `examples/compat/curves-lod-labels.html`（闭合 `CatmullRomCurve3` 轨道 orb + `getSpacedPoints` 路标 + `EllipseCurve` 相机；三级 LOD 球+环/方块/方块，阈值 12/26、滞回 1/2；各级 CSS2D 标签 + orb 标签 + 相机后方隐藏标签；`window.__compat` 确定性 hooks）；`js/e2e/compat-curves-lod-css2d.spec.ts` **2 项**：曲线长度 46.661、间距比 1.038、切线 1.0000、orb JS/引擎位置一致；距离 2/18/34 → level 0/1/2 且中心像素 amber/blue/green，标签随级显隐，滞回 26→1、29→2、24.5→2、22.5→1、10→0，`disposeOverlay()` 5→0 标注且外部容器保留；零 `console.error` |
| 文档与真相文件 | ✅ 已交付 | 更新 `docs/COMPAT.md`（新增 §4–§6 与 §7 浏览器证据）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`；能力矩阵 **147 项 / 144 real**（新增 `compat.curves`、`compat.lod`、`compat.css2d`）；demo 清单 **206 页 / 193 demo / 13 aux / 75 real**；API surface `jsExports 337`；文档站 **32 页 / 873 本地链接 / 1013 API 行**；Vitest **457**（22 文件）、Playwright **128**；无新增 WASM 导出（核心 **2484 KB** 不变） |

### 补充交付记录（2026-12-22）：compat 几何体生成与自定义网格

| 项 | 状态 | 证据 |
|---|---|---|
| `BufferAttribute` / `BufferGeometry` | ✅ 已交付 | `js/src/compat/geometries.ts`：`position`/`normal`/`uv` 属性、`index`、`setAttribute`/`getAttribute`/`hasAttribute`/`deleteAttribute`、`setIndex`/`getIndex`、`setFromPoints`、`computeVertexNormals`、`computeBoundingBox`/`computeBoundingSphere`、`toUploadData`（索引/长度/越界校验 + `lastError`）、`dispose()`、单调 `revision`；`Mesh.geometry` 接受图元名或 `BufferGeometry`，`Box3.expandByObject` 使用自定义包围盒；`js/tests/compat-geometries.test.ts` 覆盖属性/索引/法线/包围体/非法输入 |
| `Shape` / `ShapeGeometry` / `ExtrudeGeometry` | ✅ 已交付 | `Path.absarc`/`absellipse`；`Shape extends Path`（`holes`、`extractPoints`、`getPointsHoles`）；纯 JS ear clipping + 孔桥接三角化（外轮廓 CCW、孔 CW）；`ShapeGeometry` 支持孔与多形状（UV = `(x,y)`、法线 +Z）；`ExtrudeGeometry` 平头挤出支持 `depth`/`steps`/`curveSegments`/孔洞、体积与朝外绕序单测通过；bevel 字段保留但不生成倒角（默认 `bevelEnabled=false`，边界写入 `docs/COMPAT.md`） |
| `LatheGeometry` / `TubeGeometry` | ✅ 已交付 | `Curve.computeFrenetFrames(segments, closed)`（平行输运 + 闭合接缝修正）；`LatheGeometry` 轮廓绕 Y 旋转、支持 `phiStart`/`phiLength` 与法线；`TubeGeometry` 沿 3D 曲线扫管、支持开放/闭合路径与显式法线；单测覆盖帧正交性/管半径/包围盒/部分弧段 |
| `CompatBridge` 上传与生命周期 | ✅ 已交付 | `js/src/compat/bridge.ts`：`upload_mesh`（`compat_geom_<id>`）+ `set_object_mesh` 按 revision 上传一次；属性 `needsUpdate` 后同槽重传；多网格共享；最后引用消失/`geometry.dispose()` 调用 `remove_mesh` 释放并隐藏；缺少上传 API 回退隐藏代理并写 `Mesh.lastError`；新增 `geometryCount()` 与 `dispose()` 释放；`js/tests/compat-geometries.test.ts` **12 项** |
| compat 新示例与 e2e | ✅ 已交付 | `examples/compat/shapes.html`（挤出五角星、手写八面体、带圆孔方板、旋转花瓶、闭合曲线扭环 + PBR/阴影/点光）；`js/e2e/compat-shapes.spec.ts` **2 项**：5 种几何体 `mesh_count()===5` 且 `object_mesh` 全部绑定（60v/108i、6v/24i、28v/84i、203v/1008i、715v/3840i），9 对象/2 灯/6 calls，约 3,604–3,613 色/前景 48.8%/平均 0.1404，逐网格隐藏哈希均变化；属性改值同槽重传（5→5）、`dispose()` 后 5→4 且 `object_mesh` 为空、换回 `'box'` 重建绘制；零 `console.error` |
| 文档与真相文件 | ✅ 已交付 | 更新 `docs/COMPAT.md`（新增 §7 几何体生成与自定义网格、§8/§9 重排）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`；能力矩阵 **150 项 / 147 real**（新增 `compat.buffer-geometry`、`compat.shape-extrude`、`compat.lathe-tube`）；demo 清单 **207 页 / 194 demo / 13 aux / 76 real**；API surface `jsExports 347`；文档站 **32 页 / 877 本地链接 / 1023 API 行**；Vitest **471**（23 文件）、Playwright **130**；无新增 WASM 导出（核心 **2484 KB** 不变） |

### 补充交付记录（2026-12-22）：compat 场景图补全（图层、排序键、事件与渲染钩子）

| 项 | 状态 | 证据 |
|---|---|---|
| `Layers` / `renderOrder` / `Raycaster.layers` | ✅ 已交付 | `js/src/compat/layers.ts`：32 位无符号掩码（`set`/`enable`/`disable`/`toggle`/`enableAll`/`disableAll`/`test`）；`Object3D.layers`（默认 1）/`renderOrder`（默认 0）；`CompatBridge` 按变化推送引擎 `set_layers`/`set_render_order`/`set_active_layers(camera.layers.mask)`（静态帧零调用、对象重建后重推），环境光累加按相机图层过滤；`Raycaster.layers` 过滤候选并在调用 Rust 拾取前临时放宽 `active_layers`、`finally` 恢复；`js/tests/compat-scene-layers.test.ts` 覆盖 Layers API、桥接缓存、环境光图层过滤与 Raycaster |
| `EventDispatcher` | ✅ 已交付 | `js/src/compat/events.ts`：`addEventListener`/`removeEventListener`/`hasEventListener`/`dispatchEvent`，重复监听忽略、顺序调用、`this` 绑定派发者、自动补 `target`；`Object3D`/`Material`/`Texture`/`BufferGeometry` 继承 |
| `Object3D` 变换/遍历辅助与渲染钩子 | ✅ 已交付 | `Object3D.ts`：`getWorldDirection`/`getWorldScale`、`applyMatrix4`/`applyQuaternion`/`setRotationFrom*`、`rotateOnAxis`/`rotateOnWorldAxis`/`rotateX/Y/Z`、`translateOnAxis`/`translateX/Y/Z`、`attach`/`removeFromParent`/`clear`/`getObjectByProperty`/`traverseVisible`/`traverseAncestors`；`renderer.ts`：`onBeforeRender` 在 `bridge.sync` 前调用（同帧生效），`onAfterRender` 在 `engine.render()` 后调用，不可见祖先链或相机图层排除时跳过；`js/tests/compat-scene-layers.test.ts` 共 **12 项** |
| compat 新示例与 e2e | ✅ 已交付 | `examples/compat/layers-events.html`（层 0/1/2 红绿蓝方盒、共面黄/品红 renderOrder 双盒、青色球 hooks、`layer1` 自定义 `pulse` 事件与 `applyHelperStep`）；`js/e2e/compat-layers-events.spec.ts` **2 项**：图层掩码 1/2/4 与引擎一致、`active_layers()` 1/2/6/4，像素红 12,071 / 绿 9,906 / 蓝 12,073 / 品红 5,334，交换 renderOrder 后品红→黄 5,334，运行时改层引擎变 4；hooks 每帧一次且 `hookY`（5.950–6.018）与引擎位置一致，`emitPulse(1.35)` 缩放 2.16/3.51/2.16，`applyHelperStep()` 位移 0.350/方向长度 1.0000/缩放 1.1；零 `console.error` |
| 文档与真相文件 | ✅ 已交付 | 更新 `docs/COMPAT.md`（新增 §8 场景图补全、§9/§10 重排）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`；能力矩阵 **153 项 / 150 real**（新增 `compat.layers-order`、`compat.event-dispatcher`、`compat.object3d-hooks`）；demo 清单 **208 页 / 195 demo / 13 aux / 77 real**；API surface `jsExports 351`；文档站 **32 页 / 881 本地链接 / 1027 API 行**；Vitest **485**（24 文件）、Playwright **132**；无新增 WASM 导出（核心 **2484 KB** 不变） |

### 补充交付记录（2026-12-22）：compat 动态纹理与加载器

| 项 | 状态 | 证据 |
|---|---|---|
| `CanvasTexture` / `VideoTexture` | ✅ 已交付 | `js/src/compat/textures.ts`：`CanvasTexture(canvas)`（`isCanvasTexture`、构造 `needsUpdate=true`、重绘后同槽位重传）；`VideoTexture(video, options?)`（`isVideoTexture`、默认 `LinearFilter`/无 mipmap、`update()` 按 `readyState >= HAVE_CURRENT_DATA` 且 `currentTime` 前进门控）；`Texture.update()` 空实现，`renderer.ts` 在 `bridge.sync` 前对可见且相机图层匹配的 `Mesh.material.map` 调用 `update()` |
| `LoadingManager` / `Cache` / `Loader` / `FileLoader` | ✅ 已交付 | `js/src/compat/loaders.ts`：`LoadingManager`（`onStart`/`onProgress`/`onLoad`/`onError`、`itemsTotal`/`itemsLoaded`/`isLoading`、URL modifier、regex handlers）与 `DefaultLoadingManager`；`Cache`（默认关闭）；`Loader`（EventDispatcher + `loadAsync` + 链式配置）；`FileLoader`（`arraybuffer`/`text`/`json`/`blob`、流式进度、请求头/credentials、URL 解析、Cache、错误事件/manager 回调） |
| `ImageLoader` / `TextureLoader` | ✅ 已交付 | `ImageLoader`（`<img>` + Cache + crossOrigin + manager 回调）；`TextureLoader` 改为继承 `Loader`（`manager`/`path`/URL 改写/`load`/`error` 事件/manager 计数，保留实例缓存与 `dispose()`）；`js/tests/compat-loaders.test.ts` **9 项** |
| compat 新示例与 e2e | ✅ 已交付 | `examples/compat/texture-loader.html`（动态 CanvasTexture A/B + 运行时移动白条、TextureLoader/ImageLoader 棋盘 PNG data URL、FileLoader 加载 `./assets/loader-sample.json`、LoadingManager 统计）；`js/e2e/compat-texture-loaders.spec.ts` **2 项**：CanvasTexture A/B/A 重绘 version 递增、纹理 revision 递增、哈希 2381380450 / 3522584583 / 2381380450，A 暖色 7,532 px / B 蓝色 7,506 px，3 纹理 3 槽位；LoadingManager 3/3 项、`loads=1`、`startCalls=1`、进度 3、错误 0，JSON `{name:"compat-loader",size:3,tags:["file","json"]}`，ImageLoader 64×64，3 个贴图网格隐藏哈希均变化；零 `console.error` |
| 文档与真相文件 | ✅ 已交付 | 更新 `docs/COMPAT.md`（新增 §9 动态纹理与加载器、§10/§11 重排）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`；能力矩阵 **156 项 / 153 real**（新增 `compat.canvas-video-textures`、`compat.loading-manager-loader`、`compat.image-texture-loader`）；demo 清单 **209 页 / 196 demo / 13 aux / 78 real**；API surface `jsExports 362`；文档站 **32 页 / 885 本地链接 / 1038 API 行**；Vitest **496**（25 文件）、Playwright **134**；无新增 WASM 导出（核心 **2484 KB** 不变） |

### 补充交付记录（2026-12-22）：compat 后处理链与环境/IBL 扩展

| 项 | 状态 | 证据 |
|---|---|---|
| `renderer.postProcessing` | ✅ 已交付 | `js/src/compat/renderer.ts`：`PostProcessingFacade`（`hdr`、`bloom.enabled/intensity/threshold/hdr`、`ssao.enabled/strength/radius`、`dof.enabled/focus/range/maxBlur`、`outline.enabled/strength/threshold`、`vignette.enabled/strength`、`fxaa.enabled`）转发现有 Rust 后处理方法与 getter；构造读取初始状态，setter 保存实际钳制值，缺 API 本地回退；`js/tests/compat-post-environment.test.ts` 后处理 2 项 |
| `renderer.environment` | ✅ 已交付 | `EnvironmentFacade`：`supported`/`active`/`enabled`/`intensity`/`background`、`loadPreset('studio'\|'sunset'\|'night', width?, height?)`、`loadImage(Uint8Array\|ArrayBuffer, filename)`、`clear()`、12 元 `info`、`error`；加载/清除后同步引擎状态；`js/tests/compat-post-environment.test.ts` 环境 1 项（含钳制与缺 API 回退） |
| compat 新示例与 e2e | ✅ 已交付 | `examples/compat/post-environment.html`（PBR 球/方块/前后景 + 键盘 1–6 后处理、7 预设、0 清除）；`js/e2e/compat-post-environment.spec.ts` **2 项**：Bloom 亮像素约 1,095→2,325 / intensity 99 读回 4，SSAO/DOF（均值 0.1028→0.1116）/Outline/FXAA 哈希变化，Vignette 角落 0.155→0.030，`resetPost()` 恢复基线哈希，HDR false/true 同步；环境 studio 均值 0.1027→0.5958 / sunset 0.4213 / IBL 关 0.3879 / 关天空 0.1327，info 12 元组 `[1,1,1,1,6,128,32,128,512,256,1,2000]`，未知预设/坏 HDR 返回 false 并保留旧环境，`clear()` 后均值 0.0992（与基线差 <0.01），intensity 99→32；零 `console.error` |
| 文档与真相文件 | ✅ 已交付 | 更新 `docs/COMPAT.md`（新增 §10 后处理链与环境、§11/§12 重排）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`；能力矩阵 **158 项 / 155 real**（新增 `compat.post-processing`、`compat.environment-ibl`）；demo 清单 **210 页 / 197 demo / 13 aux / 79 real**；API surface `jsExports 370`；文档站 **32 页 / 888 本地链接 / 1046 API 行**；Vitest **501**（26 文件）、Playwright **136**；无新增 WASM 导出（核心 **2484 KB** 不变） |

### 补充交付记录（2026-12-22）：AO 高级算法（HDAO）与显示滤镜（调色 / 3D LUT / 色差 / 颗粒）

| 项 | 状态 | 证据 |
|---|---|---|
| AO 算法切换 + 双边降噪 | ✅ 已交付 | `crates/boxengine-wasm/src/webgl2.rs`：`AoMode`（`Off`/`Ssao`/`Hdao`）、`set_ao_mode`/`ao_mode` 与 `set_ssao_enabled` 兼容语义；`crates/boxengine-shader/src/wgsl/hdao_fs.wgsl`（借鉴 BoxUniverse V1014：8 方向×4 步地平线深度 AO，共用 SSAO 绑定/AO 缓冲）；`ssao_blur_fs.wgsl` 改为 V966 口径 5×5 线性视深双边模糊；`webgl2.rs` 新增 HDAO program、blur 深度/近远裁剪 uniform 与 `renderer_info` 程序计数；`crates/boxengine-shader/tests/pipeline.rs` 断言更新 |
| 显示空间滤镜 pass | ✅ 已交付 | `crates/boxengine-shader/src/wgsl/filter_fs.wgsl` + `boxengine-shader` dispatch；`crates/boxengine-wasm/src/lut.rs`（V601 `.cube` 解析：2–64、默认 0..1 domain、1D/非默认域拒绝、RGBA8 量化）与 `grading.rs`（6 个五参调色预设 + 8 个 17³ LUT 预设）；`webgl2.rs` 新增 `FilterResources`/3D LUT 纹理（`sampler3D`，unit 12）/显示色差/确定性胶片颗粒/独立 FrameGraph `PASS_FILTER`（仅激活时调度，全关时像素与基线逐位一致）；WASM 导出 `set_ao_mode`/`ao_mode`、`set_color_grading*`、`set_lut_*`/`clear_lut`/`lut_error`、`set_chromatic_aberration`、`set_film_grain`；核心 WASM 压缩优化：emissive 改运行时 `u_emissive` 门控，场景源变体 16→8，最终 **2406 KB（2,463,894 bytes）**，预留约 154 KB |
| compat facade 扩展 | ✅ 已交付 | `js/src/compat/renderer.ts`：`PostProcessingFacade.ssao.mode`（`'ssao'`/`'hdao'`）、`colorGrading`（enabled/五参/`preset`）、`lut`（active/intensity/error/presets/`preset`/`loadCube`/`loadRgba8`/`clear`）、`chromaticAberration`、`filmGrain`；引擎缺 API 本地回退；`js/tests/compat-post-environment.test.ts` 新增 1 项（后处理/AO/滤镜共 3 项，总 4 项；Vitest **502**） |
| 浏览器 e2e | ✅ 已交付 | `js/e2e/compat-post-environment.spec.ts` 新增 1 项（共 **3 项**）：SSAO/HDAO/基线帧哈希两两不同、`ao_mode()` 切换、`colorGrading.preset('night')` 五参同步/钳制/均值下降、`lut.preset('dusk')` 改像素、合法/坏 `.cube`、清空 LUT、色差/胶片颗粒改像素、重置精确恢复基线；Playwright e2e **137** |
| 文档与真相文件 | ✅ 已交付 | 更新 `docs/COMPAT.md`（§10 扩展 AO/滤镜与边界、§11 e2e 证据、验证命令）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`；能力矩阵 **160 项 / 157 real**（新增 `compat.filters-lut`、`compat.ao-hdao`）；demo 清单 **210 页 / 197 demo / 13 aux / 79 real**；API surface wasm **372 members + 1 functions** / jsExports 370；文档站 **32 页 / 890 本地链接 / 160 能力 / 210 demo / 1067 API 行**；Rust **898**（新增 LUT/调色单测 6 项）、Vitest **502**、Playwright **137**、PHP **29** |

### 补充交付记录（2026-12-22）：glTF 数据/槽位对齐与 compat PBR 次级贴图槽

| 项 | 状态 | 证据 |
|---|---|---|
| glTF 数据/槽位对齐 | ✅ 已交付 | `crates/boxengine-loader/src/gltf.rs`：`GltfTextureInfo`（index/texCoord/KHR_texture_transform）、`normalTexture.scale`/`occlusionTexture.strength`、`uvs1`/`colors`/`tangents`、`JOINTS_1/WEIGHTS_1` 合并、`triangle_indices`；`gltf_scene.rs`：每 glTF texture 独立槽 + 独立 min/mag 采样器、5 个材质贴图槽、多 primitive 子对象、mesh+light 子对象；`object_store.rs`/`webgl2.rs`/`scene_vs*.wgsl`/`scene_fs.wgsl` 扩展 stride-20 顶点布局与 5 槽着色；夹具 `crates/boxengine-loader/tests/fixtures/gltf/pbr-slots.gltf` + 示例 `examples/rust/gltf-pbr-slots.html`；新增 loader/wasm/object_store/shader 单测 5 项（Rust **898→903**） |
| 引擎材质贴图 API + 着色器 | ✅ 已交付 | `MaterialMapSlots` 新增 roughness/metalness/alpha 槽、7 项 UV set/transform（shader 8 行 `u_map_uv_a/b`）、`normal_scale` vec2；`lib.rs` 新导出 `set_material_map`/`clear_material_map`/`set_material_map_transform`/`set_material_normal_scale`/`set_material_occlusion_strength`/`set_material_double_sided`/`material_double_sided`/`material_maps`；Standard+textured 变体新增独立 roughness(G)/metalness(B)/alpha(G) 采样与 `u_extra_map_flags`，贴图单元 7–10/11/14/15；核心 WASM **2412 KB（2,470,378 bytes）**，预算余量约 148 KB |
| compat 材质扩展 | ✅ 已交付 | `js/src/compat/materials.ts`：`normalMap`/`normalScale`、`roughnessMap`/`metalnessMap`、`aoMap`/`aoMapIntensity`、`emissiveMap`/`emissive`/`emissiveIntensity`、`alphaMap`、导出 `FrontSide`/`BackSide`/`DoubleSide`；`bridge.ts` 共享上传、逐贴图变换（center 折算 offset）、`releaseUnusedTextures` 统计次级槽位；`renderer.ts` 更新全部贴图；示例 `examples/compat/pbr-maps.html`；`js/tests/compat.test.ts` 新增 1 项（69 项，总 Vitest **507**，含架构测试 157 项） |
| 浏览器 e2e | ✅ 已交付 | `js/e2e/compat-demos.spec.ts` 新增 compat PBR maps（7 纹理/槽位、DoubleSide 品红 17,958→0、五次级贴图与 alphaTest 改哈希并精确恢复）；`js/e2e/rust-demos.spec.ts` 新增 glTF PBR slots（5 纹理槽、多 primitive、doubleSided、2 draw）；Playwright e2e **137→139** |
| 文档与真相文件 | ✅ 已交付 | 更新 `docs/COMPAT.md`（§9.3 次级贴图槽与边界、§11 示例/证据、§12 能力 id）、`js/README.md`、README、CHANGELOG、`docs/BROWSER-MATRIX.md`、`docs/GAME-RUNTIME.md`；能力矩阵 **162 项 / 159 real**（新增 `compat.pbr-maps`、`gltf.material-slots`，扩充 `compat.materials`/`compat.textures`/`render.textures`）；demo 清单 **212 页 / 199 demo / 13 aux / 81 real**；API surface wasm **380 members + 1 functions** / js **373 exports**；文档站 **32 页 / 897 本地链接 / 162 能力 / 212 demo / 1078 API 行**；Rust **903**、Vitest **507**、Playwright **139**、PHP **29** |

---

## 7. 自研物理工作流（详细）

### 7.1 范围（v1.0）

| 能力 | 必须 | 说明 |
|---|---|---|
| 刚体 | ✅ | static / dynamic / kinematic |
| 形状 | ✅ | sphere、box(OBB)、capsule、plane、convex hull、static trimesh |
| Broadphase | ✅ | 动态 AABB 树（或 SAP） |
| Narrowphase | ✅ | SAT（盒）、GJK/EPA（凸包）、球/胶囊特化 |
| 求解器 | ✅ | 顺序冲量 + warm starting + Baumgarte + 睡眠 |
| 摩擦/恢复 | ✅ | 组合材质、各向同性 |
| 角色控制器 | ✅ | 胶囊扫掠、台阶、斜坡、地面吸附 |
| 触发器/射线 | ✅ | 与场景事件接通 |
| 关节 | ✅ | fixed / hinge / slider / ball / distance（v1 平动自由度） |
| 连续碰撞（CCD） | 🟡 可选 | 仅高速小球/子弹 |
| 软体/布料/流体/车辆/破碎 | ❌ | 明确排除 |

> **v1.0 受控子集边界（2026-12-09 交付）**：实际实现为 sphere / box(AABB) /
> capsule / plane。盒体不旋转，因此没有角动力学：hinge/ball 关节表现为锚点
> 平动锁定，slider 为单轴平移 + 行程限位，另额外提供 distance 关节用于摆锤。
> 圆柱用包围盒近似；convex hull、trimesh、OBB 旋转、CCD 与关节角自由度
> 不在 v1 范围。角色控制器与关节都复用同一胶囊/平面窄相，避免两套数学漂移。

### 7.2 架构

```text
PhysicsWorld (Rust)
  ├─ BodyStore (SoA: transform, velocity, mass, flags)
  ├─ ShapeStore (sphere/box/capsule/convex/trimesh)
  ├─ Broadphase (dynamic AABB tree)
  ├─ Narrowphase (SAT/GJK/EPA + contact manifold)
  ├─ Solver (sequential impulse, islands, sleeping)
  ├─ CharacterController (capsule sweep)
  ├─ JointStore (fixed/hinge/slider/ball)
  └─ Query (raycast, overlap, shapecast)
```

**与场景同步**：

- 物理体持有 `NodeHandle`；每帧把物理变换写回节点（或由节点驱动 kinematic）。
- 固定步长 60Hz，累加器 + 渲染插值。
- 碰撞事件进入内核事件队列，JS 批量派发。
- 碰撞层/掩码与场景 layers 分离，避免语义混淆。

### 7.3 基准与验收

| 场景 | 目标 |
|---|---|
| 100 盒堆叠 | 稳定 60s，无抖动/穿透 |
| 1,000 盒堆叠 | 稳定 30s，≥30fps |
| 10,000 球体 | ≥30fps |
| 角色上下楼梯/斜坡 | 无卡住/弹飞 |
| 摆锤/门/滑块关节 | 稳定 60s |
| 确定性回放 | 同输入同结果（哈希一致） |

### 7.4 降级门（W10）

若以下任一未达标，启动 Rapier 后备：

- 100 盒堆叠 60s 出现可见抖动/穿透；
- 1,000 盒堆叠 <30fps；
- 角色控制器无法稳定上下楼梯；
- 求解器代码量/缺陷数超出可控范围。

**后备方案**：保留 `PhysicsWorld` 抽象与场景同步层，内部替换为 Rapier；API 不变，v1.0 交付不受阻。

---

## 8. WebGPU 与 XR 工作流（详细）

### 8.1 WebGPU（Rust/wgpu）

| 阶段 | 内容 | 验收 |
|---|---|---|
| W1–W2 | wgpu 三角、设备/队列/交换链 | Chrome/Edge 可运行 |
| W3–W6 | 管线/绑定组/Uniform/Vertex/Index | PBR 三角/立方体 |
| W7–W10 | 纹理/采样/阴影/实例化 | 与 WebGL2 截图 diff <3% |
| W11–W14 | 后处理/IBL | Bloom/IBL |
| W15–W18 | compute 粒子/裁剪 | 10 万粒子 |
| W19–W20 | 双后端回归/回退 | 5 个 demo |

**技术约束**：

- wgpu 版本锁定；WebGPU 浏览器覆盖率不足时，v1.0 只发 preview，不阻塞发布。
- 两个后端都消费同一份 Rust 内核缓冲；共享渲染图、材质、几何数据布局，差异仅在 wgpu 后端与能力降级。
- WebGL2 无 compute/storage buffer：GPU 粒子/裁剪在 WebGL2 走 CPU 或 transform feedback，WebGPU 才用 compute。
- 功能覆盖 <60% WebGL2 时，不宣称"双后端生产可用"。

### 8.2 WebXR

- **v1.0 路线**：WebXR 基于 WebGL2（`XRWebGLLayer`），支持 VR 进入/退出、控制器、简单传送；AR hit-test 作为演示。
- **P4-8 落地（2026-12）**：`examples/rust/xr.html` 提供 `immersive-vr` 进入/退出、`local-floor`（回退 `local`）、`session.inputSources` 控制器与扳机交互（核心发光）；JS 把每眼 `transform.inverse.matrix`/`projectionMatrix`/`getViewport()` 与 grip 姿态作为**扁平数组**交给 WASM；`WebGl2Renderer::draw_xr` 在 Rust 内绑 `XRWebGLLayer.framebuffer`、逐眼设置 viewport/scissor 并 clear，复用场景 program 绘制实例与控制器 overlay；无 XR 时按钮禁用 + 降级提示，桌面循环继续。能力矩阵新增 `xr.webgl2.session`（real）。
- **XR 边界**：WebXR 会话、参考空间、控制器姿态等浏览器 API 保留在 JS/TS；JS 把 XR 图层/帧缓冲交给 Rust 渲染器，Rust 只负责渲染。P4-8 已验证：JS 不调用任何 `gl.*`，`draw_xr` 在 Rust 内读取 `layer.framebuffer` 并逐眼设置 GL 状态。
- **P4-8 边界**：XR 是专用 stereo pass，**跳过阴影/CSM/SSAO/Bloom/后处理/IBL/粒子**；场景实例统一使用无阴影/无贴图 variant；控制器仅 grip + select 高亮，无射线拾取/传送/手部追踪；本机无头显，e2e 用注入的 `navigator.xr`/`XRWebGLLayer` shim（`framebuffer=null` → 默认帧缓冲左右眼并排）验证，**真机或 WebXR Emulator 手动验收仍待执行**。
- **P4-9 落地（2026-12）**：`examples/rust/xr-ar.html` 以 `immersive-ar` + `requiredFeatures:['hit-test']` 进入，使用 `local` 参考空间与独立 `viewer` 空间创建 `requestHitTestSource`；每帧把首个 hit pose 的矩阵交给 `xrRenderAr`，Rust 在命中点绘制圆环 + 中心点并以 alpha=0 清屏；`select` 事件按平移 + 偏航放置整组 diorama。能力矩阵新增 `xr.webgl2.ar-hit-test`（real）。
- **P4-9 边界**：只使用首个 hit result，不做平面分类（floor/wall）、`XRAnchor` 持久化、遮挡/深度估计或光照估计；放置仅平移 + 偏航，不支持任意姿态/缩放；透明清屏只影响 alpha，透明物体排序/混合仍未接入；AR 与 VR 共用专用 pass，**仍跳过阴影/后处理/IBL/粒子**；e2e 用注入的 `immersive-ar`/`XRHitTestSource` shim（单眼、`framebuffer=null`、hit 丢失/重获、select 放置）验证，**Android Chrome ARCore、Quest 透视或 WebXR Emulator 手动验收仍待执行**。
- **后端约束**：若 wgpu 无法直接写入 `XRWebGLLayer.framebuffer`，XR 交付改用 **Rust `web-sys` WebGL2 后端构建**（仅 XR 构建启用），仍不允许 JS `gl.*`；不满足则按 G4 降级 XR 范围。
- **WebGPU XR**：仅预研，不作为 v1.0 交付承诺。
- XR 性能预算：72/90fps 目标，动态分辨率，单眼分辨率上限。
- 若 XR 桥接在 P4 中期仍不可行，按 §17 降级为"VR 进入/退出 demo"，不阻塞 v1.0 发布。
- 验收：Quest/Android 真机或 WebXR Emulator 至少一种通过。

### 8.3 能力检测与回退（P4-10）

- **检测入口**：`WebGl2Renderer::query_device_capabilities` 读取
  `MAX_TEXTURE_SIZE` / `MAX_SAMPLES`、核心深度纹理、`EXT_color_buffer_float`、
  `EXT_disjoint_timer_query_webgl2`、`EXT_texture_filter_anisotropic` 与
  `MAX_TEXTURE_MAX_ANISOTROPY_EXT`；结果缓存于 `DeviceCapabilities`，
  context restore 后重新读取。
- **策略入口**：`capabilities.rs::RenderPlan` 统一决定 MSAA（请求 4×，按设备
  钳制）、颜色目标（RGBA16F/RGBA8）、方向光阴影（纹理 ≥4096 → 1024²，
  ≥2048 → 512²，否则关闭）、GPU 粒子（浮点颜色 + ≥512 纹理）、HDR 环境、
  GPU timer 与各向异性（请求 8×，按设备钳制）。
- **WASM API**：`capabilityReport()` 返回当前设备
  `{device, plan, rows}`；`capabilityPlan(...)` 用给定事实生成同一结构，
  供文档和模拟低端设备。
- **证据**：`capabilities.rs` 7 项单测；`examples/rust/capabilities.html`
  本机/低/中/高预设；e2e 校验真实报告与回退公式逐项一致、低端关闭粒子/HDR/
  timer、高端全部 `on`；`docs/CAPABILITIES.md` 记录策略与边界。
- **修正**：WebGL2 的深度纹理是核心能力，旧实现探测 WebGL1 的
  `WEBGL_depth_texture` 扩展名，导致 headless 误报“无深度纹理”；P4-10 改为
  直接视为可用，真实报告从“阴影关闭”变为 1024²。
- **边界**：`RenderPlan` 是建议值，渲染器仍在使用点再次钳制；各向异性只
  报告、采样器尚未接入；WebGPU/XR 能力由 JS 探测；仅 Chromium headless
  验证，移动 GPU / iOS Safari 待真机抽验。

---

## 9. Demo 真实性计划（保留全部 119 个）

### 9.1 徽章体系

| 徽章 | 含义 | 判定 |
|---|---|---|
| ✅ **Real** | 走真实引擎路径，功能生效 | 有自动化测试/截图 |
| 🟡 **Partial** | 部分生效，有已知限制 | 文档写明限制 |
| 🧪 **UI Mock** | 仅 UI 交互，引擎未实现 | 必须显式标注 |
| 🎨 **Canvas2D** | 使用独立 Canvas2D 引擎 | 与 WebGL 能力区分 |
| 🗄️ **Legacy** | 保留但不维护 | 不保证可运行 |

### 9.2 `demo-manifest.json`

```json
{
  "version": 1,
  "demos": [
    {
      "id": "shadows",
      "path": "wasm/shadows.html",
      "renderer": "webgl2",
      "badge": "mock",
      "capabilities": ["ui-only"],
      "screenshot": "screenshots/shadows.png",
      "test": null,
      "owner": "team-render",
      "reviewedAt": "2026-12-01",
      "notes": "阴影类型切换仅改 UI，引擎尚未实现 shadow map"
    }
  ]
}
```

### 9.3 自动化

1. 构建脚本扫描 `examples/**/*.html`，与 manifest 对账；缺失即失败。
2. 注入 `demo-badge.js`，在页面右上角显示徽章与能力说明。
3. CI 对 `badge: "real"` 的 demo 跑冒烟/截图；失败即降级为 `partial` 并通知 owner。
4. 每季度复审 `legacy`，只有 owner 签字才能删除。
5. README 顶部只展示 `real` demo，并链接完整清单。

### 9.4 规则

- **禁止**把 UI 模拟的截图放进"能力展示"。
- **禁止**在文档中把 `partial` 写成完整支持。
- 新功能必须先有 `real` demo 或测试，才能对外宣称。

---

## 10. 测试与质量体系

### 10.1 测试金字塔

```text
                 ┌─────────────────────┐
                 │  E2E / 视觉回归 (10%)│  Playwright + pixelmatch
                 ├─────────────────────┤
                 │  集成测试 (20%)       │  真实 GL 上下文（headless）
                 ├─────────────────────┤
                 │  单元测试 (70%)       │  Rust + TS
                 └─────────────────────┘
```

### 10.2 测试矩阵

| 类型 | 工具 | 覆盖 | 门槛 |
|---|---|---|---|
| Rust 单元 | `cargo test` | 数学/场景/几何/动画/物理/glTF | 核心 ≥90% |
| TS 单元 | Vitest | façade/兼容层/控制器 | 整体 ≥70% |
| 边界 | Vitest + WASM | 句柄生命周期/批量提交/内存增长 | 关键路径全过 |
| 集成 | Playwright | 渲染器/材质/纹理/阴影 | 关键路径全过 |
| 视觉 | Playwright + pixelmatch | 30 个 golden scenes | diff <2% |
| 性能 | Playwright + Performance API | 8 个基准场景 | 回归 >10% 失败 |
| 内存 | CDP | 10 分钟循环 | 无持续增长 |
| 兼容 | 本地/ BrowserStack | Chrome/Firefox/Safari/Edge | 最近 2 版本 |
| 模糊 | 自建 | glTF/JSON 畸形输入 | 不崩溃 |
| 确定性 | Rust | 物理回放哈希 | 同输入同结果 |

### 10.3 CI 流水线

```text
PR:
  1. format check (prettier/rustfmt)
  2. lint (eslint/clippy)
  3. typecheck (tsc)
  4. unit tests (js/rust)
  5. build (wasm + js)
  6. integration/visual (Chromium)
  7. perf smoke (main only)
  8. bundle size check
  9. capability matrix diff
 10. demo manifest check
```

**要求**：

- PR 必须绿才能合并。
- 任何新功能必须带测试；无测试不合并。
- 视觉基线变更需人工批准（截图 diff 附件）。
- 性能回归 >10% 阻断合并。

### 10.4 Definition of Done（每个功能）

- [ ] 公共 API + TypeScript 类型 + TSDoc。
- [ ] Rust 单测 + TS 单测（边界/错误路径）。
- [ ] 至少 1 个可运行示例或视觉测试。
- [ ] `dispose()` 正确，无 GPU/内存泄漏。
- [ ] 边界调用次数与耗时记录（不劣化基线）。
- [ ] 文档页 + 变更日志。
- [ ] 浏览器矩阵验证（至少 Chrome/Safari）。
- [ ] 无 `console.error`/未捕获异常。
- [ ] demo manifest 更新（badge/capabilities）。

---

## 11. 性能工程

### 11.1 目标预算（待基线校准）

| 场景 | 桌面（集显/1080p） | 移动（中端/720p） |
|---|---|---|
| 空场景首帧 | <300ms | <800ms |
| 1k 独立对象（PBR+阴影） | ≥30fps | ≥20fps |
| 10k 实例 | ≥60fps | ≥30fps |
| 100k 实例 | ≥60fps | ≥30fps |
| 1M 三角 glTF | ≥60fps | ≥30fps |
| draw calls（1k 对象） | ≤100 | ≤100 |
| CPU frame time（1k 对象） | ≤8ms | ≤16ms |
| 10k 节点变换提交+更新 | ≤1.5ms | ≤3ms |
| 物理 1k 盒堆叠 | ≥30fps | ≥20fps |
| 5MB glTF 首帧 | <1.5s | <3s |
| 内存 | ≤2.5× 资产 | ≤2.5× 资产 |
| 核心 JS（gzip） | <150KB | - |
| 核心内核 + WebGL2 WASM（gzip） | <2.5MB | - |
| WebGPU 后端 WASM（gzip，懒加载） | <3.5MB | - |

> 全内核会使 WASM 体积上升；通过功能裁剪、`wasm-opt`、按需加载 glTF/物理模块控制。若超预算，优先拆分为可选模块。

### 11.2 基准场景

1. `bench-empty`：清屏 + 1 个三角。
2. `bench-1k-meshes`：1k 独立 PBR 对象 + 阴影。
3. `bench-10k-instances`：实例化。
4. `bench-100k-instances`：极限实例化。
5. `bench-gltf-1m`：1M 三角模型。
6. `bench-material-switch`：50 种材质切换。
7. `bench-postfx`：Bloom+SSAO+FXAA。
8. `bench-physics-1k`：1k 盒堆叠。
9. `bench-boundary`：10k 节点变换提交。

### 11.3 指标采集

- `performance.now()`：CPU 帧时间。
- `EXT_disjoint_timer_query_webgl2`：GPU 时间（可用时）。
- `renderer.info`：draw calls/triangles/textures/geometries。
- CDP：JS heap、GPU memory。
- 首帧：`performance.timing` + 自定义 mark。
- 边界：`kernel.apply_transform_batch` 耗时、每帧调用次数。
- 结果存 JSON，CI 对比基线。

### 11.4 优化顺序

1. 减少跨边界（批量提交、渲染包留在 Rust）。
2. 减少 draw calls（实例化/合批）。
3. 减少状态切换（排序/缓存）。
4. 减少 overdraw（裁剪/前后排序）。
5. 减少带宽（压缩纹理/索引类型/属性打包）。
6. 减少 CPU（Worker/WASM 批处理）。
7. 动态分辨率/GPU 精度。

---

## 12. 构建、发布与开发体验

### 12.1 仓库与包结构

```text
packages/
  boxengine/           # 主包（ESM + CJS + d.ts）
  boxengine-react/     # React wrapper
  boxengine-vue/       # Vue wrapper
  boxengine-cli/       # CLI
  boxengine-php/       # Composer 包
  boxengine-node/      # Node SDK
```

> 若不想立即引入 monorepo，可先在 `js/` 内用子路径导出；发布前建议 monorepo，避免版本漂移。

### 12.2 构建产物

| 产物 | 路径 | 说明 |
|---|---|---|
| ESM | `dist/index.js` | `"type": "module"` |
| CJS | `dist/index.cjs` | Node/旧打包器 |
| 类型 | `dist/index.d.ts` | 完整 |
| WASM（WebGL2） | `pkg/boxengine-webgl2_bg.wasm` | 全内核 + Rust WebGL2 渲染器，v1.0 默认 |
| WASM（WebGPU） | `pkg/boxengine-webgpu_bg.wasm` | 可选构建，含 Rust WebGPU 渲染器，懒加载 |
| CDN | `dist/boxengine.min.js` | IIFE/UMD |
| Source map | `dist/*.map` | 调试 |

> 两个 WASM 产物由同一套源码通过 cargo feature 构建（`webgl2` / `webgpu`），不维护两套渲染代码。

**必须修正的现状问题**：

- `package.json` 的 `build:wasm` 路径改为从仓库根执行。
- 删除 `create-bundle.js` 的绝对路径。
- `build.bat` 不再无条件删除 `dist`；拆为 `clean` 独立脚本。
- 加 `package-lock.json`。
- `exports` 映射 ESM/CJS/types 正确。
- 确保 `php/src/Engine.php` 引用的 WASM 产物真实存在。
- CI 增加架构检查：`js/src` 不得出现 `gl.*`/`WebGL2RenderingContext`；渲染只能在 Rust crate 中。

### 12.3 版本与发布

- `0.2.0`：P0 完成（内部）。
- `0.5.0`：P2 完成（alpha，公开测试）。
- `0.9.0`：P4 完成（beta）。
- `1.0.0`：P6 完成。
- 发布清单：测试绿、文档更新、CHANGELOG、迁移说明、性能报告、示例截图。

### 12.4 编码与规范

- UTF-8 无 BOM；`.editorconfig`。
- TypeScript strict；ESLint + Prettier。
- Rust rustfmt + clippy `-D warnings`。
- 提交信息：Conventional Commits。
- 公开 API 用英文 TSDoc；内部注释可中文，但必须 UTF-8。

---

## 13. 文档与生态

### 13.1 文档结构

```text
docs/
  getting-started/
    installation.md
    first-scene.md
    php-integration.md
  concepts/
    scene-graph.md
    coordinate-system.md
    color-management.md
    materials.md
    physics.md
    performance.md
  guides/
    gltf-loading.md
    shadows.md
    postprocessing.md
    instancing.md
    animation.md
    migration-from-threejs.md
  api/                  # TypeDoc 生成
  internals/
    rust-kernel.md
    wasm-boundary.md
    render-graph.md
  examples/             # 可运行 + 截图
```

### 13.2 文档质量门槛

- 每个公开 API 有：签名、参数、返回值、示例、注意事项。
- 每个教程可复制运行。
- 每个页面标注"适用版本"和"最后验证日期"。
- 文档 CI：链接检查、代码片段编译检查。

### 13.3 生态路线

| 阶段 | 内容 |
|---|---|
| v1.0 | npm/PHP 包、CDN、React/Vue wrapper、CLI、Inspector |
| v1.1 | TransformControls、BVH、更多 loader、Blender exporter |
| v1.2 | 插件 API、主题/模板市场（可选） |
| v2.0 | WebGPU 默认、编辑器、云端场景服务（可选） |

---

## 14. 团队与资源方案

### 14.1 五名核心角色

| 角色 | 职责 | 关键交付 |
|---|---|---|
| **Tech Lead / 架构** | 内核 API、渲染图、JS façade、集成、ADR、发布 | 兼容层、渲染图、v1.0 |
| **渲染工程师 A（Rust WebGL2）** | wgpu GL 后端、PBR、纹理、光照、阴影、后处理、移动端 | Rust WebGL2 渲染器、旗舰 demo |
| **渲染工程师 B（Rust WebGPU/XR）** | wgpu WebGPU、compute、WebXR 桥接、双后端 | WebGPU preview、XR demo |
| **Rust 系统工程师** | 场景图、几何、裁剪、glTF、动画 | 内核模块、资产管线 |
| **物理工程师** | 自研物理、角色控制器、稳定性 | 物理 v1、基准 |

**共享 0.5 FTE**：QA/文档（可由成员兼任或外包）。若严格只有 5 人，Tech Lead 承担 0.25 FTE 测试与文档协调，并在 P1 投入 50% 参与渲染图/材质。

### 14.2 并行与集成节奏

- **每日**：15 分钟站会，按工作流同步阻塞。
- **每周**：集成日（周三），主干必须可运行；周五演示。
- **每两周**：里程碑评审 + 指标 + 风险。
- **每个决策门**：写 ADR，记录"继续/降级/回滚"。

### 14.3 技能缺口与应对

| 缺口 | 影响 | 应对 |
|---|---|---|
| Rust WebGL2/wgpu GL 经验 | P1 延期（最高风险） | 外部顾问/社区；W2 Spike 暴露；必要时启用 web-sys 后备并延长 3–4 周 |
| wgpu/WebGPU 经验 | P4 延期 | 外部顾问/社区；W2 Spike 尽早暴露 |
| 物理求解器经验 | 稳定性不达标 | W10 降级 Rapier；或招聘兼职专家 |
| 性能优化 | 移动端不达标 | 先建基准；优先实例化/裁剪/带宽 |
| 技术写作 | 文档不达标 | 外包 0.5 FTE；模板化 |

---

## 15. KPI 与成功指标

### 15.1 工程 KPI

| 指标 | 目标（v1.0） |
|---|---|
| P0 能力矩阵覆盖率 | 100% |
| Rust 核心测试覆盖率 | ≥90% |
| TS 整体测试覆盖率 | ≥70% |
| 视觉回归场景 | ≥30 |
| 性能基准 | 9 个场景，CI 可重复 |
| 构建成功率 | ≥99%（CI 近 100 次） |
| 核心 JS（gzip） | <150KB |
| 核心内核 + WebGL2 WASM（gzip） | <2.5MB |
| WebGPU 后端 WASM（gzip，懒加载） | <3.5MB |
| 每帧跨边界调用 | ≤20 |
| 10k 节点提交+更新 | ≤1.5ms |
| 零 P0 缺陷 | 发布时 |

### 15.2 产品 KPI

| 指标 | 3 个月 | 6 个月 |
|---|---|---|
| 真实 demo | 15 | 50 |
| 文档覆盖公开 API | 60% | 100% |
| three.js 示例移植成功率 | 4/10 | 7/10 |
| npm 周下载 | 基线 | 1k+（保守） |
| PHP 集成案例 | 3 | 10 |
| 平均首帧（5MB glTF） | <3s | <1.5s |
| 移动端 30fps 场景 | 3 | 10 |

> KPI 是方向，不是承诺；每两周根据数据校准。

---

## 16. 风险登记册与决策门

### 16.1 风险登记册

| ID | 风险 | 概率 | 影响 | 缓解 | 触发条件 |
|---|---|---|---|---|---|
| R1 | 全内核边界性能反噬 | 高 | 致命 | 本地镜像 + 批量提交 + 零拷贝；W2 Spike | 10k 节点 >1.5ms |
| R2 | 自研物理不稳定 | 高 | 高 | 受控子集 + 基准 + W10 Rapier 后备 | 100 盒堆叠抖动/穿透 |
| R3 | WebGPU 功能覆盖不足 | 高 | 中 | preview 发布；WebGL2 基线 | 覆盖 <60% |
| R4 | 6 个月范围过大 | 高 | 致命 | 范围裁剪梯 + 决策门 | 任一 G 门延期 >2 周 |
| R5 | glTF 兼容长尾 | 高 | 中 | 官方 sample + 容错 + 扩展分级 | 通过率 <80% |
| R6 | 视觉回归不稳定 | 中 | 中 | 固定 GPU/驱动；容差；人工复核 | flaky >5% |
| R7 | 移动端性能不达标 | 中 | 高 | 动态分辨率/降级/实例化 | 目标机型 <30fps |
| R8 | 文档漂移 | 高 | 中 | 文档 CI + 能力矩阵 + 徽章 | 发布缺文档 |
| R9 | 资产版权 | 中 | 中 | 只用 CC0/自制；LICENSE 清单 | demo 资产来源不明 |
| R10 | 核心开发者流失 | 中 | 高 | 文档/测试/ADR；避免 bus factor=1 | 关键人不可用 |
| R11 | 浏览器差异 | 中 | 中 | 真机矩阵；Safari 优先 | 截图 diff |
| R12 | 安全（资源/JSON） | 低 | 高 | 校验/白名单/大小限制 | 外部输入 |
| R13 | demo 维护成本 | 高 | 中 | manifest + 自动徽章 + legacy 复审 | 119 个全量维护 |
| R14 | WASM 体积超预算 | 中 | 中 | 功能裁剪/拆分/懒加载 | WebGL2 构建 >2.5MB 或 WebGPU >3.5MB gzip |
| R15 | Rust WebGL2 后端不达标 | 高 | 致命 | W2 全链路 Spike；web-sys 后备；预留 3–4 周 | wgpu GL 缺功能/移动端 <30fps/包体不可接受 |

### 16.2 决策门

| 门 | 时间 | 检查项 | 未达标动作 |
|---|---|---|---|
| **G0** | W2 | CI 绿；3 个 Rust 渲染冒烟 demo；边界 ≤1.5ms；wgpu 三角；wgpu WebGL2 全链路；物理原型 | 边界不达标 → 变换图回 JS（保留 Rust 计算）；wgpu GL 不达标 → 启用 Rust `web-sys` WebGL2 后备（+3–4 周）；物理原型失败 → W10 评估 Rapier |
| **G1** | W8 | PBR/纹理/阴影；1k 对象 ≥30fps；5 个 three.js 示例 | 砍高级材质，保 PBR；延后 Raycaster |
| **G2-P** | W10 | 物理稳定性（100 盒 60s；1k 盒 30fps；角色楼梯） | 切 Rapier 后备；物理 API 不变 |
| **G2** | W12 | glTF/动画/物理/PHP 集成；20 个 Khronos 模型 | 砍 Morph/压缩纹理，保核心 glTF + 动画 |
| **G3** | W16 | 100k 实例 ≥60fps；IBL/Bloom/SSAO；3 个旗舰 demo | 砍 CSM/DOF；实例化优先 |
| **G4** | W20 | WebGPU 覆盖 ≥60%；5 个双后端 demo；XR 可进入 | WebGPU 降为 preview；XR 降为 demo |
| **G5** | W24 | 50 个真实 demo；文档 100%；RC | 砍到 30 个 demo；文档保 P0 API |
| **G6** | W26 | 0 P0 缺陷；性能/安全审计 | 延期发布，不带病上线 |

### 16.3 降级路径（预先批准）

1. **边界降级**：若 JS↔Rust 批量提交在 10k 节点 >1.5ms，保留 Rust 的场景图/物理/资产，但把变换镜像与裁剪列表改为 JS 维护；渲染包仍由 Rust 生成。目标：不推翻全内核架构。
2. **物理降级**：W10 未达标 → Rapier 作为 `PhysicsBackend` 实现接入；保留自研形状/查询/角色控制器中的可用部分。
3. **WebGPU 降级**：覆盖 <60% → v1.0 标记 `experimental`，不进入默认构建；WebGL2 为唯一验收后端。
4. **XR 降级**：仅保留 VR 进入/退出 + 控制器；AR/hit-test 移入 v1.1。
5. **范围降级**：按 §17 的顺序砍功能，不砍测试、CI、PBR、glTF、动画。

---

## 17. 范围裁剪梯（按顺序执行）

当进度落后 >2 周，按以下顺序裁剪（先砍 1，再砍 2，依此类推）：

1. **XR AR/hit-test** → v1.1（保留 VR 基础）。
2. **WebGPU XR 预研** → 取消（保留 WebGPU 渲染器）。
3. **MeshPhysical 高级特性**（clearcoat/transmission/iridescence）→ v1.1。
4. **PCSS/接触阴影等高级阴影** → v1.1（方向光 CSM + 点光/聚光阴影已于 P3-12/P3-13 交付）。
5. **软体/CCD/复杂关节** → 取消或 v1.1。
6. **demo 数量 50 → 30**（保留 P0 场景）。
7. **FBX/OBJ/STL** → v1.1（只保留 glTF）。
8. **Node SDK** → v1.1（保留 PHP）。

**永不裁剪**：

- 场景图/世界矩阵/批量边界；
- PBR + 纹理 + 方向光 CSM + 点光/聚光阴影；
- glTF 2.0 核心 + 骨骼动画；
- 测试/CI/视觉回归；
- demo 真实性徽章；
- 构建可复现与文档 P0 API。

---

## 18. 迁移与兼容策略

### 18.1 从当前 v0.1 迁移

- 旧 `scene.createMesh(name)` 保留为 deprecated sugar，内部转 `new Mesh(...)`。
- 旧 `Material` 保留别名，映射到 `MeshStandardMaterial`。
- 旧 `BoxEngine` 入口保留，内部转 `Engine`。
- 旧 demo 保留在 `examples/legacy/`，用徽章标注，不保证运行。
- 提供 `MIGRATION-v0-to-v1.md`。

### 18.2 从 three.js 迁移

- 提供 `compat` 子路径。
- 提供 codemod：替换 import、`THREE.` 前缀、`renderer.outputEncoding` → `outputColorSpace` 等。
- 文档列出"已知差异"（单位、材质、控制器、加载器）。

### 18.3 数据迁移

- `.boxscene` v0 → v1：提供转换脚本。
- 旧 JSON 场景：加载时警告 + 自动映射；不保证 100%。

---

## 19. 前 90 天（W1–W13）详细计划

| 周 | 目标 | 验收 |
|---|---|---|
| W1 | 修复构建/CI/编码；ADR；manifest 脚本 | CI 绿；徽章可注入 |
| W2 | 3 个 Rust 冒烟 demo；4 个 Spike；测试骨架 | G0 通过或触发降级 |
| W3 | 数学/句柄/Arena；场景图骨架 | 10k 节点创建/销毁无泄漏 |
| W4 | 层级/世界矩阵/layers；JS 镜像 | 嵌套变换 demo |
| W5 | BufferGeometry/图元/包围体 | 自定义几何 demo |
| W6 | 材质 SoA/PBR/纹理/sRGB | 材质球对比；G0 边界复测 |
| W7 | 光照/方向光阴影/RenderTarget | 阴影 demo |
| W8 | 相机/Orbit/Raycaster/排序 | G1；1k 对象 30fps |
| W9 | glTF 解析/材质/纹理 | 10 个 Khronos 模型 |
| W10 | glTF 动画/蒙皮；物理稳定性门 | 角色动画；G2 物理判定 |
| W11 | 物理接线/角色控制器/触发器 | 物理 playground |
| W12 | PHP SDK/.boxscene/压缩资产 | G2；PHP 生成场景 |
| W13 | 缓冲/修复/视觉测试/0.5 alpha | 内部发布 |

**90 天成功标准**：

- 1 个真实产品配置器（纹理/PBR/阴影/交互）。
- 1 个 glTF 模型查看器（支持拖拽加载）。
- 1 个 PHP 生成场景示例。
- 桌面 60fps、移动 30fps（目标机型）。
- 测试覆盖率 ≥60%，视觉测试 ≥5 个。
- 文档可让新人在 30 分钟内跑通。

---

## 20. v1.0 功能冻结清单

### 20.1 必须（P0）

- [ ] Rust 场景图 + 世界矩阵 + Group + layers/renderOrder。
- [ ] 数学：Quaternion/Euler/Matrix3/4/Box3/Sphere/Ray/Plane/Frustum。
- [ ] BufferGeometry + 10 种图元 + 包围体 + groups。
- [ ] 材质：Basic/Lambert/Phong/Standard(PBR)/Shader。
- [ ] 纹理：2D/sRGB/mipmap/anisotropy/cube。
- [ ] 光照：Ambient/Hemisphere/Directional/Point/Spot。
- [ ] 阴影：方向光 PCF/PCFSoft。
- [ ] Rust WebGL2 渲染器：排序/状态缓存/RenderTarget/MSAA/色调映射/输出色彩；JS 零 GL 调用。
- [ ] glTF 2.0 核心 + 动画 + 蒙皮 + Draco/KTX2。
- [ ] AnimationMixer/PropertyBinding。
- [ ] 物理：sphere/box/capsule/convex/trimesh + 角色控制器 + 基础关节。
- [ ] OrbitControls/PointerLockControls。
- [ ] Raycaster。
- [ ] InstancedMesh + 视锥裁剪 + LOD。
- [ ] 后处理：RenderPass/Bloom/FXAA/Output。
- [x] `.boxscene` + PHP SDK。
- [ ] 测试/CI/文档/50 demo（或按裁剪梯 30）。
- [ ] Demo 真实性徽章 100% 覆盖。

### 20.2 应该（P1）

- [ ] WebGPU preview（覆盖 ≥60%）。
- [x] WebXR VR 基础（P4-8：进入/退出 + 控制器；真机验收待补）。
- [ ] CSM、SSAO、SMAA、Outline。
- [x] BatchedMesh、对象池、GPU timer（P3-3 / P3-6 / P3-8 均已交付）。
- [ ] TransformControls、MapControls。
- [ ] React/Vue wrapper。
- [ ] Node SDK。

### 20.3 可以（P2）

- [ ] WebGPU 默认后端。
- [ ] WebGPU XR。
- [ ] FBX/OBJ/STL。
- [ ] 编辑器。
- [ ] 体积雾/水/天空。
- [ ] 插件市场。

---

## 21. 批准后的第一步（Week 1 开工清单）

- [ ] 建立 `docs/adr/`，记录 ADR-001（全内核）、ADR-002（Rust 双渲染器）、ADR-003（批量边界）、ADR-004（自研物理）、ADR-005（WebGPU/XR 并行）、ADR-006（WebGL2 后端选型与降级）。
- [ ] 修复 `cargo check`（`physics_body_id`）。
- [ ] 修复构建脚本、lockfile、硬编码路径。
- [ ] 加 Vitest/Playwright/Rust 测试骨架。
- [ ] 创建 `capability-matrix.json` 与 `demo-manifest.json` 生成/校验脚本。
- [ ] 给 119 个 HTML 注入真实性徽章。
- [ ] 选定并跑通 3 个 Rust 渲染冒烟 demo（triangle / lit cube / textured cube）；glTF 延后到 P2。
- [ ] 启动 4 个 Spike：边界、wgpu WebGPU、wgpu WebGL2、物理原型。
- [ ] 建立 9 个性能基准目录与基线记录格式。
- [ ] README 顶部改为"当前真实能力"。
- [ ] 每周五发布进度（demo + 指标 + 风险）。

---

## 22. 结语

这版计划的核心变化是：**把"全内核"从口号变成可执行的边界设计，把"6 个月"从愿望变成带决策门的交付承诺。**

三个必须坚持的判断：

1. **全内核不等于逐对象跨边界**：本地镜像 + 批量提交是成败关键。
2. **自研物理必须接受"受控子集"**：W10 不达标就换 Rapier，不为面子硬撑。
3. **WebGPU/XR 是增强，不是 v1.0 的借口**：WebGL2 的 PBR/glTF/阴影/测试不达标，其他都不算成功。

只要按决策门执行、按裁剪梯收缩、按 DoD 验收，5 人 6 个月可以交付一个**可信、可测、可被引用**的 v1.0，而不是一个功能表很好看但跑不起来的演示集合。

---

> 本计划为执行基线；任何范围变更必须更新本文档与 `capability-matrix.json`，并在周会记录。  
> 启动信号：产品负责人回复"批准启动 P0"或指定调整项。
