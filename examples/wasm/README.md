# BoxEngine WASM 示例


<!-- truth-banner:v1 -->
> ⚠️ **历史文档（2026-12 之前），内容未经验证**
>
> 本文件记录的是当时的设计意图与宣称能力。2026-12-01 的审计确认其中多项能力
> **尚未实现或从未接入渲染路径**（例如 WebGPU 后端、glTF、阴影）。请勿以本文档
> 作为实现状态的依据。
>
> - 当前真实能力：[README「已验证可用」](../../README.md) ＋ [capability-matrix.json](../../capability-matrix.json)
> - 完整差距：[与 three.js r187 的差距分析](../../docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)
> - 执行计划：[2027 产品与工程升级计划 v2.2](../../docs/plan/2027-ENGINE-PRODUCT-PLAN.md)
> - 已确认决策：[ENGINE-UPGRADE-2027.md](../../ENGINE-UPGRADE-2027.md)
>
> **2026-12-22 补记**：历史 TS 路径（`boxengine-bundle.js` / `boxengine-browser.js`）现已在
> `js/src/WebGLRenderer.ts` 实现 Cook-Torrance GGX PBR 与 1024² 单方向光阴影（3×3 PCF），
> 见 [`pbr-shadows.html`](pbr-shadows.html) 与根目录 README 的边界说明；本文件其余历史内容仍未经逐条验证。
>
> **2026-12-24 补记**：同一路径已补齐六槽位纹理绑定（albedo/normal/roughness/metallic/emissive/occlusion，
> 逐槽独立 UV `repeat`/`offset`），见 [`texture-pbr.html`](texture-pbr.html) 与
> [`pbr-maps.html`](pbr-maps.html)；像素证据在 `js/e2e/legacy-texture.spec.ts` 与
> `js/e2e/legacy-pbr-maps.spec.ts`。仍无 IBL/alphaMap/切线顶点属性。

---


本目录包含使用BoxEngine WASM引擎的完整示例，展示如何用PHP和JavaScript构建3D Web应用。

## 📁 示例列表

| 示例 | 文件 | 说明 | 难度 |
|------|------|------|------|
| PHP + WASM 基础 | `basic.php` | 用PHP生成场景，WASM渲染 | ⭐ 基础 |
| JS API 基础 | `basic.html` | 直接用JS API调用WASM | ⭐ 基础 |
| 完整Web集成 | `complete.html` | 完整3D应用示例 | ⭐⭐⭐ 高级 |

## 🚀 快速开始

### 1. 查看索引页

```bash
# 运行PHP服务器
php -S localhost:8000

# 或使用Python
python -m http.server 8000

# 然后访问
http://localhost:8000/examples/wasm/index.php
```

### 2. 运行PHP示例

```bash
# 生成HTML文件
php examples/wasm/basic.php

# 用浏览器打开
start examples/wasm/scene.html
```

### 3. 直接打开HTML示例

```bash
# 直接在浏览器中打开
start examples/wasm/basic.html
start examples/wasm/complete.html
```

## 📚 示例详解

### 示例1: PHP + WASM 基础示例

**文件**: `basic.php`

**功能**: 展示如何用PHP SDK生成3D场景数据，然后在浏览器中用WASM引擎渲染。

**核心代码**:

```php
<?php
use BoxEngine\Engine;

// 创建引擎
$engine = new Engine('canvas3d');

// 构建场景
$scene = $engine->scene()
    ->addDirectionalLight('sun', [0.5, 1, 0.3], [1, 0.95, 0.8], 1.5)
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0], 32)
    ->setCamera([10, 8, 10], [0, 0, 0], 45);

// 输出HTML页面
echo $engine->renderPage($scene, ['title' => 'My 3D Scene']);
?>
```

**数据流**:
```
PHP生成JSON → 嵌入HTML → JS加载 → WASM渲染
```

**可复制的代码片段**:

```php
// 创建不同类型的物体
$scene->addBox('name', [width, height, depth], [x, y, z]);
$scene->addSphere('name', $radius, [x, y, z], $segments);
$scene->addCylinder('name', $radius, $height, [x, y, z]);
$scene->addCone('name', $radius, $height, [x, y, z]);
$scene->addTorus('name', $radius, $tube, [x, y, z]);

// 创建不同类型的灯光
$scene->addDirectionalLight('sun', [dx, dy, dz], [r, g, b], $intensity);
$scene->addPointLight('lamp', [x, y, z], [r, g, b], $intensity, $range);
$scene->addSpotLight('spot', [x, y, z], [dx, dy, dz], [r, g, b], $intensity, $range, $angle);

// 设置相机
$scene->setCamera([eyeX, eyeY, eyeZ], [targetX, targetY, targetZ], $fov);
```

---

### 示例2: JS API + WASM 基础示例

**文件**: `basic.html`

**功能**: 直接使用JavaScript/TypeScript API调用BoxEngine WASM引擎。

**核心代码**:

```javascript
import { BoxEngine } from '../../js/src/index.ts';

// 创建引擎
const engine = new BoxEngine('canvas3d');
await engine.initialize();

// 创建场景
const scene = engine.createScene('main');

// 创建相机
const camera = scene.createCamera('main');
camera.setPosition(5, 5, 5);
camera.setTarget(0, 0, 0);
camera.setPerspective(45, 0.1, 1000);

// 创建灯光
const light = scene.createLight('sun', 'directional');
light.setDirection(0.5, 1, 0.3);
light.setIntensity(1.5);

// 创建网格
const cube = scene.createMesh('cube');
cube.setPosition(0, 1, 0);

// 渲染循环
engine.startRenderLoop();
```

**可复制的代码片段**:

```javascript
// 创建物体
const mesh = scene.createMesh('name');
mesh.setPosition(x, y, z);
mesh.setRotation(rx, ry, rz);
mesh.setScale(sx, sy, sz);
mesh.setColor(r, g, b, a);

// 灯光操作
const light = scene.createLight('name', 'directional'|'point'|'spot');
light.setPosition(x, y, z);
light.setDirection(dx, dy, dz);
light.setIntensity(value);
light.setRange(value);

// 场景查询
const names = scene.object_names();
const count = scene.object_count();
const obj = scene.getMesh('name');
scene.removeMesh('name');

// 渲染控制
engine.render();
engine.startRenderLoop();
engine.stopRenderLoop();
```

---

### 示例3: 完整Web集成示例

**文件**: `complete.html`

**功能**: 展示完整的3D Web应用，包含场景管理、属性编辑、导出功能。

**功能特性**:
- 场景创建与清空
- 物体添加与删除
- 属性实时编辑（位置、旋转、缩放、颜色）
- 灯光控制
- 场景导出为JSON

**可复制的代码片段**:

```javascript
// 场景管理
const scene = engine.createScene('main');
scene.clearScene();
scene.destroy();

// 导出场景
const json = engine.exportSceneToJson();
const blob = new Blob([json], { type: 'application/json' });
const url = URL.createObjectURL(blob);

// 物体属性编辑
const mesh = scene.getMesh('name');
const pos = mesh.getPosition();
const rot = mesh.getRotation();
const scale = mesh.getScale();
```

---

## 🔧 集成到你的项目

### 方式1: PHP生成页面

```php
<?php
use BoxEngine\Engine;

$engine = new Engine('canvas3d', [
    'backend' => 'auto',
    'antialias' => true,
]);

$scene = $engine->scene()
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0])
    ->setCamera([10, 8, 10], [0, 0, 0], 45);

// 方式A: 生成完整页面
echo $engine->renderPage($scene, ['title' => 'My Scene']);

// 方式B: 嵌入现有页面
?>
<!DOCTYPE html>
<html>
<head>
    <?= $engine->renderInitScript() ?>
</head>
<body>
    <?= $engine->renderCanvas() ?>
    <?= $scene->toHtml() ?>
</body>
</html>
```

### 方式2: 前端直接调用

```html
<script type="module">
    import { BoxEngine } from './js/src/index.ts';
    
    async function init() {
        const engine = new BoxEngine('canvas');
        await engine.initialize();
        
        const scene = engine.createScene('main');
        
        // 从API获取数据
        const response = await fetch('/api/scene');
        const data = await response.json();
        
        // 加载场景
        for (const obj of data.objects) {
            const mesh = scene.createMesh(obj.name);
            mesh.setPosition(...obj.position);
        }
        
        engine.startRenderLoop();
    }
    
    init();
</script>
```

### 方式3: REST API + 前端

```php
<?php
// api/scene.php
use BoxEngine\SceneBuilder;

$scene = (new SceneBuilder())
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0]);

header('Content-Type: application/json');
echo $scene->toJson();
?>
```

```javascript
// 前端加载
const response = await fetch('/api/scene');
const sceneData = await response.json();

// 加载到引擎
engine.loadSceneFromJson(JSON.stringify(sceneData));
```

---

## 📖 API参考

### PHP SDK

| 类 | 方法 | 说明 |
|----|------|------|
| `Engine` | `__construct($canvasId, $options)` | 创建引擎 |
| `Engine` | `scene()` | 创建场景构建器 |
| `Engine` | `renderPage($scene, $options)` | 渲染完整页面 |
| `Engine` | `renderInitScript()` | 渲染JS初始化脚本 |
| `Engine` | `renderCanvas($attrs)` | 渲染Canvas元素 |
| `SceneBuilder` | `addBox($name, $size, $pos)` | 添加立方体 |
| `SceneBuilder` | `addSphere($name, $radius, $pos)` | 添加球体 |
| `SceneBuilder` | `addDirectionalLight(...)` | 添加方向光 |
| `SceneBuilder` | `addPointLight(...)` | 添加点光源 |
| `SceneBuilder` | `setCamera($pos, $target, $fov)` | 设置相机 |
| `SceneBuilder` | `toJson()` | 转换为JSON |

### JS/TS API

| 类 | 方法 | 说明 |
|----|------|------|
| `BoxEngine` | `initialize()` | 初始化引擎 |
| `BoxEngine` | `createScene($name)` | 创建场景 |
| `BoxEngine` | `render()` | 渲染一帧 |
| `BoxEngine` | `startRenderLoop()` | 启动渲染循环 |
| `BoxEngine` | `exportSceneToJson()` | 导出场景 |
| `Scene` | `createCamera($name)` | 创建相机 |
| `Scene` | `createLight($name, $type)` | 创建灯光 |
| `Scene` | `createMesh($name)` | 创建网格 |
| `Mesh` | `setPosition(x, y, z)` | 设置位置 |
| `Mesh` | `setRotation(x, y, z)` | 设置旋转 |
| `Mesh` | `setScale(x, y, z)` | 设置缩放 |
| `Mesh` | `setColor(r, g, b, a)` | 设置颜色 |

---

## 🎯 常见用例

### 1. 产品展示

```php
<?php
$scene = $engine->scene()
    ->addSphere('product', 1, [0, 1, 0], 64)
    ->addPointLight('spot', [3, 5, 3], [1, 1, 1], 2.0)
    ->setCamera([3, 2, 3], [0, 1, 0], 45);
?>
```

### 2. 数据可视化

```php
<?php
// 动态生成柱状图
foreach ($data as $i => $value) {
    $height = $value * 5;
    $scene->addBox("bar_{$i}", [1, $height, 1], [$i * 2, $height/2, 0]);
}
?>
```

### 3. 建筑可视化

```php
<?php
// 加载建筑数据
$scene->addBox('building', [$w, $h, $d], [$x, $y, $z]);
$scene->addBox('floor', [$w, 0.1, $d], [$x, $floorY, $z]);
$scene->addDirectionalLight('sun', [0.5, 1, 0.3]);
?>
```

### 4. 游戏场景

```javascript
// 动态创建物体
const enemy = scene.createMesh('enemy');
enemy.setPosition(spawnX, spawnY, spawnZ);

// 游戏循环
function gameLoop() {
    // 更新逻辑
    enemy.setPosition(enemy.getPosition().x + speed, 0, 0);
    
    // 渲染
    engine.render();
    requestAnimationFrame(gameLoop);
}
```

---

## 🔍 调试技巧

### 1. 启用调试模式

```php
$engine = new Engine('canvas3d', ['debug' => true]);
```

```javascript
const engine = new BoxEngine('canvas3d', { debug: true });
```

### 2. 查看场景数据

```javascript
console.log(engine.exportSceneToJson());
```

### 3. 检查物体列表

```javascript
const names = scene.object_names();
console.log('场景物体:', names);
```

### 4. 性能监控

```javascript
engine.startRenderLoop((time) => {
    console.log('FPS:', 1000 / (time - lastTime));
});
```

---

## 📝 注意事项

1. **WASM加载**: 首次加载需要下载WASM模块，建议添加加载提示
2. **跨域问题**: 如果从文件系统打开，可能遇到CORS问题，建议使用HTTP服务器
3. **性能**: 大量物体时注意优化，使用实例化渲染
4. **移动端**: 触摸事件需要额外处理，参考示例中的交互代码

---

## 🤝 贡献

欢迎提交PR添加更多示例或改进现有示例！

## 📄 许可证

MIT License
