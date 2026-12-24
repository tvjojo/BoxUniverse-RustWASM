/**
 * Zero-dependency BoxEngine inspector overlay.
 *
 * The overlay only reads the diagnostics the Rust engine already exposes
 * (`fps`, draw/state counters, memory, GPU timer). It never calls WebGL and
 * never changes render state, so it can be mounted on any demo or game.
 *
 * ```ts
 * import { Inspector } from '@boxuniverse/boxengine/inspector';
 * const inspector = new Inspector(engine).mount(); // F2 toggles it
 * // later: inspector.dispose();
 * ```
 */

/** Numeric array returned by the WASM stats APIs. */
export type InspectorArray = ArrayLike<number>;

/**
 * The narrow slice of `BoxEngineWasm` the inspector reads.
 *
 * Every method is optional so the overlay also works with a partial mock or an
 * older wasm build; missing readings render as `–`/`n/a`.
 */
export interface InspectorEngine {
  renderer_name?(): string;
  fps?(): number;
  last_draw_ms?(): number;
  /** `[drawn, culled, instances]` */
  scene_stats?(): InspectorArray;
  /** `[programSwitches, meshSwitches, textureBinds, draws, triangleSorts, triangleSortSkips]` */
  state_stats?(): InspectorArray;
  /** `[heapBytes, objects, groups, instanceCapacity, lod, textures, meshes, sceneInstances]` */
  memory_stats?(): InspectorArray;
  object_count?(): number;
  instance_group_count?(): number;
  transparent_draws?(): number;
  shader_program_count?(): number;
  texture_count?(): number;
  gpu_timer_supported?(): boolean;
  gpu_frame_time_ms?(): number;
  quality_preset?(): string;
}

/** One immutable reading of the engine diagnostics. */
export interface InspectorSnapshot {
  renderer: string;
  fps: number;
  frameMs: number;
  drawCalls: number;
  culled: number;
  instances: number;
  objects: number;
  groups: number;
  transparent: number;
  programs: number;
  textures: number;
  programSwitches: number;
  meshSwitches: number;
  textureBinds: number;
  triangleSorts: number;
  triangleSortSkips: number;
  heapBytes: number;
  instanceCapacity: number;
  lodLevels: number;
  uploadedMeshes: number;
  gpuSupported: boolean;
  gpuMs: number;
  quality: string;
}

/** Read a number or return a fallback without letting a throwing API escape. */
function numberFrom(
  read: (() => number) | undefined,
  engine: InspectorEngine,
  fallback = 0,
): number {
  if (!read) return fallback;
  try {
    const value = read.call(engine);
    return Number.isFinite(value) ? value : fallback;
  } catch {
    return fallback;
  }
}

function arrayFrom(
  read: (() => InspectorArray) | undefined,
  engine: InspectorEngine,
): InspectorArray {
  if (!read) return [];
  try {
    return read.call(engine) ?? [];
  } catch {
    return [];
  }
}

function at(values: InspectorArray, index: number, fallback = 0): number {
  const value = values[index];
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
}

function stringFrom(
  read: (() => string) | undefined,
  engine: InspectorEngine,
  fallback: string,
): string {
  if (!read) return fallback;
  try {
    const value = read.call(engine);
    return typeof value === 'string' && value.length > 0 ? value : fallback;
  } catch {
    return fallback;
  }
}

/** Collect every diagnostic the engine currently exposes. */
export function collectInspector(engine: InspectorEngine): InspectorSnapshot {
  const scene = arrayFrom(engine.scene_stats, engine);
  const state = arrayFrom(engine.state_stats, engine);
  const memory = arrayFrom(engine.memory_stats, engine);
  const gpuSupported = (() => {
    try {
      return engine.gpu_timer_supported?.call(engine) === true;
    } catch {
      return false;
    }
  })();
  const gpuMs = gpuSupported ? numberFrom(engine.gpu_frame_time_ms, engine, -1) : -1;
  return {
    renderer: stringFrom(engine.renderer_name, engine, 'unknown'),
    fps: numberFrom(engine.fps, engine),
    frameMs: numberFrom(engine.last_draw_ms, engine),
    drawCalls: at(scene, 0),
    culled: at(scene, 1),
    instances: at(scene, 2),
    objects: numberFrom(engine.object_count, engine) || at(memory, 1),
    groups: numberFrom(engine.instance_group_count, engine) || at(memory, 2),
    transparent: numberFrom(engine.transparent_draws, engine),
    programs: numberFrom(engine.shader_program_count, engine),
    textures: numberFrom(engine.texture_count, engine) || at(memory, 5),
    programSwitches: at(state, 0),
    meshSwitches: at(state, 1),
    textureBinds: at(state, 2),
    triangleSorts: at(state, 4),
    triangleSortSkips: at(state, 5),
    heapBytes: at(memory, 0),
    instanceCapacity: at(memory, 3),
    lodLevels: at(memory, 4),
    uploadedMeshes: at(memory, 6),
    gpuSupported,
    gpuMs,
    quality: stringFrom(engine.quality_preset, engine, 'default'),
  };
}

/** Format bytes as a compact MB reading (1024-based, one decimal). */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 MB';
  const mb = bytes / (1024 * 1024);
  return mb >= 10 ? `${mb.toFixed(0)} MB` : `${mb.toFixed(1)} MB`;
}

/** Render a snapshot as the overlay's plain-text lines. */
export function formatInspectorLines(snapshot: InspectorSnapshot): string[] {
  const gpu = snapshot.gpuSupported && snapshot.gpuMs >= 0
    ? `${snapshot.gpuMs.toFixed(2)} ms`
    : 'n/a';
  return [
    `renderer  ${snapshot.renderer}`,
    `fps       ${snapshot.fps.toFixed(1)}   frame ${snapshot.frameMs.toFixed(2)} ms`,
    `draws     ${snapshot.drawCalls}   culled ${snapshot.culled}   inst ${snapshot.instances}`,
    `scene     ${snapshot.objects} obj   ${snapshot.groups} groups   ${snapshot.transparent} blended`,
    `shaders   ${snapshot.programs} prog   ${snapshot.textures} tex   ${snapshot.quality}`,
    `state     prog ${snapshot.programSwitches}  vao ${snapshot.meshSwitches}  tex ${snapshot.textureBinds}  sort ${snapshot.triangleSorts}/${snapshot.triangleSortSkips}`,
    `memory    ${formatBytes(snapshot.heapBytes)} heap   cap ${snapshot.instanceCapacity}   lod ${snapshot.lodLevels}   mesh ${snapshot.uploadedMeshes}`,
    `gpu       ${gpu}`,
  ];
}

export interface InspectorOptions {
  /** Element that receives the overlay; defaults to `document.body`. */
  container?: HTMLElement;
  /** Start visible (default `true`). */
  visible?: boolean;
  /** KeyboardEvent key that toggles the overlay; `null` disables it. */
  hotkey?: string | null;
  /** Refresh interval in milliseconds (default `250`). */
  intervalMs?: number;
  /** Header label (default `BoxEngine`). */
  title?: string;
}

const STYLE = [
  'position:fixed',
  'top:12px',
  'right:12px',
  'z-index:2147483000',
  'min-width:300px',
  'padding:8px 10px',
  'border:1px solid rgba(125,160,225,.35)',
  'border-radius:8px',
  'background:rgba(6,10,20,.86)',
  'box-shadow:0 8px 28px rgba(0,0,0,.45)',
  'color:#cfe0ff',
  'font:11px/1.55 ui-monospace,SFMono-Regular,Consolas,monospace',
  'white-space:pre',
  'pointer-events:auto',
  'user-select:none',
].join(';');

/**
 * Floating diagnostics panel driven by `requestAnimationFrame`-independent
 * polling, so it keeps readable numbers even when the demo throttles frames.
 */
export class Inspector {
  readonly engine: InspectorEngine;
  readonly element: HTMLElement | null;
  private readonly options: Required<Omit<InspectorOptions, 'container'>> & {
    container?: HTMLElement;
  };
  private readonly pre: HTMLElement | null;
  private timer: ReturnType<typeof setInterval> | null = null;
  private visible = true;
  private disposed = false;
  private mounted = false;
  private latest: InspectorSnapshot;
  private readonly onKeyDown = (event: KeyboardEvent): void => {
    const hotkey = this.options.hotkey;
    if (!hotkey || event.key !== hotkey) return;
    event.preventDefault();
    this.toggle();
  };

  constructor(engine: InspectorEngine, options: InspectorOptions = {}) {
    this.engine = engine;
    this.options = {
      visible: options.visible ?? true,
      hotkey: options.hotkey === undefined ? 'F2' : options.hotkey,
      intervalMs: Math.max(50, options.intervalMs ?? 250),
      title: options.title ?? 'BoxEngine',
      container: options.container,
    };
    this.visible = this.options.visible;
    this.latest = collectInspector(engine);

    if (typeof document === 'undefined') {
      this.element = null;
      this.pre = null;
      return;
    }

    const root = document.createElement('div');
    root.dataset.boxengineInspector = '1';
    root.setAttribute('role', 'status');
    root.setAttribute('aria-live', 'off');
    root.style.cssText = STYLE;

    const header = document.createElement('div');
    header.style.cssText =
      'display:flex;justify-content:space-between;align-items:center;gap:12px;margin-bottom:4px;color:#8fb4ff;font-weight:600';
    const label = document.createElement('span');
    label.textContent = this.options.title;
    const close = document.createElement('button');
    close.type = 'button';
    close.textContent = '×';
    close.title = 'Hide inspector (F2)';
    close.setAttribute('aria-label', 'Hide inspector');
    close.style.cssText =
      'all:unset;cursor:pointer;padding:0 2px;color:#8fb4ff;font:14px/1 ui-monospace,monospace';
    close.addEventListener('click', () => this.setVisible(false));
    header.append(label, close);

    const pre = document.createElement('pre');
    pre.style.cssText = 'margin:0;font:inherit;color:inherit';
    root.append(header, pre);

    root.hidden = !this.visible;
    this.element = root;
    this.pre = pre;
  }

  /** Attach to the configured container and start polling. */
  mount(): this {
    if (this.disposed || !this.element || this.mounted) return this;
    const container = this.options.container ?? document.body;
    container.appendChild(this.element);
    if (typeof window !== 'undefined' && this.options.hotkey) {
      window.addEventListener('keydown', this.onKeyDown);
    }
    this.mounted = true;
    this.update();
    if (this.visible) this.start();
    return this;
  }

  /** Latest reading (recomputed on demand, even when hidden). */
  snapshot(): InspectorSnapshot {
    this.latest = collectInspector(this.engine);
    return this.latest;
  }

  /** Read the engine and repaint the panel. */
  update(): void {
    if (this.disposed) return;
    this.latest = collectInspector(this.engine);
    if (this.pre) this.pre.textContent = formatInspectorLines(this.latest).join('\n');
  }

  setVisible(visible: boolean): this {
    if (this.disposed) return this;
    this.visible = visible;
    if (this.element) this.element.hidden = !visible;
    if (visible) {
      this.update();
      this.start();
    } else {
      this.stop();
    }
    return this;
  }

  toggle(): this {
    return this.setVisible(!this.visible);
  }

  get isVisible(): boolean {
    return this.visible;
  }

  /** Stop polling, remove the hotkey and detach the element. */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.mounted = false;
    this.stop();
    if (typeof window !== 'undefined') {
      window.removeEventListener('keydown', this.onKeyDown);
    }
    this.element?.remove();
  }

  private start(): void {
    if (this.timer !== null || this.disposed || !this.mounted) return;
    this.timer = setInterval(() => this.update(), this.options.intervalMs);
  }

  private stop(): void {
    if (this.timer === null) return;
    clearInterval(this.timer);
    this.timer = null;
  }
}
