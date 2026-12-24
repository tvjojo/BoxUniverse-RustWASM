# BoxEngine vs Three.js 对比分析


<!-- truth-banner:v1 -->
> ⚠️ **历史文档（2026-12 之前），内容未经验证**
>
> 本文件记录的是当时的设计意图与宣称能力。2026-12-01 的审计确认其中多项能力
> **尚未实现或从未接入渲染路径**。请勿以本文档作为实现状态的依据。
>
> - 当前真实能力：[README「已验证可用」](README.md) ＋ [capability-matrix.json](capability-matrix.json)
> - 完整差距：[与 three.js r187 的差距分析](docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)
> - 执行计划：[2027 产品与工程升级计划 v2.2](docs/plan/2027-ENGINE-PRODUCT-PLAN.md)
> - 已确认决策：[ENGINE-UPGRADE-2027.md](ENGINE-UPGRADE-2027.md)

---


## 一、功能对比

| 功能 | Three.js | BoxEngine | 差距 | 优先级 |
|------|----------|-----------|------|--------|
| **渲染** | WebGL1/2, WebGPU | WebGL2 | 缺WebGPU | 中 |
| **场景图** | 完整父子层级 | 基础支持 | 需增强 | 高 |
| **材质系统** | PBR, Standard, Phong, Toon | Basic, Phong | 缺PBR | 高 |
| **纹理** | 2D, Cube, 3D, Array | 基础2D | 需增强 | 中 |
| **几何体** | BufferGeometry, 基础形状 | 基础box/sphere | 需扩展 | 高 |
| **动画** | AnimationMixer,骨骼,变形 | 无 | 缺失 | 高 |
| **物理** | Cannon, Ammo.js集成 | 无 | 缺失 | 高 |
| **音频** | PositionalAudio | AudioManager | 需增强 | 低 |
| **后处理** | 多种Pass | 基础Bloom/FXAA | 需扩展 | 中 |
| **拾取** | Raycaster | 无 | 缺失 | 高 |
| **实例化** | InstancedMesh | 无 | 缺失 | 高 |
| **加载器** | GLTF, OBJ, FBX | 无 | 缺失 | 中 |
| **控制** | Orbit, Fly, PointerLock | 基础支持 | 需增强 | 中 |
| **LOD** | Level of Detail | 无 | 缺失 | 低 |
| **粒子** | Points, Sprite | 无 | 缺失 | 中 |

## 二、性能对比

| 指标 | Three.js | BoxEngine | 优化方向 |
|------|----------|-----------|----------|
| **Draw Calls** | 合批/实例化 | 每对象一次 | InstancedMesh |
| **内存管理** | 对象池,Dispose | 基础GC | 对象池 |
| **渲染优化** | 视锥裁剪,遮挡 | 无 | 视锥裁剪 |
| **着色器** | 材质缓存 | 每对象编译 | 着色器缓存 |
| **几何体** | 合并顶点 | 独立VBO | 几何体合并 |

## 三、API易用性对比

### Three.js
```javascript
// 创建场景
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(75, w/h, 0.1, 1000);
const renderer = new THREE.WebGLRenderer();

// 创建立方体
const geometry = new THREE.BoxGeometry(1, 1, 1);
const material = new THREE.MeshStandardMaterial({ color: 0x00ff00 });
const cube = new THREE.Mesh(geometry, material);
scene.add(cube);

// 渲染循环
function animate() {
    requestAnimationFrame(animate);
    cube.rotation.x += 0.01;
    renderer.render(scene, camera);
}
```

### BoxEngine (当前)
```javascript
// 创建场景
const engine = new BoxEngine.BoxEngine('canvas');
await engine.initialize();
const scene = engine.createScene();

// 创建立方体
const mesh = scene.createMesh('cube');
mesh.setScale(1, 1, 1);
const mat = new BoxEngine.Material('mat');
mat.setColor(new BoxEngine.Color(0, 1, 0));
mesh.setMaterial(mat);

// 渲染循环
engine.startRenderLoop((time) => {
    mesh.setRotation(time * 0.001, 0, 0);
});
```

### 改进目标
1. 支持链式API
2. 支持直接传参 `scene.createMesh({ position: [0,1,0], scale: 1 })`
3. 支持 `mesh.setColor(0x00ff00)` 直接传颜色值
4. 支持事件系统 `mesh.onClick(() => {})`

## 四、PHP协作对比

### Three.php (现有PHP库)
```php
<?php
$scene = new Three\Scene();
$camera = new Three\PerspectiveCamera(75, 16/9, 0.1, 1000);
$geometry = new Three\BoxGeometry(1, 1, 1);
$material = new Three\MeshStandardMaterial(['color' => 0x00ff00]);
$mesh = new Three\Mesh($geometry, $material);
$scene->add($mesh);
echo json_encode($scene->toJSON());
?>
```

### BoxEngine PHP (当前)
```php
<?php
$engine = new \BoxEngine\Engine('canvas');
$scene = $engine->createScene();
$mesh = $scene->createMesh('cube');
$material = new \BoxEngine\Material('mat');
$material->setColor(new \BoxEngine\Color(0, 1, 0));
$mesh->setMaterial($material);
?>
```

### PHP协作改进方向
1. **场景序列化**: PHP生成JSON → JS渲染
2. **配置驱动**: PHP定义配置 → JS自动创建
3. **数据绑定**: PHP数据 → 实时3D图表
4. **模板系统**: PHP模板 → 3D场景组件

## 五、实施计划

### Phase 1: 核心API改进 (本周)
- [x] 增强Material系统 (PBR/Standard)
- [x] 添加Raycaster拾取
- [x] 添加Animation系统
- [x] 添加InstancedMesh

### Phase 2: 性能优化 (下周)
- [ ] 视锥裁剪
- [ ] 对象池
- [ ] 着色器缓存
- [ ] 几何体合并

### Phase 3: PHP协作增强 (第三周)
- [ ] 场景序列化API
- [ ] 配置驱动生成
- [ ] 数据绑定支持
- [ ] 模板系统

### Phase 4: 高级功能 (第四周)
- [ ] 粒子系统
- [ ] LOD支持
- [ ] 更多加载器
- [ ] 音频可视化
