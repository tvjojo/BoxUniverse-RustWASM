# BoxUniverse-RustWASM 升级产品规划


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


## 项目定位
**轻量级 Web 3D 业务引擎** - 面向PHP/前端开发者，提供比Three.js更简洁的API和更好的PHP集成

## 竞品分析

### Three.js 优势
- 完整的WebGL2/WebGPU渲染管线
- 丰富的材质系统 (PBR, Toon, Shader等)
- 纹理/模型加载 (glTF, FBX, OBJ)
- 后处理效果 (Bloom, SSAO, 色调映射)
- 阴影系统
- 音频系统
- 成熟的社区和文档

### BoxUniverse-RustWASM 当前状态
- ✅ 优秀的API设计
- ✅ 完整的数学库 (Vec3, Mat4, Color)
- ✅ Canvas 2D软件渲染回退 (30+示例)
- ❌ 无WebGL2/WebGPU实际渲染
- ❌ 无着色器系统
- ❌ 无纹理支持
- ❌ 无输入处理
- ❌ 无音频系统
- ⚠️ 物理/动画crate存在但未绑定

---

## 升级路线图

### Phase 1: 核心渲染能力 (Critical)

#### 1.1 WebGL2渲染管线
**目标**: 实现真正的GPU加速渲染

**任务清单**:
- [ ] 创建WebGL2渲染器类 (`js/src/WebGLRenderer.ts`)
- [ ] 实现着色器编译和链接
- [ ] 创建顶点/索引缓冲区管理
- [ ] 实现Draw Call批处理
- [ ] 添加深度测试和模板测试
- [ ] 实现视锥体裁剪

**文件变更**:
- 新增: `js/src/WebGLRenderer.ts`
- 新增: `js/src/Shader.ts`
- 新增: `js/src/Buffer.ts`
- 修改: `js/src/Renderer.ts` (添加WebGL2后端)
- 修改: `js/src/Mesh.ts` (实现实际渲染)

#### 1.2 着色器系统
**目标**: 支持自定义GLSL着色器

**任务清单**:
- [ ] 创建内置着色器库
  - [ ] 基础材质着色器 (MeshBasic)
  - [ ] Phong光照着色器
  - [ ] PBR着色器 (简化版)
- [ ] 实现着色器热重载
- [ ] 添加Uniform管理
- [ ] 创建材质着色器绑定

**文件变更**:
- 新增: `js/src/shaders/` 目录
- 新增: `js/src/shaders/mesh-basic.glsl`
- 新增: `js/src/shaders/mesh-phong.glsl`
- 新增: `js/src/shaders/mesh-pbr.glsl`

#### 1.3 纹理系统
**目标**: 支持纹理加载和绑定

**任务清单**:
- [ ] 实现纹理加载器 (PNG, JPEG, WebP)
- [ ] 创建纹理类 (`js/src/Texture.ts`)
- [ ] 支持Mipmap
- [ ] 实现纹理过滤和重复模式
- [ ] 添加立方体贴图支持

**文件变更**:
- 新增: `js/src/Texture.ts`
- 新增: `js/src/TextureLoader.ts`
- 修改: `js/src/Material.ts` (添加纹理属性)

---

### Phase 2: 交互与输入 (Important)

#### 2.1 输入系统
**目标**: 完整的输入处理

**任务清单**:
- [ ] 创建输入管理器 (`js/src/InputManager.ts`)
- [ ] 实现键盘状态跟踪
- [ ] 实现鼠标位置和按钮状态
- [ ] 添加滚轮事件
- [ ] 支持触摸事件 (移动端)
- [ ] 实现指针锁定 (FPS游戏)
- [ ] 添加游戏手柄支持

**文件变更**:
- 新增: `js/src/InputManager.ts`
- 新增: `js/src/events/` 目录
- 修改: `js/src/BoxEngine.ts` (集成输入系统)

#### 2.2 摄像机控制
**目标**: 预设摄像机控制方案

**任务清单**:
- [ ] 轨道控制器 (OrbitControls)
- [ ] 第一人称控制器 (PointerLockControls)
- [ ] 飞行控制器 (FlyControls)
- [ ] 跟随控制器 (FollowControls)
- [ ] 平滑阻尼支持

**文件变更**:
- 新增: `js/src/controls/OrbitControls.ts`
- 新增: `js/src/controls/PointerLockControls.ts`
- 新增: `js/src/controls/FlyControls.ts`
- 新增: `js/src/controls/FollowControls.ts`

---

### Phase 3: 音频与物理 (Important)

#### 3.1 音频系统
**目标**: Web Audio API集成

**任务清单**:
- [ ] 创建音频管理器 (`js/src/AudioManager.ts`)
- [ ] 实现音频加载 (MP3, WAV, OGG)
- [ ] 支持3D空间音频
- [ ] 添加音量和音调控制
- [ ] 实现音频淡入淡出
- [ ] 支持音频循环

**文件变更**:
- 新增: `js/src/AudioManager.ts`
- 新增: `js/src/AudioLoader.ts`
- 新增: `js/src/AudioListener.ts`

#### 3.2 物理系统绑定
**目标**: 将Rust物理引擎绑定到JS

**任务清单**:
- [ ] 绑定PhysicsWorld到WASM
- [ ] 绑定RigidBody
- [ ] 绑定Collider (Box, Sphere, Plane)
- [ ] 实现碰撞事件回调
- [ ] 添加射线检测
- [ ] 创建物理材质

**文件变更**:
- 修改: `crates/boxengine-wasm/src/lib.rs`
- 新增: `js/src/Physics.ts`
- 新增: `js/src/RigidBody.ts`

---

### Phase 4: 材质与效果 (Enhancement)

#### 4.1 材质系统增强
**目标**: 丰富的材质类型

**任务清单**:
- [ ] 基础材质 (MeshBasicMaterial)
- [ ] Phong材质 (MeshPhongMaterial)
- [ ] PBR材质 (MeshStandardMaterial)
- [ ] 线框材质 (WireframeMaterial)
- [ ] 点材质 (PointsMaterial)
- [ ] 自定义材质 (ShaderMaterial)

**文件变更**:
- 新增: `js/src/materials/` 目录
- 新增: `js/src/materials/MeshBasicMaterial.ts`
- 新增: `js/src/materials/MeshPhongMaterial.ts`
- 新增: `js/src/materials/MeshStandardMaterial.ts`

#### 4.2 后处理效果
**目标**: 常用后处理效果

**任务清单**:
- [ ] 后处理管道 (`js/src/postprocessing/EffectComposer.ts`)
- [ ] Bloom效果
- [ ] SSAO (环境光遮蔽)
- [ ] 色调映射
- [ ] 抗锯齿 (FXAA/MSAA)
- [ ] 景深效果

**文件变更**:
- 新增: `js/src/postprocessing/EffectComposer.ts`
- 新增: `js/src/postprocessing/BloomPass.ts`
- 新增: `js/src/postprocessing/SSAOPass.ts`

---

### Phase 5: 高级功能 (Enhancement)

#### 5.1 场景图层次
**目标**: 支持父子对象关系

**任务清单**:
- [ ] 实现场景图节点
- [ ] 支持世界/本地坐标转换
- [ ] 添加脏标记优化
- [ ] 实现视锥体裁剪

**文件变更**:
- 修改: `js/src/Scene.ts`
- 新增: `js/src/SceneNode.ts`

#### 5.2 阴影系统
**目标**: 实时阴影渲染

**任务清单**:
- [ ] 阴影贴图 (ShadowMap)
- [ ] 方向光阴影
- [ ] 点光源阴影
- [ ] 聚光灯阴影
- [ ] 阴影软化

**文件变更**:
- 新增: `js/src/shadows/ShadowMap.ts`
- 修改: `js/src/Light.ts`
- 修改: `js/src/shaders/` (添加阴影着色器)

#### 5.3 资产加载
**目标**: 支持3D模型格式

**任务清单**:
- [ ] glTF 2.0加载器
- [ ] OBJ加载器
- [ ] FBX加载器 (基础)
- [ ] 资产预加载和缓存

**文件变更**:
- 新增: `js/src/loaders/GLTFLoader.ts`
- 新增: `js/src/loaders/OBJLoader.ts`
- 新增: `js/src/loaders/FBXLoader.ts`

---

## 实施优先级

### P0 - 立即实施 (1-2周)
1. WebGL2渲染管线
2. 着色器系统
3. 纹理系统
4. 输入系统

### P1 - 短期实施 (2-4周)
1. 摄像机控制器
2. 材质系统增强
3. 物理系统绑定
4. 音频系统

### P2 - 中期实施 (1-2月)
1. 后处理效果
2. 阴影系统
3. 场景图层次
4. 资产加载

### P3 - 长期实施 (2-3月)
1. 粒子系统增强
2. 动画系统绑定
3. 性能优化
4. 文档完善

---

## 技术架构

### 渲染管线架构
```
Input → Scene Graph → Frustum Culling → Sorting → Rendering
                                                  ↓
                                            WebGL2 Context
                                                  ↓
                                            Shader Programs
                                                  ↓
                                            Vertex/Fragment Shaders
                                                  ↓
                                            Framebuffer
                                                  ↓
                                            Post-Processing
                                                  ↓
                                            Screen Output
```

### 类设计
```
BoxEngine (主入口)
├── Scene (场景管理)
│   ├── SceneNode (场景图节点)
│   └── Camera (摄像机)
├── Renderer (渲染器)
│   ├── WebGLRenderer (WebGL2渲染)
│   └── CanvasRenderer (Canvas 2D回退)
├── InputManager (输入管理)
├── AudioManager (音频管理)
├── PhysicsWorld (物理世界)
└── AssetManager (资产管理)
    ├── TextureLoader
    ├── ModelLoader
    └── AudioLoader
```

---

## 性能目标

| 指标 | 当前状态 | 目标 |
|------|---------|------|
| 三角形数量 | ~1000 (Canvas 2D) | 100,000+ (WebGL2) |
| 帧率 | 30-60 FPS | 稳定60 FPS |
| 内存占用 | ~50MB | <100MB |
| WASM大小 | ~500KB | <1MB |
| 首屏渲染 | ~2s | <1s |

---

## 兼容性目标

| 浏览器 | 当前支持 | 目标支持 |
|--------|---------|---------|
| Chrome | 94+ | 90+ |
| Firefox | 113+ | 80+ |
| Safari | 15+ | 14+ |
| Edge | 94+ | 80+ |
| 移动端 | ❌ | ✅ iOS Safari 14+, Chrome for Android |

---

## 文档计划

### API文档
- [ ] 完整的TypeScript类型定义
- [ ] 每个类的JSDoc注释
- [ ] 在线API参考

### 教程
- [ ] 快速入门指南
- [ ] 5分钟创建第一个3D场景
- [ ] 材质和光照教程
- [ ] 动画系统教程
- [ ] 物理系统教程
- [ ] 音频系统教程

### 示例
- [ ] 50+交互式示例
- [ ] 按难度分类 (初级/中级/高级)
- [ ] 按功能分类

---

## 成功指标

### 功能完整性
- [ ] WebGL2渲染管线 (100%)
- [ ] 着色器系统 (100%)
- [ ] 纹理系统 (100%)
- [ ] 输入系统 (100%)
- [ ] 音频系统 (80%)
- [ ] 物理系统 (70%)
- [ ] 后处理效果 (60%)

### 性能指标
- [ ] WebGL2渲染性能 > Three.js 80%
- [ ] WASM包大小 < 1MB
- [ ] 首屏渲染 < 1s
- [ ] 60FPS稳定运行

### 开发者体验
- [ ] API简洁性 > Three.js
- [ ] 文档完整性 > Three.js
- [ ] PHP集成体验 > Three.js
- [ ] 学习曲线 < Three.js

---

## 风险评估

| 风险 | 可能性 | 影响 | 缓解措施 |
|------|--------|------|---------|
| WASM性能不达标 | 低 | 高 | 使用SIMD优化，减少JS-WASM通信 |
| 浏览器兼容性问题 | 中 | 中 | 渐进增强，Canvas 2D回退 |
| 开发周期延长 | 高 | 中 | 优先实现核心功能，分阶段交付 |
| 与Three.js功能差距大 | 中 | 高 | 专注于差异化优势 (PHP集成、简洁API) |

---

## 差异化优势

### 1. PHP集成
- 独特的PHP SDK
- SceneBuilder链式API
- 适合PHP全栈开发者

### 2. 简洁API
- 比Three.js更简洁的API设计
- 更少的概念，相同的功能
- 更低的学习曲线

### 3. Rust性能
- WASM加速的数学运算
- 高性能的场景管理
- 更小的包体积

### 4. BoxUniverse生态
- 与BoxUniverse IDE兼容
- 可加载.boxgame文件
- 桌面和Web统一开发

---

## 总结

本升级计划将BoxUniverse-RustWASM从一个原型级项目提升为一个功能完整的轻量级Web 3D引擎。通过6个月的分阶段实施，我们将实现：

1. **完整的WebGL2渲染管线** - 真正的GPU加速渲染
2. **丰富的材质和着色器系统** - PBR、Phong、自定义着色器
3. **完整的输入和音频系统** - 游戏级的交互体验
4. **后处理和阴影效果** - 专业级的视觉效果
5. **独特的PHP集成** - 差异化竞争优势

最终目标：提供一个比Three.js更简洁、更适合PHP/前端开发者的轻量级Web 3D解决方案。
