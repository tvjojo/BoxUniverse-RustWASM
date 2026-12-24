# 游戏运行时与快速起步模板

BoxEngine 的游戏运行时（`@boxuniverse/boxengine/game`）是一组**纯 TypeScript、零 WebGL、零 WASM 依赖**的浏览器游戏构建块，位于 `js/src/game/`。它只负责模拟与状态，不创建渲染上下文、不持有引擎对象；渲染仍通过 `compat` 外观交给 Rust/WASM 渲染器，因此 JavaScript 侧不会出现任何 `gl.*` 调用。

## 模块一览

| 模块 | 职责 | 关键导出 |
|---|---|---|
| `GameLoop.ts` | 固定步长模拟 + 每帧渲染插值，帧时间钳制与子步数上限，暂停/恢复/变速 | `GameLoop`、`GameLoopOptions`、`GameLoopCallbacks`、`GameLoopScheduler` |
| `ActionInput.ts` | 物理键位到命名动作/轴的映射，边沿（`pressed`/`released`）保持到 `endFrame()` | `ActionInput`、`ActionInputOptions`、`AxisBinding` |
| `KinematicCharacter.ts` | XZ 平面加速/阻尼移动、圆与 AABB 障碍滑动、世界边界约束、`teleport` | `KinematicCharacter`、`KinematicCharacterOptions`、`CharacterCollider` |
| `FollowCamera.ts` | 与帧率无关的指数平滑跟随相机，`snap` 立即就位 | `FollowCamera`、`FollowCameraOptions` |
| `SaveStore.ts` | 命名空间化 JSON 存档：`localStorage` 自动探测 + 内存回退，损坏/配额异常不抛出 | `SaveStore`、`createMemoryStorage`、`StorageLike` |
| `GameSession.ts` | 单局状态机（`ready`/`running`/`paused`/`over`）、分数与历史最佳持久化 | `GameSession`、`GameSessionOptions`、`GameStatus` |

入口：`js/src/game/index.ts`，在 `js/package.json` 中通过 `./game` 导出，类型声明随 `dist/game/index.d.ts` 发布。

## 接线示例

```js
import init, { BoxEngineWasm } from '@boxuniverse/boxengine/wasm';
import {
  AmbientLight, DirectionalLight, Mesh, MeshStandardMaterial,
  PerspectiveCamera, Scene, WebGLRenderer, setEngineFactory,
} from '@boxuniverse/boxengine/compat';
import {
  ActionInput, FollowCamera, GameLoop, GameSession, KinematicCharacter, SaveStore,
} from '@boxuniverse/boxengine/game';

await init();
setEngineFactory((canvas) => new BoxEngineWasm(canvas.id));

const renderer = new WebGLRenderer({ canvas: '#stage', antialias: true });
renderer.shadowMap.enabled = true;
const scene = new Scene();
const camera = new PerspectiveCamera(50, window.innerWidth / window.innerHeight, 0.1, 120);

const character = new KinematicCharacter({
  x: 0, z: 4, radius: 0.55, maxSpeed: 6.5,
  bounds: { minX: -9, maxX: 9, minZ: -6, maxZ: 6 },
  obstacles: [{ kind: 'circle', x: -4, z: -2, radius: 1.1 }],
});
const player = new Mesh('capsule', new MeshStandardMaterial({ color: 0x5d8dff }));
player.scale.set(1.1, 2.0, 1.1);
player.castShadow = true;
scene.add(player);

const input = new ActionInput({
  bindings: { pause: ['KeyP', 'Escape'], restart: ['KeyR'] },
  axes: {
    moveX: { negative: ['KeyA', 'ArrowLeft'], positive: ['KeyD', 'ArrowRight'] },
    moveZ: { negative: ['KeyW', 'ArrowUp'], positive: ['KeyS', 'ArrowDown'] },
  },
});
const follow = new FollowCamera(camera, { offset: [0, 8.5, 10], lookAtOffset: [0, 0.9, 0], damping: 6 });
follow.snap(character.position);

const store = new SaveStore({ namespace: 'my-game' });
const session = new GameSession({ store, bestKey: 'best' });

const loop = new GameLoop({
  update(dt) {
    if (session.status !== 'running') return;
    character.setMoveInput(input.axis('moveX'), input.axis('moveZ'));
    character.update(dt);
    player.position.set(character.position.x, 1, character.position.z);
  },
  render(delta) {
    if (input.pressed('restart')) {
      character.teleport(0, 0, 4);
      session.restart();
      loop.resume();
    }
    follow.update(delta, character.position);
    renderer.render(scene, camera);
    input.endFrame();
  },
});

window.addEventListener('beforeunload', () => {
  loop.dispose(); input.dispose(); follow.dispose(); character.dispose();
  session.dispose(); store.dispose(); renderer.dispose();
});

session.restart();
loop.start();
```

## 各模块要点

### GameLoop

- `new GameLoop({ update(dt, tick), render?(alpha, frameDelta) }, options?)`。
- 选项：`fixedStep`（默认 `1/60`）、`maxFrameTime`（默认 `0.25s`，卡顿帧钳制）、`maxSubSteps`（默认 `5`，超出的累加器丢弃而不是无限追赶）、`timeScale`（默认 `1`，`set timeScale` 拒绝非法值）、`scheduler`（可注入 `{ request, cancel, now }`，便于测试或自定义宿主）。
- `start()` 以当前时钟重置帧计时但保留 `elapsed`/`tick`；`stop()` 停止调度并保留累计值；`pause()` 冻结模拟但仍调用 `render(0, frameDelta)`（HUD/遮罩保持响应）；`resume()` 丢弃暂停期间的墙钟；`advance(dt)` 手动推进（同样受钳制）。
- 属性：`running`、`paused`、`elapsed`、`tick`、`frame`、`isDisposed`。`dispose()` 取消挂起的帧并忽略后续调用。

### ActionInput

- 构造：`new ActionInput({ target?, bindings?, axes?, preventDefault? })`；`target` 缺省为 `window`，传 `null` 可先不监听。
- `bind(action, ...codes)` / `bindAxis(axis, negative, positive)`：键位按 `KeyboardEvent.code` 或 `key` 匹配，单字母同时兼容 `KeyW` 与 `w`，`Space` 兼容空格。
- `isDown(action)`、`pressed(action)`、`released(action)`（边沿保持到 `endFrame()`）、`axis(axis)` 返回 `-1/0/+1`（同时按住正反方向抵消为 0）。
- 同一物理键被多个绑定共享时按 token 计数，释放一个绑定不影响另一个；`blur` 清空所有按住状态并记录释放边沿；`preventDefault` 默认 `true` 且只对已绑定 token 生效。
- `attach`/`detach`/`dispose` 管理监听器；每个模块都实现了 `dispose()` 且重复调用安全。

### KinematicCharacter

- 构造可传 `x/y/z/radius/maxSpeed/acceleration/damping/bounds/obstacles`，非法数值回落到默认值；`obstacles` 支持圆 `{ kind:'circle', x, z, radius }` 与盒 `{ kind:'box', minX, maxX, minZ, maxZ }`。
- `setMoveInput(x, z)` 将期望方向长度归一化到 1，忽略 NaN；`update(dt)` 以加速度逼近目标速度，无输入时按 `damping` 指数衰减；`dt` 被钳制到 `0.25s`。
- 碰撞解析：圆-圆、圆-AABB 推出并沿剩余方向滑动，世界边界 `bounds` 限制角色中心并清零对应速度分量；`teleport(x, y, z)` 移动后立即解算碰撞；`setObstacles`/`addObstacle`/`clearObstacles`/`setBounds(null)` 运行时可调。
- 属性：`position`、`velocity`、`speed`、`heading`（弧度，0 朝 +Z，向 +X 为正）、`obstacles`。

### FollowCamera

- `new FollowCamera(camera, { offset?, lookAtOffset?, damping? })`，默认偏移 `(0, 8, 10)`、注视偏移 `(0, 1, 0)`、阻尼 `8`；`damping = 0` 表示立即就位。
- `snap(target)` 在出生/重开时立即就位并把内部平滑目标对齐；`update(dt, target)` 使用 `1 - exp(-damping * dt)` 的帧率无关平滑，`dt` 钳制到 `0.25s`，仅在相机或目标实际变化时返回 `true`；非法目标返回 `false`。
- `setOffset(x, y, z)` 修改偏移；`damping` setter 忽略非法值；`dispose()` 后调用为空操作。

### SaveStore

- `new SaveStore({ namespace?, storage? })`：`namespace` 默认 `'boxengine'`（含 `:` 会替换为 `-`），`storage` 缺省自动探测 `localStorage`，传 `null` 强制使用内存回退（`createMemoryStorage()` 可创建显式内存存储）。
- API：`read<T>(key, fallback)`、`write(key, value)`、`remove(key)`、`has(key)`、`keys()`、`clear()`、`dispose()`；空 key 与保留的内部索引键 `__index__` 被拒绝。
- 任何存储异常（配额、隐私模式、损坏 JSON）都不会抛出：返回回退值/`false` 并把原因写入 `lastError`；命名空间索引用 `keys()` 列出本命名空间写过的键。

### GameSession

- `new GameSession({ store?, bestKey?, namespace?, score?, best?, status? })`：`store` 缺省自动创建（使用 `namespace`，默认 `'boxengine-game'`），传 `null` 关闭持久化，传入外部 store 时 `dispose()` 不会释放它。
- 构造时从 store 读取最佳分（非法/损坏值按 `0` 处理）；`restart()`/`start()` 重置分数进入 `running`；`pause()`/`resume()`/`togglePause()`；`addScore(points)` 仅接受正有限数，刷新并持久化 `best`；`finish()` 进入 `over` 并保存最佳分；`reset()` 清回 `ready`。
- `paused`/`over`/`active` 便捷布尔属性；`dispose()` 后所有变更变为空操作。

## compat（three.js 兼容层）同步扩展

- **`InstancedMesh`**（`js/src/compat/InstancedMesh.ts`，仅从 `@boxuniverse/boxengine/compat` 导出）：
  - 构造 `(geometry = 'box', materialOrColor = 0xffffff, count = 16)`；容量固定并夹到 `1..100000`（兼容层上限，引擎本身允许 500000），`count` 夹到 `0..capacity`。
  - `setMatrixAt(index, matrix)` 仅接受有限 16 元 `Matrix4`；`getMatrixAt`、`setColorAt`（`Color`/十六进制/字符串/数组）、`getColorAt`、`setVisibleAt`/`getVisibleAt`（可见性走实例颜色的 alpha 通道）越界静默忽略/返回单位矩阵或白色。
  - `CompatBridge` 把整组交给 Rust GPU 实例化 API（`create_instanced` 等）：`count` 变化时整段推送矩阵/颜色，`count` 不变时单实例 transform/color/visible 走增量 API；缺 per-index API 或单点失败时回退整段 buffer 推送；几何替换触发 `remove_object` + 重建；`castShadow` 通过 `set_instance_cast_shadows` 整组同步；缺少实例化 API 的旧引擎回退为隐藏代理并写入 `lastError`。
  - 组变换（`ring.rotation.y`、`position` 等）由 Rust 实例化组按组对象 `model` 变换整个实例化组。
- **阴影同步**：`Mesh.castShadow` 与 `InstancedMesh.castShadow` 经 `set_cast_shadows` / `set_instance_cast_shadows` 在首帧和变化时推送；灯光和 `Group` 不参与投射标记同步。`receiveShadow` 仅保留为 three.js 兼容字段（Rust 侧没有 `set_receive_shadows`，不产生引擎调用）。
- **`Clock` / `MathUtils`**：从 `compat/math.ts` 经 `@boxuniverse/boxengine/compat` 导出。`Clock(autoStart = true, now?)` 支持注入时钟，提供 `start`/`stop`/`getDelta`/`getElapsedTime`；`MathUtils` 提供 `clamp`、`lerp`、`inverseLerp`、`euclideanModulo`、`degToRad`、`radToDeg`、`mapLinear`、`smoothstep`、`smootherstep`、`pingpong`、`damp`、`isPowerOfTwo`、`ceilPowerOfTwo`、`floorPowerOfTwo`、`randInt`、`randFloat`、`randFloatSpread`、`seededRandom`、`generateUUID`。

> 说明：`receiveShadow` 目前只是兼容字段；PBR 阴影由 Rust 方向光/点光/聚光/级联阴影路径决定。完整限制见 [BROWSER-MATRIX.md](BROWSER-MATRIX.md) 与 `js/README.md`。

2026-12-22 追加的 compat 数学原语、相机控制（`MapControls` / `PointerLockControls` / `FlyControls`）、`AnimationMixer`、曲线/路径（`CatmullRomCurve3` / `EllipseCurve` / `CurvePath` / `Path` / `Shape` 等）、`LOD`、`CSS2DRenderer`/`CSS2DObject`、几何体生成/自定义网格（`BufferAttribute` / `BufferGeometry` / `ShapeGeometry` / `ExtrudeGeometry` / `LatheGeometry` / `TubeGeometry`）、场景图补全（`Layers`、`renderOrder`、`EventDispatcher`、`Object3D` 变换辅助、`onBeforeRender`/`onAfterRender` 钩子）、动态纹理/加载器（`CanvasTexture`、`VideoTexture`、`LoadingManager`、`Cache`、`Loader`、`FileLoader`、`ImageLoader`、`TextureLoader`）、`WebGLRenderer` 后处理/环境扩展（`postProcessing`、`environment`）、AO 算法切换（SSAO/HDAO + 5×5 双边降噪）与显示滤镜（五参调色预设、3D `.cube`/内置 LUT、色差、胶片颗粒），以及 PBR 次级材质贴图槽（`normalMap`/`roughnessMap`/`metalnessMap`/`aoMap`/`emissiveMap`/`alphaMap`、`normalScale`/`aoMapIntensity`/`emissive`、`DoubleSide`）详见 [`COMPAT.md`](COMPAT.md)。

## 快速起步：`boxengine create --template`

```sh
npx boxengine create my-game --template game
npx boxengine create my-showcase --template showcase
npx boxengine create my-basic            # 等价于 --template basic
```

| 模板 | 生成文件 | 说明 |
|---|---|---|
| `basic`（默认） | `package.json`、`scene.boxscene`、`index.html`、`main.js`、`README.md` | 原始 `.boxscene` 5 文件起步项目（输出字节与之前一致） |
| `game` | `package.json`、`index.html`、`main.js`、`README.md` | 可玩收集玩法：影子/灯光/障碍/6 个光球、`ActionInput`、`KinematicCharacter`、`FollowCamera`、`GameSession` + `SaveStore`、HUD、`P`/`Escape` 暂停、`R` 重开 |
| `showcase` | `package.json`、`index.html`、`main.js`、`README.md` | PBR 展品 + 阴影 + ACES 色调映射 + `OrbitControls` + 12 柱 `InstancedMesh` 环形演示 |

- 三个模板的 `main.js` 只导入已发布的包子路径（`@boxuniverse/boxengine/wasm`、`/compat`、`/game`），不依赖外网资产；`package.json` 的依赖版本取当前 CLI 版本（`^0.4.0-p2`）。
- 未知模板名会被拒绝：`error: unknown template '<name>' (expected basic, game, showcase)`，退出码 `1`，且不会创建目录。
- 每个模板均为真实可运行页面；`game` 与 `showcase` 不含 `scene.boxscene` 与 `validate` 脚本，因为它们直接用 TS 场景描述并驱动 compat 外观。

## 示例页面

- `examples/games/collect-quest.html`：8 个光球收集玩法。出生点正前方（+X）第一个光球可由长按 `D` 直接收集；每球 +10 分，全部收集后再 +50 并 `finish()`；最佳分写入 `localStorage` 的 `boxengine-collect-quest:best`；`window.__game` 暴露全部运行时状态（`loop`/`session`/`character`/`input`/`follow`/`store`/`orbs`/`player`/`resetRun`），`window.__compat` 暴露渲染器与场景。
- `examples/games/showcase-3d.html`：PBR 展品（金球、铜环面、珍珠球、钴立方、玉锥）+ 圆柱底座、方向光阴影 + 两个点光源、ACES Filmic 色调映射、`OrbitControls`（带阻尼与距离约束）、12 柱 GPU 实例化环形；`window.__compat` 暴露 `renderer/scene/camera/controls/ring`。
- 共享启动代码 `examples/games/common.js`：加载 WASM 并通过 `setEngineFactory` 注册 Rust 引擎工厂，提供 `bindResize`；页面本身不直接调用 WASM 引擎或任何 `gl.*`。
- 两页均由 `js/e2e/game-demos.spec.ts` 在真实浏览器中验证：真实像素回读、键盘输入驱动位移与计分、暂停冻结与恢复、重开重置、完成结算与最佳分持久化、`InstancedMesh` 隐藏时实例数/绘制数回落、OrbitControls 拖拽改变相机、零 `console.error`。

## 测试与证据

| 范围 | 文件 | 覆盖 |
|---|---|---|
| 运行时单测 | `js/tests/game.test.ts` | GameLoop 固定步/插值/钳制/暂停/变速/销毁；ActionInput 动作/轴/边沿/blur；KinematicCharacter 加速/归一化/滑动/边界/NaN/teleport；FollowCamera snap/平滑/阻尼；SaveStore 持久化/回退/损坏/配额；GameSession 生命周期/最佳分/共享 store |
| 兼容层单测 | `js/tests/compat.test.ts` | `Clock`/`MathUtils`、`castShadow` 同步、`InstancedMesh` 容量/增量/回退/重建/错误边界/dispose |
| CLI 单测与 e2e | `js/tests/cli.test.ts`、`js/e2e/cli.spec.ts` | 三模板文件契约、`runCli` 输出与未知模板退出码、打包后 CLI 生成模板 |
| 浏览器 e2e | `js/e2e/game-demos.spec.ts` | 两个示例页的真实渲染、交互与像素断言 |
| 架构约束 | `js/tests/architecture.test.ts` | 示例页与共享脚本零 `gl.*`、只走 compat 外观、`game` 入口打包可加载 |
| 包可安装性 | `tools/verify-packages.mjs` | `npm pack` 后原生 ESM 导入 `@boxuniverse/boxengine/game` 及 compat 新导出 |

相关计划条目见 `docs/plan/2027-ENGINE-PRODUCT-PLAN.md`。
