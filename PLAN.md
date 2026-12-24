# BoxUniverse-RustWASM 产品规划方案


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


## 📋 项目概述

### 1.1 项目定位
**BoxUniverse-RustWASM** 是一个基于 Rust + WebAssembly 的高性能 3D 引擎，旨在完全替代 Three.js，为 PHP、HTML、JS、Rust 等技术栈提供完美的 3D 渲染能力。

### 1.2 核心目标
| 目标 | 描述 |
|------|------|
| **完全替代 Three.js** | 提供相同或更好的功能集，性能更优 |
| **PHP 友好** | 通过 JS 桥接，PHP 开发者可轻松嵌入 3D 功能 |
| **BoxUniverse IDE 完全兼容** | 直接加载和运行 BoxUniverse 创建的场景和资源 |
| **快速可用** | 优先实现核心功能，快速上线 |

### 1.3 目标用户
1. **PHP 全栈开发者** - 在 PHP 项目中嵌入 3D 功能
2. **前端 3D 开发者** - 寻求更好的性能和现代 API
3. **游戏/应用开发者** - 需要完整的 3D 引擎功能

---

## 🏗️ 技术架构

### 2.1 整体架构图

```
┌─────────────────────────────────────────────────────────────────────────┐
│                           用户层 (User Layer)                           │
├─────────────────────────────────────────────────────────────────────────┤
│  PHP 网页    │  HTML/JS 网页  │  Rust 应用  │  BoxUniverse IDE         │
│  (桥接模式)  │  (直接调用)    │  (原生调用)  │  (项目导出)              │
└──────┬───────┴───────┬────────┴──────┬──────┴──────────┬────────────────┘
       │               │               │                 │
       ▼               ▼               ▼                 ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                      JS/TS API 层 (JavaScript API)                      │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐    │
│  │   Engine    │  │    Scene    │  │   Camera    │  │   Renderer  │    │
│  │   核心引擎   │  │   场景管理   │  │   相机控制   │  │   渲染器    │    │
│  └─────────────┘  └─────────────┘  └─────────────┘  └─────────────┘    │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐    │
│  │    Mesh     │  │  Material   │  │    Light    │  │   Loader    │    │
│  │   网格几何   │  │   材质系统   │  │   灯光系统   │  │   资源加载   │    │
│  └─────────────┘  └─────────────┘  └─────────────┘  └─────────────┘    │
└──────┬──────────────────────────────────────────────────────────────────┘
       │
       ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                    WASM 绑定层 (wasm-bindgen)                           │
│  ┌─────────────────────────────────────────────────────────────────┐    │
│  │  BoxEngine (Rust struct) → JS class                            │    │
│  │  - new(canvas_id)                                              │    │
│  │  - createScene() / loadScene(data)                             │    │
│  │  - render() / resize() / dispose()                             │    │
│  └─────────────────────────────────────────────────────────────────┘    │
└──────┬──────────────────────────────────────────────────────────────────┘
       │
       ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                     Rust 核心层 (Core Engine)                           │
│  ┌─────────────────────────────────────────────────────────────────┐    │
│  │                    BoxUniverse 核心模块                          │    │
│  │  ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐  │    │
│  │  │  Render │ │ Physics │ │Animation│ │  Scene  │ │  Audio  │  │    │
│  │  │ 渲染引擎 │ │ 物理引擎 │ │ 动画系统 │ │ 场景管理 │ │ 音频系统 │  │    │
│  │  └─────────┘ └─────────┘ └─────────┘ └─────────┘ └─────────┘  │    │
│  │  ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐  │    │
│  │  │   ECS   │ │  Math   │ │  Asset  │ │  Input  │ │  Script │  │    │
│  │  │实体组件系│ │ 数学库   │ │ 资源管理 │ │ 输入系统 │ │ 脚本系统 │  │    │
│  │  └─────────┘ └─────────┘ └─────────┘ └─────────┘ └─────────┘  │    │
│  └─────────────────────────────────────────────────────────────────┘    │
└──────┬──────────────────────────────────────────────────────────────────┘
       │
       ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                    GPU 后端层 (Graphics Backend)                        │
│  ┌─────────────────────────────┐  ┌─────────────────────────────┐      │
│  │      WebGPU (wgpu)          │  │      WebGL2 (glow)          │      │
│  │  - 现代 GPU API              │  │  - 兼容旧浏览器              │      │
│  │  - Compute Shader           │  │  - 移动设备支持              │      │
│  │  - 最佳性能                  │  │  - 广泛兼容性                │      │
│  └─────────────────────────────┘  └─────────────────────────────┘      │
└─────────────────────────────────────────────────────────────────────────┘
```

### 2.2 技术栈

| 层次 | 技术 | 说明 |
|------|------|------|
| **构建工具** | wasm-pack, Trunk | WASM 编译和开发服务器 |
| **JS 绑定** | wasm-bindgen | Rust ↔ JS 自动绑定 |
| **渲染后端** | wgpu (WebGPU), glow (WebGL2) | 双后端自动切换 |
| **数学库** | glam | 高性能 SIMD 友好 |
| **物理引擎** | boxuniverse-physics | GJK/EPA、碰撞、刚体 |
| **动画系统** | boxuniverse-animation | 骨骼、IK、状态机 |
| **场景格式** | .boxscene, .boxgame | BoxUniverse 原生格式 |

### 2.3 PHP 交互方案

```php
<!-- PHP 网页中使用 BoxUniverse-RustWASM -->
<!DOCTYPE html>
<html>
<head>
    <script type="module">
        import { BoxEngine } from './boxuniverse_wasm.js';
        
        // PHP 可以通过 JSON 传递场景数据
        const sceneData = <?= json_encode($scene_data) ?>;
        
        // 初始化引擎
        const engine = new BoxEngine('canvas3d');
        
        // 加载场景（从 PHP 传递的数据）
        engine.loadSceneFromJson(JSON.stringify(sceneData));
        
        // 渲染循环
        function animate() {
            engine.render();
            requestAnimationFrame(animate);
        }
        animate();
    </script>
</head>
<body>
    <canvas id="canvas3d" width="800" height="600"></canvas>
    
    <!-- PHP 可以生成交互控件 -->
    <?php foreach ($objects as $obj): ?>
        <button onclick="engine.setPosition(<?= $obj['id'] ?>, ...)">
            <?= $obj['name'] ?>
        </button>
    <?php endforeach; ?>
</body>
</html>
```

---

## 📦 模块规划

### 3.1 核心模块 (Phase 1 - 快速可用)

| 模块 | 功能 | 优先级 | 来源 |
|------|------|--------|------|
| **boxengine-core** | 引擎初始化、生命周期管理 | P0 | 新建 |
| **boxengine-render** | 渲染器封装、WebGPU/WebGL 自动切换 | P0 | boxuniverse-render |
| **boxengine-scene** | 场景图、对象管理 | P0 | boxuniverse-scene |
| **boxengine-mesh** | 几何体生成（立方体、球体、平面等） | P0 | boxuniverse-core |
| **boxengine-material** | PBR 材质系统 | P0 | boxuniverse-render |
| **boxengine-camera** | 相机控制（轨道、第一人称等） | P0 | boxuniverse-camera |
| **boxengine-light** | 灯光系统（方向光、点光源） | P0 | boxuniverse-scene |
| **boxengine-loader** | 资源加载（.boxgame、glTF） | P0 | boxuniverse-gltf |

### 3.2 扩展模块 (Phase 2 - 功能增强)

| 模块 | 功能 | 优先级 | 来源 |
|------|------|--------|------|
| **boxengine-physics** | 物理模拟、碰撞检测 | P1 | boxuniverse-physics |
| **boxengine-animation** | 骨骼动画、关键帧、IK | P1 | boxuniverse-animation |
| **boxengine-particle** | GPU 粒子系统 | P1 | boxuniverse-particle |
| **boxengine-audio** | 3D 空间音频 | P2 | boxuniverse-audio |
| **boxengine-ui** | 2D UI 叠加层 | P2 | boxuniverse-ui |
| **boxengine-postprocess** | 后处理效果（Bloom、SSAO） | P2 | boxuniverse-render |
| **boxengine-terrain** | 地形生成 | P2 | boxuniverse-ecs |
| **boxengine-water** | 水体渲染 | P3 | boxuniverse-ecs |

### 3.3 工具模块 (Phase 3 - 生态建设)

| 工具 | 功能 | 优先级 | 来源 |
|------|------|--------|------|
| **boxengine-cli** | 命令行工具（构建、优化、预览） | P1 | 新建 |
| **boxengine-vscode** | VS Code 扩展（场景预览） | P2 | 新建 |
| **boxengine-php-sdk** | PHP SDK（Composer 包） | P1 | 新建 |
| **boxengine-wp-plugin** | WordPress 插件 | P2 | 新建 |
| **boxengine-docs** | 文档网站 | P1 | 新建 |

---

## 🎯 JS/TS API 设计

### 4.1 核心 API

```typescript
// boxengine.d.ts

export class BoxEngine {
    /**
     * 创建引擎实例
     * @param canvasId - Canvas 元素 ID
     * @param options - 配置选项
     */
    constructor(canvasId: string, options?: EngineOptions);
    
    /**
     * 销毁引擎，释放资源
     */
    dispose(): void;
    
    /**
     * 调整渲染尺寸
     */
    resize(width: number, height: number): void;
    
    /**
     * 渲染一帧
     */
    render(): void;
    
    /**
     * 获取场景管理器
     */
    get scene(): SceneManager;
    
    /**
     * 获取相机管理器
     */
    get camera(): CameraManager;
    
    /**
     * 获取资源加载器
     */
    get loader(): AssetLoader;
}

export class SceneManager {
    /**
     * 创建空场景
     */
    create(): Scene;
    
    /**
     * 从 JSON 加载场景（兼容 BoxUniverse .boxscene）
     */
    loadFromJson(json: string): Scene;
    
    /**
     * 从二进制加载场景（兼容 BoxUniverse .boxgame）
     */
    loadFromBinary(data: ArrayBuffer): Scene;
    
    /**
     * 获取当前场景
     */
    get current(): Scene | null;
}

export class Scene {
    /**
     * 添加网格对象
     */
    addMesh(geometry: Geometry, material?: Material): MeshObject;
    
    /**
     * 添加灯光
     */
    addLight(type: LightType, options?: LightOptions): Light;
    
    /**
     * 添加相机
     */
    addCamera(type: CameraType, options?: CameraOptions): Camera;
    
    /**
     * 通过 ID 获取对象
     */
    getObjectById(id: number): SceneObject | null;
    
    /**
     * 通过名称获取对象
     */
    getObjectByName(name: string): SceneObject | null;
    
    /**
     * 移除对象
     */
    removeObject(id: number): void;
    
    /**
     * 导出为 JSON（兼容 BoxUniverse .boxscene）
     */
    toJson(): string;
    
    /**
     * 导出为二进制（兼容 BoxUniverse .boxgame）
     */
    toBinary(): ArrayBuffer;
}

export class SceneObject {
    readonly id: number;
    name: string;
    
    // 变换
    position: Vec3;
    rotation: Vec3;
    scale: Vec3;
    
    /**
     * 设置位置
     */
    setPosition(x: number, y: number, z: number): this;
    
    /**
     * 设置旋转（欧拉角，度）
     */
    setRotation(x: number, y: number, z: number): this;
    
    /**
     * 设置缩放
     */
    setScale(x: number, y: number, z: number): this;
    
    /**
     * 获取世界矩阵
     */
    getWorldMatrix(): Mat4;
}

export class MeshObject extends SceneObject {
    /**
     * 设置材质
     */
    setMaterial(material: Material): this;
    
    /**
     * 设置几何体
     */
    setGeometry(geometry: Geometry): this;
    
    /**
     * 设置可见性
     */
    setVisible(visible: boolean): this;
}

// 几何体
export class Geometry {
    static box(width: number, height: number, depth: number): Geometry;
    static sphere(radius: number, widthSegments?: number, heightSegments?: number): Geometry;
    static plane(width: number, height: number): Geometry;
    static cylinder(radiusTop: number, radiusBottom: number, height: number): Geometry;
    static cone(radius: number, height: number): Geometry;
    static torus(radius: number, tube: number): Geometry;
    
    /**
     * 从顶点数据创建
     */
    static fromVertices(vertices: Float32Array, indices?: Uint32Array): Geometry;
    
    /**
     * 从 BoxUniverse Mesh 创建
     */
    static fromBoxUniverseMesh(data: ArrayBuffer): Geometry;
}

// 材质
export class Material {
    static standard(options?: StandardMaterialOptions): Material;
    static basic(color: Color): Material;
    static phong(options?: PhongMaterialOptions): Material;
    
    /**
     * 从 BoxUniverse Material 创建
     */
    static fromBoxUniverse(data: any): Material;
}

// 灯光
export class Light extends SceneObject {
    color: Color;
    intensity: number;
    
    static directional(direction: Vec3, color: Color, intensity: number): Light;
    static point(position: Vec3, color: Color, intensity: number): Light;
    static spot(position: Vec3, direction: Vec3, color: Color, intensity: number): Light;
}

// 相机
export class Camera extends SceneObject {
    /**
     * 设置为透视相机
     */
    setPerspective(fov: number, near: number, far: number): this;
    
    /**
     * 设置为正交相机
     */
    setOrtho(left: number, right: number, top: number, bottom: number): this;
    
    /**
     * 设置目标点（用于轨道相机）
     */
    setTarget(x: number, y: number, z: number): this;
    
    /**
     * 启用轨道控制器
     */
    enableOrbitControls(): OrbitControls;
}

// 轨道控制器
export class OrbitControls {
    enabled: boolean;
    damping: boolean;
    autoRotate: boolean;
    autoRotateSpeed: number;
    
    /**
     * 更新控制器（每帧调用）
     */
    update(): void;
    
    /**
     * 设置目标点
     */
    setTarget(x: number, y: number, z: number): void;
    
    /**
     * 设置距离范围
     */
    setDistanceLimits(min: number, max: number): void;
}

// 资源加载器
export class AssetLoader {
    /**
     * 加载 BoxUniverse .boxgame 文件
     */
    loadBoxGame(url: string): Promise<Scene>;
    
    /**
     * 加载 BoxUniverse .boxscene 文件
     */
    loadBoxScene(url: string): Promise<Scene>;
    
    /**
     * 加载 glTF 模型
     */
    loadGltf(url: string): Promise<MeshObject>;
    
    /**
     * 加载纹理
     */
    loadTexture(url: string): Promise<Texture>;
    
    /**
     * 加载立方体纹理（天空盒）
     */
    loadCubeTexture(urls: string[]): Promise<CubeTexture>;
}

// 工具类
export interface Vec3 {
    x: number;
    y: number;
    z: number;
}

export interface Color {
    r: number;
    g: number;
    b: number;
    a?: number;
}

export interface Mat4 {
    elements: Float32Array;
}

export interface EngineOptions {
    backend?: 'webgpu' | 'webgl' | 'auto';
    antialias?: boolean;
    alpha?: boolean;
    pixelRatio?: number;
    debug?: boolean;
}

export interface StandardMaterialOptions {
    color?: Color;
    roughness?: number;
    metallic?: number;
    emissive?: Color;
    map?: Texture;
    normalMap?: Texture;
    roughnessMap?: Texture;
    metallicMap?: Texture;
}
```

### 4.2 PHP SDK API

```php
<?php
// boxengine-php-sdk

namespace BoxEngine;

class Engine {
    /**
     * 创建引擎实例
     */
    public function __construct(string $canvasId, array $options = []);
    
    /**
     * 获取场景构建器
     */
    public function scene(): SceneBuilder;
    
    /**
     * 渲染 JavaScript 初始化代码
     */
    public function renderInitScript(): string;
    
    /**
     * 渲染 Canvas 元素
     */
    public function renderCanvas(array $attributes = []): string;
}

class SceneBuilder {
    /**
     * 添加立方体
     */
    public function addBox(string $name, array $size, array $position = [0,0,0]): self;
    
    /**
     * 添加球体
     */
    public function addSphere(string $name, float $radius, array $position = [0,0,0]): self;
    
    /**
     * 添加灯光
     */
    public function addDirectionalLight(array $direction, array $color = [1,1,1], float $intensity = 1.0): self;
    
    /**
     * 设置相机
     */
    public function setCamera(array $position, array $target = [0,0,0]): self;
    
    /**
     * 导出为 JSON
     */
    public function toJson(): string;
    
    /**
     * 导出为 HTML（包含 JS 初始化代码）
     */
    public function toHtml(): string;
}
```

**PHP 使用示例**：

```php
<?php
use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

// 创建引擎
$engine = new Engine('canvas3d');

// 构建场景
$scene = $engine->scene()
    ->addDirectionalLight([0.5, 1, 0.3], [1, 0.95, 0.8], 1.5)
    ->addBox('ground', [10, 0.1, 10], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0])
    ->setCamera([5, 5, 5], [0, 0, 0]);
?>

<!DOCTYPE html>
<html>
<head>
    <title>PHP + BoxUniverse 3D</title>
    <?= $engine->renderInitScript() ?>
</head>
<body>
    <?= $engine->renderCanvas(['width' => 800, 'height' => 600]) ?>
    
    <script>
        // 加载场景
        const sceneData = <?= $scene->toJson() ?>;
        engine.loadSceneFromJson(sceneData);
        
        // 渲染循环
        function animate() {
            engine.render();
            requestAnimationFrame(animate);
        }
        animate();
    </script>
</body>
</html>
```

---

## 📅 任务分配与时间计划

### 5.1 Phase 1: 核心引擎 (4-6 周)

#### Week 1-2: 项目搭建与核心框架
| 任务 | 描述 | 负责模块 |
|------|------|----------|
| T1.1 | 创建 BoxUniverse-RustWASM 项目结构 | 项目初始化 |
| T1.2 | 配置 Cargo workspace 和构建系统 | build |
| T1.3 | 实现 BoxEngine 核心类（初始化、生命周期） | boxengine-core |
| T1.4 | 封装 Renderer trait 为 WebEngine | boxengine-render |
| T1.5 | 实现 wasm-bindgen 绑定层 | boxengine-wasm |
| T1.6 | 创建基础 JS API（BoxEngine class） | boxengine-js |

#### Week 3-4: 场景与几何体
| 任务 | 描述 | 负责模块 |
|------|------|----------|
| T2.1 | 实现 SceneManager 和 Scene 类 | boxengine-scene |
| T2.2 | 实现 SceneObject 变换系统 | boxengine-scene |
| T2.3 | 实现基础几何体（Box, Sphere, Plane） | boxengine-mesh |
| T2.4 | 实现 Material 系统（Standard, Basic） | boxengine-material |
| T2.5 | 实现 Camera 和 OrbitControls | boxengine-camera |
| T2.6 | 实现 Light 系统 | boxengine-light |

#### Week 5-6: 资源加载与集成
| 任务 | 描述 | 负责模块 |
|------|------|----------|
| T3.1 | 实现 .boxgame 文件加载器 | boxengine-loader |
| T3.2 | 实现 .boxscene 文件加载器 | boxengine-loader |
| T3.3 | 实现 glTF 加载器 | boxengine-loader |
| T3.4 | 集成 BoxUniverse 格式支持 | boxengine-format |
| T3.5 | 编写基础示例和测试 | examples |
| T3.6 | 创建 npm 包和发布配置 | package |

### 5.2 Phase 2: 功能增强 (4-6 周)

#### Week 7-8: 物理与动画
| 任务 | 描述 | 负责模块 |
|------|------|----------|
| T4.1 | 集成 boxuniverse-physics | boxengine-physics |
| T4.2 | 实现 PhysicsWorld JS 绑定 | boxengine-physics |
| T4.3 | 集成 boxuniverse-animation | boxengine-animation |
| T4.4 | 实现动画播放 API | boxengine-animation |
| T4.5 | 实现骨骼蒙皮渲染 | boxengine-animation |

#### Week 9-10: 高级渲染
| 任务 | 描述 | 负责模块 |
|------|------|----------|
| T5.1 | 实现 GPU 粒子系统 | boxengine-particle |
| T5.2 | 实现后处理效果（Bloom, SSAO） | boxengine-postprocess |
| T5.3 | 实现阴影系统 | boxengine-render |
| T5.4 | 实现天空盒和环境光照 | boxengine-scene |
| T5.5 | 实现体积雾和大气散射 | boxengine-scene |

#### Week 11-12: 音频与UI
| 任务 | 描述 | 负责模块 |
|------|------|----------|
| T6.1 | 集成 boxuniverse-audio | boxengine-audio |
| T6.2 | 实现 3D 空间音频 API | boxengine-audio |
| T6.3 | 实现 2D UI 叠加层 | boxengine-ui |
| T6.4 | 实现文本渲染 | boxengine-ui |
| T6.5 | 性能优化和测试 | all |

### 5.3 Phase 3: 生态建设 (持续)

#### 工具开发
| 任务 | 描述 | 优先级 |
|------|------|--------|
| T7.1 | 创建 boxengine-cli 命令行工具 | P1 |
| T7.2 | 创建 PHP SDK (Composer 包) | P1 |
| T7.3 | 创建 VS Code 扩展 | P2 |
| T7.4 | 创建 WordPress 插件 | P2 |
| T7.5 | 创建文档网站 | P1 |

#### 示例与教程
| 任务 | 描述 | 优先级 |
|------|------|--------|
| T8.1 | 基础示例（几何体、材质、灯光） | P0 |
| T8.2 | PHP 集成示例 | P1 |
| T8.3 | 物理模拟示例 | P1 |
| T8.4 | 动画示例 | P1 |
| T8.5 | 粒子效果示例 | P2 |

---

## 📊 里程碑与交付物

### 6.1 里程碑定义

| 里程碑 | 目标日期 | 交付物 |
|--------|----------|--------|
| **M1: 核心可用** | Week 6 | 基础 3D 渲染、场景加载、JS API |
| **M2: 功能完整** | Week 12 | 物理、动画、粒子、音频 |
| **M3: 生态就绪** | Week 16 | PHP SDK、CLI 工具、文档 |
| **M4: 生产就绪** | Week 20 | 性能优化、测试覆盖、示例 |

### 6.2 交付物清单

#### M1 交付物
- [ ] BoxUniverse-RustWASM npm 包
- [ ] JS/TS API 文档
- [ ] 基础示例（3个）
- [ ] BoxUniverse 格式加载器

#### M2 交付物
- [ ] 物理系统 JS 绑定
- [ ] 动画系统 JS 绑定
- [ ] 粒子系统 JS 绑定
- [ ] 高级渲染示例（5个）

#### M3 交付物
- [ ] PHP SDK (Composer 包)
- [ ] boxengine-cli 工具
- [ ] 文档网站
- [ ] 教程和指南

#### M4 交付物
- [ ] 性能基准测试报告
- [ ] 测试覆盖率 > 80%
- [ ] 完整示例库（10+）
- [ ] 生产部署指南

---

## ⚠️ 风险评估与应对

### 7.1 技术风险

| 风险 | 影响 | 概率 | 应对策略 |
|------|------|------|----------|
| WASM 包体积过大 | 高 | 中 | 使用 wasm-opt -Oz、tree-shaking、代码分割 |
| WebGPU 兼容性问题 | 中 | 高 | 保留 WebGL2 后端作为回退 |
| BoxUniverse 格式兼容性 | 高 | 低 | 详细分析格式规范，编写完整测试用例 |
| 性能不如预期 | 中 | 中 | 基准测试、性能分析、优化关键路径 |

### 7.2 项目风险

| 风险 | 影响 | 概率 | 应对策略 |
|------|------|------|----------|
| 开发周期超期 | 中 | 中 | 优先实现核心功能，推迟非关键特性 |
| 社区接受度低 | 中 | 低 | 提供详细文档、示例和迁移指南 |
| BoxUniverse IDE 不兼容 | 高 | 低 | 与 IDE 团队紧密协作，提前验证格式 |

---

## 🔧 技术实现细节

### 8.1 项目结构

```
BoxUniverse-RustWASM/
├── Cargo.toml                    # Workspace 配置
├── package.json                  # npm 包配置
├── README.md                     # 项目说明
├── PLAN.md                       # 本文件
│
├── crates/                       # Rust crates
│   ├── boxengine-core/           # 核心引擎
│   ├── boxengine-render/         # 渲染器封装
│   ├── boxengine-scene/          # 场景管理
│   ├── boxengine-mesh/           # 几何体
│   ├── boxengine-material/       # 材质系统
│   ├── boxengine-camera/         # 相机控制
│   ├── boxengine-light/          # 灯光系统
│   ├── boxengine-physics/        # 物理系统
│   ├── boxengine-animation/      # 动画系统
│   ├── boxengine-particle/       # 粒子系统
│   ├── boxengine-audio/          # 音频系统
│   ├── boxengine-loader/         # 资源加载
│   ├── boxengine-format/         # 格式支持
│   └── boxengine-wasm/           # WASM 绑定
│
├── js/                           # JavaScript/TypeScript
│   ├── src/
│   │   ├── BoxEngine.ts          # 核心引擎类
│   │   ├── Scene.ts              # 场景管理
│   │   ├── Camera.ts             # 相机控制
│   │   ├── Renderer.ts           # 渲染器
│   │   ├── Mesh.ts               # 网格对象
│   │   ├── Material.ts           # 材质系统
│   │   ├── Light.ts              # 灯光系统
│   │   ├── Loader.ts             # 资源加载
│   │   ├── math/
│   │   │   ├── Vec3.ts
│   │   │   ├── Mat4.ts
│   │   │   └── Color.ts
│   │   └── utils/
│   │       ├── EventDispatcher.ts
│   │       └── Logger.ts
│   ├── types/
│   │   └── boxengine.d.ts        # TypeScript 类型定义
│   └── index.ts                  # 入口文件
│
├── php/                          # PHP SDK
│   ├── composer.json
│   ├── src/
│   │   ├── Engine.php
│   │   ├── SceneBuilder.php
│   │   ├── Math/
│   │   └── Utils/
│   └── examples/
│
├── tools/                        # 开发工具
│   ├── cli/                      # 命令行工具
│   ├── vscode/                   # VS Code 扩展
│   └── wordpress/                # WordPress 插件
│
├── examples/                     # 示例
│   ├── basic/                    # 基础示例
│   ├── advanced/                 # 高级示例
│   └── php/                      # PHP 示例
│
├── docs/                         # 文档
│   ├── api/                      # API 文档
│   ├── guides/                   # 教程
│   └── migration/                # 迁移指南
│
└── tests/                        # 测试
    ├── rust/                     # Rust 测试
    ├── js/                       # JavaScript 测试
    └── integration/              # 集成测试
```

### 8.2 Cargo.toml 配置示例

```toml
[workspace]
members = [
    "crates/boxengine-core",
    "crates/boxengine-render",
    "crates/boxengine-scene",
    # ... 其他 crates
]
resolver = "2"

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "Apache-2.0"
repository = "https://github.com/your-org/BoxUniverse-RustWASM"

[workspace.dependencies]
# BoxUniverse 原始模块
boxuniverse-render = { path = "../BoxUniverse/boxuniverse-render" }
boxuniverse-physics = { path = "../BoxUniverse/boxuniverse-physics" }
boxuniverse-animation = { path = "../BoxUniverse/boxuniverse-animation" }
boxuniverse-scene = { path = "../BoxUniverse/boxuniverse-scene" }
boxuniverse-math = { path = "../BoxUniverse/boxuniverse-math" }
boxuniverse-format = { path = "../BoxUniverse/boxuniverse-format" }
boxuniverse-core = { path = "../BoxUniverse/boxuniverse-core" }
boxuniverse-ecs = { path = "../BoxUniverse/boxuniverse-ecs" }

# 通用依赖
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
js-sys = "0.3"
web-sys = "0.3"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
anyhow = "1"
tracing = "0.1"

# 数学
glam = "0.29"

# 渲染
wgpu = "23"
glow = "0.14"

[profile.release]
opt-level = "z"        # 优化体积
lto = true             # 链接时优化
codegen-units = 1      # 单 codegen unit
panic = "abort"        # 减小体积
strip = true           # 去除符号

[profile.release-wasm]
inherits = "release"
opt-level = "z"
lto = true
```

### 8.3 构建脚本

```bash
#!/bin/bash
# build.sh - 构建脚本

set -e

echo "Building BoxUniverse-RustWASM..."

# 1. 编译 WASM
echo "Compiling WASM..."
wasm-pack build --target web --release --out-dir pkg

# 2. 优化 WASM 体积
echo "Optimizing WASM..."
wasm-opt -Oz -o pkg/boxuniverse_bg.wasm pkg/boxuniverse_bg.wasm

# 3. 生成 TypeScript 类型
echo "Generating TypeScript types..."
wasm-bindgen --target web --out-dir pkg pkg/boxuniverse_bg.wasm

# 4. 构建 JS 包
echo "Building JS bundle..."
npm run build

# 5. 运行测试
echo "Running tests..."
cargo test
npm test

echo "Build complete!"
```

---

## 📚 参考资源

### 9.1 BoxUniverse 模块映射

| BoxUniverse 模块 | BoxUniverse-RustWASM 模块 | 说明 |
|------------------|---------------------------|------|
| boxuniverse-render | boxengine-render | 渲染器封装 |
| boxuniverse-physics | boxengine-physics | 物理系统 |
| boxuniverse-animation | boxengine-animation | 动画系统 |
| boxuniverse-scene | boxengine-scene | 场景管理 |
| boxuniverse-math | boxengine-math | 数学库 |
| boxuniverse-format | boxengine-format | 格式支持 |
| boxuniverse-ecs | boxengine-ecs | ECS 系统 |
| boxuniverse-core | boxengine-core | 核心引擎 |

### 9.2 相关项目参考

| 项目 | 参考点 |
|------|--------|
| Three.js | API 设计、功能集、社区生态 |
| Bevy | ECS 架构、WASM 支持 |
| three-d | Rust 3D 渲染库设计 |
| wgpu | WebGPU 实现 |

---

## ✅ 下一步行动

1. **确认方案** - 用户审核本 PLAN.md
2. **创建项目** - 初始化 BoxUniverse-RustWASM 项目结构
3. **实现 T1.1-T1.6** - 搭建核心框架
4. **编写示例** - 创建第一个可运行的示例

---

*文档版本: 1.0*
*创建日期: 2026-09-01*
*最后更新: 2026-09-01*
