# BoxEngine WASM 示例 - 快速参考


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

---


## 📁 文件结构

```
examples/wasm/
├── index.php          # 索引页面 (PHP)
├── basic.php          # PHP调用WASM示例
├── basic.html         # JS API调用WASM示例
├── complete.html      # 完整Web集成示例
└── README.md          # 详细文档
```

## 🚀 快速启动

### 方式1: 使用PHP服务器 (推荐)

```bash
# 进入项目根目录
cd E:\C\boxrust-universe\BoxUniverse-RustWASM

# 启动PHP内置服务器
php -S localhost:8000

# 访问示例
http://localhost:8000/examples/wasm/index.php
```

### 方式2: 直接打开HTML文件

```bash
# 直接在浏览器中打开
start examples\wasm\basic.html
start examples\wasm\complete.html
```

## 📝 示例说明

### 1. basic.php - PHP调用WASM

**用途**: 用PHP生成3D场景数据，浏览器中用WASM渲染

**核心代码**:
```php
<?php
use BoxEngine\Engine;

$engine = new Engine('canvas3d');
$scene = $engine->scene()
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0])
    ->setCamera([10, 8, 10], [0, 0, 0], 45);

echo $engine->renderPage($scene);
?>
```

**使用场景**:
- 产品展示网站
- 后端驱动的3D应用
- 数据可视化

---

### 2. basic.html - JS API调用WASM

**用途**: 直接用JavaScript调用BoxEngine WASM引擎

**核心代码**:
```javascript
import { BoxEngine } from '../../js/src/index.ts';

const engine = new BoxEngine('canvas3d');
await engine.initialize();

const scene = engine.createScene('main');
const cube = scene.createMesh('cube');
cube.setPosition(0, 1, 0);

engine.startRenderLoop();
```

**使用场景**:
- 前端驱动的3D应用
- 游戏开发
- 交互式工具

---

### 3. complete.html - 完整Web集成

**用途**: 完整的3D Web应用示例

**功能特性**:
- ✅ 场景创建与清空
- ✅ 物体添加与删除
- ✅ 属性实时编辑
- ✅ 灯光控制
- ✅ 场景导出为JSON

**使用场景**:
- 3D编辑器
- 场景设计器
- 复杂交互应用

---

## 🔧 复制代码片段

### PHP: 创建物体

```php
// 立方体
$scene->addBox('name', [width, height, depth], [x, y, z]);

// 球体
$scene->addSphere('name', $radius, [x, y, z], $segments);

// 圆柱
$scene->addCylinder('name', $radius, $height, [x, y, z]);

// 圆锥
$scene->addCone('name', $radius, $height, [x, y, z]);

// 甜甜圈
$scene->addTorus('name', $radius, $tube, [x, y, z]);
```

### PHP: 创建灯光

```php
// 方向光
$scene->addDirectionalLight('sun', [dx, dy, dz], [r, g, b], $intensity);

// 点光源
$scene->addPointLight('lamp', [x, y, z], [r, g, b], $intensity, $range);

// 聚光灯
$scene->addSpotLight('spot', [x, y, z], [dx, dy, dz], [r, g, b], $intensity, $range, $angle);
```

### JS: 创建物体

```javascript
const mesh = scene.createMesh('name');
mesh.setPosition(x, y, z);
mesh.setRotation(rx, ry, rz);
mesh.setScale(sx, sy, sz);
mesh.setColor(r, g, b, a);
```

### JS: 创建灯光

```javascript
const light = scene.createLight('name', 'directional');
light.setDirection(dx, dy, dz);
light.setIntensity(1.5);
light.setColor(1, 0.95, 0.8);
```

### JS: 场景操作

```javascript
// 获取物体列表
const names = scene.object_names();

// 删除物体
scene.removeMesh('name');

// 导出场景
const json = engine.exportSceneToJson();
```

---

## 🎯 常见用例代码

### 产品展示

```php
<?php
$scene = $engine->scene()
    ->addSphere('product', 1, [0, 1, 0], 64)
    ->addPointLight('spot', [3, 5, 3], [1, 1, 1], 2.0)
    ->setCamera([3, 2, 3], [0, 1, 0], 45);
?>
```

### 数据可视化

```php
<?php
foreach ($data as $i => $value) {
    $height = $value * 5;
    $scene->addBox("bar_{$i}", [1, $height, 1], [$i * 2, $height/2, 0]);
}
?>
```

### 动态物体创建

```javascript
// 随机生成物体
for (let i = 0; i < 10; i++) {
    const mesh = scene.createMesh(`box_${i}`);
    mesh.setPosition(
        (Math.random() - 0.5) * 10,
        1,
        (Math.random() - 0.5) * 10
    );
    mesh.setColor(Math.random(), Math.random(), Math.random(), 1);
}
```

### 实时属性编辑

```javascript
// 监听滑块变化
document.getElementById('pos-x').addEventListener('input', (e) => {
    const mesh = scene.getMesh(selectedObject);
    if (mesh) {
        mesh.setPosition(parseFloat(e.target.value), 1, 0);
    }
});
```

---

## 🔍 调试

### 启用调试模式

```php
$engine = new Engine('canvas3d', ['debug' => true]);
```

```javascript
const engine = new BoxEngine('canvas3d', { debug: true });
```

### 查看场景数据

```javascript
console.log(engine.exportSceneToJson());
```

### 检查物体列表

```javascript
console.log(scene.object_names());
console.log(scene.object_count());
```

---

## 📚 相关文档

- [完整API文档](../../docs/API.md)
- [快速开始指南](../../docs/QUICKSTART.md)
- [PHP SDK文档](../../php/README.md)
- [JS/TS API文档](../../js/README.md)

---

## 🤝 问题反馈

如果遇到问题或有建议，请在GitHub提交Issue。
