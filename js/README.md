# @boxuniverse/boxengine

Rust + WebAssembly 3D engine for the web, with a three.js-compatible façade.

```bash
npm install @boxuniverse/boxengine
```

```js
import { BoxEngine } from '@boxuniverse/boxengine';

const engine = new BoxEngine();
engine.initialize('canvas-id');
engine.set_demo('lit-cube');
engine.render(performance.now());
```

## Entry points

| Import | Contents |
|---|---|
| `@boxuniverse/boxengine` | Engine, scene graph, materials, geometry and `.boxscene` helpers |
| `@boxuniverse/boxengine/compat` | three.js-style `Object3D` / `Scene` / `Mesh` / `LOD` / `CSS2DObject` / `CSS2DRenderer` / `BatchedMesh` / `InstancedMesh` façade, `Layers` / `EventDispatcher`, maths primitives (`Vector4`, `Matrix3`, `Box3`, `Sphere`, `Plane`, `Ray`, `Spherical`, `Frustum`, extended `Vector2`/`Vector3`), curves and paths (`Curve`, `LineCurve`, `QuadraticBezierCurve`, `CubicBezierCurve`, `SplineCurve`, `EllipseCurve`, `LineCurve3`, `QuadraticBezierCurve3`, `CubicBezierCurve3`, `CatmullRomCurve3`, `CurvePath`, `Path`, `Shape`), generated geometry (`BufferAttribute`, `BufferGeometry`, `ShapeGeometry`, `ExtrudeGeometry`, `LatheGeometry`, `TubeGeometry`), dynamic textures and loaders (`CanvasTexture`, `VideoTexture`, `TextureLoader`, `ImageLoader`, `FileLoader`, `Loader`, `LoadingManager`, `DefaultLoadingManager`, `Cache`), `WebGLRenderer` post-processing/environment facades (`postProcessing`, `environment`), `Clock` / `MathUtils`, `OrbitControls` / `MapControls` / `PointerLockControls` / `FlyControls`, `AnimationMixer` / `AnimationClip` / `AnimationAction` / `KeyframeTrack`s, `Raycaster` |
| `@boxuniverse/boxengine/game` | Browser game runtime: `GameLoop`, `ActionInput`, `KinematicCharacter`, `FollowCamera`, `GameSession`, `SaveStore` |
| `@boxuniverse/boxengine/format` | `.boxscene` validator and error codes |
| `@boxuniverse/boxengine/node` | Node-only scene builder, page renderer and asset policy |
| `@boxuniverse/boxengine/cli` | `boxengine` CLI implementation (create / validate / serve / migrate / screenshot / benchmark) |
| `@boxuniverse/boxengine/inspector` | Zero-dependency FPS/draw-call overlay |
| `@boxuniverse/boxengine/react` | React `BoxEngineCanvas` adapter |
| `@boxuniverse/boxengine/vue` | Vue 3 `BoxEngineCanvas` adapter |
| `@boxuniverse/boxengine/wasm` | Raw wasm-bindgen `BoxEngineWasm` binding |
| `@boxuniverse/boxengine/gameplay` | Ported gameplay package (RNG, AI, tilemap, 2D physics, navigation) |

The browser entry points keep every WebGL call inside the Rust/WASM renderer.
Node-only modules (`/node`, `/cli`) must not be imported by browser bundles.

## Quick start (CLI templates)

```bash
npx boxengine create my-game --template game
npx boxengine create my-showcase --template showcase
npx boxengine create my-basic            # same as --template basic
```

- `basic` (default): five-file `.boxscene` starter (`package.json`, `scene.boxscene`, `index.html`, `main.js`, `README.md`).
- `game`: playable collect-the-orbs starter using the `compat` façade and the `/game` runtime (shadows, HUD, pause/restart, persisted best score).
- `showcase`: PBR exhibits, shadows, ACES tone mapping, `OrbitControls` and a 12-pillar GPU-instanced ring.
- Unknown template names exit with code `1` and do not create the directory.

Generated files only import the published subpaths (`@boxuniverse/boxengine/wasm`, `/compat`, `/game`), so `npm install && npm run dev` works without extra wiring.

## Game runtime

`@boxuniverse/boxengine/game` is pure TypeScript with no WebGL or WASM dependency. Pass your renderer/scene callbacks in and call `dispose()` on every module when tearing down.

```js
import {
  ActionInput,
  FollowCamera,
  GameLoop,
  GameSession,
  KinematicCharacter,
  SaveStore,
} from '@boxuniverse/boxengine/game';
```

| Module | Notes |
|---|---|
| `GameLoop` | Fixed-timestep `update(dt, tick)` + per-frame `render(alpha, frameDelta)`; pauses simulation while still rendering, clamps long frames and caps sub-steps |
| `ActionInput` | Maps physical keys to named actions/axes; `pressed`/`released` edges persist until `endFrame()`; only bound keys call `preventDefault()` |
| `KinematicCharacter` | XZ acceleration/damping, circle/AABB obstacle sliding, world bounds and `teleport()` |
| `FollowCamera` | Frame-rate independent smoothing; `snap(target)` on spawn/restart; `update(dt, target)` returns whether the camera moved |
| `SaveStore` | Namespaced JSON values in `localStorage` (or an injected/memory store); never throws on corruption or quota errors |
| `GameSession` | Score/best with persistence and a `ready`/`running`/`paused`/`over` lifecycle |

See the repository `docs/GAME-RUNTIME.md` for the full wiring example and per-module API notes.

## Compatibility façade notes

- `InstancedMesh` (exported from `@boxuniverse/boxengine/compat` only) forwards a whole group to the Rust GPU-instancing API: `setMatrixAt` / `getMatrixAt`, `setColorAt` / `getColorAt`, `setVisibleAt` / `getVisibleAt`, `count`, `capacity` (clamped to `1..100000`). Per-instance changes sync incrementally; `count` changes resend the buffers; replacing `geometry` rebuilds the engine group; missing engine APIs fall back to a hidden proxy and set `lastError`. Group transforms (`rotation`, `position`, …) transform the whole instanced group.
- `castShadow` is synced for `Mesh` and `InstancedMesh` (per group). `receiveShadow` is kept as a three.js-compatible field only — the Rust side has no separate per-object `receiveShadow` toggle, so it does not trigger engine calls.
- `Clock(autoStart, now?)` and `MathUtils` are exported from the compat entry.
- Maths primitives are exported from the compat entry: `Vector4`, `Matrix3`, `Spherical`, `Box3`, `Sphere`, `Plane`, `Ray`, `Frustum`, plus extended `Matrix4` / `Vector3` helpers (`makeBasis`/`extractBasis`/`getMaxScaleOnAxis`, `set`/`applyNormalMatrix`/`clamp`/…). `Matrix4.lookAt` returns a real view matrix; `Frustum.intersectsBox` uses per-plane sphere-radius tests. They hold no GPU/DOM resources and need no `dispose()`.
- Camera controls: `OrbitControls` (configurable `mouseButtons`/`touches`, `screenSpacePanning`, MIDDLE dolly, pointer capture, two-finger pinch), `MapControls` (ground-plane pan), `PointerLockControls` (`lock`/`unlock`/`isLocked`/`getDirection`/`moveForward`/`moveRight`) and `FlyControls` (WASD/R/F/Q/E/arrows + drag look, `update(delta)`). All support `connect()`/`disconnect()` and idempotent `dispose()`.
- Animation: `AnimationClip` + `KeyframeTrack` subclasses (`Number`/`Vector`/`Quaternion`/`Color`), `AnimationMixer` and `AnimationAction`. Tracks bind `node.property` (including `material.color`, `material.opacity`, `light.intensity`), with weighted blending + original-value restore, fades/cross-fades, `LoopOnce`/`LoopRepeat`/`LoopPingPong`, `loop`/`finished` events and `dispose()` on clips/mixers. This is JS property animation only; skeletal/morph animation stays in the Rust glTF pipeline.
- Curves and paths: `Curve` base with `getPoint`/`getPointAt` (arc length)/`getPoints`/`getSpacedPoints`/`getLength`/`getLengths`/`getUtoTmapping`/`getTangent`/`getTangentAt`/`updateArcLengths`, plus `LineCurve`, `QuadraticBezierCurve`, `CubicBezierCurve`, `SplineCurve`, `EllipseCurve`, `LineCurve3`, `QuadraticBezierCurve3`, `CubicBezierCurve3`, `CatmullRomCurve3` (centripetal/chordal/uniform, closed loops), `CurvePath` and `Path`. Arc-length tables are cached — call `updateArcLengths()` after editing control points (`CurvePath` propagates to its segments). Curves are pure data and need no `dispose()`.
- `LOD`: `addLevel(object, distance, hysteresis)`, `levels`, `getCurrentLevel()`, `getObjectForDistance(distance)`, `autoUpdate`, `update(camera)` with hysteresis bands, `removeLevel(object)` and `dispose()`. `WebGLRenderer.render()` updates every `LOD` before syncing visibility to the Rust engine, so only the selected level is drawn.
- CSS2D labels: `CSS2DObject(element?)` + `CSS2DRenderer({ element? })` with `setSize`/`getSize`/`render(scene, camera)`/`dispose()`. Labels are projected into a DOM overlay (center pivot, depth `zIndex`), hidden when their node/ancestor is invisible, behind the camera, outside near/far, disposed, or removed from the scene. `CSS2DObject` is DOM-only and skipped by the engine bridge; label pixels still come from Rust WebGL2.
- Generated geometry: `Mesh.geometry` accepts a `BufferGeometry` (as well as a primitive name). `BufferAttribute` + `BufferGeometry` support `position`/`normal`/`uv` attributes and an index; `computeVertexNormals()`, `computeBoundingBox()`, `computeBoundingSphere()` and `dispose()` match the three.js subset. `Shape` (extends `Path`, with `holes`, `extractPoints`) feeds `ShapeGeometry` (flat XY, +Z normals, hole triangulation) and `ExtrudeGeometry` (flat extrusion along +Z with `depth`/`steps`/holes; bevel fields are accepted but not generated, `bevelEnabled` defaults `false`). `LatheGeometry` revolves a `(radius, height)` profile around Y; `TubeGeometry` sweeps a tube along any 3D `Curve` via `computeFrenetFrames()`. The bridge uploads each geometry once per revision through Rust `upload_mesh`/`set_object_mesh`, re-uploads into the same slot after attribute edits, shares uploads between meshes and releases them after `dispose()` or when the last mesh disappears; without upload support it falls back to a hidden proxy and sets `Mesh.lastError`.
- Scene graph parity: `Layers` (32-bit masks, `set`/`enable`/`disable`/`toggle`/`enableAll`/`disableAll`/`test`) on every `Object3D` and camera, `renderOrder`, and `EventDispatcher` (inherited by `Object3D`, `Material`, `Texture`, `BufferGeometry`). The bridge pushes `layers`, the camera's masks via `set_active_layers`, and `renderOrder` to the Rust engine, so meshes/instances/lights are filtered in Rust and the opaque draw sort honors `renderOrder`; `Raycaster.layers` filters pick results. `Object3D` also gains transform/traversal helpers (`getWorldDirection`, `getWorldScale`, `applyMatrix4`, `applyQuaternion`, `rotateOnAxis`, `rotateOnWorldAxis`, `translateX/Y/Z`, `setRotationFrom*`, `attach`, `removeFromParent`, `clear`, `traverseVisible`, `traverseAncestors`) and `onBeforeRender`/`onAfterRender` hooks invoked by `WebGLRenderer.render()` (`onBeforeRender` runs before the bridge sync so its mutations apply in the same frame).
- Dynamic textures and loaders: `CanvasTexture(canvas)` uploads painted 2D canvas pixels when `needsUpdate = true`; `VideoTexture(video, options?)` bumps `needsUpdate` in `update()` only when `readyState >= HAVE_CURRENT_DATA` and `currentTime` advanced (the renderer calls `update()` on `map` and every secondary material map before syncing). `LoadingManager` implements `onStart`/`onProgress`/`onLoad`/`onError`, `setURLModifier`/`resolveURL`, regex handler registration and `DefaultLoadingManager`; `Cache` (disabled by default) backs `FileLoader`/`ImageLoader`. `FileLoader` streams `arraybuffer`/`text`/`json`/`blob` with progress, headers/credentials and `loadAsync`; `ImageLoader` loads an `<img>`; `TextureLoader` extends `Loader` and integrates manager/path/events while keeping its decoded-pixel cache and `dispose()`.
- Material PBR maps: `MeshStandardMaterial` (and the shared `Material` fields) now expose `normalMap` + `normalScale`, separate `roughnessMap`/`metalnessMap`, `aoMap` + `aoMapIntensity`, `emissiveMap` + `emissive`/`emissiveIntensity`, `alphaMap`, and `side` (`FrontSide`/`BackSide`/`DoubleSide`, exported). The bridge binds them through Rust `set_material_map`/`clear_material_map`, pushes per-map `repeat`/`offset`/`rotation`/`center` via `set_material_map_transform`, and shares texture uploads across base and secondary slots; `alphaMap` uses green-channel cutout (combine with `alphaTest > 0` or `opacity < 1` for blending), and `BackSide` is approximated as `FrontSide`.
- Renderer extensions (BoxEngine-specific; three.js core has no direct Bloom/SSAO/environment preset API): `renderer.postProcessing` exposes the native Rust chain — `hdr`, `bloom` (`enabled`/`intensity`/`threshold`/`hdr`), `ssao` (`enabled`/`strength`/`radius`/`mode` with `'ssao'|'hdao'`), `dof` (`enabled`/`focus`/`range`/`maxBlur`), `outline` (`enabled`/`strength`/`threshold`), `vignette` (`enabled`/`strength`), `fxaa` (`enabled`), `colorGrading` (five params + built-in presets), `lut` (intensity + 8 built-in presets + `.cube`/RGBA8 upload + `clear`), `chromaticAberration`, `filmGrain` — with getters storing the engine's actual clamped values and local fallbacks for engines without these methods. `renderer.environment` exposes `supported`/`active`/`enabled`/`intensity`/`background`, `loadPreset('studio'|'sunset'|'night', width?, height?)`, `loadImage(bytes, filename)`, `clear()`, `info` and `error`.
- See `docs/COMPAT.md` in the repository for full API notes, boundaries and the controls/animation/curves/LOD/CSS2D/shapes/layers-events/texture-loaders/pbr-maps/post-environment/ao-filters e2e evidence.

## Links

- [Repository README](https://github.com/boxuniverse/BoxUniverse-RustWASM)
- [Getting started](https://github.com/boxuniverse/BoxUniverse-RustWASM/blob/main/docs/QUICKSTART.md)
- [Capability matrix](https://github.com/boxuniverse/BoxUniverse-RustWASM/blob/main/capability-matrix.json)

Version `0.4.0-p2` is a pre-release; the v1.0 release notes are still pending.
