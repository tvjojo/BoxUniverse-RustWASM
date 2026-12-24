/**
 * `.boxscene` scene builder + HTML page generator (Node SDK, P2-D3).
 *
 * The builder produces `.boxscene` v1 documents that always pass the shared
 * validator (`js/src/format/boxscene.ts`), so a scene authored here can be
 * handed straight to the WASM runtime through `engine.boxscene_load(...)`.
 *
 * Nothing in this module touches the filesystem: asset *policy* (path / size /
 * timeout enforcement) lives in `../node/assets.ts`.
 */

import {
  validateBoxScene,
  type Issue,
  type Validation,
} from '../format/boxscene.js';

export type Vec3Tuple = [number, number, number];

export type MaterialKind = 'basic' | 'lambert' | 'phong' | 'standard';
export type LightKind = 'directional' | 'point' | 'spot';

export interface SceneMaterialOptions {
  kind?: MaterialKind;
  color?: string;
  opacity?: number;
  roughness?: number;
  metalness?: number;
  emissive?: string;
  /** Alpha-test / cutout threshold (0 = blended). */
  alphaTest?: number;
  /** Declared texture asset id; bound after `upload_texture(id, ...)`. */
  map?: string;
  /** Base-colour UV repeat (default `[1, 1]`). */
  uvRepeat?: [number, number];
  /** Base-colour UV offset (default `[0, 0]`). */
  uvOffset?: [number, number];
  /** Base-colour UV rotation in radians (default `0`). */
  uvRotation?: number;
  /** Pivot for `uvRotation` (default `[0, 0]`). */
  uvCenter?: [number, number];
}

export type BoxSceneMaterial = Required<
  Omit<
    SceneMaterialOptions,
    'alphaTest' | 'map' | 'uvRepeat' | 'uvOffset' | 'uvRotation' | 'uvCenter'
  >
> & {
  alphaTest?: number;
  map?: string;
  uvRepeat?: [number, number];
  uvOffset?: [number, number];
  uvRotation?: number;
  uvCenter?: [number, number];
};

export interface NodeOptions {
  position?: Vec3Tuple;
  rotation?: Vec3Tuple;
  scale?: Vec3Tuple;
  material?: SceneMaterialOptions;
  parent?: string;
  visible?: boolean;
  /** Per-object shadow casting; defaults to true in the engine. */
  castShadow?: boolean;
}

export interface SceneLightOptions {
  color?: string;
  intensity?: number;
  position?: Vec3Tuple;
  direction?: Vec3Tuple;
  range?: number;
  angle?: number;
  castShadow?: boolean;
}

export interface SceneCameraOptions {
  position: Vec3Tuple;
  target: Vec3Tuple;
  fov?: number;
  near?: number;
  far?: number;
}

export interface AssetOptions {
  id?: string;
  bytes?: number;
  sha256?: string;
}

export interface BoxSceneNode {
  id: string;
  type: 'Group' | 'Mesh';
  transform?: { position?: Vec3Tuple; rotation?: Vec3Tuple; scale?: Vec3Tuple };
  children?: string[];
  geometry?: { kind: string; params: number[] };
  material?: BoxSceneMaterial;
  visible?: boolean;
  castShadow?: boolean;
}

export interface BoxSceneLight {
  id: string;
  type: LightKind;
  color: string;
  intensity: number;
  position: Vec3Tuple;
  direction?: Vec3Tuple;
  range?: number;
  angle?: number;
  castShadow?: boolean;
}

export interface BoxSceneCamera {
  id: string;
  type: 'perspective';
  fov: number;
  near: number;
  far: number;
  position: Vec3Tuple;
  target: Vec3Tuple;
}

export interface BoxSceneData {
  version: string;
  meta?: { generator?: string; created?: string };
  engine?: { minVersion?: string };
  scene: {
    background?: string;
    environment?: string;
    nodes: BoxSceneNode[];
    lights: BoxSceneLight[];
    cameras: BoxSceneCamera[];
  };
  assets?: {
    baseUrl: string;
    files: Array<{ id: string; url: string; type: string; bytes?: number; sha256?: string }>;
  };
}

/** Thrown when a builder call or `build()` produces an invalid document. */
export class BoxSceneError extends Error {
  readonly issues: Issue[];

  constructor(message: string, issues: Issue[] = []) {
    super(message);
    this.name = 'BoxSceneError';
    this.issues = issues;
  }
}

interface PendingNode {
  node: BoxSceneNode;
  parent?: string;
}

const DEFAULT_GENERATOR = 'boxengine-node/1.0';

function materialDefaults(options: SceneMaterialOptions = {}): BoxSceneMaterial {
  const material: BoxSceneMaterial = {
    kind: options.kind ?? 'standard',
    color: options.color ?? '#ffffff',
    opacity: options.opacity ?? 1,
    roughness: options.roughness ?? 0.8,
    metalness: options.metalness ?? 0,
    emissive: options.emissive ?? '#000000',
  };
  if (options.alphaTest !== undefined) material.alphaTest = options.alphaTest;
  if (options.map !== undefined) material.map = options.map;
  if (options.uvRepeat !== undefined) material.uvRepeat = options.uvRepeat;
  if (options.uvOffset !== undefined) material.uvOffset = options.uvOffset;
  if (options.uvRotation !== undefined) material.uvRotation = options.uvRotation;
  if (options.uvCenter !== undefined) material.uvCenter = options.uvCenter;
  return material;
}

/**
 * Fluent builder for `.boxscene` v1 documents.
 *
 * ```ts
 * const scene = new SceneBuilder()
 *   .background('#0b1020')
 *   .addBox('ground', [24, 0.5, 16], { position: [0, -0.25, 0] })
 *   .addSphere('ball', 0.8, { position: [0, 1.6, 0], material: { color: '#3aa0ff' } })
 *   .addDirectionalLight('sun', { position: [5, 10, 6], intensity: 2.6, castShadow: true })
 *   .setCamera('main', { position: [9, 6, 13], target: [0, 1, 0], fov: 48 });
 * const html = renderPage(scene, { wasmPath: '../../pkg/boxengine_wasm.js' });
 * ```
 */
export class SceneBuilder {
  private readonly generator: string;
  private readonly created?: string;
  private backgroundColour?: string;
  private environmentUrl?: string;
  private readonly pending: PendingNode[] = [];
  private readonly lights: BoxSceneLight[] = [];
  private readonly cameras: BoxSceneCamera[] = [];
  private baseUrlValue?: string;
  private readonly files: NonNullable<BoxSceneData['assets']>['files'] = [];
  private minVersion?: string;

  constructor(options: { generator?: string; created?: string; minVersion?: string } = {}) {
    this.generator = options.generator ?? DEFAULT_GENERATOR;
    this.created = options.created;
    this.minVersion = options.minVersion;
  }

  background(hex: string): this {
    this.backgroundColour = hex;
    return this;
  }

  environment(url: string): this {
    this.environmentUrl = url;
    return this;
  }

  /** Root-relative or relative asset base, e.g. `/assets/` or `assets/`. */
  baseUrl(url: string): this {
    this.baseUrlValue = url;
    return this;
  }

  asset(url: string, type: string, options: AssetOptions = {}): this {
    const id = options.id ?? `asset_${this.files.length}`;
    this.files.push({
      id,
      url,
      type,
      ...(options.bytes !== undefined ? { bytes: options.bytes } : {}),
      ...(options.sha256 !== undefined ? { sha256: options.sha256 } : {}),
    });
    return this;
  }

  addGroup(id: string, options: NodeOptions = {}): this {
    return this.push({ id, type: 'Group' }, options);
  }

  addBox(id: string, params: [number, number, number], options: NodeOptions = {}): this {
    return this.push({ id, type: 'Mesh', geometry: { kind: 'box', params } }, options);
  }

  addSphere(id: string, radius: number, options: NodeOptions = {}): this {
    return this.push({ id, type: 'Mesh', geometry: { kind: 'sphere', params: [radius] } }, options);
  }

  addPlane(id: string, params: [number, number], options: NodeOptions = {}): this {
    return this.push({ id, type: 'Mesh', geometry: { kind: 'plane', params } }, options);
  }

  addCylinder(id: string, params: [number, number], options: NodeOptions = {}): this {
    return this.push({ id, type: 'Mesh', geometry: { kind: 'cylinder', params } }, options);
  }

  addCone(id: string, params: [number, number], options: NodeOptions = {}): this {
    return this.push({ id, type: 'Mesh', geometry: { kind: 'cone', params } }, options);
  }

  addCapsule(id: string, params: [number, number], options: NodeOptions = {}): this {
    return this.push({ id, type: 'Mesh', geometry: { kind: 'capsule', params } }, options);
  }

  addDirectionalLight(id: string, options: SceneLightOptions = {}): this {
    return this.pushLight('directional', id, options);
  }

  addPointLight(id: string, options: SceneLightOptions = {}): this {
    return this.pushLight('point', id, options);
  }

  addSpotLight(id: string, options: SceneLightOptions = {}): this {
    return this.pushLight('spot', id, options);
  }

  setCamera(id: string, options: SceneCameraOptions): this {
    this.cameras.push({
      id,
      type: 'perspective',
      fov: options.fov ?? 45,
      near: options.near ?? 0.1,
      far: options.far ?? 1000,
      position: options.position,
      target: options.target,
    });
    return this;
  }

  private push(node: BoxSceneNode, options: NodeOptions): this {
    const transform: BoxSceneNode['transform'] = {};
    if (options.position) transform.position = options.position;
    if (options.rotation) transform.rotation = options.rotation;
    if (options.scale) transform.scale = options.scale;
    if (Object.keys(transform).length > 0) node.transform = transform;
    if (options.material) node.material = materialDefaults(options.material);
    if (options.visible === false) node.visible = false;
    if (options.castShadow !== undefined) node.castShadow = options.castShadow;
    this.pending.push({ node, parent: options.parent });
    return this;
  }

  private pushLight(type: LightKind, id: string, options: SceneLightOptions): this {
    this.lights.push({
      id,
      type,
      color: options.color ?? '#ffffff',
      intensity: options.intensity ?? 1,
      position: options.position ?? [0, 0, 0],
      ...(options.direction ? { direction: options.direction } : {}),
      ...(options.range !== undefined ? { range: options.range } : {}),
      ...(options.angle !== undefined ? { angle: options.angle } : {}),
      ...(options.castShadow ? { castShadow: true } : {}),
    });
    return this;
  }

  /** Resolve parent/child links and return the raw `.boxscene` document. */
  build(): BoxSceneData {
    // Fresh copies every call: `build()` must stay idempotent so a builder can
    // be validated, serialised and rendered in any order.
    const nodes: BoxSceneNode[] = [];
    const index = new Map<string, BoxSceneNode>();
    for (const { node } of this.pending) {
      if (index.has(node.id)) {
        throw new BoxSceneError(`duplicate node id '${node.id}'`);
      }
      const copy: BoxSceneNode = { ...node };
      if (copy.transform) copy.transform = { ...copy.transform };
      if (copy.geometry) copy.geometry = { ...copy.geometry, params: [...copy.geometry.params] };
      if (copy.material) copy.material = { ...copy.material };
      index.set(copy.id, copy);
      nodes.push(copy);
    }

    for (const { node, parent } of this.pending) {
      if (!parent) continue;
      const parentNode = index.get(parent);
      if (!parentNode) {
        throw new BoxSceneError(
          `node '${node.id}' references unknown parent '${parent}'`,
        );
      }
      parentNode.children = [...(parentNode.children ?? []), node.id];
    }

    const scene: BoxSceneData['scene'] = { nodes, lights: this.lights, cameras: this.cameras };
    if (this.backgroundColour) scene.background = this.backgroundColour;
    if (this.environmentUrl) scene.environment = this.environmentUrl;

    const document: BoxSceneData = {
      version: '1.0',
      meta: {
        generator: this.generator,
        ...(this.created ? { created: this.created } : {}),
      },
      ...(this.minVersion ? { engine: { minVersion: this.minVersion } } : {}),
      scene,
      ...(this.baseUrlValue || this.files.length > 0
        ? { assets: { baseUrl: this.baseUrlValue ?? '', files: this.files } }
        : {}),
    };
    return document;
  }

  /** Validate the built document; throws [`BoxSceneError`] when invalid. */
  validate(): Validation {
    return validateBoxScene(this.build());
  }

  /** Validate and return the document, or throw with structured issues. */
  buildValidated(): BoxSceneData {
    const document = this.build();
    const report = validateBoxScene(document);
    if (!report.ok) {
      const summary = report.errors
        .slice(0, 5)
        .map((e) => `${e.path}: ${e.message}`)
        .join('; ');
      throw new BoxSceneError(`invalid .boxscene: ${summary}`, report.errors);
    }
    return document;
  }

  toJSON(pretty = true): string {
    const document = this.buildValidated();
    return pretty ? `${JSON.stringify(document, null, 2)}\n` : JSON.stringify(document);
  }
}

// ---------------------------------------------------------------------------
// Page generation
// ---------------------------------------------------------------------------

export interface PageOptions {
  /** DOM id of the canvas element. Must be `[A-Za-z0-9_-]+`. */
  canvasId?: string;
  title?: string;
  /** Module specifier for `boxengine_wasm.js`, relative to the page. */
  wasmPath?: string;
  /** Show the debug HUD (default true). */
  hud?: boolean;
  /** Extra module script appended after the engine bootstrap. */
  script?: string;
}

const DEFAULT_CANVAS_ID = 'boxscene-stage';
const DEFAULT_WASM_PATH = './boxengine_wasm.js';

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

/**
 * Inline a JSON value into an HTML `<script>` block safely: `<` becomes
 * `<`, so a scene string can never terminate the script tag.
 */
function inlineJson(value: unknown): string {
  return JSON.stringify(value).replace(/</g, '\\u003c');
}

function assertCanvasId(canvasId: string): string {
  if (!/^[A-Za-z0-9_-]+$/.test(canvasId)) {
    throw new BoxSceneError(
      `canvasId '${canvasId}' must match [A-Za-z0-9_-]+ (it is interpolated into HTML)`,
    );
  }
  return canvasId;
}

/**
 * Render a standalone HTML page that boots the WASM engine and loads the
 * scene through `engine.boxscene_load(...)`.
 *
 * The generated page is intentionally self-contained: the scene JSON is inlined
 * (HTML-escaped) and the only external dependency is the WASM module.
 */
export function renderPage(
  scene: SceneBuilder | BoxSceneData,
  options: PageOptions = {},
): string {
  const canvasId = assertCanvasId(options.canvasId ?? DEFAULT_CANVAS_ID);
  const title = escapeHtml(options.title ?? 'BoxEngine scene');
  const wasmPath = escapeHtml(options.wasmPath ?? DEFAULT_WASM_PATH);
  const document = scene instanceof SceneBuilder ? scene.buildValidated() : scene;
  const report = validateBoxScene(document);
  if (!report.ok) {
    throw new BoxSceneError('renderPage received an invalid .boxscene document', report.errors);
  }
  const hud = options.hud !== false;
  const extraScript = options.script ? `\n${options.script}\n` : '';

  return `<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<meta name="generator" content="boxengine-node/1.0" />
<title>${title}</title>
<link rel="icon" href="data:," />
<style>
  html, body { margin: 0; height: 100%; background: #05060a; overflow: hidden;
    font-family: system-ui, -apple-system, sans-serif; }
  #${canvasId} { display: block; width: 100vw; height: 100vh; }
  #hud { position: fixed; left: 12px; top: 12px; padding: 8px 10px; border-radius: 6px;
    background: rgba(0,0,0,.62); color: #9fb4d8; font: 12px/1.5 ui-monospace, monospace;
    white-space: pre; pointer-events: none; ${hud ? '' : 'display: none;'}}
  #error { position: fixed; inset: 0; display: none; place-items: center; text-align: center;
    background: rgba(5,6,10,.92); color: #ff8f8f; font: 14px/1.7 ui-monospace, monospace;
    padding: 24px; white-space: pre-wrap; }
</style>
</head>
<body>
<canvas id="${canvasId}"></canvas>
<div id="hud">initialising…</div>
<div id="error"></div>
<script type="module">
import init, { BoxEngineWasm } from ${JSON.stringify(wasmPath)};

const sceneData = ${inlineJson(document)};
const canvasId = ${JSON.stringify(canvasId)};

function fail(message) {
  const overlay = document.getElementById('error');
  overlay.style.display = 'grid';
  overlay.textContent = message;
  document.getElementById('hud').textContent = 'error';
  console.error('[boxscene]', message);
  window.__boxscene = { ok: false, errors: [{ code: 'bootstrap', path: '$', message }] };
}

window.boxengineReady = (async () => {
  await init();
  const engine = new BoxEngineWasm(canvasId);
  engine.initialize();
  engine.set_demo('scene');

  const report = JSON.parse(engine.boxscene_validate(JSON.stringify(sceneData)));
  if (!report.ok) {
    const summary = report.errors.map((e) => e.path + ': ' + e.message).join('\\n');
    fail('.boxscene failed validation:\\n' + summary);
    throw new Error('invalid .boxscene');
  }
  engine.boxscene_load(JSON.stringify(sceneData));

  window.__boxengine = engine;
  window.__boxscene = {
    ok: true,
    errors: report.errors,
    warnings: report.warnings,
    loadedWarnings: engine.boxscene_warnings(),
    objectCount: engine.object_count(),
    lightCount: sceneData.scene && sceneData.scene.lights ? sceneData.scene.lights.length : 0,
    cameraPosition: Array.from(engine.camera_position()),
    shadows: engine.shadows_enabled(),
  };

  const resize = () => {
    const canvas = document.getElementById(canvasId);
    if (canvas) engine.resize(canvas.clientWidth, canvas.clientHeight);
  };
  window.addEventListener('resize', resize);
  resize();
  return engine;
})();

let last = performance.now();
function frame(now) {
  const engine = window.__boxengine;
  if (engine) {
    const dt = Math.min((now - last) / 1000, 1 / 20);
    last = now;
    engine.render(now);
    const hud = document.getElementById('hud');
    if (hud) {
      const scene = engine.scene_stats();
      const box = window.__boxscene;
      hud.textContent =
        'source      .boxscene v1 (boxengine-node)\\n' +
        'objects     ' + box.objectCount + '  lights ' + engine.light_count() + '\\n' +
        'warnings    ' + (box.warnings.length + box.loadedWarnings.length) + '\\n' +
        'draw calls  ' + scene[0] + '   culled ' + scene[1] + '\\n' +
        'fps         ' + engine.fps().toFixed(1) + '\\n' +
        'dt          ' + (dt * 1000).toFixed(2) + 'ms';
    }
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);${extraScript}
</script>
</body>
</html>
`;
}