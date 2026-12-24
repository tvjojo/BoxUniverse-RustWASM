# BoxEngine PHP SDK

> P2-D2 交付（2026-12-09）。PHP 是 **`.boxscene` 的服务端生成侧**：构建场景文档、
> 校验、渲染成自包含 HTML 页面；渲染永远发生在浏览器的 Rust/WASM 内核里。

## 一行代码生成可交互场景

```php
<?php
require __DIR__ . '/../autoload.php';

use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

echo Engine::page(
    (new SceneBuilder())
        ->addBox('ground', [24, 0.5, 16], ['position' => [0, -0.25, 0]])
        ->addSphere('ball', 0.8, ['position' => [0, 1.6, 0], 'material' => ['color' => '#3aa0ff']])
        ->addDirectionalLight('sun', ['position' => [5, 10, 6], 'intensity' => 2.6, 'castShadow' => true])
        ->setCamera('main', ['position' => [9, 6, 13], 'target' => [0, 1, 0], 'fov' => 48]),
    ['title' => 'My scene', 'wasmPath' => './boxengine_wasm.js']
);
```

生成的页面：

1. `import init, { BoxEngineWasm } from '<wasmPath>'`（唯一外部依赖）；
2. 内联 `.boxscene` 文档（HTML 安全转义，`<` → `<`）；
3. `engine.boxscene_validate(...)` → 失败时在页面上显示结构化错误；
4. `engine.boxscene_load(...)` → 由 Rust 内核创建网格/层级/灯光/相机/材质；
5. 渲染循环 + HUD + `window.__boxscene` 测试钩子。

## 安装

```powershell
composer require boxuniverse/boxengine      # 使用 Composer 时
```

仓库内**不带 `vendor/`**，因此 SDK 同时提供 `php/autoload.php`（PSR-4 兜底）：

```php
require __DIR__ . '/../autoload.php';   // 等价于 composer 的 vendor/autoload.php
```

要求：PHP ≥ 8.0，`ext-json`。资产读取仅用本地文件系统，不需要 `allow_url_fopen`。

## API

### `SceneBuilder` — 构建 `.boxscene` v1

| 方法 | 说明 |
|---|---|
| `background('#0b1020')` / `environment($url)` | 场景背景 / 环境贴图（v1 只警告） |
| `baseUrl('assets/')` / `asset($url, $type, $opts)` | 资产清单（`id`/`bytes`/`sha256`） |
| `addGroup($id, $opts)` | 空 Group 节点（层级变换） |
| `addBox($id, [w,h,d], $opts)` | 盒子 |
| `addSphere($id, $radius, $opts)` | 球 |
| `addPlane($id, [w,d], $opts)` | XZ 平面 |
| `addCylinder($id, [r,h], $opts)` / `addCone(...)` / `addCapsule(...)` | 其余图元 |
| `addDirectionalLight` / `addPointLight` / `addSpotLight` | 灯光（≤8 盏） |
| `setCamera($id, ['position'=>…, 'target'=>…, 'fov'=>…])` | 透视相机 |
| `$opts['parent']` | 把节点挂到父节点下（父必须先声明） |
| `build()` / `validate()` / `buildValidated()` / `toJson()` | 文档、校验、序列化 |

`validate()` 返回与 Rust / TypeScript **相同的错误码**（`invalid_id`、`duplicate_id`、
`missing_geometry`、`invalid_color`、`unsafe_asset_url`、`asset_too_large`…）。
`buildValidated()` / `toJson()` 在非法文档上抛 `BoxSceneException`（`issues()` 为结构化三元组）。

### `Engine` — 页面渲染

| 方法 | 说明 |
|---|---|
| `Engine::page($scene, $options)` | **静态一行 API**，返回完整 HTML |
| `(new Engine($canvasId))->renderPage($scene, $options)` | 同上（可定制 canvas） |
| `renderCanvas($attrs)` / `renderInitScript($options)` | 只要画布 / 只要引导脚本（嵌入已有页面） |
| `generateSceneScript($scene)` | 追加 `boxscene_load` 片段 |

`$options`：`title`、`canvasId`（必须匹配 `[A-Za-z0-9_-]+`，否则抛异常）、
`wasmPath`、`hud`（默认 true）、`script`（页面末尾追加的模块脚本）。

### `AssetLoader` — 资产安全（P2-D4）

```php
$loader = new BoxEngine\AssetLoader('/srv/app/assets', [
    'maxBytes'         => 64 * 1024 * 1024,   // 单文件上限
    'maxTotalBytes'    => 256 * 1024 * 1024,  // 清单总量上限
    'allowedExtensions' => ['glb', 'png', 'hdr'],
]);

$buffer = $loader->read('env/studio.hdr');       // 路径 + 扩展名 + 大小全部校验
$files  = $loader->readManifest($sceneDocument); // 逐条校验声明的 bytes 与总量
```

策略要点（详见 [`docs/BOXSCENE.md`](../docs/BOXSCENE.md) §5）：

- **只读本地**：带 scheme 的 URL 直接 `remote_blocked`（没有网络面 = 没有超时与 SSRF 面）；
- **路径**：拒绝 `..`、编码后的 `%2e%2e`、`\`、控制字符、绝对路径、盘符；
  `realpath` 归一后必须仍落在 base 目录内（**符号链接逃逸同样拒绝**）；
- **大小**：读取前 `filesize` 上限、读后二次校验、清单总量上限；
- 所有失败都抛 `AssetException`，`code()` 与 Rust/TS 的错误码一致。

## 示例与测试

| 样例 | 生成器 | 提交产物 | 场景规模 | 说明 |
|---|---|---|---|---|
| 基础场景 | `php/examples/basic.php` | `examples/php/basic.html` / `basic.scene.json` | 6 节点 / 2 灯 / 1 相机 | 地面、台座、立方体、球体、圆柱与两盏灯 |
| 完整 `.boxscene` 样例 | `php/examples/boxscene.php` | `examples/php/boxscene.html` / `boxscene.scene.json` | 9 节点 / 3 灯 / 1 相机 | 与 Node SDK 完全一致的跨语言基准（Group 层级、PBR、阴影） |
| Showcase 旋转展台 | `php/examples/showcase.php` | `examples/php/showcase.html` / `showcase.scene.json` | 9 节点 / 3 灯 / 1 相机 | 六种图元、PBR、三盏灯，并注入内联旋转动画脚本（`window.__showcase`） |
| 样例画廊 | `php/examples/gallery.php` | `examples/php/index.html` | — | 中文暗色画廊（仅静态导航，不加载 WASM），列出全部样例与启动命令 |
| 动态路由器 | `php/examples/router.php` | — | — | PHP 内置服务器路由：`/`、`/basic`、`/boxscene`、`/showcase`、`/health`、`/samples.json`；非 GET/HEAD 返回 405 + `Allow`，未知路径 `return false` 交静态文件 |

```powershell
# 重新生成全部提交产物
php php/examples/basic.php
php php/examples/boxscene.php
php php/examples/showcase.php
php php/examples/gallery.php

# 单元/产物漂移测试（29 项，无 Composer / PHPUnit 依赖）
php php/tests/run.php
npm --prefix js run test:php      # 等价入口
```

### 本地启动样例

在仓库根目录执行（先确保 `pkg/boxengine_wasm.js` 已构建，或用 `npm --prefix js run build:wasm` 生成）：

```powershell
# 方式 A：动态路由（直接渲染生成器，不需要先写文件）
php -S 127.0.0.1:8080 php/examples/router.php
# 打开 http://127.0.0.1:8080/            → 样例画廊
#      http://127.0.0.1:8080/basic        → 基础场景
#      http://127.0.0.1:8080/boxscene     → 完整 .boxscene 样例
#      http://127.0.0.1:8080/showcase     → Showcase 旋转展台
#      http://127.0.0.1:8080/health       → {"ok":true,"samples":["basic","boxscene","showcase"]}
#      http://127.0.0.1:8080/samples.json → 样例清单（节点/灯/相机数量与源码路径）

# 方式 B：静态文件（提交产物）
php -S 127.0.0.1:8000
# 打开 http://127.0.0.1:8000/examples/php/index.html
```

路由器还会把 `/basic.html`、`/boxscene.html`、`/showcase.html`、`/index.html` 映射到同名页面，
其余路径（如 `/pkg/boxengine_wasm.js`、`/examples/php/basic.html`）原样交给内置服务器；
不存在的路径返回 404。

`php/tests/run.php` 覆盖：构建器层级/校验/异常、页面生成与 HTML 安全转义、
资产策略（穿越、编码穿越、符号链接、大小、扩展名、清单总量、远程拒绝）、
路由器（GET/HEAD、405 + Allow、JSON 端点）、画廊卡片与命令文本、
**提交产物漂移检查**（生成结果必须与 `examples/php/*` 逐字节一致）以及生成页合法 UTF-8。

浏览器侧证据：

- `js/e2e/sdk-demos.spec.ts`：`examples/php/boxscene.html` 在真实浏览器中
  12 对象 / 3 灯光 / 阴影开启 / 前景 46.5% / 绘制 0.2ms。
- `js/e2e/php-samples.spec.ts`（**6 项**）：通过 `php -S 127.0.0.1:<port> php/examples/router.php`
  启动真实服务器，验证动态 `/basic`（8 对象 / 2 灯 / 1,175 色 / 前景 44.2%）、
  `/boxscene`（12 对象 / 3 灯 / 1,987 色 / 前景 46.5%）、
  `/showcase`（12 对象 / 3 灯 / 2,084–2,104 色 / 前景 44.3%，并确认 `window.__showcase` 旋转推进）、
  画廊与 `/health`/`/samples.json`/404、静态 `/examples/php/index.html` → `boxscene.html`
  及静态 `showcase.html` 动画；全部零 `console.error`。

## 边界

- 生成的是 **`.boxscene` v1**，不含动画、蒙皮、自定义几何（那些走 glTF）；贴图仅支持基础色栅格图（`map` + UV repeat/offset/rotation/center）；
- 不兼容 BoxUniverse 旧格式（[ADR-007](../docs/adr/0007-drop-boxuniverse-compat.md)）；
- `examples/php/index.html` 现为 PHP 样例画廊（`tools/demo-manifest-lib.mjs` 归类为 `aux` / `php-gallery`，不加载 WASM）；`examples/php/*` 下所有场景页均由 PHP SDK 生成。