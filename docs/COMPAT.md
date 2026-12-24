# compat 外观扩展：数学、相机控制、动画、曲线、LOD、CSS2D、几何体、场景图层与加载器

> 交付日期：**2026-12-22**  
> 范围：`@boxuniverse/boxengine/compat`（`js/src/compat/`）。全部是纯 JavaScript 类型与逻辑，
> 不新增 WASM 导出、不改变核心 WASM 体积预算；渲染仍由 Rust WebGL2 渲染器完成，
> 兼容层不调用任何 `gl.*`。

## 1. 数学类型补全（`geometry.ts` / `math.ts`）

| 类 | 主要能力 |
|---|---|
| `Vector4` | `set`/`copy`/`clone`/`add`/`sub`/`multiplyScalar`/`divideScalar`/`dot`/`length`/`lengthSq`/`normalize`/`applyMatrix4`/`equals`/`fromArray`/`toArray` |
| `Matrix3` | `identity`/`set`/`copy`/`clone`/`fromArray`/`toArray`/`setFromMatrix4`/`multiplyMatrices`/`multiply`/`premultiply`/`determinant`/`invert`/`transpose`/`getNormalMatrix`/`equals`（列主序） |
| `Spherical` | `set`/`copy`/`clone`/`equals`/`makeSafe`/`setFromVector3`/`setFromCartesianCoords` |
| `Box3` | `set`/`makeEmpty`/`isEmpty`/`copy`/`clone`/`makeBoundingBoxFromPoints`/`setFromPoints`/`setFromObject`/`expandByObject`/`expandByPoint`/`union`/`intersect`/`containsPoint`/`containsBox`/`getCenter`/`getSize`/`getBoundingSphere`/`clampPoint`/`distanceToPoint`/`intersectsBox`/`intersectsSphere`/`intersectsPlane`/`translate`/`applyMatrix4`/`equals` |
| `Sphere` | `set`/`makeEmpty`/`isEmpty`/`copy`/`clone`/`setFromPoints`/`setFromBox`/`containsPoint`/`distanceToPoint`/`intersectsSphere`/`intersectsBox`/`intersectsPlane`/`clampPoint`/`getBoundingBox`/`applyMatrix4`/`translate`/`equals` |
| `Plane` | `set`/`setComponents`/`setFromNormalAndCoplanarPoint`/`setFromCoplanarPoints`/`copy`/`clone`/`normalize`/`distanceToPoint`/`projectPoint`/`coplanarPoint`/`intersectLine`/`intersectsLine`/`intersectsBox`/`intersectsSphere`/`translate`/`applyMatrix4`/`equals` |
| `Ray` | `set`/`copy`/`clone`/`at`/`lookAt`/`recast`/`closestPointToPoint`/`distanceSqToPoint`/`distanceToPoint`/`intersectSphere`/`intersectsSphere`/`intersectBox`/`intersectsBox`/`intersectPlane`/`intersectsPlane`/`applyMatrix4`/`equals` |
| `Frustum` | `set`/`copy`/`clone`/`setFromProjectionMatrix`/`intersectsObject`/`intersectsSphere`/`intersectsBox`/`containsPoint` |
| `Vector2` | 除纹理 UV 所需字段外，新增 `add`/`sub`/`addVectors`/`subVectors`/`multiplyScalar`/`divideScalar`/`negate`/`dot`/`cross`/`length`/`lengthSq`/`normalize`/`distanceTo`/`distanceToSquared`/`lerp`/`lerpVectors`（供曲线、`CSS2DObject.center` 等复用） |

`Matrix4` 新增 `set`/`makeBasis`/`extractBasis`/`getMaxScaleOnAxis`；`Vector3` 新增
`addVectors`/`subVectors`/`addScaledVector`/`crossVectors`/`applyMatrix3`/`applyNormalMatrix`/
`negate`/`setScalar`/`min`/`max`/`clamp`/`applyAxisAngle` 与 three.js 拼写别名
`distanceToSquared`。

要点：

- `Matrix4.lookAt(eye, target, up)` 返回**视图矩阵** `R^T · T(-eye)`（与 three.js 一致，可直接
  作为相机 `matrixWorldInverse` 使用）。
- `Vector3.applyNormalMatrix(m3)` 按列主序 3×3 读取法线矩阵（`e[0],e[3],e[6] / e[1],e[4],e[7] /
  e[2],e[5],e[8]`），变换后归一化。
- `Frustum.intersectsBox` 与 `intersectsObject` 使用**逐平面球半径退化测试**
  （每个平面取 `normal·positiveVertex + constant` 与负半径比较），不使用 `Plane.intersectsBox`
  的 straddle 语义。
- `Raycaster` 的 `ray` 字段改用 `geometry.ts` 的 `Ray`。
- 这些数学类型只持有普通数字/数组，不占用 GPU 或 DOM 资源，因此没有 `dispose()`；
  单测见 `js/tests/compat-geometry.test.ts`（12 项）。

## 2. 相机控制（`controls.ts`）

| 类 | 用途与主要 API |
|---|---|
| `OrbitControls` | 围绕 `target` 的球坐标轨道控制。`mouseButtons`（`MOUSE.LEFT/MIDDLE/RIGHT` → `ROTATE/DOLLY/PAN`）、`touches`（单指旋转 / 双指缩放平移）、`screenSpacePanning`、`enableDamping`/`dampingFactor`、距离与极角/方位角限制、指针捕获、`connect()`/`disconnect()`/`update()`/`dispose()` |
| `MapControls` | 地图浏览语义：继承 `OrbitControls`，`screenSpacePanning = false`，默认左键**地面平移**、中键缩放、右键旋转；平移在 `update()` 中立即应用并清零偏移，旋转按阻尼指数衰减 |
| `PointerLockControls` | 第一人称指针锁定视角。`lock()`/`unlock()`/`isLocked`/`pointerSpeed`/`minPolarAngle`/`maxPolarAngle`、`getObject()`/`getDirection()`/`moveForward(distance)`/`moveRight(distance)`；监听 `document` 的 `pointerlockchange`/`pointerlockerror`/`mousemove`；`connect()`/`disconnect()`/`dispose()` |
| `FlyControls` | 六自由度飞行。键盘 `WASD` 平移、`R/F` 升降、`Q/E` 滚转、方向键视角；`dragToLook` 时拖拽旋转；`movementSpeed`/`rollSpeed`/`rotationSpeed`/`autoForward`；每帧调用 `update(deltaSeconds)`；`isMoving()`/`connect()`/`disconnect()`/`dispose()` |

全部控制类：

- 只从 DOM 输入计算相机变换，不触碰 WebGL 上下文；没有 `domElement` 时仍可编程调用。
- `dispose()` 可重复调用，移除所有 DOM 监听并清空按键/拖拽状态；初始化脚本、相机切换或页面
  卸载时必须调用。
- 兼容导出 `MOUSE`、`TOUCH`、`MouseButtons`、`TouchActions`、`ControlEvent`。
- 单测见 `js/tests/compat-controls.test.ts`（10 项），浏览器证据见 §11 与
  `js/e2e/compat-controls-animation.spec.ts`。

## 3. 动画系统（`animation.ts`）

- **轨道**：`KeyframeTrack` 及子类 `NumberKeyframeTrack`、`VectorKeyframeTrack`、
  `QuaternionKeyframeTrack`、`ColorKeyframeTrack`。支持 `InterpolateDiscrete` /
  `InterpolateLinear`（默认）/ `InterpolateSmooth`；轨道时间必须升序且值数量与关键帧匹配。
- **片段**：`AnimationClip(name, duration, tracks)`；`duration < 0` 时按最长轨道自动计算
  （`resetDuration()`）；`clone()`；`dispose()` 清空轨道引用。
- **属性绑定**：轨道名使用 `node.property` 语法，可指向节点/材质/灯光属性，例如
  `hero.position`、`hero.quaternion`、`hero.material.color`、`hero.material.opacity`、
  `sun.intensity`；标量分量可用 `[x]`/`[y]`/`[z]`/`[w]`、`[r]`/`[g]`/`[b]`/`[a]` 或数字下标。
  绑定通过 `mixer.clipAction(clip, root?)` 的根对象 `getObjectByName` 解析；无法解析的轨道被跳过。
- **播放**：`AnimationMixer(root)` 缓存 `clipAction()` / `existingAction()`；`update(delta)` 推进所有
  活动动作并写入场景图；`stopAllAction()`；`uncacheAction()` / `uncacheClip()` / `uncacheRoot()`；
  `dispose()` 停止全部动作、清空缓存与监听并使后续 `update()` 变成空操作、`clipAction()` 抛错。
- **`AnimationAction`**：`play()`/`stop()`/`reset()`/`halt(duration?)`、`time`（可读写，用于
  确定性 seek）、`timeScale`、`weight`、`paused`、`enabled`、`setLoop(mode, repetitions)`、
  `setWeight`/`setEffectiveWeight`/`setEffectiveTimeScale`、`fadeIn`/`fadeOut`/
  `crossFadeFrom`/`crossFadeTo`/`stopFading`、`isRunning()`/`isScheduled()`。
- **循环与事件**：`LoopOnce`、`LoopRepeat`、`LoopPingPong`；`clampWhenFinished`。跨越循环边界时
  Mixer 派发 `loop`（`{ type, action, loopDelta }`），`LoopOnce` 结束或达到 `repetitions` 时派发
  `finished`（`{ type, action, direction }`）；用 `addEventListener()` / `removeEventListener()` 订阅。
- **混合**：同一帧内按解析后的绑定键聚合权重。总权重 ≥1 时归一化加权；<1 时与原值快照按
  `1 - totalWeight` 混合；四元数按首个动作对齐半球符号后加权并归一化，避免翻转。
- **边界**：这是 **JS 场景属性动画**，不处理骨骼蒙皮/morph target（它们仍走 Rust glTF 动画管线）；
  常量 `AdditiveAnimationBlendMode`、`ZeroCurvatureEnding` 等按 three.js 数值导出，但加性混合与
  切线结束模式暂未参与求值；`crossFadeTo(..., warp)` 的 `warp` 参数被忽略；`stop()` 只解除调度，
  不把属性恢复为动画前的值（原值仅用于权重 <1 的混合）；`dispose()` 之后 `update()` 为空操作。
- 单测见 `js/tests/compat-animation.test.ts`（12 项）。

## 4. 曲线与路径（`curves.ts`）

| 类 | 主要能力 |
|---|---|
| `Curve<T>` | 抽象基类：`getPoint(t, target?)`、`getPointAt(u, target?)`（按弧长）、`getPoints(divisions)`、`getSpacedPoints(divisions)`、`getLength()`、`getLengths(divisions)`、`updateArcLengths()`、`getUtoTmapping(u, distance?)`、`getTangent(t)`、`getTangentAt(u)`、`computeFrenetFrames(segments, closed)`、`copy(source)`；`arcLengthDivisions`（默认 200）与 `cacheArcLengths` |
| `LineCurve` / `LineCurve3` | 2D / 3D 直线段 |
| `QuadraticBezierCurve` / `QuadraticBezierCurve3` | 2D / 3D 二次贝塞尔 |
| `CubicBezierCurve` / `CubicBezierCurve3` | 2D / 3D 三次贝塞尔 |
| `CatmullRomCurve3` | 3D Catmull-Rom 样条：`points`、`closed`、`curveType`（`centripetal` 默认 / `chordal` / `catmullrom`）、`tension`；重复控制点使用 `dt >= 1e-4` 保护 |
| `SplineCurve` | 2D 均匀 Catmull-Rom 样条（`points`） |
| `EllipseCurve` | 2D 椭圆/圆弧：`aX`/`aY`/`xRadius`/`yRadius`/`aStartAngle`/`aEndAngle`/`aClockwise`/`aRotation` |
| `CurvePath<T>` | `curves` 分段列表、`add()`、`closePath()`、`getPoint(t)`、`getPointAt(u)`、`getLength()`、`getCurveLengths()`、`updateArcLengths()`；`autoClose` 字段按 three.js 保留 |
| `Path` | 2D 绘制式路径：`moveTo`/`lineTo`/`quadraticCurveTo`/`bezierCurveTo`/`splineThru`/`setFromPoints`/`absarc`/`absellipse`/`closePath`、`currentPoint` |
| `Shape` | `Path` + `holes: Path[]`；`extractPoints(divisions)` / `getPointsHoles(divisions)` 把轮廓与孔采样为 `Vector2` 环 |

要点与边界：

- `getPoint(t)` 使用自然参数；`getPointAt(u)` 先用弧长表二分查找 `t`，因此 `getSpacedPoints()`
  的相邻点按弧长均匀分布；`getTangent()` 用有限差分并归一化，退化曲线回退到 +X。
- 弧长表缓存到 `curve.cacheArcLengths`；**修改控制点后必须调用 `updateArcLengths()`**（单测显式
  验证缓存未刷新前保持旧长度）。`CurvePath.updateArcLengths()` 会先递归刷新所有子曲线并清空
  `cacheLengths`，避免子段缓存陈旧。
- `CurvePath.getPoint(t)` 把 `t` 视作整条路径的弧长比例（与 three.js 的曲线路径采样一致），
  `CurvePath.closePath()` 追加一条首尾直线段；`Path.closePath()` 仅在 `currentPoint` 与首点不同
  时补线。
- `CatmullRomCurve3` 支持闭合环（`closed = true`，`getPoint(0)` 与 `getPoint(1)` 首尾相接）、
  三种参数化与零长段保护；`EllipseCurve` 支持顺时针/逆时针、整圆与旋转。
- 纯 JS 数据/数学对象（只持有数字与数组），**没有 GPU/DOM 资源，无需 `dispose()`**。
- 单测见 `js/tests/compat-curves.test.ts`（15 项，含 `Vector2` 算术与 `CurvePath`/`Path`）。

## 5. 细节层次（`LOD.ts`）

- `LOD extends Object3D`：
  - `addLevel(object, distance = 0, hysteresis = 0)`：按 `distance` 升序插入 `levels` 并把
    `object` 加为子节点；距离与滞后带取绝对值；首个 level 立即可见，之后新增 level 时保持当前
    可见 level 不变（其索引随插入更新），直到下一次 `update(camera)`。
  - `levels: LODLevel[]`（`{ object, distance, hysteresis }`）。
  - `getCurrentLevel()`：当前 level 索引，空时为 `-1`。
  - `getObjectForDistance(distance)`：仅按 `distance >= level.distance` 选择（忽略 hysteresis，
    与 three.js 一致）。
  - `update(camera)`：从相机世界位置与 LOD 世界位置算距离；进入更远 level 需
    `distance >= level.distance + level.hysteresis`，退回更近 level 需
    `distance < level.distance - level.hysteresis`，因此阈值附近不会抖动。`autoUpdate = false`
    时跳过更新。
  - `removeLevel(object)`：从 `levels` 移除；若仍为子节点则从子节点移除。
  - `dispose()`：移除所有 level 及其子对象、清空 `levels`、索引回到 `-1`；可重复调用。
- **渲染集成**：`WebGLRenderer.render(scene, camera)` 在 `bridge.sync(scene, camera)` **之前**
  遍历场景并调用每个 `autoUpdate` LOD 的 `update(camera)`，然后才把 effective visibility 下发
  给 Rust 引擎；未选中的 level 不产生 draw。`LOD` 节点本身在桥接层是隐藏的变换代理（与 `Group`
  相同）。
- **边界**：距离按相机世界位置计算（若相机对象带正数 `zoom` 字段则除以 `zoom`；当前 compat
  相机没有 `zoom` 字段）；只做可见性切换，不合并/烘焙几何；`dispose()` 会从 LOD 移除子对象但
  不会递归 `dispose()` 子对象自身持有的资源。
- 单测见 `js/tests/compat-lod-css2d.test.ts`（LOD 4 项 + CSS2D 4 项）。

## 6. CSS2D 标注层（`css2d.ts`）

| 类 | 用途与主要 API |
|---|---|
| `CSS2DObject` | 挂在 compat 场景节点上的 DOM 标注：`element`（可传入或自动创建 `<div>`）、`center: Vector2`（默认 `(0.5, 0.5)`）、`isCSS2DObject`、`disposed`、`dispose()`（从 DOM 移除并隐藏，可重复调用） |
| `CSS2DRenderer` | `domElement`、`setSize(width, height)`、`getSize()`、`render(scene, camera)`、`dispose()`、`isDisposed`；`domElement` 可由 `{ element }` 传入外部容器，否则自动创建 `<div>` |

渲染语义：

- `render(scene, camera)` 先更新场景矩阵与相机矩阵，用 `projectionMatrix · inverse(camera.matrixWorld)`
  把标注节点世界位置投影到 NDC，再换算为像素坐标并写入
  `transform: translate(${-100*center.x}%,${-100*center.y}%) translate(${sx}px,${sy}px)`；
  `zIndex` 取 `Math.round((1 - ndcZ) * 500000)`，近处标注覆盖远处标注。
- 标注在以下情况隐藏（`display = none`）：节点或任一祖先 `visible = false`、标注已
  `dispose()`、相机后方（裁剪空间 `w <= 1e-6`）、超出 near/far（NDC z 不在 `[-1, 1]`）、
  或已从场景移除（上一次渲染跟踪过但本次未再访问）。
- 标注首次可见时才追加到 `domElement`；`setSize()` 设置容器宽高并有 `overflow: hidden`。
  渲染器不做视口外的 DOM 裁剪（与 three.js 一致：元素仍在 DOM 中，仅被容器裁剪）。
- `dispose()` 隐藏并移除所有已跟踪标注；外部传入的容器保留在文档中，自动创建的容器若已挂到
  DOM 则一并移除；`render()` 在 dispose 后为空操作，`dispose()` 可重复调用。
- **桥接**：`CSS2DObject` 是纯 DOM 标注，`CompatBridge` 跳过它，不会在 Rust 引擎里创建对象；
  其世界位置由父节点变换决定。渲染像素仍全部来自 Rust WebGL2。
- 单测见 `js/tests/compat-lod-css2d.test.ts`（使用 `jsdom` 环境验证投影、中心偏移、zIndex、
  遮挡/可见性、stale 标注隐藏与 dispose 容器规则）。

## 7. 几何体生成与自定义网格（`geometries.ts`）

| 类 | 主要能力 |
|---|---|
| `BufferAttribute` | `array`/`itemSize`/`count`/`normalized`；`getX/Y/Z/W`、`setX/Y/Z/W`、`setXY`/`setXYZ`/`setXYZW`；`needsUpdate = true` 递增 `version`（桥接据此判断重传）；plain array 自动复制为 `Float32Array` |
| `BufferGeometry` | `attributes`（`position`/`normal`/`uv`）、`index`、`setAttribute`/`getAttribute`/`hasAttribute`/`deleteAttribute`、`setIndex`/`getIndex`、`setFromPoints`、`computeVertexNormals()`、`computeBoundingBox()`/`computeBoundingSphere()`、`dispose()`、`revision`（几何 + 全部属性/索引版本单调递增）、`toUploadData()`（转换为 `upload_mesh` 的扁平数组，含格式校验与 `lastError`） |
| `ShapeGeometry` | `new ShapeGeometry(shapes, curveSegments = 12)`；将 `Shape` 轮廓与孔三角化为 XY 平面、朝向 +Z 的网格（法线 `(0,0,1)`，UV 为 `(x, y)`）；支持单个或多个 `Shape` |
| `ExtrudeGeometry` | `new ExtrudeGeometry(shapes, options)`；沿 +Z 挤出：前后盖、侧壁、孔洞、`depth`、`steps`、`curveSegments`；法线与绕序朝外 |
| `LatheGeometry` | `new LatheGeometry(points, segments = 12, phiStart = 0, phiLength = 2π)`；(radius, height) 轮廓绕 Y 轴旋转成面；支持部分弧段与法线计算 |
| `TubeGeometry` | `new TubeGeometry(path, tubularSegments = 64, radius = 1, radialSegments = 8, closed = false)`；沿 3D 曲线用 `computeFrenetFrames` 扫出管面，支持开放/闭合曲线与显式法线 |

**网格上传与生命周期（`bridge.ts`）**：

- `Mesh.geometry` 接受图元名字符串或 `BufferGeometry`。桥接为每个几何体在首次同步时调用
  `upload_mesh(name, positions, normals, uvs, indices)`（名为 `compat_geom_<id>`），随后
  `set_object_mesh(meshName, geometryName)`；缺少法线/UV 时上传空数组，由 Rust 侧重算法线/补零。
- 每个几何体**每个 revision 只上传一次**；属性数组修改后设置 `attribute.needsUpdate = true`
  （或调用 `computeVertexNormals()` / `setIndex()` 等）会在同一槽位重传，绑定保持有效；
  静态帧零上传调用。
- 多个 `Mesh` 可共享同一 `BufferGeometry`（只上传一次）；最后一个引用消失后桥接调用
  `remove_mesh` 释放引擎网格。`BufferGeometry.dispose()` 标记释放：下一次同步清空绑定、
  隐藏使用该几何体的网格并移除上传；之后给 `Mesh.geometry` 换回图元名字符串会重建引擎对象并恢复绘制。
- `BufferGeometry` 没有 `position`/索引非 3 倍数/索引越界时 `toUploadData()` 返回 `null` 并写入
  `lastError`（同一 revision 不会每帧重试）；`Mesh.lastError` 记录桥接侧错误。
- 引擎若未实现 `upload_mesh`/`set_object_mesh`，带 `BufferGeometry` 的网格回退为隐藏 box 代理
  （不会错误绘制占位方块），`Mesh.lastError` 给出原因。
- `CompatibilityBridge.geometryCount()` 返回当前上传的几何体数，`dispose()` 释放全部上传。

边界与差异：

- `BufferGeometry` 只支持固定 `position`(vec3) / `normal`(vec3) / `uv`(vec2) 三种属性名与单个
  索引缓冲；`groups`、`drawRange` 字段保留但桥接**不转发**（始终绘制完整索引列表）。
- `InstancedMesh` / `BatchedMesh` 仍只接受引擎图元名字符串（不接受 `BufferGeometry` 对象）；
  `BatchedMesh.addGeometry` 可接受已上传网格名。
- `Shape` 三角化使用纯 JS **ear clipping + 孔桥接**，自动把外轮廓整理为 CCW、孔整理为 CW；
  适用于简单多边形与常见孔洞（已在方孔、星形、圆孔上验证），对自交多边形不做修复。
- `ShapeGeometry` 输出位于 XY 平面、法线 +Z、UV 为 `(x, y)`，与 three.js 一致；`Shape.extractPoints`
  对直线段只取端点、对曲线/椭圆按 `divisions` 采样。
- `ExtrudeGeometry` 当前仅生成**平头挤出**：`bevelEnabled` 默认 `false`（与 three.js 默认 `true`
  不同），且即使传入 `bevelEnabled: true` 也不会生成倒角几何（`bevelThickness`/`bevelSize`/
  `bevelSegments` 仅保留在 `parameters` 中）；`depth` 为挤出的 Z 厚度、`steps` 细分侧壁。
- `LatheGeometry` 的轮廓点应按 **Y 递增**排列（与 three.js 示例一致）以保证外表面朝向；
  两端半径为 0 时会产生退化三角形，浏览器端会被剔除/忽略。
- `TubeGeometry` 要求路径实现 `getPointAt` 与 `computeFrenetFrames`（3D `Curve` 均可）；
  `computeFrenetFrames` 使用平行输运避免扭转，闭合曲线会分配接缝修正。
- `BufferGeometry`/生成器只持有 CPU 数组，无 GPU 句柄；`dispose()` 是标记与版本递增（不抛错、可重复调用），
  实际引擎释放由桥接在下一次同步完成。
- 单测见 `js/tests/compat-geometries.test.ts`（12 项）。

## 8. 场景图补全：图层、排序键、事件与渲染钩子

### 8.1 `Layers` 与 `renderOrder`（`layers.ts` / `bridge.ts` / `Raycaster.ts`）

- **`Layers`**：32 位无符号掩码（默认仅通道 0，`mask = 1`），提供 `set`/`enable`/`disable`/
  `toggle`/`enableAll`/`disableAll`/`test`，`mask` 始终为无符号 32 位数值。
- **`Object3D.layers` / `Object3D.renderOrder`**：每个节点（含 `Camera`、`Light`、`Mesh`、
  `Group`）默认 `layers = new Layers()`、`renderOrder = 0`。
- **桥接同步**：
  - 每个节点在变化时调用引擎 `set_layers(name, layers.mask)`（状态缓存，静态帧零调用；
    引擎对象重建时状态复位并重推）。
  - `WebGLRenderer.render()` 的 `bridge.sync(scene, camera)` 在相机掩码变化时调用
    `set_active_layers(camera.layers.mask)`（缓存，静态帧零调用）。Rust 引擎按
    `object.layers & active_layers` 过滤普通网格、`InstancedMesh` 组与**灯光**（含点光/聚光/方向光）。
  - `AmbientLight` 不进引擎灯光列表，而是在桥接层累加为 `set_ambient_color`；累加时同样检查
    `(ambient.layers.mask & camera.layers.mask) !== 0`，因此环境光也遵守相机图层。
  - 图层是**逐节点**语义，不从父节点继承（与 three.js 一致）：父节点被相机图层排除不会连带
    隐藏其子节点，除非未来引擎层级可见性另有处理；当前桥接层只折叠 `visible` 祖先链。
- **`Raycaster.layers`**：默认只拾取通道 0；`intersectObjects()` 先按 `raycaster.layers.test(object.layers)`
  过滤 JS 侧候选对象。调用 Rust `raycast_scene` 前临时把引擎 `active_layers` 设为全 1
  （`0xffffffff`）并在 `finally` 中恢复原值，避免渲染相机的图层掩码把拾取对象过滤掉。
  缺少 `active_layers()` getter 的引擎不会被临时改写（此时仍受引擎当前活动图层影响）。
- **`renderOrder`**：变化时调用引擎 `set_render_order(name, order)`（取整，非有限值为 0；
  静态帧零调用）。引擎以该值作为场景实例稳定排序键；最终绘制顺序还受引擎程序合批与
  不透明/透明通道规则影响。
- 单测见 `js/tests/compat-scene-layers.test.ts`（Layers/桥接/Raycaster 4 项）。

### 8.2 `EventDispatcher`（`events.ts`）

- 独立纯 JS 类：`addEventListener(type, listener)`（忽略重复监听）、
  `removeEventListener(type, listener)`、`hasEventListener(type, listener?)`、
  `dispatchEvent({ type, ... })`。
- 监听器按注册顺序调用，`this` 绑定为派发者；若事件对象未提供 `target` 则自动写入派发者。
- **继承关系**：`Object3D`（因此 `Scene`/`Mesh`/`Camera`/`Light`/`Group`/`LOD`/`CSS2DObject`）、
  `Material`、`Texture`、`BufferGeometry` 均继承 `EventDispatcher`；`AnimationMixer` 与
  各控制器保留各自已有的监听实现。
- 事件派发只是同步 JS 调用，不触碰引擎或 GPU；单测见 `compat-scene-layers.test.ts`（Event 2 项）。

### 8.3 `Object3D` 变换/遍历辅助与渲染钩子

| 分类 | 新增 API |
|---|---|
| 世界空间查询 | `getWorldDirection(target?)`（节点返回世界 +Z；`Camera` 仍覆盖为 -Z）、`getWorldScale(target?)` |
| 本地变换 | `applyMatrix4(matrix)`、`applyQuaternion(q)`、`setRotationFromAxisAngle`/`setRotationFromEuler`/`setRotationFromQuaternion`/`setRotationFromMatrix`、`rotateOnAxis`/`rotateOnWorldAxis`、`rotateX/Y/Z`、`translateOnAxis`、`translateX/Y/Z` |
| 层级操作 | `attach(object)`（保持世界变换重新挂载）、`removeFromParent()`、`clear()`、`getObjectByProperty(name, value)`、`traverseVisible(callback)`、`traverseAncestors(callback)` |
| 渲染钩子 | `onBeforeRender(renderer, scene, camera, geometry, material, group)`、`onAfterRender(...)`（默认空实现，可覆盖或赋实例函数） |

**钩子调用顺序与边界（`renderer.ts`）**：

- `WebGLRenderer.render()` 先 `scene.updateMatrixWorld()`，随后遍历场景调用自定义的
  `onBeforeRender`；随后更新 `LOD`、`bridge.sync(scene, camera)`、`engine.render()`，最后对
  刚才记录的节点调用 `onAfterRender`。
- 因此 `onBeforeRender` 中的位置/材质/可见性/图层修改会在**同一帧**同步到 Rust 引擎；
  `onAfterRender` 中的修改从下一帧生效。
- 只有可见祖先链全部可见、且 `camera.layers.test(object.layers)` 通过的自定义钩子才会被调用；
  非 `Mesh` 节点的 `geometry`/`material` 实参为 `null`，`group` 当前恒为 `null`。
- 钩子异常不捕获（与 three.js 一样直接向上抛出）；默认原型空实现不产生额外分配。
- 边界：`attach`/`add` 不阻止把节点挂到自身后代形成环；`setRotationFromMatrix(Matrix4)` 会把
  列主序 4×4 的上左 3×3 转成内部行主序数组再写入四元数；纯 JS 场景图对象无 `dispose()`。
- 单测见 `compat-scene-layers.test.ts`（Object3D 辅助 4 项 + 渲染钩子 2 项）。

## 9. 动态纹理与加载器（`textures.ts` / `loaders.ts`）

### 9.1 `CanvasTexture` / `VideoTexture`

| 类 | 主要能力 |
|---|---|
| `CanvasTexture` | 继承 `Texture`，`type='CanvasTexture'`、`isCanvasTexture=true`；构造时把画布作为 `image` 并自动 `needsUpdate = true`（version 1）。每次重绘画布后设置 `texture.needsUpdate = true`，桥接在下一次同步重新上传（同一 `compat_tex_<id>` 槽位） |
| `VideoTexture` | 继承 `Texture`，`type='VideoTexture'`、`isVideoTexture=true`；`minFilter`/`magFilter` 默认 `LinearFilter`、`generateMipmaps=false`，可选 `wrapS`/`wrapT`；`update()` 仅在 `video.readyState >= HAVE_CURRENT_DATA`（缺省 2）且 `currentTime` 前进（或无 `currentTime` 字段）时递增 `needsUpdate`，同一帧重复调用不会重复上传 |
| `Texture.update()` | 基类空实现；`WebGLRenderer.render()` 对每个可见且相机图层匹配的 `Mesh` 的 `map` 与全部次级贴图（`normalMap`/`roughnessMap`/`metalnessMap`/`aoMap`/`emissiveMap`/`alphaMap`）调用一次 `update()`，再执行 `bridge.sync()`，因此自定义动态纹理可覆盖该方法实现逐帧刷新 |

要点与边界：

- 画布像素通过 `texturePixels()` 的 `drawablePixels()` 读取（优先 `OffscreenCanvas` 2D，
  否则临时 `<canvas>` 2D 的 `drawImage` + `getImageData`）；`flipY` 仍在上传前翻转行序。
- `CanvasTexture` **不会自动检测画布变化**，必须手动 `needsUpdate = true`（与 three.js 一致）。
- `VideoTexture` 依赖浏览器对 `<video>` 的解码与 `drawablePixels` 可读取当前帧；视频尚未就绪时
  `toUploadData`/`texturePixels` 返回 `null`，桥接保持未绑定直到出现有效帧。CanvasTexture 的
  逐像素重传由 e2e 验证；VideoTexture 的 `readyState`/`currentTime` 门控由单测覆盖，未在无头
  e2e 中播放真实视频。
- 两个类均继承 `Texture`/`EventDispatcher`，`dispose()` 清空 `image` 并让桥接在下一次同步释放
  引擎纹理上传。

### 9.2 `LoadingManager` / `Cache` / `Loader` / `FileLoader` / `ImageLoader` / `TextureLoader`

- **`LoadingManager`**：
  - 构造 `(onLoad?, onProgress?, onError?)`；字段 `onStart(url, loaded, total)`、`onLoad()`、
    `onProgress(url, loaded, total)`、`onError(url)`、`itemsTotal`、`itemsLoaded`、`isLoading`。
  - `itemStart(url)` 增加 `itemsTotal`，仅在一批加载首次开始时调用 `onStart`；`itemEnd(url)`
    增加 `itemsLoaded` 并调用 `onProgress`，全部完成时重置 `isLoading=false` 并调用 `onLoad`；
    `itemError(url)` 调用 `onError`（不增加 `itemsLoaded`）。
  - `setURLModifier(fn|null)` + `resolveURL(url)`；`addHandler(regex, loader)`、
    `getHandler(url)`、`removeHandler(regex)`。单例 `DefaultLoadingManager` 作为各 Loader 默认值。
- **`Cache`**：静态 `enabled`（默认 `false`）、`files` Map，`add/get/remove/clear`；关闭时
  `add` 不写入、`get` 返回 `undefined`。`FileLoader`/`ImageLoader` 以解析后的 URL 为键。
- **`Loader`（抽象基类，继承 `EventDispatcher`）**：`manager`、`path`、`resourcePath`、
  `requestHeader`、`crossOrigin`、`withCredentials`；`loadAsync(url, onProgress?)` 包装
  `load()` 回调为 Promise；链式 `setPath`/`setResourcePath`/`setRequestHeader`/
  `setWithCredentials`/`setCrossOrigin`。
- **`FileLoader`**：`responseType` 支持 `arraybuffer`（默认）/`text`/`json`/`blob`，
  `setResponseType`/`setMimeType`；请求 URL 为 `manager.resolveURL(path + url)`，可注入
  `fetchImpl`；转发 `requestHeader`，`withCredentials=true` 时 `credentials='include'`。
  响应体可读流时逐块累计并派发 `ProgressEvent`（`lengthComputable` 取决于 `content-length`），
  无流时退回 `response.arrayBuffer()` 后派发一次进度；成功调用 `onLoad(response)` 并
  `dispatchEvent({type:'load', url, response})`，HTTP 非 2xx/网络错误调用 `onError`、派发
  `error` 事件并 `manager.itemError(url)`。
- **`ImageLoader`**：解析 URL（`manager.resolveURL(path + url)`），支持 `Cache`/`crossOrigin`；
  通过 `document.createElementNS(...,'img')` 加载，`load` 事件回调 `HTMLImageElement` 并写入
  `Cache`，错误派发 `error` 事件并 `manager.itemError(url)`；无 `document` 时立即报错。
- **`TextureLoader`**：现在继承 `Loader`，默认使用 `DefaultLoadingManager`，支持 `path`/
  `manager.resolveURL`/`EventDispatcher` 的 `load`/`error` 事件；`load(url, onLoad, onProgress,
  onError)` 立即返回 `Texture` 并在后台 fetch→blob→`createImageBitmap`（或 `<img>` 回退）解码，
  完成后设置 `image`/`needsUpdate=true` 并 `manager.itemEnd(url)`；保留实例级缓存
  `getCached`/`isCached` 与 `dispose()`，`loadAsync(url)` 解析到解码完成的 `Texture`。
- 边界：`FileLoader` 目前不支持 `AbortController` 取消/并发去重（核心 `src/LoadingManager.ts`
  已有独立实现，二者不共享状态）；`ImageLoader`/`TextureLoader` 依赖浏览器 DOM/解码器；
  `TextureLoader` 的缓存按输入 `url` 存储，不等同于全局 `Cache`；`Loader` 的 `resourcePath`
  仅保存，供未来 loader 使用。
- 单测见 `js/tests/compat-loaders.test.ts`（9 项）。

### 9.3 次级材质贴图槽（PBR maps，`materials.ts` / `bridge.ts`）

| 字段 | 引擎 / WASM | 说明 |
|---|---|---|
| `normalMap` + `normalScale`（`Vector2`） | `set_material_map(name, 'normal', tex)` + `set_material_map_transform` + `set_material_normal_scale(x, y)` | 切线空间法线贴图；有 `TANGENT` 属性时用顶点切线，否则用屏幕空间导数 cotangent frame；`normalScale` 两轴独立 |
| `roughnessMap` / `metalnessMap` | `set_material_map(name, 'roughness' \| 'metalness', tex)` | 独立的 three.js 粗糙度（G）/ 金属度（B）贴图，与 glTF packed `metallic_roughness` 槽分离 |
| `aoMap` + `aoMapIntensity` | `set_material_map(name, 'occlusion', tex)` + `set_material_occlusion_strength(0..1)` | 只调制间接光（ambient/hemisphere/IBL） |
| `emissiveMap` + `emissive` + `emissiveIntensity` | `set_material_map(name, 'emissive', tex)` + `set_material_emissive` | 自发光颜色 × 强度再乘贴图；无贴图时也走运行时 `u_emissive` |
| `alphaMap` | `set_material_map(name, 'alpha', tex)` | 采样 G 通道乘入 alpha，在 cutout/混合判定之前 |
| `side`（`FrontSide=0` / `BackSide=1` / `DoubleSide=2`） | `set_material_double_sided` / `material_double_sided` | `DoubleSide` 关闭背面剔除；`BackSide` 不翻转正面（按 FrontSide 近似） |
| 诊断 | `material_maps(name)` → `[base, metallic_roughness, normal, occlusion, emissive, roughness, metalness, alpha]` | 槽位或 `-1` |

要点与边界：

- 每个次级贴图通过同一个 `ensureTexture()` 上传并按 version 共享；删除/`dispose()` 会在
  `releaseUnusedTextures()` 中释放所有引用（包含所有次级槽位）。
- 次级贴图使用各自的 `repeat`/`offset`/`rotation`/`center`；与 three.js 一致，围绕
  `center` 旋转被折算进仿射 offset 后传给引擎的 per-map uniform（`u_map_uv_a/b[8]`）。
- 引擎公开 API：`set_material_map(name, map, texture)`、`clear_material_map(name, map)`、
  `set_material_map_transform(name, map, scaleX, scaleY, offsetX, offsetY, rotation)`、
  `set_material_normal_scale`、`set_material_occlusion_strength`、`set_material_double_sided`；
  `map` 接受 `base` / `metallic_roughness` / `normal` / `occlusion`（`ao`） / `emissive` /
  `roughness` / `metalness`（`metallic`） / `alpha`，未知槽位或贴图返回 `false` 且不改状态。
- 贴图单元分配：glTF 5 槽在 unit 7–10，兼容 roughness/metalness/alpha 在 11/14/15（加基础色 2、
  阴影 1/6、IBL 3/4/5，仍不超过 WebGL2 16 个 fragment texture unit 下限）。
- `alphaMap` 使用绿色通道且只影响着色器 alpha，**不会**改变纹理的 `has_alpha` 分类：若需要半透明
  混合路径请让基础贴图带 alpha 或设置 `opacity < 1`；配合 `alphaTest > 0` 时可直接走 cutout。
- `normalMap`/`aoMap`/`emissiveMap`/`alphaMap` 的 UV 缺省使用 `uv0`（compat `BufferGeometry`
  只上传 `uv0`）；glTF 材质的 `TEXCOORD_1` + `KHR_texture_transform` 走引擎内部的 per-map
  `uv_sets` / `uv_transforms`。
- 单测见 `js/tests/compat.test.ts`（新增 secondary PBR maps/emissive/DoubleSide 测试，
  `compat.test.ts` 共 69 项；纹理 describe 含基础贴图与次级贴图测试）。

## 10. 后处理链与环境（`renderer.ts` 扩展）

> 这两组接口是 **BoxEngine 扩展**（three.js 核心没有 Bloom/SSAO/环境预设对象，通常由
> `EffectComposer`/PMREM 等 addon 实现）。它们通过 `WebGLRenderer` 的最新 Rust 能力直接
> 暴露引擎原生后处理链与 IBL；类型见 `PostProcessingFacade` / `EnvironmentFacade`。
> 后处理基础方法复用既有 WASM 导出；AO 算法切换（`set_ao_mode`/`ao_mode`）与
> 滤镜（调色 / LUT / 色差 / 胶片颗粒）与次级材质贴图槽新增对应 WASM 导出，核心 WASM 经
> “emissive 运行时化”去重后为 2412 KB（仍 < 2560 KB 预算）。

### 10.1 `renderer.postProcessing`

| 属性 | 引擎方法（get/set） | 说明 |
|---|---|---|
| `hdr` | `hdr_enabled` / `set_hdr_enabled` | RGBA16F 线性 HDR 场景目标；设备不支持 `EXT_color_buffer_float` 时保持 RGBA8 并返回实际状态 `false` |
| `bloom.enabled` / `bloom.intensity` / `bloom.threshold` / `bloom.hdr` | `set_bloom_enabled` / `set_bloom_intensity` / `set_bloom_threshold` / `set_bloom_hdr_enabled`（均配 getter） | 亮部提取 + 半分辨率分离高斯；强度/阈值 0–4；`hdr` 切换 Bloom ping-pong 目标为 RGBA16F |
| `ssao.enabled` / `ssao.strength` / `ssao.radius` / `ssao.mode` | `set_ssao_enabled` / `set_ssao_strength` / `set_ssao_radius` + `set_ao_mode` / `ao_mode` | AO 强度 0–1、半径 0.05–4；`mode` 为 `'ssao'`（半空间采样）或 `'hdao'`（V1014 地平线深度 AO），设置 mode 会同时开启 AO；关闭 `enabled` 保留上次算法（`ao_mode()='off'` 直到再次开启） |
| `dof.enabled` / `dof.focus` / `dof.range` / `dof.maxBlur` | `set_dof_enabled` / `set_dof_focus` / `set_dof_range` / `set_dof_max_blur` | 焦点/范围 0.1–10000、最大模糊 0–32 像素 |
| `outline.enabled` / `outline.strength` / `outline.threshold` | `set_outline_enabled` / `set_outline_strength` / `set_outline_threshold` | 深度轮廓强度 0–1、阈值 0.0001–0.5（默认 0.0005；阈值过大可能检测不到边缘） |
| `vignette.enabled` / `vignette.strength` | `set_vignette_enabled` / `set_vignette_strength` | 暗角强度 0–1 |
| `fxaa.enabled` | `set_fxaa_enabled` | 最终显示空间 FXAA（需要全分辨率 LDR 中间目标） |
| `colorGrading.enabled` / `temperature` / `tint` / `contrast` / `saturation` / `brightness` | `set_color_grading_enabled` / `set_color_grading` / `color_grading_enabled` / `color_grading_info` | 五参调色：温度/色调 −1–1、对比/饱和 0–2、亮度 −1–1；`colorGrading.preset(name)` 应用内置预设并开启（`dawn`/`noon`/`dusk`/`night`/`dungeon`/`flashback`） |
| `lut.active` / `lut.intensity` / `lut.error` / `lut.presets` | `lut_active` / `set_lut_intensity` / `lut_intensity` / `lut_error` / `lut_presets` | 3D LUT 滤镜：`lut.preset(name)`（内置 17³ 预设 `day`/`dusk`/`night`/`map_verdant`/`map_arid`/`indoor_warm`/`low_hp`/`boss_cold`）、`lut.loadCube(text)`（`.cube` 解析）、`lut.loadRgba8(size, bytes)`（2–64，红最快序）与 `lut.clear()`；强度 0–1 |
| `chromaticAberration` / `filmGrain` | `set_chromatic_aberration` / `chromatic_aberration` / `set_film_grain` / `film_grain` | 显示空间色差偏移 0–0.01、胶片颗粒 0–1（确定性屏幕坐标 hash，不随时间闪动） |

行为：

- 构造时从引擎 getter 读取初始状态；若引擎未实现某个方法，则使用本地回退值并让 setter
  只更新本地状态（不抛错）。
- setter 调用引擎后保存引擎返回的**实际值**（float 精度可能为 1.8 → 1.799999952），
  因此钳制/降级结果与 Rust 侧一致（例如 `bloom.intensity = 99` 读回 `4`）。
- 开启/关闭效果由引擎按需分配或保留 GPU 缓冲；`renderer.dispose()` 释放引擎资源。
  无额外 JS 资源，无需单独 `dispose()`。
- 滤镜/AO 额外边界：
  - 调色与 LUT 在**显示空间独立 filter pass**（post tone map / FXAA 之后）执行，仅当
    `colorGrading.enabled`、`chromaticAberration > 0.0001`、`filmGrain > 0` 或
    `lut.active` 至少一项为真时分配中间目标并加入帧图；全部关闭时帧图保持原路径，
    逐帧输出与基线一致。
  - `.cube` 解析仅接受 `LUT_3D_SIZE` 2–64、默认 `DOMAIN_MIN/MAX=0..1`、每行三浮点
    （红最快序）；`LUT_1D_SIZE`、非默认域、行列数不匹配、`NaN/Inf` 明确拒绝并写入
    `lut.error`；超域值钳制 0..1 后量化 RGBA8。未知 LUT/调色预设返回 `false` 且不覆盖现有状态。
  - AO 预通道与 SSAO/DOF/Outline 共用单采样深度纹理；实例组暂不参与 AO；
    SSAO 结果经 **5×5 深度感知双边模糊**（线性视深范围权重）取代原 4×4 box blur；HDAO
    为 8 方向 × 4 步（32 样本，半分辨率）的地平线深度差近似，不做显式法线重建；
    `set_ao_mode(Off)` 等价关闭 AO，资源保留供再次开启，`renderer.dispose()` 释放全部程序/纹理/FBO/LUT。
  - 3D LUT 采样使用 WebGL2 `sampler3D`（RGBA8、Linear/Clamp、半纹素校正）；
    色差为显示空间 RGB 通道偏移重采样；胶片颗粒为静态 hash，不做时间累积/TAA。
- 单测见 `js/tests/compat-post-environment.test.ts`（后处理/AO/滤镜 3 项）。

### 10.2 `renderer.environment`

| 成员 | 说明 |
|---|---|
| `supported`（只读） | 引擎是否支持环境/IBL（有渲染器即支持） |
| `active`（只读） | 是否已烘焙并持有环境 cubemap |
| `enabled` | 开关 IBL（不销毁已烘焙 cubemap，用于 A/B） |
| `intensity` | IBL 强度倍率，引擎钳制 0–32，setter 保存实际值 |
| `background` | 是否把 equirect 源作为天空背景绘制 |
| `loadPreset(name, width = 0, height = 0)` | 烘焙程序化 HDR 预设 `studio` / `sunset` / `night`；`width/height=0` 用引擎默认 512×256；成功返回 `true` 并同步 enabled/intensity/background/error |
| `loadImage(bytes, filename)` | 加载 Radiance `.hdr` / OpenEXR `.exr` 字节（接受 `Uint8Array` 或 `ArrayBuffer`），按扩展名/魔数选择解码器，成功后自动启用 |
| `clear()` | 释放环境 cubemap 与程序，清空错误并同步状态（强度/背景设置按引擎行为保留） |
| `info`（只读） | `environment_info()` 数组：`[supported, active, enabled, hdr, specularLevels, specularBase, irradianceSize, brdfSize, sourceWidth, sourceHeight, background, intensity×1000]` |
| `error`（只读） | 最近一次失败原因（成功时为空字符串；引擎无 getter 时回退到 facade 记录的错误） |

边界：`loadPreset` 失败（未知预设）或 `loadImage` 失败时返回 `false` 且不覆盖先前已烘焙的
环境；`clear()` 后回到无环境光照水平（PBR 程序变体可能造成与初始帧的细微像素差，e2e 用均值
容差验证）；facade 未暴露 `set_environment_pixels` 的原始浮点 equirect 入口（引擎 API 保留）。
单测见 `compat-post-environment.test.ts`（环境 1 项）。

## 11. 示例与浏览器证据

| 页面 | 演示内容 |
|---|---|
| `examples/compat/controls.html` | 地面 + 5×5 方块城市 + 中央塔 + 旋转 `beacon` 组；方向光阴影 + 点光；通过 `window.__compat.setMode('map' \| 'pointerlock' \| 'fly')` 或键盘 `1`/`2`/`3` 切换 `MapControls`、`PointerLockControls`、`FlyControls`，旧控制对象 `dispose()` |
| `examples/compat/animation.html` | `heroClip`（2s，`hero.position`/`hero.quaternion`/`hero.material.color`/`hero.material.opacity`，`LoopRepeat`）与 `pulseClip`（1.5s，`beacon.scale`/`beacon.material.color`/`sun.intensity`，`LoopPingPong`）；Mixer 的 `loop`/`finished` 事件计数；空格暂停、`R` 重置；`window.__compat.setPaused()` 与 action `time` seek 供确定性验证 |
| `examples/compat/curves-lod-labels.html` | 闭合 `CatmullRomCurve3` 轨道上的 `curve_orb`（`getPointAt(u)` 匀速）+ `getSpacedPoints(10)` 路标；`EllipseCurve` 驱动实时相机；3 级 `LOD`（近：球+圆环，中：方块，远：方块，阈值 12/26 + hysteresis 1/2）；每级挂 `CSS2DObject` 标签（仅当前级可见）、orb 标签与相机后方隐藏标签；`window.__compat` 提供 `setPaused`/`applyOrb`/`setCameraAt`/`renderFrame`/`sampleCurve`/`disposeOverlay` |
| `examples/compat/shapes.html` | 五种生成几何体：挤出五角星（`ExtrudeGeometry`）、手写八面体（`BufferGeometry` + `BufferAttribute` + `computeVertexNormals`）、带圆孔方板（`Shape` + `Path.absarc` + `ShapeGeometry`）、旋转花瓶（`LatheGeometry`）、闭合曲线扭环（`CatmullRomCurve3` + `TubeGeometry`）；PBR 材质 + 方向光阴影/点光；`window.__compat` 暴露 `meshes`/`geometries`/`setPaused`/`renderFrame` |
| `examples/compat/layers-events.html` | 三个通道色块（层 0 红 / 层 1 绿 / 层 2 蓝）；同位置共面双盒（黄 `renderOrder=0` / 品红 `renderOrder=1`）用于验证绘制顺序；青色球带 `onBeforeRender`（改 Y + 记录参数）/`onAfterRender`（计数）；`layer1` 监听自定义 `pulse` 事件缩放；`window.__compat` 暴露 `camera`/`meshes`/`stats`/`setPaused`/`renderFrame`/`emitPulse`/`swapRenderOrder`/`setCameraMask`/`applyHelperStep` |
| `examples/compat/texture-loader.html` | 左侧 `CanvasTexture` 动态画布（`setPattern('A'\|'B')` 重绘并 `needsUpdate`，运行时循环绘制移动白条）；中间 `TextureLoader` 通过 `LoadingManager` 加载棋盘 PNG data URL；右侧 `ImageLoader` 加载同一 PNG 到 `Texture`；`FileLoader`（`json`）加载 `./assets/loader-sample.json`；`window.__compat` 暴露 `meshes`/`textures`/`manager`/`stats`/`setPaused`/`renderFrame`/`setPattern` |
| `examples/compat/pbr-maps.html` | PBR 主球（`map` + `normalMap` + `roughnessMap` + `metalnessMap` + `aoMap` + `emissiveMap`）、`alphaMap` + `alphaTest` 镂空卡片、背面朝向相机仅 `DoubleSide` 可见的自定义 BufferGeometry 竖面；`window.__compat` 暴露 `renderer`/`scene`/`camera`/`textures`/`meshes` |
| `examples/compat/post-environment.html` | PBR 金属球 + 蓝/红方块 + 前后景球体；`renderer.postProcessing` 驱动 Bloom/SSAO/DOF/Outline/Vignette/FXAA/HDR；`renderer.environment` 加载 studio/sunset/night 预设与天空；键盘 `1–6` 切换后处理、`7` 轮换环境、`0` 清除；`window.__compat` 暴露 `renderer`/`post`/`environment`/`resetPost`/`setPaused`/`renderFrame` |

`js/e2e/compat-demos.spec.ts` 新增 **compat PBR maps**（真实浏览器 + Rust WebGL2 像素回读）：
7 张 DataTexture 上传到 7 个不同槽位，`material_maps('pbr_ball')` 为
`[0, -1, 1, 4, 5, 2, 3, -1]`（base/MR/normal/occlusion/emissive/roughness/metalness/alpha），
`alpha_card` 仅 alpha 槽 `[-1,…,6]`；`DoubleSide` 翻转测试中背面竖面品红像素
**17,958 → 0**、帧哈希变化，恢复后哈希与基线完全一致；五次级贴图同时置空改变哈希、
恢复后精确回到基线；`alphaTest=0` 填充镂空并使哈希变化、恢复后回到基线；零 `console.error`。

`js/e2e/compat-controls-animation.spec.ts`（2 项，真实浏览器 + Rust WebGL2 像素回读）：

- **controls**：初始 `MapControls`、34 对象 / 2 灯光；真实左键拖拽平移（target/camera 同步位移
  且高度不变）、右键拖拽旋转（target 不动）；切到 `FlyControls` 后真实按 `W` 前飞并拖拽转向；
  切到 `PointerLockControls` 后合成带 `movementX/Y` 的 `mousemove` 改变视角，
  `moveForward(1.5)`/`moveRight(0.75)` 位移精确；回读像素约 700–760 色 / 前景约 73.8% /
  28 calls / <0.5ms（beacon 自转使色数随相位波动）；零 `console.error`。
- **animation**：实时循环推进（`mixer.time`、位置与脉冲变化）；9 对象 / 1 灯光；像素约 800 色 /
  前景 44.2% / 7 calls / <0.5ms；冻结后 seek 到 `heroAction.time = 0 / 0.5 / 1.0` 验证位置/四元数/
  材质色与透明度关键帧，并经 `engine.get_color('hero')` 验证 alpha 同步到 Rust 材质；`pulse`
  `t=0 → 1.5` 使太阳强度 1.4→3.6、beacon 缩放 1→1.45、平均亮度 0.1040→0.1527；
  `mixer.update(2.1)` 触发 `loop` 事件；零 `console.error`。

`js/e2e/compat-curves-lod-css2d.spec.ts`（2 项，真实浏览器 + Rust WebGL2 像素回读）：

- **curves**：实时循环 0.65s 内 orb 沿曲线位移 **2.325**、`u` 推进；`sampleCurve()` 返回
  闭合 centripetal `CatmullRomCurve3` 长度 **46.661**、`getSpacedPoints(8)` 9 点相邻间距
  **5.519–5.730**（max/min = **1.038**）、归一化切线长度 **1.0000**、`getPointAt(0/1)` 首尾
  距离 < 0.05；暂停后 `applyOrb(0.25)` 使 JS 位置 `(-0.02, 3.58, 6.91)` 与
  `engine.get_position('curve_orb')` 一致，orb 标签变换随 `u=0.25 → 0.75` 改变；距离 18 时
  `LOD.getCurrentLevel() === 1` 且仅 mid 标签可见；实时像素 **23 色 / 平均 0.1159 / 13 calls /
  <0.5ms**；零 `console.error`。
- **LOD + CSS2D**：暂停后固定相机距离渲染并回读中心像素——近（距离 2）level 0、中心
  **(255,176,32)** 琥珀球+环、仅 near 标签可见；中（18）level 1、中心 **(58,123,255)** 蓝色方块；
  远（34）level 2、中心 **(57,255,136)** 绿色方块；空间对象数 ≥20 / 灯光 ≥1；滞后带实测
  距离 26→level 1、29→level 2、24.5→level 2、22.5→level 1、10→level 0，标签始终只显示
  当前级；相机后方标签 `display: none`；`disposeOverlay()` 前跟踪标注 **5** 个 → 后 **0** 个，
  外部 `#labels` 容器保留、重复 dispose 安全、之后 `renderFrame()` 不再重新添加；零 `console.error`。

`js/e2e/compat-shapes.spec.ts`（2 项，真实浏览器 + Rust WebGL2 像素回读）：

- **five geometry families**：五种生成几何体全部上传并绑定（`engine.mesh_count() === 5`，
  `object_mesh` 全部非空）：`ExtrudeGeometry` 60v/108i、`BufferGeometry` 6v/24i、
  `ShapeGeometry` 28v/84i、`LatheGeometry` 203v/1008i、`TubeGeometry` 715v/3840i；
  9 对象 / 2 灯光 / 6 calls；真实像素 **约 3,604–3,613 色 / 前景 48.8% / 平均 0.1404 / <0.5ms**；
  逐个隐藏五个网格后像素哈希都变化（全部确实在绘制）；零 `console.error`。
- **lifecycle**：修改 `position` 顶点 + `needsUpdate = true` 后在同一槽位重传（`mesh_count` 5→5、
  `object_mesh('shape_raw')` 槽位不变、像素哈希变化）；`plate` 几何体 `dispose()` 后上传释放
  （`mesh_count` 5→4、`object_mesh` 变 `null`、对象数不变、像素变化）；把 `plate` 换回图元
  `'box'` 后重建引擎对象继续绘制（上传数保持 4）；零 `console.error`。

`js/e2e/compat-layers-events.spec.ts`（2 项，真实浏览器 + Rust WebGL2 像素回读）：

- **layers + renderOrder**：`layer0/1/2_mesh` 的 JS 掩码与引擎 `layers()` 均为 **1/2/4**；
  引擎 `active_layers()` 随相机掩码依次为 **1 / 2 / 6 / 4**；像素统计：相机层 0 →
  红 **12,071 px** + 品红 **5,334 px**（黄 0），层 1 → 绿 **9,906 px**，层 1+2 → 绿 9,906 +
  蓝 **12,073 px**，层 2 → 蓝 12,073；运行时把 `layer0_mesh.layers.set(2)` 后引擎 `layers()`
  变 **4** 且红/蓝同时可见；交换 `renderOrder`（0/1 → 1/0）后共面双盒的胜出颜色由
  品红 **5,334 px** 切到黄 **5,334 px**；9 对象 / 1 灯光；零 `console.error`。
- **EventDispatcher + hooks + helpers**：`onBeforeRender`/`onAfterRender` 每帧各调用一次
  （两次手动渲染 1→2），参数字段全部匹配（renderer/scene/camera/geometry/material/group=null，
  geometryType=`sphere`），`onBeforeRender` 写入的 `hookY`（实测 5.950–6.018，随暂停帧相位）与
  `engine.get_position('hook_sphere')` 的 `engineY` 一致；重复监听被忽略（log 仅 1 条），
  `removeEventListener` 后不再触发；`emitPulse(1.35)` 使 `layer1` 缩放到 **2.16 / 3.51 / 2.16**；
  材质事件监听 1 次；`applyHelperStep()` 使节点位移 **0.350**、四元数变化、世界方向长度
  **1.0000**、世界缩放 **1.1**，渲染后引擎位置与 JS 一致；零 `console.error`。

`js/e2e/compat-texture-loaders.spec.ts`（2 项，真实浏览器 + Rust WebGL2 像素回读）：

- **CanvasTexture**：暂停后 `setPattern('A')` → `setPattern('B')` → `setPattern('A')`，
  画布纹理 version 每次 +1、引擎纹理 revision 每次上传 +1、frame hash
  **2381380450 / 3522584583 / 2381380450**（A→B 变化、回到 A 完全复现）；A 图案暖色
  **7,532 px** / 蓝色 0，B 图案蓝色 **7,506 px** / 暖色 0；3 张贴图分别绑定 3 个不同引擎槽位；
  帧 582 色 / 前景 50.8% / 平均 0.1673；零 `console.error`。
- **LoadingManager + loaders**：manager 3/3 项完成、`loads=1`、`startCalls=1`、进度回调 3 次、
  错误 0；`FileLoader` 解析 JSON `{"name":"compat-loader","size":3,"tags":["file","json"]}`；
  `ImageLoader` 得到 64×64 `HTMLImageElement`；`TextureLoader` 解出 64×64 像素并绑定；
  `engine.texture_count()===3` 且 `renderer.info.memory.textures===3`，槽位 canvas 0 / image 1 /
  loaded 2；逐个隐藏 3 个贴图网格像素哈希均变化（三张纹理都真正参与绘制）；6+ 对象 / 1+ 灯 /
  4+ calls；零 `console.error`。

`js/e2e/compat-post-environment.spec.ts`（3 项，真实浏览器 + Rust WebGL2 像素回读）：

- **后处理链**：基线（开关全关）亮像素约 1,095 / 平均亮度 0.1028 / 角落 0.155；Bloom
  （threshold 0.6 / intensity 1.8）亮像素升至约 2,325、平均 0.1038（`intensity=99` 读回 **4**）；
  SSAO（0.85 / 半径 0.9）帧哈希变化；DOF（focus 12.2 / range 2 / maxBlur 14）平均升至 0.1116；
  Outline（强度 0.8 / 阈值 0.0005）平均 0.1014；Vignette（0.9）角落降至 **0.030**；FXAA 哈希
  变化；HDR 关/开读回 false/true；所有 UI 值与引擎 getter 一致（f32 精度内）；`resetPost()`
  后帧哈希与基线完全一致（恢复）；零 `console.error`。
- **环境/IBL**：初始 `supported=true / active=false / enabled=false / intensity=1 / background=false`；
  `loadPreset('studio')` + intensity 2 + background true → `active/engineActive/enabled=true`，
  `environment_info` 12 元组 `[1,1,1,1,6,128,32,128,512,256,1,2000]`（background=1、intensity×1000=2000），
  平均亮度 **0.1027 → 0.5958**（哈希变化）；`sunset` 平均 0.4213、IBL 关 0.3879、关天空 0.1327；
  未知预设 `bogus` 返回 false 且错误含 `unknown environment preset 'bogus'`、已有环境保持 active；
  损坏 HDR 字节返回 false 且 error 非空；`clear()` 后 active=false、error 空、平均 **0.0992**
  （回到基线水平，与基线均值差 < 0.01）；`intensity=99` 钳制读回 **32**；零 `console.error`。
- **AO HDAO + 显示滤镜**：SSAO 帧哈希与 HDAO 帧哈希不同且都区别于基线；`ssao.mode='hdao'`
  后 `ao_mode()='hdao'`，关闭 `ssao.enabled` 后 `ao_mode()='off'`；`colorGrading.preset('night')`
  后 UI/引擎五参一致（temperature −0.28 / saturation 0.88），temperature=99 钳制为 1，
  帧均值明显低于基线；`lut.preset('dusk')` 后 active=true、强度 1、`lut.presets` 8 项、
  帧哈希变化；未知预设返回 false 且 error 含 `unknown LUT preset`；`.cube` 恒等 LUT
  加载成功、损坏 `.cube` 返回 false 并写 error、`clear()` 后 active=false/error 空；
  `chromaticAberration=0.008` 与 `filmGrain=0.6` 均改变像素；重置后帧哈希精确恢复基线；
  零 `console.error`。

## 12. 验证命令

```powershell
npx --prefix js vitest run tests/compat-geometry.test.ts tests/compat-controls.test.ts tests/compat-animation.test.ts tests/compat-curves.test.ts tests/compat-lod-css2d.test.ts tests/compat-geometries.test.ts tests/compat-scene-layers.test.ts tests/compat-loaders.test.ts tests/compat-post-environment.test.ts tests/compat.test.ts
npx --prefix js playwright test e2e/compat-controls-animation.spec.ts e2e/compat-curves-lod-css2d.spec.ts e2e/compat-shapes.spec.ts e2e/compat-layers-events.spec.ts e2e/compat-texture-loaders.spec.ts e2e/compat-post-environment.spec.ts
npm --prefix js run typecheck
npm --prefix js run build:js
```

相关计划条目见 `docs/plan/2027-ENGINE-PRODUCT-PLAN.md`；能力矩阵条目见
`capability-matrix.json` 的 `compat.math-primitives`、`compat.camera-controls`、
`compat.animation-mixer`、`compat.curves`、`compat.lod`、`compat.css2d`、
`compat.buffer-geometry`、`compat.shape-extrude`、`compat.lathe-tube`、
`compat.layers-order`、`compat.event-dispatcher`、`compat.object3d-hooks`、
`compat.canvas-video-textures`、`compat.loading-manager-loader`、
`compat.image-texture-loader`、`compat.pbr-maps`、`compat.post-processing`、`compat.filters-lut`、
`compat.ao-hdao`、`compat.environment-ibl`。
