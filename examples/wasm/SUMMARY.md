# BoxEngine WASM 示例 - 完整总结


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


## 📋 概述

本文档总结了BoxEngine WASM的所有示例，包括PHP和JavaScript两种调用方式，以及物理、粒子、动画、材质、序列化、交互、性能优化等高级功能示例。

---

## 📁 示例文件列表

| 文件 | 大小 | 说明 |
|------|------|------|
| `examples/wasm/basic.php` | 16.6KB | **PHP调用WASM示例** |
| `examples/wasm/basic.html` | 15.6KB | **JS API调用WASM示例** |
| `examples/wasm/complete.html` | 19.3KB | **完整Web集成示例** |
| `examples/wasm/physics.html` | 16.9KB | **物理模拟示例** |
| `examples/wasm/particles.html` | 19.5KB | **粒子系统示例** |
| `examples/wasm/animation.html` | 20.7KB | **动画系统示例** |
| `examples/wasm/materials.html` | 19.6KB | **材质系统示例** |
| `examples/wasm/serialization.html` | 19.2KB | **场景序列化示例** |
| `examples/wasm/interaction.html` | 24.2KB | **交互控制示例** |
| `examples/wasm/performance.html` | 20.7KB | **性能优化示例** |
| `examples/wasm/index.php` | 16.4KB | **索引页面** |
| `examples/wasm/README.md` | 9.9KB | **详细文档** |
| `examples/wasm/QUICKSTART.md` | 5.0KB | **快速参考** |
| `examples/wasm/UPGRADE-GUIDE.md` | 10.0KB | **升级指南** |

**总计**: 14个文件，244KB

---

## 🎯 示例分类

### 1. 基础示例
| 示例 | 功能 | 技术栈 |
|------|------|--------|
| `basic.php` | PHP生成场景 → WASM渲染 | PHP + JS + WASM |
| `basic.html` | JS直接调用WASM | JS + WASM |
| `complete.html` | 完整3D应用 | JS + WASM |

### 2. 高级功能示例
| 示例 | 功能 | 核心技术 |
|------|------|----------|
| `physics.html` | 物理模拟 | 重力、碰撞、弹性 |
| `particles.html` | 粒子效果 | 发射器、生命周期、颜色渐变 |
| `animation.html` | 动画系统 | 关键帧、缓动函数、状态机 |
| `materials.html` | 材质系统 | PBR、金属度、粗糙度 |

### 3. 应用示例
| 示例 | 功能 | 应用场景 |
|------|------|----------|
| `serialization.html` | 场景序列化 | 数据持久化、场景编辑器 |
| `interaction.html` | 交互控制 | 游戏、编辑器、可视化 |
| `performance.html` | 性能优化 | 大规模场景、实时应用 |

---

## 🚀 快速启动

### 1. 查看索引页

```bash
# 启动PHP服务器
php -S localhost:8000

# 访问索引页
http://localhost:8000/examples/wasm/index.php
```

### 2. 直接打开HTML示例

```bash
# 在浏览器中打开
start examples\wasm\basic.html
start examples\wasm\complete.html
start examples\wasm\physics.html
start examples\wasm\particles.html
start examples\wasm\animation.html
start examples\wasm\materials.html
start examples\wasm\serialization.html
start examples\wasm\interaction.html
start examples\wasm\performance.html
```

---

## 📚 可复制的代码片段

### PHP: 创建场景

```php
<?php
use BoxEngine\Engine;

$engine = new Engine('canvas3d');
$scene = $engine->scene()
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0])
    ->addDirectionalLight('sun', [0.5, 1, 0.3], [1, 0.95, 0.8], 1.5)
    ->setCamera([10, 8, 10], [0, 0, 0], 45);

echo $engine->renderPage($scene);
?>
```

### JS: 创建物体

```javascript
import { BoxEngine } from '../../js/src/index.ts';

const engine = new BoxEngine('canvas3d');
await engine.initialize();

const scene = engine.createScene('main');
const cube = scene.createMesh('cube');
cube.setPosition(0, 1, 0);
cube.setColor(0.2, 0.6, 1.0, 1);

engine.startRenderLoop();
```

### JS: 物理模拟

```javascript
// 创建物理物体
const ball = scene.createMesh('ball');
ball.setPosition(0, 5, 0);

// 物理更新
function updatePhysics(dt) {
    velocityY += gravity * dt;
    ball.setPosition(
        ball.getPosition().x,
        ball.getPosition().y + velocityY * dt,
        ball.getPosition().z
    );
}
```

### JS: 粒子系统

```javascript
// 创建粒子
const particle = scene.createMesh('particle');
particle.setPosition(0, 0, 0);
particle.setColor(1, 0.5, 0, 1);

// 粒子更新
function updateParticles(dt) {
    for (const p of particles) {
        p.position.y += p.velocityY * dt;
        p.lifetime -= dt;
    }
}
```

### JS: 场景序列化

```javascript
// 导出场景
const json = engine.exportSceneToJson();

// 导入场景
engine.loadSceneFromJson(json);

// 保存到localStorage
localStorage.setItem('scene', json);

// 下载场景文件
const blob = new Blob([json], { type: 'application/json' });
const url = URL.createObjectURL(blob);
const a = document.createElement('a');
a.href = url;
a.download = 'scene.json';
a.click();
```

### JS: 交互控制

```javascript
// 物体选择
const raycaster = new Raycaster();
const intersects = raycaster.intersectObjects(scene.children);

// 键盘控制
window.addEventListener('keydown', (e) => {
    switch (e.key) {
        case 'w': player.position.z -= speed; break;
        case 's': player.position.z += speed; break;
        case 'a': player.position.x -= speed; break;
        case 'd': player.position.x += speed; break;
    }
});
```

### JS: 性能优化

```javascript
// 视锥体剔除
camera.setFrustumCulling(true);

// LOD设置
mesh.setLOD([
    { distance: 0, detail: 1.0 },
    { distance: 50, detail: 0.5 },
    { distance: 100, detail: 0.25 }
]);

// 对象池
const pool = engine.createObjectPool(() => {
    return scene.createMesh('particle');
});
```

---

## 🎯 常见用例

### 1. 产品展示 (PHP)

```php
<?php
$scene = $engine->scene()
    ->addSphere('product', 1, [0, 1, 0], 64)
    ->addPointLight('spot', [3, 5, 3], [1, 1, 1], 2.0)
    ->setCamera([3, 2, 3], [0, 1, 0], 45);
?>
```

### 2. 数据可视化 (PHP)

```php
<?php
foreach ($data as $i => $value) {
    $height = $value * 5;
    $scene->addBox("bar_{$i}", [1, $height, 1], [$i * 2, $height/2, 0]);
}
?>
```

### 3. 游戏开发 (JS)

```javascript
// 角色控制
const player = scene.createMesh('player');
player.setPosition(0, 1, 0);

// 游戏循环
function gameLoop() {
    // 移动
    if (keys['w']) player.position.z -= speed;
    if (keys['s']) player.position.z += speed;
    
    // 渲染
    engine.render();
}
```

### 4. 3D编辑器 (JS)

```javascript
// 选择物体
canvas.addEventListener('click', (e) => {
    const raycaster = new Raycaster();
    const intersects = raycaster.intersectObjects(scene.children);
    
    if (intersects.length > 0) {
        selectedObject = intersects[0].object;
        showProperties(selectedObject);
    }
});
```

### 5. 场景编辑器 (JS)

```javascript
// 保存场景
const json = engine.exportSceneToJson();
localStorage.setItem('scene', json);

// 加载场景
const saved = localStorage.getItem('scene');
engine.loadSceneFromJson(saved);
```

### 6. 实时应用 (JS)

```javascript
// 性能监控
function updatePerformance() {
    const fps = Math.round(1000 / avgFrameTime);
    document.getElementById('fps').textContent = fps;
}

// 对象池
const particlePool = [];
function getParticle() {
    if (particlePool.length > 0) {
        return particlePool.pop();
    }
    return scene.createMesh('particle');
}

function releaseParticle(particle) {
    particlePool.push(particle);
}
```

---

## 📊 升级方向

参考 `UPGRADE-GUIDE.md` 了解如何：

1. **扩展现有示例** - 添加更多功能
2. **创建新示例** - 基于现有代码
3. **优化性能** - 识别瓶颈并优化
4. **添加测试** - 确保代码质量

---

## 🔧 技术栈

- **PHP**: 后端场景生成、数据处理
- **JavaScript/TypeScript**: 前端交互、渲染控制
- **WebAssembly**: 高性能3D渲染、物理模拟
- **WebGL/WebGPU**: 底层图形API

---

## 📝 注意事项

1. **WASM加载**: 首次加载需要下载WASM模块，建议添加加载提示
2. **跨域问题**: 如果从文件系统打开，可能遇到CORS问题，建议使用HTTP服务器
3. **性能**: 大量物体时注意优化，使用对象池和实例化渲染
4. **移动端**: 触摸事件需要额外处理，参考示例中的交互代码

---

## 🤝 贡献

欢迎提交PR添加更多示例或改进现有示例！

## 📄 许可证

MIT License
