# `.boxscene` v1 — 场景格式规范与安全策略

- 状态：**已交付（2026-12-09，P2-D1/D2/D3/D4；2026-12-15/17 增加贴图 `map` / UV 变换与旋转 / `loadBoxScene`）**
- 关联：[计划 §3.8 / §P2-D](../plan/2027-ENGINE-PRODUCT-PLAN.md)、[ADR-007 不兼容旧格式](adr/0007-drop-boxuniverse-compat.md)、[Spike 4 物理](spikes/004-physics.md)
- 参考实现：
  - Rust：`crates/boxengine-format/src/lib.rs`（WASM 运行时使用）
  - TypeScript：`js/src/format/boxscene.ts`（Node SDK / 页面生成器使用）
  - PHP：`php/src/SceneBuilder.php`（生成侧结构校验）
- 夹具：`testdata/boxscene/cases.json`（**41 条**，Rust 与 TS 必须给出相同的 `ok` 与错误码）

> 设计目标：**确定性、可 diff、可签名、可版本迁移**；非法输入必须给出
> 结构化错误（`code` + `path` + `message`），未知字段只警告不崩溃。

---

## 1. 文档结构

```jsonc
{
  "version": "1.0",                       // 必填，仅接受 "1.0"
  "meta":   { "generator": "boxengine-node/1.0", "created": "2026-12-09T00:00:00Z" },
  "engine": { "minVersion": "1.0" },      // 可选；更高次版本 → 警告/错误
  "scene":  { "background": "#0b1020", "environment": "env/studio.hdr",
              "nodes": [], "lights": [], "cameras": [] },
  "assets": { "baseUrl": "assets/", "files": [ /* 见 §5 */ ] }
}
```

### 1.1 节点（`scene.nodes[]`）

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | string | 必填；`[A-Za-z0-9_][A-Za-z0-9_.:-]*`，长度 ≤64；与灯光/相机**共享 id 空间** |
| `type` | `"Group"` \| `"Mesh"` | Group 不绘制，只承载层级变换 |
| `transform.position` | `[f32; 3]` | 默认 `[0,0,0]` |
| `transform.rotation` | `[f32; 3]` | **弧度**，XYZ 欧拉序 |
| `transform.scale` | `[f32; 3]` | 默认 `[1,1,1]`；每轴非零且 `\|v\| ≤ 1e6` |
| `geometry` | object | Mesh 必填，Group 禁止 |
| `material` | object | 可选 |
| `children` | `string[]` | 子节点 id；禁止重复、禁止环 |
| `visible` | bool | 默认 `true` |
| `castShadow` | bool | 默认 `true`；`false` 时该节点不写入阴影贴图（对应引擎 `set_cast_shadows`） |
| `receiveShadow` | bool | **识别但忽略**（v1 的接收由灯光级开关驱动）→ 警告 `shadow_flags_ignored` |

### 1.2 几何（`geometry`）

`{ "kind": "...", "params": [...] }`；参数必须为**正有限数**，长度由 kind 决定：

| kind | params | 换算到引擎图元（单位图元 → 缩放） |
|---|---|---|
| `box` | `[w, h, d]` | `[w, h, d]`（单位立方体） |
| `sphere` | `[radius]` | `[2r, 2r, 2r]`（图元半径 0.5） |
| `plane` | `[width, depth]` | `[w, 1, d]`（XZ 平面，法线 +Y） |
| `cylinder` | `[radius, height]` | `[2r, h, 2r]`（图元半径 0.5、高 1） |
| `cone` | `[radius, height]` | `[2r, h, 2r]` |
| `capsule` | `[radius, totalHeight]` | `[2r, h, 2r]`（图元半径 0.25、总高 1；要求 `h ≥ 2r`） |
| `torus` | — | ❌ **不在 v1**（引擎有图元，但 `.boxscene` 不接受；用 JS `create_mesh`） |

最终缩放 = `geometryScale(kind, params) × transform.scale`。

### 1.3 材质（`material`）

| 字段 | 类型 | 默认 |
|---|---|---|
| `kind` | `basic` \| `lambert` \| `phong` \| `standard` | `standard` |
| `color` | `#rgb` / `#rrggbb` | `#ffffff` |
| `opacity` | 0..1 | `1` |
| `roughness` | 0..1 | `0.8` |
| `metalness` | 0..1 | `0` |
| `emissive` | `#rgb` / `#rrggbb` | `#000000` |
| `alphaTest` | 0..1 | `0`（关闭；`> 0` 走逐片元 cutout，幸存片元写深度并投射镂空阴影） |
| `map` | asset id | — | 引用 `assets.files` 中的 `png` / `jpg` / `jpeg` 贴图；需先以同名 `upload_texture()` 上传，或用 `loadBoxScene()` 自动完成 |
| `uvRepeat` | `[u, v]`，有限数 | `[1, 1]` | 顶点阶段采样前 `uv * repeat + offset` |
| `uvOffset` | `[u, v]`，有限数 | `[0, 0]` | 同上；阴影/cutout/XR 路径共用同一变换 |
| `uvRotation` | 弧度（有限数） | `0` | 绕 `uvCenter` 旋转（与 three.js `texture.rotation` 同向） |
| `uvCenter` | `[u, v]`，有限数 | `[0, 0]` | 旋转轴心（three.js `texture.center`） |

> 采样变换顺序与 three.js `Texture.updateMatrix` 一致：先绕 `uvCenter` 旋转，
> 再乘 `uvRepeat`，最后加 `uvCenter + uvOffset`；阴影/cutout/XR/depth 预通道共用同一变换。
>
> v1 支持**基础色栅格贴图**（`map` + `uvRepeat`/`uvOffset`/`uvRotation`/`uvCenter`）；不支持法线贴图、
> 粗糙度/金属度/自发光贴图与自定义 sampler（固定 `repeat` + `linear`）。
> `opacity` 写入颜色 alpha 走透明混合，`alphaTest` 走 cutout（阴影/SSAO/DOF 深度同步，
> 镂空区域同样从阴影贴图剔除）。

### 1.4 灯光（`scene.lights[]`）

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | string | 同节点 id 规则 |
| `type` | `directional` \| `point` \| `spot` \| `hemisphere` | |
| `color` | hex | |
| `intensity` | 0..1e6 | |
| `position` | `[f32;3]` | 灯光节点位置 |
| `direction` | `[f32;3]`（非零） | 可选；缺省沿用引擎默认 `-Z` |
| `range` | 0..1e7 | point/spot 衰减半径 |
| `angle` | (0,180) 度 | spot 外锥角；内锥取 `0.6 × angle` |
| `castShadow` | bool | **v1 支持**：任一方向光/点光/聚光置 true → 开启全局阴影通道（每帧最近 1 个点光 + 1 个聚光投影） |

上限 **8 盏**（与 shader 槽位一致）。

### 1.5 相机（`scene.cameras[]`）

`type` 必须是 `perspective`；`fov ∈ (0,180)`；`near > 0`；`far > near`；
`position` 与 `target` 必填且不得重合。v1 只应用第一台相机。

---

## 2. 校验契约

### 2.1 错误（阻塞）

| code | 触发条件 |
|---|---|
| `invalid_json` | JSON 语法错误（`path = "$"`） |
| `invalid_root` | 顶层不是对象 / 缺少 `scene` |
| `missing_version` / `invalid_version` / `unsupported_version` | `version` 缺失、非字符串、非 `"1.0"` |
| `engine_version_unsupported` | `engine.minVersion` 高于本构建（同主版本高次版本降级为警告） |
| `too_many_nodes` / `too_many_lights` / `too_many_cameras` / `too_many_assets` | 超过 4096 / 8 / 8 / 256 |
| `invalid_id` / `duplicate_id` | id 不合法 / 跨 nodes·lights·cameras 重复 |
| `unknown_node_type` | `type` 不是 `Group`/`Mesh` |
| `missing_geometry` / `geometry_not_allowed` | Mesh 缺几何 / Group 带几何 |
| `unsupported_geometry` | kind 不在 §1.2（含 `torus`） |
| `invalid_geometry_params` | 参数个数、正负性、胶囊高度不合法 |
| `invalid_transform` / `invalid_visible` | 向量/缩放/`visible` 类型错误 |
| `unknown_child` / `duplicate_child` / `cyclic_hierarchy` | 子引用悬空、重复、成环 |
| `invalid_color` / `invalid_material` / `invalid_background` | 颜色/材质/背景非法 |
| `invalid_light` / `invalid_light_type` | 灯光字段或类型非法 |
| `invalid_field_type` | 通用类型错误（相机、`meta`、`engine`、`assets` 结构等） |
| `invalid_asset_url` / `unsafe_asset_url` | url 为空/超长/含逃逸 |
| `duplicate_asset_id` / `unsupported_asset_type` / `asset_too_large` / `assets_too_large` / `invalid_sha256` | 资产清单问题 |
| `invalid_texture` | `material.map` 不是合法 asset id / `uvRepeat`·`uvOffset`·`uvCenter` 不是 2 个有限数 / `uvRotation` 不是有限数 / `map` 指向非 `png`·`jpg`·`jpeg` 资产 |
| `unknown_asset` | `material.map` 引用了 `assets.files` 中不存在的 id（或完全没有资产清单） |

### 2.2 警告（不阻塞）

| code | 含义 |
|---|---|
| `unknown_field` | 未知字段被忽略（向前兼容） |
| `shadow_flags_ignored` | 节点级 `receiveShadow` 在 v1 忽略（`castShadow` 已生效） |
| `environment_unsupported` | 声明了 `scene.environment`，但 v1 不渲染 HDR 环境贴图 |
| `asset_size_unknown` | 资产未声明 `bytes`，由加载器自行限流 |
| `engine_version_unsupported` | 同主版本、更高次版本 |

### 2.3 双端一致性

`testdata/boxscene/cases.json` 是唯一事实来源：

```powershell
cargo test -p boxengine-format        # Rust：41 条夹具 + 10 项专项
npm --prefix js test                  # TS：41 条夹具 + 9 项专项（50 项）
```

两侧对每条夹具断言**相同的 `ok`、相同的错误码集合、相同的警告码集合**，
且每条 issue 必须带非空 `path` 与 `message`。

---

## 3. 运行时 API（WASM）

| API | 说明 |
|---|---|
| `boxscene_validate(json)` | 返回 `{ok, errors, warnings}` JSON，**不改变引擎状态** |
| `boxscene_load(json)` | 校验 → 清空场景 → 应用节点/层级/灯光/相机/材质/背景/阴影；失败时抛出同结构 JSON，**且不改动状态** |
| `boxscene_warnings()` | 最近一次 load 的非阻塞警告（`"$path: message"`） |
| `boxscene_missing_textures()` | 最近一次 load 引用、但尚未以同名上传的贴图 asset id 列表（空数组 = 全部绑定成功） |
| `create_group(name)` | 空 Group 节点（不绘制、不可拾取） |
| `set_camera_clip(near, far)` | `.boxscene` 的相机裁剪面 |
| `set_material_emissive(name, r, g, b)` | 自发光颜色 |
| `set_uv_transform(name, repeat_x, repeat_y, offset_x, offset_y)` | per-material UV repeat/offset（`boxscene_load` 应用 `uvRepeat`/`uvOffset`） |
| `set_uv_rotation(name, rotation, center_x, center_y)` | per-material UV 旋转（弧度）与轴心；`boxscene_load` 应用 `uvRotation`/`uvCenter` |
| `uv_rotation(name)` | 读取 `[cos, sin, center_x, center_y]` |

载入顺序：`clear_scene` → 背景色 → 相机 → 节点（几何缩放 × 变换，材质 → 贴图绑定/UV 变换）→
父子链接 → 灯光 → 阴影开关。`boxscene_load` 只绑定**已上传**的同名贴图；
异步加载请使用 `loadBoxScene()`（见 §4.4）。

---

## 4. SDK

### 4.1 Node（`@boxuniverse/boxengine/node`）

```js
import { SceneBuilder, renderPage } from '@boxuniverse/boxengine/node';

const scene = new SceneBuilder()
  .background('#0b1020')
  .addBox('ground', [24, 0.5, 16], { position: [0, -0.25, 0] })
  .addDirectionalLight('sun', { position: [5, 10, 6], intensity: 2.6, castShadow: true })
  .setCamera('main', { position: [9, 6, 13], target: [0, 1, 0], fov: 48 });

await fs.promises.writeFile('scene.html', renderPage(scene, {
  wasmPath: '../../pkg/boxengine_wasm.js',
}));
```

- `build()` 幂等；`buildValidated()` / `toJSON()` 在非法文档上抛 `BoxSceneError`（带 `issues`）。
- 重新生成提交产物：`npm --prefix js run build:js && node tools/build-boxscene-demos.mjs`

### 4.2 PHP（`php/`）

```php
<?php
require __DIR__ . '/../autoload.php';

use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

echo Engine::page(
    (new SceneBuilder())->addBox('cube', [1, 1, 1]),
    ['title' => 'My scene', 'wasmPath' => './boxengine_wasm.js']
);
```

- 一行生成完整可交互页面；页面内联 `.boxscene`（HTML 安全转义）并调用 `boxscene_load`。
- 提交样例：`basic`（6 节点 / 2 灯，`php/examples/basic.php`）、`boxscene`（跨语言基准，9 节点 / 3 灯，`php/examples/boxscene.php`）、`showcase`（六种图元 + 内联旋转动画，9 节点 / 3 灯，`php/examples/showcase.php`）与画廊 `examples/php/index.html`（`php/examples/gallery.php`，仅静态导航）。
- 动态路由 `php/examples/router.php` 提供 `/`、`/basic`、`/boxscene`、`/showcase`、`/health`、`/samples.json`，其余路径交内置服务器静态文件；启动方式见 [`php/README.md`](../php/README.md)。
- 重新生成提交产物：`php php/examples/basic.php && php php/examples/boxscene.php && php php/examples/showcase.php && php php/examples/gallery.php`
- 测试：`php php/tests/run.php`（29 项，无 Composer 依赖，含路由/画廊/漂移/UTF-8 检查）

### 4.3 跨语言一致性

- `js/tests/node-sdk.test.ts` 断言 **PHP 与 Node 构建出的 `scene` / `assets` 完全相等**，
  且 PHP 的 JSON 能通过 TS 校验器。
- `js/e2e/sdk-demos.spec.ts` 断言两个提交页面在真实浏览器中：
  `ok=true`、0 警告、`objectCount=12`、`lightCount=3`、相机 `(9,6,13)`、
  非法文档被 `boxscene_validate`/`boxscene_load` 拒绝且**场景未被改动**、
  Group `props` 存在但不绘制，以及真实像素（≥10 色、前景 ≥5%、绘制 <100ms）。

### 4.4 浏览器贴图加载（`loadBoxScene`）

```js
import init, { BoxEngineWasm } from '@boxuniverse/boxengine/wasm';
import { loadBoxScene } from '@boxuniverse/boxengine';

await init();
const engine = new BoxEngineWasm('stage');
engine.initialize();

const scene = await (await fetch('scene.boxscene.json')).json();
const report = await loadBoxScene(engine, scene, {
  // 可选：覆盖 assets.baseUrl；默认用文档里的值
  baseUrl: '/assets/',
});

console.log(report.textures, engine.boxscene_missing_textures());
```

流程：TS 校验 → 只抓取 `material.map` 引用的资产（`png`/`jpg`/`jpeg`）→
校验 `bytes`/`sha256` → `createImageBitmap`/2D canvas 解码为 RGBA8 →
`upload_texture(assetId, …)` → `boxscene_load()` 绑定 `map` 并应用 UV（含旋转/中心点）→
返回 `{scene, textures, warnings, missingTextures}`。

- 复用：同名贴图已上传时默认跳过下载（`reuseTextures: false` 强制重传）。
- 失败：抛 `BoxSceneLoadError`（`code` + `assetId`），并清理本次已上传的贴图。
- 可注入 `fetch` / `decode` / `signal`，便于 Node 与离线测试。
- 示例：`examples/rust/boxscene-texture.html` + `boxscene-texture.scene.json`；
  贴图夹具由 `node tools/make-boxscene-texture.mjs` 生成（64×64 RGBA，含透明边框）。

---

## 5. 资产与安全策略（P2-D4）

```jsonc
"assets": {
  "baseUrl": "assets/",            // 允许相对或根相对（`/assets/`）
  "files": [
    { "id": "checker", "url": "checker.png", "type": "png",
      "bytes": 16516,                // 可选；缺失 → 警告
      "sha256": "…" }              // 可选；64 位十六进制
  ]
}
```

材质通过 `"map": "checker"` 引用资产 id；`loadBoxScene()` 会校验声明的大小与
`sha256` 后再上传。仅 `png` / `jpg` / `jpeg` 可作为 `material.map`；
`hdr` / `glb` / `ktx2` 等资产类型仍可声明，但不能被材质贴图引用（`invalid_texture`）。

**URL 规则**（Rust / TS / PHP 三端一致）：

- 必须是相对路径（`baseUrl` 可根相对），**拒绝绝对路径**与 `//host` 协议相对；
- 拒绝任何 scheme（`http:` / `file:` / `data:` / 盘符 `C:`）；
- 拒绝 `\`、控制字符（含 NUL）、`.` / `..` 路径段；
- **百分号解码一次后重新检查**（`%2e%2e/`、`%2f` 同样拒绝）；
- 单条 url ≤ 256 字符（`baseUrl` ≤ 512）。

**数量 / 体积上限**：单文件 64 MiB、清单合计 256 MiB、资产条目 ≤ 256。

**加载器策略**：

| | `php/src/AssetLoader.php` | `js/src/node/assets.ts` |
|---|---|---|
| 本地读取 | `realpath` 归一 + 前缀包含检查（含符号链接逃逸） | 同左 |
| 扩展名白名单 | ✅ `allowedExtensions` | ✅ 同 |
| 读取前 `filesize` 上限 | ✅（读后二次校验） | ✅（`stat` + 读后校验） |
| 清单总量上限 | ✅ `maxTotalBytes` | ✅ |
| 远程 URL | ❌ 直接 `remote_blocked`（无网络面 → 无超时/SSRF 面） | 默认 `remote_blocked`；`allowRemote` + `allowedHosts` 才开启 |
| 超时 | 不适用（本地读） | `timeoutMs`（默认 10s）经 `AbortController` 中断 |
| SSRF | 通过"只读本地"规避 | 私网/回环地址默认拒绝（`allowPrivateHosts` 仅测试/内网） |

恶意输入用例：`js/tests/node-sdk.test.ts`（34 项）与 `php/tests/run.php`（29 项）。

---

## 6. 已知边界（**不要**当成已实现）

- ❌ `.boxscene` 不含动画、蒙皮、自定义几何（glTF 仍是唯一入口）；贴图仅支持
  **基础色栅格图**（`map` + `uvRepeat`/`uvOffset`/`uvRotation`/`uvCenter`），
  不含法线/粗糙度/金属度/自发光贴图。
- ❌ 不渲染 `scene.environment`（HDR/IBL 属 P3），仅警告。
- ❌ `torus` 几何不进格式；圆柱/球的物理仍是 AABB 近似（见 Spike 4）。
- ❌ 节点级 `receiveShadow` 仍被忽略；v1 的接收由**灯光级全局阴影**驱动
  （方向光 + 每帧最近的 1 个点光/1 个聚光）；`castShadow` 已逐对象生效。
- ❌ v1 只应用第一台相机，`up` 不可配置。
- ⚠️ 未实现 HMAC 签名（格式已按"可 diff、可签名"设计，签名属后续工具链）。
- ⚠️ WebGPU 后端的 `.boxscene` 载入待 P4（格式与校验完全后端无关）。

---

## 7. 验收记录（2026-12-17）

| 项 | 结果 |
|---|---|
| Rust 校验器 | ✅ `boxengine-format` **10 项**（41 夹具 + 专项） |
| TS 校验器 | ✅ `js/tests/boxscene.test.ts` **50 项**；`js/tests/boxscene-load.test.ts` **14 项** |
| Node SDK / 资产安全 | ✅ `js/tests/node-sdk.test.ts` **34 项** |
| PHP SDK / 资产安全 | ✅ `php/tests/run.php` **29 项**（含路由、画廊、提交产物漂移与 UTF-8 检查） |
| 跨语言一致 | ✅ PHP 与 Node 的 `scene`/`assets` 深度相等；PHP JSON 通过 TS 校验器 |
| 浏览器 e2e | ✅ `js/e2e/sdk-demos.spec.ts` **5 项**：12 对象 / 3 灯光 / 阴影开启（含点光/聚光投影）/ 1998 色 / 前景 46.5% / 绘制 0.2ms；贴图页 `texture_count=1`、UV `[2,2,0.25,0.25]`、旋转 `[cos30°, sin30°, 0.5, 0.5]`、cutout 0.5、2605 色 / 前景 47.0% / 绘制 0.3ms；`js/e2e/php-samples.spec.ts` **6 项**：路由器动态 `/basic`（8 对象 / 2 灯 / 1175 色）、`/boxscene`（12 对象 / 3 灯 / 1987 色）、`/showcase`（12 对象 / 3 灯 / 2,084–2,104 色 + 旋转动画）、`/health`/`/samples.json`/404 与静态画廊/页面 |
| WASM 体积 | ✅ **2484 KB**（预算 2560 KB，余量 76 KB） |
| demo 清单 | ✅ 205 页 / 192 demo（74 real，2026-12-22 复算），`examples/php/index.html` 归类 `aux` / `php-gallery`，`examples/rust/boxscene-texture.html` 判定 `real` |