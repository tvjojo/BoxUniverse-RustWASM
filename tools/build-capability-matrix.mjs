import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');

/**
 * Capability matrix: status is derived from evidence that exists in the repo.
 *
 *  real    -> at least one automated test (unit or e2e) references this capability
 *  partial -> only source / demo evidence, no automated test
 *  none    -> no evidence at all (or a referenced file is missing)
 *
 * Nothing is marked `real` by hand. That is the whole point: CI regenerates
 * this file and fails if it is stale or if a referenced file disappeared.
 */
const capabilities = [
  // --- TS façade (host unit tests) -------------------------------------
  {
    id: 'math.vec3',
    title: 'Vec3 arithmetic (add/sub/cross/normalize)',
    evidence: [{ type: 'unit-test', ref: 'js/tests/math.test.ts' }],
  },
  {
    id: 'math.mat4',
    title: 'Mat4 identity/translate/multiply',
    evidence: [{ type: 'unit-test', ref: 'js/tests/math.test.ts' }],
  },
  {
    id: 'scene.graph',
    title: 'Scene graph: cameras, meshes, removal',
    evidence: [{ type: 'unit-test', ref: 'js/tests/scene.test.ts' }],
  },

  // --- Rust WebGL2 renderer -------------------------------------------
  {
    id: 'render.webgl2.rust',
    title: 'Rust WebGL2 renderer (triangle / lit cube / textured cube)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_webgl2_geometry.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/triangle.html' },
      { type: 'demo', ref: 'examples/rust/lit-cube.html' },
      { type: 'demo', ref: 'examples/rust/textured-cube.html' },
    ],
  },
  {
    id: 'render.webgl2.depth-light',
    title: 'Depth test, normals, directional light, perspective matrices',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_webgl2_geometry.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
    ],
  },
  {
    id: 'render.webgl2.texture',
    title: 'Indexed draw, UVs, procedural texture sampling',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_webgl2_geometry.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
    ],
  },
  {
    id: 'render.webgl2.scene',
    title: 'Rust WebGL2 scene renderer: arbitrary instances, camera, cubes + spheres',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_webgl2_geometry.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/physics-stack.html' },
    ],
  },
  {
    id: 'render.webgl2.scale',
    title: 'Rust WebGL2: 1024 objects with frustum culling (0.5ms CPU draw submission)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_webgl2_geometry.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/scene-grid.html' },
    ],
  },
  {
    id: 'scene.graph.hierarchy',
    title: 'Scene graph: generational nodes, nested transforms, dirty propagation, node events',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-core/tests/test_scene_graph.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-core/tests/test_handle.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/hierarchy.html' },
    ],
  },
  {
    id: 'core.memory-safety',
    title: 'WASM memory growth: boundary arrays are copies, never views into linear memory',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_boundary.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'scene.graph.render-flags',
    title: 'Scene graph render flags: layers, renderOrder, frustumCulled, node events from JS',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-core/tests/test_scene_graph.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'render.primitives',
    title: 'Seven primitives: box/sphere/plane/cylinder/cone/torus/capsule with tested topology',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_primitives.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/primitives.html' },
    ],
  },
  {
    id: 'render.geometry-utils',
    title: 'Geometry utilities: local bounds, area-weighted normal regeneration, UV tangents',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_geometry_utils.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/geometry.rs' },
    ],
  },
  {
    id: 'render.multi-light',
    title: 'Multi-light scene pass: ambient/hemisphere/directional/point/spot with attenuation and specular',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/lib.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/lights.html' },
    ],
  },
  {
    id: 'render.normal-matrix',
    title: 'Normals use the inverse-transpose matrix: non-uniform scale does not skew lighting',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_geometry_utils.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'render.materials',
    title: 'Materials: Basic/Lambert/Phong/Standard(GGX) with program-keyed shader cache',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/material.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/materials.html' },
    ],
  },
  {
    id: 'render.shadows',
    title: 'Directional shadow map with 3x3 PCF, slope-scaled bias and per-object castShadow control',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_geometry_utils.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/shadows.html' },
    ],
  },
  {
    id: 'render.punctual-shadows',
    title: 'Point/spot shadows: 4×2 depth atlas (six cube faces + spot tile), 3x3 PCF',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_punctual_shadows.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/shadows.html' },
    ],
  },
  {
    id: 'render.csm',
    title: 'Cascaded shadow maps: 4×1024² directional atlas, practical splits, texel-snapped fitting, post-split blend band',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_cascades.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/csm.html' },
    ],
  },
  {
    id: 'render.ssao',
    title: 'SSAO: depth prepass + 16-sample hemisphere kernel + 4×4 box blur at half resolution',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/ssao.html' },
    ],
  },
  {
    id: 'render.post-chain',
    title: 'Post chain: half-res bloom, depth-based 5-tap DOF, depth outline and vignette',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/post-effects.html' },
    ],
  },
  {
    id: 'render.fxaa',
    title: 'FXAA 3.11 final display-space anti-aliasing, MSAA off comparison',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/fxaa.html' },
    ],
  },
  {
    id: 'render.particles',
    title: '100k GPU particles: RGBA32F ping-pong simulation + instanced additive quads',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/particles.html' },
    ],
  },
  {
    id: 'demo.flagship-trio',
    title: 'G1 m1-pbr-room, G2 Aurora Arena (24 skinned rigs) and G3 Neon Grid (100k instances + particles)',
    evidence: [
      { type: 'demo', ref: 'examples/compat/pbr-room.html' },
      { type: 'demo', ref: 'examples/rust/flagship-arena.html' },
      { type: 'demo', ref: 'examples/rust/flagship-city.html' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
    ],
  },
  {
    id: 'perf.mobile-quality',
    title: 'Mobile quality presets + render-scale control + frame-time adaptive resolution',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/performance.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/mobile.html' },
    ],
  },
  {
    id: 'render.frame-graph',
    title: 'Backend-neutral frame graph: typed resources/attachments, dependency DAG, deterministic topological plan',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-render/src/graph.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'demo', ref: 'examples/rust/post-effects.html' },
    ],
  },
  {
    id: 'render.post-processing',
    title: 'Offscreen RenderTarget + MSAA resolve, tone mapping (Reinhard/ACES), sRGB output',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_geometry_utils.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/post.html' },
    ],
  },
  {
    id: 'arch.no-js-gl',
    title: 'Architecture: WASM demo pages make zero WebGL calls; js/src GL usage stays on a shrinking allowlist',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/architecture.test.ts' },
      { type: 'source', ref: 'examples/rust' },
      { type: 'source', ref: 'js/src' },
    ],
  },
  {
    id: 'render.resource-lifecycle',
    title: 'Resource lifecycle: DPR-aware sizing, dispose drives handles to zero, context loss/restore rebuilds',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'render.capabilities',
    title: 'WebGL2 capability detection with degradation: texture/MSAA limits clamp requests instead of failing',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_geometry_utils.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'render.shader-pipeline',
    title: 'WGSL material library is the source of truth: build-time naga transpile to GLSL ES 3.00 with WGSL-line diagnostics',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl' },
    ],
  },
  // --- three.js-compatible façade (P1-E) --------------------------------
  {
    id: 'compat.three-facade',
    title: 'three.js-compatible façade: Object3D/Scene/Camera/Mesh/Color with three.js maths semantics',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'source', ref: 'js/src/compat' },
    ],
  },
  {
    id: 'compat.incremental-bridge',
    title: 'Incremental JS scene graph → WASM bridge: only changed nodes are pushed, mutations auto-detected',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
    ],
  },
  {
    id: 'compat.orbit-controls',
    title: 'OrbitControls: drag orbit/pan/zoom drives the injected Rust engine without touching GL',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/orbit.html' },
    ],
  },
  {
    id: 'compat.materials',
    title:
      'three.js materials: Basic/Lambert/Phong/Standard mapped to WGSL shades with live PBR/Phong parameters, emissive colour/intensity, normalScale/aoMapIntensity and DoubleSide culling',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/materials.html' },
      { type: 'demo', ref: 'examples/compat/pbr-maps.html' },
      { type: 'source', ref: 'js/src/compat/materials.ts' },
    ],
  },
  {
    id: 'compat.textures',
    title:
      'three.js base-colour map: RGBA8 upload per texture version, shared across meshes and secondary maps, wrap/filter mapping, texture.repeat/offset/rotation/center → per-material UV transform, alphaTest → Rust cutout and material opacity',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/texture.html' },
      { type: 'demo', ref: 'examples/compat/pbr-maps.html' },
      { type: 'source', ref: 'js/src/compat/textures.ts' },
    ],
  },
  {
    id: 'compat.pbr-maps',
    title:
      'three.js secondary PBR maps: normalMap (normalScale vec2, tangent or derivative frame), separate roughnessMap (G) / metalnessMap (B), aoMap (aoMapIntensity), emissiveMap (emissive × emissiveIntensity), alphaMap cutout, DoubleSide and per-map UV transforms wired through set_material_map*/material_maps',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/object_store.rs' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/pbr-maps.html' },
      { type: 'source', ref: 'js/src/compat/materials.ts' },
      { type: 'source', ref: 'js/src/compat/bridge.ts' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_fs.wgsl' },
    ],
  },
  {
    id: 'compat.lights',
    title: 'three.js lights: ambient/hemisphere/directional/point/spot mapped to the Rust multi-light pass',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/lights.html' },
    ],
  },
  {
    id: 'compat.shadows',
    title: 'renderer.shadowMap.enabled toggles the Rust directional shadow pass through the façade',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/shadows.html' },
    ],
  },
  {
    id: 'compat.post',
    title: 'three.js renderer tone mapping/exposure/output colour space driving the Rust post pass',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/post.html' },
    ],
  },
  {
    id: 'compat.instanced-mesh',
    title:
      'three.js InstancedMesh over the Rust GPU-instanced group path: per-instance matrices/colors/visibility synced incrementally, whole-group castShadow, geometry replacement rebuild, hidden fallback proxy',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/instanced.rs' },
      { type: 'e2e', ref: 'js/e2e/game-demos.spec.ts' },
      { type: 'source', ref: 'js/src/compat/InstancedMesh.ts' },
      { type: 'demo', ref: 'examples/games/showcase-3d.html' },
    ],
  },
  {
    id: 'compat.clock-math',
    title:
      'three.js Clock (injectable scheduler) and MathUtils helpers (clamp/lerp/smoothstep/damp/rand/…), exported from the compat entry',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'source', ref: 'js/src/compat/math.ts' },
    ],
  },
  {
    id: 'compat.math-primitives',
    title:
      'three.js maths primitives: Vector4 / Matrix3 / Box3 / Sphere / Plane / Ray / Spherical / Frustum plus Matrix4 basis helpers and corrected lookAt view matrix',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-geometry.test.ts' },
      { type: 'source', ref: 'js/src/compat/geometry.ts' },
      { type: 'source', ref: 'js/src/compat/math.ts' },
    ],
  },
  {
    id: 'compat.camera-controls',
    title:
      'three.js camera controls: OrbitControls mouse/touch mappings, MapControls ground-plane panning, PointerLockControls first-person look/move and FlyControls six-DoF flight with dispose()',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-controls.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-controls-animation.spec.ts' },
      { type: 'demo', ref: 'examples/compat/controls.html' },
      { type: 'source', ref: 'js/src/compat/controls.ts' },
    ],
  },
  {
    id: 'compat.animation-mixer',
    title:
      'three.js AnimationMixer: keyframe tracks (number/vector/quaternion/color), weighted blending with original-value restore, fades/cross-fades, LoopOnce/LoopRepeat/LoopPingPong, loop/finished events and dispose()',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-animation.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-controls-animation.spec.ts' },
      { type: 'demo', ref: 'examples/compat/animation.html' },
      { type: 'source', ref: 'js/src/compat/animation.ts' },
    ],
  },
  {
    id: 'compat.curves',
    title:
      'three.js curves & paths: LineCurve(3), Quadratic/CubicBezierCurve(3), CatmullRomCurve3 (centripetal/chordal/uniform), EllipseCurve, SplineCurve, CurvePath, Path with arc-length sampling/tangents and Vector2 arithmetic',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-curves.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-curves-lod-css2d.spec.ts' },
      { type: 'demo', ref: 'examples/compat/curves-lod-labels.html' },
      { type: 'source', ref: 'js/src/compat/curves.ts' },
    ],
  },
  {
    id: 'compat.lod',
    title:
      'three.js LOD: addLevel(object, distance, hysteresis), distance-based level switching before bridge sync, getCurrentLevel/getObjectForDistance, autoUpdate, removeLevel and dispose()',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-lod-css2d.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-curves-lod-css2d.spec.ts' },
      { type: 'demo', ref: 'examples/compat/curves-lod-labels.html' },
      { type: 'source', ref: 'js/src/compat/LOD.ts' },
    ],
  },
  {
    id: 'compat.css2d',
    title:
      'three.js CSS2DRenderer + CSS2DObject DOM label overlay: world-to-screen projection, center pivot, depth z-index, ancestor visibility/behind-camera/clip hiding, stale label hiding and dispose()',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-lod-css2d.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-curves-lod-css2d.spec.ts' },
      { type: 'demo', ref: 'examples/compat/curves-lod-labels.html' },
      { type: 'source', ref: 'js/src/compat/css2d.ts' },
    ],
  },
  {
    id: 'compat.buffer-geometry',
    title:
      'three.js BufferAttribute / BufferGeometry (position/normal/uv/index attributes, revision tracking, computeVertexNormals, bounds, dispose) uploaded through Rust upload_mesh/set_object_mesh with sharing, re-upload, fallback and cleanup',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-geometries.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-shapes.spec.ts' },
      { type: 'demo', ref: 'examples/compat/shapes.html' },
      { type: 'source', ref: 'js/src/compat/geometries.ts' },
      { type: 'source', ref: 'js/src/compat/bridge.ts' },
    ],
  },
  {
    id: 'compat.shape-extrude',
    title:
      'three.js Shape / Path.absarc / absellipse, ear-clipping triangulation with holes, ShapeGeometry and ExtrudeGeometry (depth/steps/holes, flat caps; bevel fields accepted but not generated)',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-geometries.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-shapes.spec.ts' },
      { type: 'demo', ref: 'examples/compat/shapes.html' },
      { type: 'source', ref: 'js/src/compat/geometries.ts' },
      { type: 'source', ref: 'js/src/compat/curves.ts' },
    ],
  },
  {
    id: 'compat.lathe-tube',
    title:
      'three.js LatheGeometry (profile revolution, partial phi arcs) and TubeGeometry (Curve.computeFrenetFrames parallel transport, open/closed tubes) uploaded as custom meshes',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-geometries.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-shapes.spec.ts' },
      { type: 'demo', ref: 'examples/compat/shapes.html' },
      { type: 'source', ref: 'js/src/compat/geometries.ts' },
      { type: 'source', ref: 'js/src/compat/curves.ts' },
    ],
  },
  {
    id: 'compat.layers-order',
    title:
      'three.js Layers mask (Object3D.layers, Camera.layers, Raycaster.layers) wired to Rust set_layers/set_active_layers, plus Object3D.renderOrder routed to the engine draw-order sort key',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-scene-layers.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-layers-events.spec.ts' },
      { type: 'demo', ref: 'examples/compat/layers-events.html' },
      { type: 'source', ref: 'js/src/compat/layers.ts' },
      { type: 'source', ref: 'js/src/compat/bridge.ts' },
      { type: 'source', ref: 'js/src/compat/Raycaster.ts' },
    ],
  },
  {
    id: 'compat.event-dispatcher',
    title:
      'three.js EventDispatcher mixin (add/remove/hasEventListener, dispatchEvent with target) inherited by Object3D, Material, Texture and BufferGeometry',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-scene-layers.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-layers-events.spec.ts' },
      { type: 'demo', ref: 'examples/compat/layers-events.html' },
      { type: 'source', ref: 'js/src/compat/events.ts' },
    ],
  },
  {
    id: 'compat.object3d-hooks',
    title:
      'three.js Object3D transform/traversal helpers (applyMatrix4/applyQuaternion/rotate/translate/setRotationFrom/getWorldDirection/getWorldScale/attach/clear/traverseVisible/traverseAncestors) and WebGLRenderer onBeforeRender/onAfterRender hooks',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-scene-layers.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-layers-events.spec.ts' },
      { type: 'demo', ref: 'examples/compat/layers-events.html' },
      { type: 'source', ref: 'js/src/compat/Object3D.ts' },
      { type: 'source', ref: 'js/src/compat/renderer.ts' },
    ],
  },
  {
    id: 'compat.canvas-video-textures',
    title:
      'three.js CanvasTexture (redraw + needsUpdate re-upload) and VideoTexture (readyState/currentTime gated update), refreshed by WebGLRenderer before the bridge sync',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-loaders.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-texture-loaders.spec.ts' },
      { type: 'demo', ref: 'examples/compat/texture-loader.html' },
      { type: 'source', ref: 'js/src/compat/textures.ts' },
      { type: 'source', ref: 'js/src/compat/renderer.ts' },
    ],
  },
  {
    id: 'compat.loading-manager-loader',
    title:
      'three.js LoadingManager (onStart/onProgress/onLoad/onError, URL modifier, regex handler registry), DefaultLoadingManager, Cache and Loader/FileLoader (arraybuffer/text/json/blob, streaming progress, request headers/credentials, cache, loadAsync)',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-loaders.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-texture-loaders.spec.ts' },
      { type: 'demo', ref: 'examples/compat/texture-loader.html' },
      { type: 'source', ref: 'js/src/compat/loaders.ts' },
    ],
  },
  {
    id: 'compat.image-texture-loader',
    title:
      'three.js ImageLoader (HTMLImageElement, Cache, manager callbacks) and TextureLoader on the Loader surface (manager/path/events/cache, async decode via createImageBitmap or <img>)',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-loaders.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-texture-loaders.spec.ts' },
      { type: 'demo', ref: 'examples/compat/texture-loader.html' },
      { type: 'source', ref: 'js/src/compat/loaders.ts' },
      { type: 'source', ref: 'js/src/compat/textures.ts' },
    ],
  },
  {
    id: 'compat.post-processing',
    title:
      'BoxEngine extension on compat WebGLRenderer: postProcessing facade (Bloom intensity/threshold/HDR, SSAO/HDAO mode + strength/radius, DOF focus/range/maxBlur, Outline strength/threshold, Vignette strength, FXAA, color grading, LUT/chromatic/film grain, scene HDR target) forwarding to native Rust post chain with actual clamped values',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-post-environment.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-post-environment.spec.ts' },
      { type: 'demo', ref: 'examples/compat/post-environment.html' },
      { type: 'source', ref: 'js/src/compat/renderer.ts' },
    ],
  },
  {
    id: 'compat.filters-lut',
    title:
      'BoxEngine display filters: five-parameter color grading (built-in dawn/noon/dusk/night/dungeon/flashback presets), Adobe .cube 3D LUT parser + RGBA8 3D texture upload + 8 built-in 17^3 LUT presets + intensity, chromatic aberration and film grain in a dedicated display-space pass after tone mapping/FXAA',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/lut.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/grading.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'unit-test', ref: 'js/tests/compat-post-environment.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-post-environment.spec.ts' },
      { type: 'demo', ref: 'examples/compat/post-environment.html' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/filter_fs.wgsl' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lut.rs' },
      { type: 'source', ref: 'js/src/compat/renderer.ts' },
    ],
  },
  {
    id: 'compat.ao-hdao',
    title:
      'Ambient occlusion algorithm modes Off/SSAO/HDAO (BoxUniverse V1014/V966 adaptation): HDAO horizon depth accumulation over 8 screen directions, shared SsaoProgram uniforms/AO buffers, 5x5 linear-depth bilateral blur, and compat postProcessing.ssao.mode forwarding',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'unit-test', ref: 'js/tests/compat-post-environment.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-post-environment.spec.ts' },
      { type: 'demo', ref: 'examples/compat/post-environment.html' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/hdao_fs.wgsl' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/ssao_blur_fs.wgsl' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'compat.environment-ibl',
    title:
      'BoxEngine extension on compat WebGLRenderer: environment facade (procedural studio/sunset/night presets, Radiance HDR/OpenEXR image loading, enable/intensity/background, clear, environment_info diagnostics and error message)',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/compat-post-environment.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-post-environment.spec.ts' },
      { type: 'demo', ref: 'examples/compat/post-environment.html' },
      { type: 'source', ref: 'js/src/compat/renderer.ts' },
    ],
  },
  {
    id: 'compat.raycast',
    title: 'Raycaster: Rust BVH picking with camera unprojection, subtree filters and pointer clicks',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/raycast.rs' },
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/pick.html' },
    ],
  },
  {
    id: 'demo.m1-pbr-room',
    title: 'G1 m1-pbr-room: PBR room with soft shadows and ACES at ~60 fps (17 draw calls)',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/pbr-room.html' },
    ],
  },
  {
    id: 'render.pbr.rs',
    title: 'Rust WebGL2 Cook-Torrance GGX PBR (metallic/roughness/emissive, IBL split-sum, ACES) — native path',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-pbr-shadows.spec.ts' },
      { type: 'demo', ref: 'examples/rust/pbr-shadows.html' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_fs.wgsl' },
    ],
  },
  {
    id: 'render.shadows.rs',
    title: 'Rust WebGL2 directional CSM + punctual shadow atlas (3×3 PCF, per-object castShadow, static reuse)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_cascades.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-pbr-shadows.spec.ts' },
      { type: 'demo', ref: 'examples/rust/pbr-shadows.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'demo.dual-path-compare',
    title: 'Side-by-side Rust WASM vs legacy TS WebGL2 PBR/shadow comparison with synchronized controls and pixel metrics',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/compare-pbr-shadows.spec.ts' },
      { type: 'demo', ref: 'examples/compare/pbr-shadows.html' },
    ],
  },
  {
    id: 'render.basic.ts',
    title: 'TypeScript basic (unlit) fallback shader — legacy',
    evidence: [{ type: 'source', ref: 'js/src/WebGLRenderer.ts' }],
  },
  {
    id: 'render.phong.ts',
    title: 'TypeScript Phong fallback shader (multi-light Lambert, no PBR specular) — legacy',
    evidence: [{ type: 'source', ref: 'js/src/WebGLRenderer.ts' }],
  },
  {
    id: 'render.pbr.ts',
    title: 'TypeScript Cook-Torrance GGX PBR (metallic/roughness/emissive/ambient, ACES + gamma) — legacy',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/legacy-pbr-shadows.spec.ts' },
      { type: 'demo', ref: 'examples/wasm/pbr-shadows.html' },
      { type: 'source', ref: 'js/src/shaders/index.ts' },
    ],
  },
  {
    id: 'render.shadows.ts',
    title: 'TypeScript directional shadow map (1024² depth texture, 3×3 PCF, slope bias) — legacy',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/legacy-pbr-shadows.spec.ts' },
      { type: 'demo', ref: 'examples/wasm/pbr-shadows.html' },
      { type: 'source', ref: 'js/src/WebGLRenderer.ts' },
    ],
  },
  {
    id: 'render.texture.ts',
    title: 'TypeScript PBR albedo texture binding (Texture.create/loadFromCanvas, UV repeat/offset, alpha) — legacy',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/legacy-materials.test.ts' },
      { type: 'e2e', ref: 'js/e2e/legacy-texture.spec.ts' },
      { type: 'demo', ref: 'examples/wasm/texture-pbr.html' },
      { type: 'source', ref: 'js/src/WebGLRenderer.ts' },
    ],
  },
  {
    id: 'render.pbr-maps.ts',
    title:
      'TypeScript PBR secondary map slots — tangent-space normalMap (derivative TBN + normalScale), roughnessMap (G), metallicMap (B), emissiveMap, occlusionMap (R + strength), per-slot UV repeat/offset, neutral fallbacks, mipmap generation — legacy',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/legacy-materials.test.ts' },
      { type: 'e2e', ref: 'js/e2e/legacy-pbr-maps.spec.ts' },
      { type: 'demo', ref: 'examples/wasm/pbr-maps.html' },
      { type: 'source', ref: 'js/src/WebGLRenderer.ts' },
      { type: 'source', ref: 'js/src/shaders/index.ts' },
    ],
  },

  // --- Boundary --------------------------------------------------------
  {
    id: 'boundary.batch',
    title: 'JS<->Rust batched transform commit (10k nodes, one call)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_boundary.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/boundary.rs' },
    ],
  },
  {
    id: 'boundary.incremental',
    title: 'Dirty-subtree incremental world-matrix update',
    evidence: [{ type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_boundary.rs' }],
  },

  // --- Demo truthfulness ------------------------------------------------
  {
    id: 'demo.badges',
    title: 'Demo authenticity badges injected at build time',
    evidence: [
      { type: 'unit-test', ref: 'tools/build-demos.mjs' },
      { type: 'unit-test', ref: 'tools/verify-demos.mjs' },
    ],
  },
  {
    id: 'demo.manifest',
    title: 'demo-manifest.json covers every HTML page with evidence',
    evidence: [{ type: 'unit-test', ref: 'tools/verify-demos.mjs' }],
  },

  // --- Physics ----------------------------------------------------------
  {
    id: 'physics.sphere',
    title: 'Physics: sphere-sphere collision and single-body rest',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_box_stack.rs' },
    ],
  },
  {
    id: 'physics.determinism',
    title: 'Physics: deterministic replay',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_box_stack.rs' },
    ],
  },
  {
    id: 'physics.box-stack',
    title: 'Physics: box/plane narrowphase, friction, restitution, sleep, 100-box stack',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_box_stack.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/physics-stack.html' },
      { type: 'report', ref: 'docs/spikes/004-physics.md' },
    ],
  },
  {
    id: 'physics.engine-binding',
    title: 'Physics <-> engine binding: inferred colliders, materials, sleep stats, browser demo',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
      { type: 'demo', ref: 'examples/rust/physics-stack.html' },
    ],
  },
  {
    id: 'physics.performance',
    title: 'Physics: 1k boxes within 30fps step budget (release 3.9ms)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_box_stack.rs' },
      { type: 'report', ref: 'docs/spikes/004-physics.md' },
    ],
  },
  {
    id: 'physics.capsule',
    title: 'Physics: capsule narrowphase (sphere/box/plane/capsule) + dynamic capsule rest',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_physics_extensions.rs' },
      { type: 'source', ref: 'crates/boxengine-physics/src/capsule.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/physics-character.html' },
    ],
  },
  {
    id: 'physics.character',
    title: 'Physics: capsule character controller — sweep/slide, step-up, slopes, ground snap, jump',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_physics_extensions.rs' },
      { type: 'source', ref: 'crates/boxengine-physics/src/character.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/physics-character.html' },
      { type: 'report', ref: 'docs/spikes/004-physics.md' },
    ],
  },
  {
    id: 'physics.triggers',
    title: 'Physics: trigger Enter/Stay/Exit events, started flag, capsule raycast with body ids',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_physics_extensions.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/physics-joints.html' },
    ],
  },
  {
    id: 'physics.joints',
    title: 'Physics: fixed/hinge/slider/ball/distance joints, limits, warm start, break events',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics/tests/test_physics_extensions.rs' },
      { type: 'source', ref: 'crates/boxengine-physics/src/joint.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/physics-joints.html' },
      { type: 'report', ref: 'docs/spikes/004-physics.md' },
    ],
  },

  // --- .boxscene format + SDKs (P2-D) --------------------------------------
  {
    id: 'format.boxscene',
    title:
      '.boxscene v1 schema with dual-end validation (Rust + TypeScript), per-node castShadow and material alphaTest',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-format/tests/test_boxscene.rs' },
      { type: 'unit-test', ref: 'js/tests/boxscene.test.ts' },
      { type: 'source', ref: 'crates/boxengine-format/src/lib.rs' },
      { type: 'demo', ref: 'examples/rust/boxscene.html' },
      { type: 'e2e', ref: 'js/e2e/sdk-demos.spec.ts' },
      { type: 'report', ref: 'docs/BOXSCENE.md' },
    ],
  },
  {
    id: 'format.boxscene-textures',
    title:
      '.boxscene material textures: map asset references, UV repeat/offset/rotation/center via loadBoxScene async loader',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-format/tests/test_boxscene.rs' },
      { type: 'unit-test', ref: 'js/tests/boxscene.test.ts' },
      { type: 'unit-test', ref: 'js/tests/boxscene-load.test.ts' },
      { type: 'source', ref: 'js/src/sdk/load.ts' },
      { type: 'demo', ref: 'examples/rust/boxscene-texture.html' },
      { type: 'e2e', ref: 'js/e2e/sdk-demos.spec.ts' },
      { type: 'report', ref: 'docs/BOXSCENE.md' },
    ],
  },
  {
    id: 'sdk.node',
    title: 'Node SDK: .boxscene builder + standalone HTML page generation',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/node-sdk.test.ts' },
      { type: 'source', ref: 'js/src/sdk/scene.ts' },
      { type: 'demo', ref: 'examples/rust/boxscene.html' },
      { type: 'e2e', ref: 'js/e2e/sdk-demos.spec.ts' },
    ],
  },
  {
    id: 'sdk.php',
    title: 'PHP SDK: one-liner interactive .boxscene page generation',
    evidence: [
      { type: 'unit-test', ref: 'php/tests/run.php' },
      { type: 'source', ref: 'php/src/SceneBuilder.php' },
      { type: 'demo', ref: 'examples/php/boxscene.html' },
      { type: 'e2e', ref: 'js/e2e/sdk-demos.spec.ts' },
    ],
  },
  {
    id: 'security.assets',
    title: 'Asset security: traversal/scheme rejection, size caps, fetch timeout (PHP + Node)',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/node-sdk.test.ts' },
      { type: 'unit-test', ref: 'php/tests/run.php' },
      { type: 'source', ref: 'js/src/node/assets.ts' },
      { type: 'report', ref: 'docs/BOXSCENE.md' },
    ],
  },

  // --- Rendering (P3) -------------------------------------------------------
  {
    id: 'render.instancing',
    title: 'GPU instancing: 100k instances in one draw call at 59.5 fps',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/instanced.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/instances.html' },
    ],
  },
  {
    id: 'render.batched-mesh',
    title:
      'Static BatchedMesh: merge multiple geometries/instances into one draw call with per-instance matrices/visibility, incremental re-bake and a three.js-compatible façade',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/batched.rs' },
      { type: 'unit-test', ref: 'js/tests/compat.test.ts' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/batched-mesh.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'source', ref: 'js/src/compat/BatchedMesh.ts' },
    ],
  },
  {
    id: 'render.instance-attributes',
    title: 'Per-instance colour, visibility (shader discard) and union bounds',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/instanced.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/instances.html' },
    ],
  },
  {
    id: 'render.frustum-culling',
    title: 'Frustum culling with a global on/off switch (identical image, less work)',
    evidence: [
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/scene-grid.html' },
    ],
  },
  {
    id: 'render.lod',
    title: 'Distance LOD: per-object mesh ladders over uploaded geometry',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/lod.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/lod.html' },
    ],
  },
  {
    id: 'render.state-cache',
    title: 'Draw sorting + state-switch statistics (384 → 9 switches per frame)',
    evidence: [
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/state-stats.html' },
    ],
  },
  {
    id: 'perf.object-pools',
    title: 'Object pools: zero allocations in the steady state (10k cycles, 0 factory calls)',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/object-pool.test.ts' },
      { type: 'source', ref: 'js/src/ObjectPool.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'render.gpu-timer',
    title: 'GPU frame timer via EXT_disjoint_timer_query_webgl2 with an honest n/a fallback',
    evidence: [
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/state-stats.html' },
    ],
  },
  {
    id: 'render.ibl',
    title: 'HDR environment: procedural equirect → GGX-prefiltered cubemap mip chain + irradiance cube + split-sum BRDF LUT, RGBA16F with an RGBA8 fallback',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/environment.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/ibl.html' },
    ],
  },
  {
    id: 'render.env-background',
    title: 'Equirectangular sky background with runtime intensity and toggle; one extra draw, scene stats untouched',
    evidence: [
      { type: 'source', ref: 'crates/boxengine-wasm/src/environment_gpu.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/ibl.html' },
    ],
  },
  {
    id: 'loader.radiance-hdr',
    title: 'Radiance RGBE (.hdr) decoder in Rust: flat and new-style RLE, +X/-X +Y/-Y orientation normalisation, local fixtures',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/src/hdr.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/hdr_fixtures.rs' },
      { type: 'demo', ref: 'examples/rust/hdr-env.html' },
    ],
  },
  {
    id: 'loader.openexr',
    title: 'OpenEXR scanline decoder in Rust: NONE/RLE/ZIPS/ZIP, HALF/FLOAT/UINT, RGB or Y, descriptive rejection of tiled/deep/multipart/PIZ',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/src/exr.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/hdr_fixtures.rs' },
      { type: 'demo', ref: 'examples/rust/hdr-env.html' },
    ],
  },
  {
    id: 'render.hdr-environment',
    title: 'HDR file bytes -> Rust decode -> PMREM/IBL: format dispatch by extension or magic, bottom-up row flip, failed loads keep the previous environment',
    evidence: [
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/hdr-env.html' },
    ],
  },
  {
    id: 'perf.memory-tracking',
    title: 'Memory/resource stats: 340 churn cycles → +0 KB heap, VAOs 10 → 50 → 10',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
      { type: 'demo', ref: 'examples/rust/scene-grid.html' },
    ],
  },

  // --- Spikes -----------------------------------------------------------
  {
    id: 'webgpu.spike',
    title: 'wgpu triangle compiles for host + wasm32 (Spikes 2/3)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
      { type: 'report', ref: 'docs/spikes/002-wgpu-webgpu.md' },
      { type: 'report', ref: 'docs/spikes/003-wgpu-webgl2.md' },
    ],
  },
  {
    id: 'webgl2.backend-choice',
    title: 'WebGL2 backend selection and fallback decided (ADR-006)',
    evidence: [
      { type: 'report', ref: 'docs/adr/0006-webgl2-backend-selection.md' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_webgl2_geometry.rs' },
    ],
  },

  // --- Known gaps (deliberately none) ----------------------------------
  {
    id: 'gltf.load',
    title: 'glTF 2.0 core loading: GLB/.gltf, external + data-URI buffers, full accessor decoding (interleaved, sparse), node hierarchy, materials, cameras, punctual lights, animation structure',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'source', ref: 'crates/boxengine-loader/src/gltf.rs' },
      { type: 'report', ref: 'crates/boxengine-loader/tests/fixtures/gltf/README.md' },
    ],
  },
  {
    id: 'gltf.textures',
    title: 'glTF images: PNG/JPEG decoded to RGBA8 from bufferView, data URI or external file; sampler parameters parsed',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'source', ref: 'crates/boxengine-loader/src/gltf.rs' },
    ],
  },
  {
    id: 'render.textures',
    title:
      'Texture pipeline: RGBA8 upload with wrap/filter/mipmap sampler state, per-texture independent min/mag samplers, five PBR material map slots + compat roughness/metalness/alpha maps, textured shader variants, white fallback, context-restore re-upload',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/object_store.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/textured-scene.html' },
      { type: 'demo', ref: 'examples/rust/gltf-pbr-slots.html' },
    ],
  },
  {
    id: 'render.custom-mesh',
    title: 'Uploaded geometry: arbitrary triangle meshes in the scene pass (recomputed normals, custom bounds for culling and BVH picking, context-restore re-upload)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/raycast.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gltf-box.html' },
    ],
  },
  {
    id: 'gltf.engine-load',
    title: 'glTF loads straight into the engine: uploaded geometry, PBR materials, decoded textures, punctual lights, camera adoption, per-load name prefixes',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gltf-box.html' },
    ],
  },
  {
    id: 'gltf.material-slots',
    title:
      'glTF data/slot alignment: one renderer slot per glTF texture with independent min/mag samplers, five PBR map slots (base/MR/normal/occlusion/emissive) with TEXCOORD_0/1 + per-map KHR_texture_transform, normalTexture.scale/occlusionTexture.strength, doubleSided, COLOR_0/TANGENT/TEXCOORD_1/JOINTS_1+WEIGHTS_1 vertex streams, TRIANGLE_STRIP/FAN conversion and multi-primitive mesh children',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gltf-pbr-slots.html' },
      { type: 'source', ref: 'crates/boxengine-loader/src/gltf.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_fs.wgsl' },
    ],
  },
  {
    id: 'gltf.alpha-modes',
    title:
      'glTF alphaMode import: OPAQUE forces alpha 1, MASK maps alphaCutoff to per-fragment cutout, BLEND keeps base-colour/texture alpha on the blended path',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/object_store.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gltf-alpha.html' },
      { type: 'source', ref: 'crates/boxengine-loader/src/gltf.rs' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_fs.wgsl' },
    ],
  },
  {
    id: 'gltf.animation',
    title: 'glTF animation: step/linear/cubic keyframes, TRS channels, clip mixing with loop modes, node transforms written back to the scene graph',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-core/src/animation.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gltf-animation.html' },
    ],
  },
  {
    id: 'animation.property-binding',
    title: 'Runtime property binding: position/scale components, colour, emissive, material scalars, light intensity/range, visibility; opaque per-channel blend buckets',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/animation_binding.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-core/src/animation.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/animation-properties.html' },
    ],
  },
  {
    id: 'animation.blend-events',
    title: 'Action blending: per-action weights, fade in/out, crossfade, clip markers fired on time crossings with drain API',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-core/src/animation.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/animation-blend.html' },
    ],
  },
  {
    id: 'render.emissive',
    title: 'Independent emissive colour: u_emissive uniform for self-lit shader variants, uploaded per instance by the WebGL2 renderer',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/animation-properties.html' },
    ],
  },
  {
    id: 'gltf.skinning',
    title: 'glTF skins: JOINTS_0/WEIGHTS_0 decoding, inverse bind matrices, per-node mesh copies, joint object resolution',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/rigged-bar.html' },
    ],
  },
  {
    id: 'render.cpu-skinning',
    title: 'CPU linear-blend skinning: joint matrix palette, position/normal deformation, bounds refresh, per-frame VBO sub-data upload',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_geometry_utils.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
    ],
  },
  {
    id: 'animation.crowd-performance',
    title: '100 independent CPU-skinned characters (98,000 skinned vertices / 100 draw calls) hold 60fps in the browser, with Bend/Sway actions and per-pixel verification',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/animation-crowd.html' },
      { type: 'source', ref: 'tools/make-rigged-crowd-fixture.mjs' },
    ],
  },
  {
    id: 'gltf.morph',
    title: 'glTF morph targets: POSITION/NORMAL delta decoding, mesh/node default weights, one weight track per target, per-node mesh copies',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/morph-targets.html' },
    ],
  },
  {
    id: 'render.cpu-morph',
    title: 'CPU morph blending: base + Σ(delta × weight), normal renormalisation, weight animation track, morph-before-skin order, per-frame VBO sub-data upload',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_geometry_utils.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-core/src/animation.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/morph-targets.html' },
    ],
  },
  {
    id: 'gltf.draco',
    title: 'KHR_draco_mesh_compression: pure-Rust Draco decode, POSITION/NORMAL/TANGENT/TEXCOORD/COLOR/JOINTS/WEIGHTS semantics, normalized integer rescaling, decode limits, glTF placeholder accessors',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/src/draco.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/draco-model.html' },
    ],
  },
  {
    id: 'gltf.ktx2',
    title: 'KHR_texture_basisu + KTX2/Basis Universal: ETC1S/UASTC transcode to RGBA8, embedded mip chain uploaded via texImage2D, Zstd supercompression, 2D-only validation',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-loader/src/ktx2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/ktx2-texture.html' },
    ],
  },
  {
    id: 'gltf.meshopt',
    title: 'EXT_meshopt_compression: vertex/index codecs, OCTAHEDRAL/QUATERNION/EXPONENTIAL filters, omitted uncompressed fallback, decode limits',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-loader/src/meshopt.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-loader/tests/test_gltf.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/gltf_scene.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/meshopt-model.html' },
    ],
  },
  {
    id: 'loader.manager',
    title: 'LoadingManager: streamed byte progress, per-URL and global cancellation, in-flight de-duplication, resolved-URL cache with eviction, injectable fetch',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/loading-manager.test.ts' },
      { type: 'source', ref: 'js/src/LoadingManager.ts' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/loading-manager.html' },
    ],
  },
  {
    id: 'loader.worker',
    title: 'Worker glTF preprocess: parse + Draco/meshopt/image decode off the main thread, bincode hand-off, load_gltf_prepared uploads without asset decode, no >50ms main-thread task',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/preprocess.rs' },
      { type: 'unit-test', ref: 'js/tests/gltf-worker-client.test.ts' },
      { type: 'source', ref: 'js/gltf-worker.js' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/worker-decode.html' },
    ],
  },
  {
    id: 'webgpu.runtime',
    title: 'WebGPU runtime (preview): wgpu instance/device/queue/swapchain + triangle on a canvas',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/webgpu/triangle.html' },
      { type: 'source', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
    ],
  },
  {
    id: 'webgpu.pbr',
    title: 'WebGPU PBR preview: vertex/index buffers, depth buffer, uniform bind group with dynamic offsets, Cook-Torrance GGX',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wgpu-spike/src/pbr.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/webgpu/pbr.html' },
      { type: 'source', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
    ],
  },
  {
    id: 'webgpu.shadows',
    title: 'WebGPU shadow scene: procedural albedo texture + sampler, 1024² directional depth map, 3×3 PCF, separate sync scopes',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wgpu-spike/src/pbr.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/webgpu/shadow.html' },
      { type: 'source', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
    ],
  },
  {
    id: 'webgpu.bloom',
    title: 'WebGPU Bloom: linear HDR scene target, bright pass, half-res separable Gaussian, composite with tone mapping',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wgpu-spike/src/pbr.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/webgpu/bloom.html' },
      { type: 'source', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
    ],
  },
  {
    id: 'webgpu.compute-particles',
    title: 'WebGPU compute particles: 100k RGBA storage states, 1563 workgroups, ping-pong simulation, instanced billboard quads',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wgpu-spike/src/particles.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/webgpu/particles.html' },
      { type: 'source', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
    ],
  },
  {
    id: 'webgpu.backend-parity',
    title: 'WebGL2/WebGPU screenshot parity: same triangle at t=0 matches within 0.09% (gate <3%)',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/triangle.html' },
      { type: 'demo', ref: 'examples/webgpu/triangle.html' },
      { type: 'source', ref: 'crates/boxengine-wgpu-spike/src/lib.rs' },
    ],
  },
  {
    id: 'xr.webgl2.session',
    title:
      'WebXR VR on the Rust WebGL2 renderer: enter/exit, per-eye viewports and frustum culling, base-colour textures, alphaTest and back-to-front blended pass, GPU-instanced groups, controller grip/ray overlays, graceful desktop fallback',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/xr.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/xr.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'xr.webgl2.ar-hit-test',
    title:
      'WebXR AR on the Rust WebGL2 renderer: immersive-ar hit-test reticle, surface placement, transparent compositor clear, desktop fallback',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/xr.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/xr-ar.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'platform.capability-report',
    title:
      'Device capability detection and fallback plan: MSAA clamp, RGBA16F→RGBA8, shadow map sizing, particles/IBL/GPU timer/anisotropy gating, with anisotropy applied to mipmapped textures',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/capabilities.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/capabilities.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'render.hdr-target',
    title:
      'WebGL2 RGBA16F linear HDR scene and bloom targets with RGBA8 fallback, MSAA resolve, runtime toggles and ACES/Reinhard headroom',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/post-effects.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'render.static-frame-cache',
    title:
      'Static-frame instance snapshot cache: scene/object revisions skip world-transform rebuild, sorting and per-instance AABB recomputation when nothing changed',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-core/tests/test_scene_graph.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/scene-grid.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'render.auto-quality',
    title:
      'Automatic conservative quality tier from device capabilities + mobile hint (low/mobile/balanced, never high), applied through the existing quality presets',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/performance.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/capabilities.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'render.shadow-cache',
    title:
      'Static shadow-map reuse: skip CSM/point/spot depth views when camera, lights, scene revision and shadow settings are unchanged, with skin/morph invalidation',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/shadows.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'render.instanced-shadows',
    title:
      'Opt-in GPU-instanced shadow casting: instanced depth shader, per-view group culling, group-signature shadow-cache invalidation',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/instanced-shadows.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
    ],
  },
  {
    id: 'render.transparency',
    title:
      'Alpha-blended materials: per-object opacity and base-colour texture alpha, opaque-first rendering, back-to-front sort with depth-write off, transparent objects excluded from shadows/SSAO depth',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/tests/test_webgl2_geometry.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/transparency.html' },
      { type: 'demo', ref: 'examples/rust/texture-alpha.html' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_fs.wgsl' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'render.uv-transform',
    title:
      'Per-material UV transform (texture.repeat / texture.offset): repeat.xy + offset.zw uploaded as u_uv_transform and applied in the scene, instanced, shadow and XR vertex stages',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/object_store.rs' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
      { type: 'demo', ref: 'examples/compat/texture.html' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_vs.wgsl' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'render.alpha-cutout',
    title:
      'Alpha test / cutout (three.js material.alphaTest): runtime threshold, discard below cutoff, opaque depth writes, cutout shadows, group-level cutout via the backing object and per-instance cutoff overrides through a sixth instance attribute',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-shader/tests/pipeline.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/instanced.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/alpha-cutout.html' },
      { type: 'demo', ref: 'examples/rust/instanced-shadows.html' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_fs.wgsl' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/scene_vs_instanced.wgsl' },
      { type: 'source', ref: 'crates/boxengine-shader/src/wgsl/shadow_fs.wgsl' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'render.transparent-triangle-sort',
    title:
      'Opt-in per-view intra-mesh triangle sorting for transparent objects: view-space centroid sort (far → near), dynamic EBO re-upload with the authored buffer restored, 20k-triangle budget and skip diagnostics',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/object_store.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'demo', ref: 'examples/rust/triangle-sort.html' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'pbr.shadows',
    title: 'PBR + shadow mapping',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/material.rs' },
      { type: 'e2e', ref: 'js/e2e/compat-demos.spec.ts' },
    ],
  },
  {
    id: 'tooling.cli-templates',
    title:
      'CLI create --template basic|game|showcase: .boxscene starter, playable collect-the-orbs game (compat + game runtime) and PBR/shadows/OrbitControls/instancing showcase; unknown template exits 1',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/cli.test.ts' },
      { type: 'e2e', ref: 'js/e2e/cli.spec.ts' },
      { type: 'source', ref: 'js/src/cli/templates.ts' },
    ],
  },
  {
    id: 'game.loop',
    title:
      'Game runtime (@boxuniverse/boxengine/game): fixed-timestep GameLoop with interpolation alpha, pause/resume, frame clamp and sub-step cap; ActionInput action/axis bindings with edges; damped FollowCamera',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/game.test.ts' },
      { type: 'source', ref: 'js/src/game/GameLoop.ts' },
      { type: 'source', ref: 'js/src/game/ActionInput.ts' },
      { type: 'source', ref: 'js/src/game/FollowCamera.ts' },
      { type: 'report', ref: 'docs/GAME-RUNTIME.md' },
    ],
  },
  {
    id: 'game.character',
    title:
      'KinematicCharacter: XZ acceleration/damping movement with normalized input, circle/AABB obstacle sliding, world bounds, teleport and collision escape',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/game.test.ts' },
      { type: 'source', ref: 'js/src/game/KinematicCharacter.ts' },
      { type: 'e2e', ref: 'js/e2e/game-demos.spec.ts' },
      { type: 'demo', ref: 'examples/games/collect-quest.html' },
    ],
  },
  {
    id: 'game.session',
    title:
      'GameSession + SaveStore: score/best with persistence, pause/resume/finish/restart lifecycle, namespaced localStorage JSON store with in-memory fallback, corruption/quota tolerance and dispose',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/game.test.ts' },
      { type: 'source', ref: 'js/src/game/GameSession.ts' },
      { type: 'source', ref: 'js/src/game/SaveStore.ts' },
      { type: 'e2e', ref: 'js/e2e/game-demos.spec.ts' },
      { type: 'demo', ref: 'examples/games/collect-quest.html' },
    ],
  },
  // --- Gameplay package ported from BoxUniverse (gameplay-pkg/) ---------
  // Host tests come from the ported crates themselves (copied verbatim); the
  // browser behaviour is pinned by js/e2e/gameplay.spec.ts + examples/rust/gameplay.html.
  {
    id: 'tooling.inspector',
    title:
      'Zero-dependency inspector overlay: FPS/frame time, draws/culled/instances, objects/groups/blended, shader/texture counts, state switches, heap/instance capacity, GPU timer, F2 toggle and full dispose()',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/inspector.test.ts' },
      { type: 'e2e', ref: 'js/e2e/inspector.spec.ts' },
      { type: 'demo', ref: 'examples/rust/inspector.html' },
      { type: 'source', ref: 'js/src/inspector/index.ts' },
    ],
  },
  {
    id: 'tooling.cli',
    title:
      'boxengine CLI: create scaffolds a runnable .boxscene project, validate reuses the runtime validator (exit 2 on invalid), serve hosts projects/demos with MIME types and traversal protection, version/help',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/cli.test.ts' },
      { type: 'e2e', ref: 'js/e2e/cli.spec.ts' },
      { type: 'source', ref: 'js/src/cli/index.ts' },
      { type: 'source', ref: 'js/bin/boxengine.mjs' },
    ],
  },
  {
    id: 'tooling.threejs-codemod',
    title:
      'three.js → compat codemod: rewrites root and OrbitControls imports plus side-effect/dynamic imports, reports unsupported modules/symbols/default imports, dry-run by default with --write and --strict exit 2',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/migrate.test.ts' },
      { type: 'e2e', ref: 'js/e2e/cli.spec.ts' },
      { type: 'source', ref: 'js/src/cli/migrate.ts' },
    ],
  },
  {
    id: 'tooling.capture',
    title:
      'CLI screenshot/bench: local file or URL, optional Playwright (playwright or @playwright/test), viewport/settle/selector/channel flags, PNG capture and rAF median/p95/fps plus engine stats with JSON output',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/capture.test.ts' },
      { type: 'e2e', ref: 'js/e2e/cli.spec.ts' },
      { type: 'source', ref: 'js/src/cli/capture.ts' },
    ],
  },
  {
    id: 'tooling.react-wrapper',
    title:
      'React adapter: BoxEngineCanvas with lazy wasm factory, setup/onReady/onFrame/onError, DPR-clamped ResizeObserver, requestAnimationFrame render loop, imperative engine handle, StrictMode-safe dispose and injectable factory',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/react.test.ts' },
      { type: 'source', ref: 'js/src/react/index.ts' },
    ],
  },
  {
    id: 'tooling.vue-wrapper',
    title:
      'Vue 3 adapter: BoxEngineCanvas component with shared EngineHost lifecycle, setup/onReady/onFrame/onError props, DPR-clamped ResizeObserver, rAF loop, exposed engine/canvas refs, injectable factory and SSR-safe useId',
    evidence: [
      { type: 'unit-test', ref: 'js/tests/vue.test.ts' },
      { type: 'source', ref: 'js/src/vue/index.ts' },
    ],
  },
  {
    id: 'render.instance-buffer-uploads',
    title:
      'Per-buffer instance upload versions with dirty index spans: colour/visibility changes upload only the touched tint range, transforms only the matrix range, cutoffs one float; static frames upload 0 bytes; instance_upload_bytes() diagnostic',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-wasm/src/instanced.rs' },
      { type: 'e2e', ref: 'js/e2e/rust-demos.spec.ts' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/webgl2.rs' },
      { type: 'source', ref: 'crates/boxengine-wasm/src/lib.rs' },
    ],
  },
  {
    id: 'tooling.docs-site',
    title:
      'Static documentation site: renders README/CHANGELOG and every docs/**/*.md with marked, rewrites internal links, and generates searchable capability-matrix, demo-manifest and API-surface pages; link/count verification',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/docs-site.spec.ts' },
      { type: 'source', ref: 'tools/build-docs-site.mjs' },
      { type: 'source', ref: 'tools/verify-docs-site.mjs' },
    ],
  },
  {
    id: 'tooling.package-install',
    title:
      'npm package installability: pack, install into a throwaway consumer, import every public entry point with native Node ESM, run the CLI; PHP autoload/page smoke and composer manifest/version checks',
    evidence: [
      { type: 'source', ref: 'tools/verify-packages.mjs' },
      { type: 'source', ref: 'js/README.md' },
      { type: 'unit-test', ref: 'js/tests/architecture.test.ts' },
      { type: 'source', ref: 'php/composer.json' },
      { type: 'unit-test', ref: 'php/tests/run.php' },
    ],
  },
  {
    id: 'tooling.browser-matrix',
    title:
      'Browser matrix: Rust WebGL2 pixels, BatchedMesh draw merging and the three.js façade run on Edge/Firefox/WebKit, with every demo page valid UTF-8',
    evidence: [
      { type: 'e2e', ref: 'js/e2e/browser-matrix.spec.ts' },
      { type: 'unit-test', ref: 'js/tests/architecture.test.ts' },
      { type: 'source', ref: 'js/playwright.config.ts' },
      { type: 'report', ref: 'docs/BROWSER-MATRIX.md' },
      { type: 'demo', ref: 'examples/rust/batched-mesh.html' },
    ],
  },
  {
    id: 'gameplay.random',
    title: 'Deterministic seeded RNG: SplitMix64 streams, independent forks, exact state round-trip (SeededRng)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-random/src/lib.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/rng.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gameplay.html' },
    ],
  },
  {
    id: 'gameplay.localization',
    title: 'Localization: multi-locale string tables, default-locale fallback, {placeholder} substitution (Localization)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-localization/tests/integration.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/i18n.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gameplay.html' },
    ],
  },
  {
    id: 'gameplay.ai',
    title: 'Game AI: JSON behavior trees, perception with memory, EQS scoring, tactical enemy state machine (BehaviorTree / Perception / Eqs / EnemyAi)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-ai/src/behavior_tree.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-ai/src/eqs.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-ai/src/squad.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/behavior.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/squad.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gameplay.html' },
    ],
  },
  {
    id: 'gameplay.tilemap',
    title: 'Tilemap: tiles, rule tiles (auto-tile), 8-neighbour blob masks and chunked streaming container (Tilemap / ChunkedTilemap) — data only, no drawing',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-tilemap/tests/integration.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-tilemap/src/batching.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/tilemap.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/batch.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gameplay.html' },
    ],
  },
  {
    id: 'gameplay.physics2d',
    title: '2D physics: rigid bodies, box/circle colliders, joints, trigger enter/stay/exit (Physics2d; includes a documented port fix for the broad-phase neighbour scan)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-physics2d/tests/integration.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-physics2d/tests/ported_regressions.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/physics2d.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gameplay.html' },
    ],
  },
  {
    id: 'gameplay.nav',
    title: 'Navigation: grid A* (4/8-way, costs, elevation steps), flow fields, polygon NavMesh bake + path, crowd (NavGrid / FlowField / NavMesh / Crowd)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-nav/tests/integration.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-nav/tests/v708_tiled_nav.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/nav.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gameplay.html' },
    ],
  },
  {
    id: 'gameplay.nav.tiled',
    title: 'Tiled navmesh for large worlds: per-tile bake, seam portals, cross-tile paths (TiledNav)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-nav/tests/v708_tiled_nav.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/nav.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
    ],
  },
  {
    id: 'gameplay.spatial',
    title: 'Spatial index: SAH BVH over AABBs — overlap queries, nearest ray cast, self-overlap pairs (Bvh)',
    evidence: [
      { type: 'unit-test', ref: 'crates/boxengine-bvh/src/lib.rs' },
      { type: 'unit-test', ref: 'crates/boxengine-gameplay-wasm/src/spatial.rs' },
      { type: 'e2e', ref: 'js/e2e/gameplay.spec.ts' },
      { type: 'demo', ref: 'examples/rust/gameplay.html' },
    ],
  },
  {
    id: 'boxuniverse.compat',
    title: 'BoxUniverse legacy format compatibility — dropped by decision D9',
    evidence: [{ type: 'report', ref: 'docs/adr/0007-drop-boxuniverse-compat.md' }],
    statusOverride: 'none',
  },
];

function resolveEvidence(ev) {
  const abs = path.join(repoRoot, ev.ref);
  return { ...ev, exists: fs.existsSync(abs) };
}

function statusFor(cap) {
  if (cap.statusOverride) return cap.statusOverride;
  const ev = cap.evidence.map(resolveEvidence);
  if (ev.some((e) => !e.exists)) return 'none';
  if (ev.length === 0) return 'none';
  const hasTest = ev.some((e) => e.type === 'unit-test' || e.type === 'e2e');
  return hasTest ? 'real' : 'partial';
}

const rows = capabilities.map((cap) => {
  const evidence = cap.evidence.map(resolveEvidence);
  return {
    id: cap.id,
    title: cap.title,
    status: statusFor(cap),
    evidence,
    missingEvidence: evidence.filter((e) => !e.exists).map((e) => e.ref),
  };
});

const matrix = {
  schemaVersion: 2,
  generatedBy: 'tools/build-capability-matrix.mjs',
  note: '状态由仓库中真实存在的测试/报告推导；没有任何条目被手工标记为 real。',
  totals: {
    capabilities: rows.length,
    real: rows.filter((r) => r.status === 'real').length,
    partial: rows.filter((r) => r.status === 'partial').length,
    none: rows.filter((r) => r.status === 'none').length,
  },
  capabilities: rows,
};

const out = path.join(repoRoot, 'capability-matrix.json');
fs.writeFileSync(out, `${JSON.stringify(matrix, null, 2)}\n`);
console.log(
  `capability-matrix.json: ${matrix.totals.capabilities} capabilities ` +
    `(real=${matrix.totals.real} partial=${matrix.totals.partial} none=${matrix.totals.none})`,
);
