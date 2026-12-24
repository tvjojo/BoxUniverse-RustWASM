/**
 * three.js-style `WebGLRenderer` facade (P1-E3).
 *
 * This is the only object in the compat layer that owns a frame loop. It never
 * touches WebGL itself: `render()` syncs the JS scene graph through
 * `CompatBridge` and forwards the draw to `BoxEngineWasm`, whose Rust WebGL2
 * backend owns the context. The `arch.no-js-gl` test enforces that.
 *
 * The engine is injected (or built by a registered factory) instead of being
 * imported here, so `src/` stays independent of the generated `pkg/` output
 * and the same facade can run against a fake engine in unit tests.
 */

import { CompatBridge, type BoxEngine } from './bridge.js';
import { Camera } from './cameras.js';
import { toLinearRGB, type ColorRepresentation } from './color.js';
import { LOD } from './LOD.js';
import { Mesh, Object3D, Scene } from './Object3D.js';
import { setRaycastEngine } from './Raycaster.js';

/** The `BoxEngineWasm` surface the renderer needs on top of `BoxEngine`. */
export interface RendererEngine extends BoxEngine {
  initialize(): void;
  render(timestamp: number): void;
  resize(width: number, height: number): void;
  set_demo(demo: string): void;
  dispose(): void;
  set_clear_color(r: number, g: number, b: number, a: number): void;
  set_tone_mapping?(name: string): boolean;
  set_output_color_space?(name: string): boolean;
  set_exposure?(exposure: number): void;
  set_shadows_enabled?(enabled: boolean): boolean;

  // Post-processing chain (optional; setters return the actual clamped state).
  set_ssao_enabled?(enabled: boolean): boolean;
  ssao_enabled?(): boolean;
  set_ssao_strength?(strength: number): number;
  ssao_strength?(): number;
  set_ssao_radius?(radius: number): number;
  ssao_radius?(): number;
  set_ao_mode?(name: string): boolean;
  ao_mode?(): string;
  set_color_grading?(
    temperature: number,
    tint: number,
    contrast: number,
    saturation: number,
    brightness: number,
  ): ArrayLike<number>;
  set_color_grading_enabled?(enabled: boolean): boolean;
  color_grading_enabled?(): boolean;
  color_grading_info?(): ArrayLike<number>;
  set_color_grading_preset?(name: string): boolean;
  color_grading_presets?(): ArrayLike<string>;
  set_lut_rgba8?(size: number, rgba: Uint8Array): boolean;
  set_lut_cube?(text: string): boolean;
  set_lut_preset?(name: string): boolean;
  clear_lut?(): void;
  set_lut_intensity?(intensity: number): number;
  lut_intensity?(): number;
  lut_active?(): boolean;
  lut_error?(): string;
  lut_presets?(): ArrayLike<string>;
  set_chromatic_aberration?(amount: number): number;
  chromatic_aberration?(): number;
  set_film_grain?(intensity: number): number;
  film_grain?(): number;
  set_bloom_enabled?(enabled: boolean): boolean;
  bloom_enabled?(): boolean;
  bloom_hdr_enabled?(): boolean;
  set_bloom_hdr_enabled?(enabled: boolean): boolean;
  set_bloom_intensity?(intensity: number): number;
  bloom_intensity?(): number;
  set_bloom_threshold?(threshold: number): number;
  bloom_threshold?(): number;
  set_dof_enabled?(enabled: boolean): boolean;
  dof_enabled?(): boolean;
  set_dof_focus?(focus: number): number;
  dof_focus?(): number;
  set_dof_range?(range: number): number;
  dof_range?(): number;
  set_dof_max_blur?(pixels: number): number;
  dof_max_blur?(): number;
  set_outline_enabled?(enabled: boolean): boolean;
  outline_enabled?(): boolean;
  set_outline_strength?(strength: number): number;
  outline_strength?(): number;
  set_outline_threshold?(threshold: number): number;
  outline_threshold?(): number;
  set_vignette_enabled?(enabled: boolean): boolean;
  vignette_enabled?(): boolean;
  set_vignette_strength?(strength: number): number;
  vignette_strength?(): number;
  set_fxaa_enabled?(enabled: boolean): boolean;
  fxaa_enabled?(): boolean;
  hdr_enabled?(): boolean;
  set_hdr_enabled?(enabled: boolean): boolean;

  // Environment / IBL (optional; the real engine implements all of them).
  set_environment_preset?(name: string, width: number, height: number): boolean;
  load_environment_image?(bytes: Uint8Array, filename: string): boolean;
  clear_environment?(): void;
  environment_supported?(): boolean;
  environment_active?(): boolean;
  environment_enabled?(): boolean;
  set_environment_enabled?(enabled: boolean): boolean;
  environment_intensity?(): number;
  set_environment_intensity?(intensity: number): number;
  environment_background?(): boolean;
  set_environment_background?(enabled: boolean): boolean;
  environment_info?(): ArrayLike<number>;
  environment_error?(): string;

  /** `[drawn, culled]` for the last frame, when the engine reports it. */
  scene_stats?(): ArrayLike<number>;
}

export interface BloomSettings {
  enabled: boolean;
  intensity: number;
  threshold: number;
  hdr: boolean;
}

export interface SsaoSettings {
  enabled: boolean;
  strength: number;
  radius: number;
  /** `'ssao'` (hemisphere sampling) or `'hdao'` (horizon depth AO). */
  mode: 'ssao' | 'hdao';
}

export interface ColorGradingSettings {
  enabled: boolean;
  temperature: number;
  tint: number;
  contrast: number;
  saturation: number;
  brightness: number;
  /** Apply a built-in preset (dawn/noon/dusk/night/dungeon/flashback). */
  preset(name: string): boolean;
}

export interface LutSettings {
  readonly active: boolean;
  intensity: number;
  readonly error: string;
  readonly presets: string[];
  /** Apply a built-in procedural LUT preset. */
  preset(name: string): boolean;
  /** Parse Adobe `.cube` text and upload as a 3D LUT. */
  loadCube(text: string): boolean;
  /** Upload RGBA8 3D LUT data (size 2..=64, red fastest). */
  loadRgba8(size: number, rgba: Uint8Array): boolean;
  clear(): void;
}

export interface DofSettings {
  enabled: boolean;
  focus: number;
  range: number;
  maxBlur: number;
}

export interface OutlineSettings {
  enabled: boolean;
  strength: number;
  threshold: number;
}

export interface VignetteSettings {
  enabled: boolean;
  strength: number;
}

export interface FxaaSettings {
  enabled: boolean;
}

/** BoxEngine extension on `WebGLRenderer`: native Rust post-processing toggles. */
export interface PostProcessingFacade {
  /** RGBA16F linear HDR scene target (needs `EXT_color_buffer_float`). */
  hdr: boolean;
  bloom: BloomSettings;
  ssao: SsaoSettings;
  dof: DofSettings;
  outline: OutlineSettings;
  vignette: VignetteSettings;
  fxaa: FxaaSettings;
  /** Color grading (temperature/tint/contrast/saturation/brightness). */
  colorGrading: ColorGradingSettings;
  /** 3D LUT filter (.cube / built-in presets / RGBA8 upload). */
  lut: LutSettings;
  /** RGB channel offset in 0..0.01 (0 = off). */
  chromaticAberration: number;
  /** Film grain strength in 0..1 (0 = off). */
  filmGrain: number;
}

/** BoxEngine extension on `WebGLRenderer`: environment / IBL controls. */
export interface EnvironmentFacade {
  readonly supported: boolean;
  readonly active: boolean;
  enabled: boolean;
  intensity: number;
  background: boolean;
  /** Bake a procedural HDR preset (`studio`, `sunset`, `night`). */
  loadPreset(name: string, width?: number, height?: number): boolean;
  /** Load Radiance `.hdr` / OpenEXR `.exr` bytes into the environment. */
  loadImage(bytes: Uint8Array | ArrayBuffer, filename: string): boolean;
  clear(): void;
  /** Engine diagnostic tuple (`environment_info()`). */
  readonly info: number[];
  /** Last environment failure message (empty on success). */
  readonly error: string;
}

interface PostState {
  hdr: boolean;
  bloom: { enabled: boolean; intensity: number; threshold: number; hdr: boolean };
  ssao: { enabled: boolean; strength: number; radius: number; mode: 'ssao' | 'hdao' };
  dof: { enabled: boolean; focus: number; range: number; maxBlur: number };
  outline: { enabled: boolean; strength: number; threshold: number };
  vignette: { enabled: boolean; strength: number };
  fxaa: { enabled: boolean };
  grading: {
    enabled: boolean;
    temperature: number;
    tint: number;
    contrast: number;
    saturation: number;
    brightness: number;
  };
  lut: { active: boolean; intensity: number; error: string };
  chromaticAberration: number;
  filmGrain: number;
}

interface EnvironmentState {
  enabled: boolean;
  intensity: number;
  background: boolean;
  error: string;
}

/** Builds an engine bound to `canvas` (typically `new BoxEngineWasm(id)`). */
export type EngineFactory = (canvas: HTMLCanvasElement) => RendererEngine;

let engineFactory: EngineFactory | null = null;

/**
 * Register how `WebGLRenderer` should construct its engine.
 *
 * Call once after `await init()`:
 * `setEngineFactory((canvas) => new BoxEngineWasm(canvas.id))`.
 */
export function setEngineFactory(factory: EngineFactory | null): void {
  engineFactory = factory;
}

/** three.js tone mapping constants (the numeric values three.js uses). */
export const NoToneMapping = 0;
export const LinearToneMapping = 1;
export const ReinhardToneMapping = 2;
export const CineonToneMapping = 3;
export const ACESFilmicToneMapping = 4;

export type { ColorRepresentation };

export interface WebGLRendererParameters {
  /** Canvas element or CSS selector; one is created when omitted. */
  canvas?: HTMLCanvasElement | string;
  /** Pre-built engine; when omitted the registered factory is used. */
  engine?: RendererEngine;
  /** Accepted for API compatibility (the Rust target owns its MSAA setting). */
  antialias?: boolean;
  alpha?: boolean;
  powerPreference?: 'default' | 'high-performance' | 'low-power';
}

interface ShadowMapFacade {
  enabled: boolean;
}

let nextCanvasId = 1;

/**
 * Drop-in `THREE.WebGLRenderer` for the subset BoxUniverse supports.
 *
 * ```ts
 * const renderer = new WebGLRenderer({ antialias: true });
 * renderer.setSize(innerWidth, innerHeight);
 * renderer.setAnimationLoop(() => renderer.render(scene, camera));
 * ```
 */
export class WebGLRenderer {
  readonly domElement: HTMLCanvasElement;
  readonly info = {
    render: { calls: 0, frame: 0 },
    memory: { geometries: 0, textures: 0 },
  };
  /** `renderer.shadowMap.enabled = true` maps onto the Rust shadow pass. */
  readonly shadowMap: ShadowMapFacade;
  /** Native Rust post-processing chain (Bloom/SSAO/DOF/Outline/Vignette/FXAA/HDR). */
  readonly postProcessing: PostProcessingFacade;
  /** Native Rust environment / IBL facade (presets, HDR files, intensity, sky). */
  readonly environment: EnvironmentFacade;

  private readonly engine: RendererEngine;
  private readonly bridge: CompatBridge;

  private pixelRatio = 1;
  private width = 0;
  private height = 0;

  private animationCallback: ((time: number, frame?: number) => void) | null = null;
  private rafId: number | null = null;
  private loopToken = 0;

  private disposed = false;
  private shadowsEnabled = false;
  private toneMappingValue = NoToneMapping;
  private outputColorSpaceValue: 'srgb' | 'srgb-linear' = 'srgb';
  private exposureValue = 1;
  private backgroundPushed: string | null = null;
  private lastClearColor: ColorRepresentation = [0.043, 0.055, 0.086];
  private lastClearAlpha = 1;
  private postState: PostState;
  private environmentState: EnvironmentState;

  constructor(parameters: WebGLRendererParameters = {}) {
    const canvas = resolveCanvas(parameters.canvas);
    if (!canvas.id) canvas.id = `boxengine-canvas-${nextCanvasId++}`;
    this.domElement = canvas;

    const engine = parameters.engine ?? engineFactory?.(canvas);
    if (!engine) {
      throw new Error(
        'WebGLRenderer: no engine available. Pass { engine } or call setEngineFactory() after init().',
      );
    }
    this.engine = engine;
    engine.initialize();
    // Compat renders always draw the scene graph, never a canned demo.
    engine.set_demo('scene');
    // three.js defaults to `SRGBColorSpace`; make the engine match instead of
    // inheriting its linear default.
    engine.set_output_color_space?.('srgb');
    this.bridge = new CompatBridge(engine);
    // `new Raycaster()` with no arguments picks up this engine (P1-E4).
    setRaycastEngine(engine);

    const renderer = this;
    this.shadowMap = {
      get enabled(): boolean {
        return renderer.shadowsEnabled;
      },
      set enabled(value: boolean) {
        renderer.setShadowsEnabled(value);
      },
    };

    this.postState = {
      hdr: engine.hdr_enabled?.() ?? true,
      bloom: {
        enabled: engine.bloom_enabled?.() ?? false,
        intensity: engine.bloom_intensity?.() ?? 1,
        threshold: engine.bloom_threshold?.() ?? 1,
        hdr: engine.bloom_hdr_enabled?.() ?? true,
      },
      ssao: {
        enabled: engine.ssao_enabled?.() ?? false,
        strength: engine.ssao_strength?.() ?? 1,
        radius: engine.ssao_radius?.() ?? 0.5,
        mode: engine.ao_mode?.() === 'hdao' ? 'hdao' : 'ssao',
      },
      dof: {
        enabled: engine.dof_enabled?.() ?? false,
        focus: engine.dof_focus?.() ?? 10,
        range: engine.dof_range?.() ?? 5,
        maxBlur: engine.dof_max_blur?.() ?? 8,
      },
      outline: {
        enabled: engine.outline_enabled?.() ?? false,
        strength: engine.outline_strength?.() ?? 0.5,
        threshold: engine.outline_threshold?.() ?? 0.05,
      },
      vignette: {
        enabled: engine.vignette_enabled?.() ?? false,
        strength: engine.vignette_strength?.() ?? 0.5,
      },
      fxaa: { enabled: engine.fxaa_enabled?.() ?? false },
      grading: (() => {
        const info = engine.color_grading_info?.() ?? [0, 0, 1, 1, 0];
        return {
          enabled: engine.color_grading_enabled?.() ?? false,
          temperature: info[0] ?? 0,
          tint: info[1] ?? 0,
          contrast: info[2] ?? 1,
          saturation: info[3] ?? 1,
          brightness: info[4] ?? 0,
        };
      })(),
      lut: {
        active: engine.lut_active?.() ?? false,
        intensity: engine.lut_intensity?.() ?? 0,
        error: engine.lut_error?.() ?? '',
      },
      chromaticAberration: engine.chromatic_aberration?.() ?? 0,
      filmGrain: engine.film_grain?.() ?? 0,
    };
    this.environmentState = {
      enabled: engine.environment_enabled?.() ?? false,
      intensity: engine.environment_intensity?.() ?? 1,
      background: engine.environment_background?.() ?? false,
      error: '',
    };

    this.postProcessing = {
      get hdr(): boolean {
        return renderer.postState.hdr;
      },
      set hdr(value: boolean) {
        const actual = engine.set_hdr_enabled?.(Boolean(value));
        renderer.postState.hdr = typeof actual === 'boolean' ? actual : Boolean(value);
      },
      bloom: {
        get enabled(): boolean {
          return renderer.postState.bloom.enabled;
        },
        set enabled(value: boolean) {
          const actual = engine.set_bloom_enabled?.(Boolean(value));
          renderer.postState.bloom.enabled =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
        get intensity(): number {
          return renderer.postState.bloom.intensity;
        },
        set intensity(value: number) {
          const actual = engine.set_bloom_intensity?.(value);
          renderer.postState.bloom.intensity =
            typeof actual === 'number' ? actual : value;
        },
        get threshold(): number {
          return renderer.postState.bloom.threshold;
        },
        set threshold(value: number) {
          const actual = engine.set_bloom_threshold?.(value);
          renderer.postState.bloom.threshold =
            typeof actual === 'number' ? actual : value;
        },
        get hdr(): boolean {
          return renderer.postState.bloom.hdr;
        },
        set hdr(value: boolean) {
          const actual = engine.set_bloom_hdr_enabled?.(Boolean(value));
          renderer.postState.bloom.hdr =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
      },
      ssao: {
        get enabled(): boolean {
          return renderer.postState.ssao.enabled;
        },
        set enabled(value: boolean) {
          const actual = engine.set_ssao_enabled?.(Boolean(value));
          renderer.postState.ssao.enabled =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
        get strength(): number {
          return renderer.postState.ssao.strength;
        },
        set strength(value: number) {
          const actual = engine.set_ssao_strength?.(value);
          renderer.postState.ssao.strength =
            typeof actual === 'number' ? actual : value;
        },
        get radius(): number {
          return renderer.postState.ssao.radius;
        },
        set radius(value: number) {
          const actual = engine.set_ssao_radius?.(value);
          renderer.postState.ssao.radius =
            typeof actual === 'number' ? actual : value;
        },
        get mode(): 'ssao' | 'hdao' {
          return renderer.postState.ssao.mode;
        },
        set mode(value: 'ssao' | 'hdao') {
          const mode = value === 'hdao' ? 'hdao' : 'ssao';
          const actual = engine.set_ao_mode?.(mode);
          renderer.postState.ssao.mode = mode;
          if (typeof actual === 'boolean') {
            renderer.postState.ssao.enabled = actual;
          } else if (engine.ao_mode) {
            renderer.postState.ssao.enabled = engine.ao_mode() !== 'off';
          }
        },
      },
      dof: {
        get enabled(): boolean {
          return renderer.postState.dof.enabled;
        },
        set enabled(value: boolean) {
          const actual = engine.set_dof_enabled?.(Boolean(value));
          renderer.postState.dof.enabled =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
        get focus(): number {
          return renderer.postState.dof.focus;
        },
        set focus(value: number) {
          const actual = engine.set_dof_focus?.(value);
          renderer.postState.dof.focus = typeof actual === 'number' ? actual : value;
        },
        get range(): number {
          return renderer.postState.dof.range;
        },
        set range(value: number) {
          const actual = engine.set_dof_range?.(value);
          renderer.postState.dof.range = typeof actual === 'number' ? actual : value;
        },
        get maxBlur(): number {
          return renderer.postState.dof.maxBlur;
        },
        set maxBlur(value: number) {
          const actual = engine.set_dof_max_blur?.(value);
          renderer.postState.dof.maxBlur =
            typeof actual === 'number' ? actual : value;
        },
      },
      outline: {
        get enabled(): boolean {
          return renderer.postState.outline.enabled;
        },
        set enabled(value: boolean) {
          const actual = engine.set_outline_enabled?.(Boolean(value));
          renderer.postState.outline.enabled =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
        get strength(): number {
          return renderer.postState.outline.strength;
        },
        set strength(value: number) {
          const actual = engine.set_outline_strength?.(value);
          renderer.postState.outline.strength =
            typeof actual === 'number' ? actual : value;
        },
        get threshold(): number {
          return renderer.postState.outline.threshold;
        },
        set threshold(value: number) {
          const actual = engine.set_outline_threshold?.(value);
          renderer.postState.outline.threshold =
            typeof actual === 'number' ? actual : value;
        },
      },
      vignette: {
        get enabled(): boolean {
          return renderer.postState.vignette.enabled;
        },
        set enabled(value: boolean) {
          const actual = engine.set_vignette_enabled?.(Boolean(value));
          renderer.postState.vignette.enabled =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
        get strength(): number {
          return renderer.postState.vignette.strength;
        },
        set strength(value: number) {
          const actual = engine.set_vignette_strength?.(value);
          renderer.postState.vignette.strength =
            typeof actual === 'number' ? actual : value;
        },
      },
      fxaa: {
        get enabled(): boolean {
          return renderer.postState.fxaa.enabled;
        },
        set enabled(value: boolean) {
          const actual = engine.set_fxaa_enabled?.(Boolean(value));
          renderer.postState.fxaa.enabled =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
      },
      colorGrading: {
        get enabled(): boolean {
          return renderer.postState.grading.enabled;
        },
        set enabled(value: boolean) {
          const actual = engine.set_color_grading_enabled?.(Boolean(value));
          renderer.postState.grading.enabled =
            typeof actual === 'boolean' ? actual : Boolean(value);
        },
        get temperature(): number {
          return renderer.postState.grading.temperature;
        },
        set temperature(value: number) {
          renderer.setColorGrading({ temperature: value });
        },
        get tint(): number {
          return renderer.postState.grading.tint;
        },
        set tint(value: number) {
          renderer.setColorGrading({ tint: value });
        },
        get contrast(): number {
          return renderer.postState.grading.contrast;
        },
        set contrast(value: number) {
          renderer.setColorGrading({ contrast: value });
        },
        get saturation(): number {
          return renderer.postState.grading.saturation;
        },
        set saturation(value: number) {
          renderer.setColorGrading({ saturation: value });
        },
        get brightness(): number {
          return renderer.postState.grading.brightness;
        },
        set brightness(value: number) {
          renderer.setColorGrading({ brightness: value });
        },
        preset(name: string): boolean {
          const ok = engine.set_color_grading_preset?.(name) ?? false;
          if (ok) {
            renderer.refreshColorGrading();
          }
          return ok;
        },
      },
      lut: {
        get active(): boolean {
          return renderer.postState.lut.active;
        },
        get intensity(): number {
          return renderer.postState.lut.intensity;
        },
        set intensity(value: number) {
          const actual = engine.set_lut_intensity?.(value);
          renderer.postState.lut.intensity =
            typeof actual === 'number' ? actual : value;
          renderer.refreshLut();
        },
        get error(): string {
          return renderer.postState.lut.error;
        },
        get presets(): string[] {
          return Array.from(engine.lut_presets?.() ?? []);
        },
        preset(name: string): boolean {
          const ok = engine.set_lut_preset?.(name) ?? false;
          renderer.refreshLut();
          return ok;
        },
        loadCube(text: string): boolean {
          const ok = engine.set_lut_cube?.(text) ?? false;
          renderer.refreshLut();
          return ok;
        },
        loadRgba8(size: number, rgba: Uint8Array): boolean {
          const ok = engine.set_lut_rgba8?.(size, rgba) ?? false;
          renderer.refreshLut();
          return ok;
        },
        clear(): void {
          engine.clear_lut?.();
          renderer.refreshLut();
        },
      },
      get chromaticAberration(): number {
        return renderer.postState.chromaticAberration;
      },
      set chromaticAberration(value: number) {
        const actual = engine.set_chromatic_aberration?.(value);
        renderer.postState.chromaticAberration =
          typeof actual === 'number' ? actual : value;
      },
      get filmGrain(): number {
        return renderer.postState.filmGrain;
      },
      set filmGrain(value: number) {
        const actual = engine.set_film_grain?.(value);
        renderer.postState.filmGrain =
          typeof actual === 'number' ? actual : value;
      },
    };

    this.environment = {
      get supported(): boolean {
        return engine.environment_supported?.() ?? false;
      },
      get active(): boolean {
        return engine.environment_active?.() ?? false;
      },
      get enabled(): boolean {
        return renderer.environmentState.enabled;
      },
      set enabled(value: boolean) {
        const actual = engine.set_environment_enabled?.(Boolean(value));
        renderer.environmentState.enabled =
          typeof actual === 'boolean' ? actual : Boolean(value);
      },
      get intensity(): number {
        return renderer.environmentState.intensity;
      },
      set intensity(value: number) {
        const actual = engine.set_environment_intensity?.(value);
        renderer.environmentState.intensity =
          typeof actual === 'number' ? actual : value;
      },
      get background(): boolean {
        return renderer.environmentState.background;
      },
      set background(value: boolean) {
        const actual = engine.set_environment_background?.(Boolean(value));
        renderer.environmentState.background =
          typeof actual === 'boolean' ? actual : Boolean(value);
      },
      loadPreset(name: string, width = 0, height = 0): boolean {
        if (!engine.set_environment_preset) {
          renderer.environmentState.error = 'engine does not implement set_environment_preset';
          return false;
        }
        const ok = engine.set_environment_preset(name, width, height);
        renderer.syncEnvironmentState();
        if (!ok && !renderer.environmentState.error) {
          renderer.environmentState.error = `unknown environment preset '${name}'`;
        }
        return ok;
      },
      loadImage(bytes: Uint8Array | ArrayBuffer, filename: string): boolean {
        if (!engine.load_environment_image) {
          renderer.environmentState.error = 'engine does not implement load_environment_image';
          return false;
        }
        const data = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
        const ok = engine.load_environment_image(data, filename);
        renderer.syncEnvironmentState();
        if (!ok && !renderer.environmentState.error) {
          renderer.environmentState.error = `could not load environment image '${filename}'`;
        }
        return ok;
      },
      clear(): void {
        engine.clear_environment?.();
        renderer.environmentState.error = '';
        renderer.syncEnvironmentState();
      },
      get info(): number[] {
        return Array.from(engine.environment_info?.() ?? []);
      },
      get error(): string {
        return engine.environment_error?.() ?? renderer.environmentState.error;
      },
    };
  }

  private syncEnvironmentState(): void {
    const engine = this.engine;
    this.environmentState.enabled =
      engine.environment_enabled?.() ?? this.environmentState.enabled;
    this.environmentState.intensity =
      engine.environment_intensity?.() ?? this.environmentState.intensity;
    this.environmentState.background =
      engine.environment_background?.() ?? this.environmentState.background;
    this.environmentState.error = engine.environment_error?.() ?? '';
  }

  private setColorGrading(patch: Partial<PostState['grading']>): void {
    const grading = this.postState.grading;
    Object.assign(grading, patch);
    const actual = this.engine.set_color_grading?.(
      grading.temperature,
      grading.tint,
      grading.contrast,
      grading.saturation,
      grading.brightness,
    );
    if (actual && actual.length >= 5) this.applyColorGradingInfo(actual);
  }

  private applyColorGradingInfo(info: ArrayLike<number>): void {
    const grading = this.postState.grading;
    grading.temperature = info[0] ?? grading.temperature;
    grading.tint = info[1] ?? grading.tint;
    grading.contrast = info[2] ?? grading.contrast;
    grading.saturation = info[3] ?? grading.saturation;
    grading.brightness = info[4] ?? grading.brightness;
  }

  private refreshColorGrading(): void {
    const info = this.engine.color_grading_info?.();
    if (info && info.length >= 5) this.applyColorGradingInfo(info);
    this.postState.grading.enabled =
      this.engine.color_grading_enabled?.() ?? this.postState.grading.enabled;
  }

  private refreshLut(): void {
    this.postState.lut.active = this.engine.lut_active?.() ?? this.postState.lut.active;
    this.postState.lut.intensity =
      this.engine.lut_intensity?.() ?? this.postState.lut.intensity;
    this.postState.lut.error = this.engine.lut_error?.() ?? '';
  }

  // --- size --------------------------------------------------------------

  setPixelRatio(value: number): void {
    if (!(value > 0) || !Number.isFinite(value)) return;
    this.pixelRatio = value;
    if (this.width > 0 && this.height > 0) this.setSize(this.width, this.height, false);
  }

  getPixelRatio(): number {
    return this.pixelRatio;
  }

  /**
   * Resize the drawing buffer (CSS pixels × pixel ratio) and the viewport.
   *
   * @param updateStyle - also write `style.width/height` in CSS pixels, like
   * three.js does for the default canvas.
   */
  setSize(width: number, height: number, updateStyle = true): void {
    this.width = width;
    this.height = height;

    const bufferWidth = Math.max(1, Math.floor(width * this.pixelRatio));
    const bufferHeight = Math.max(1, Math.floor(height * this.pixelRatio));
    this.domElement.width = bufferWidth;
    this.domElement.height = bufferHeight;

    if (updateStyle && this.domElement.style) {
      this.domElement.style.width = `${width}px`;
      this.domElement.style.height = `${height}px`;
    }

    this.engine.resize(bufferWidth, bufferHeight);
  }

  getSize(): { width: number; height: number } {
    return { width: this.width, height: this.height };
  }

  // --- clear colour / output --------------------------------------------

  setClearColor(color: ColorRepresentation, alpha = 1): void {
    this.lastClearColor = color;
    this.lastClearAlpha = alpha;
    const [r, g, b] = parseColor(color);
    this.engine.set_clear_color(r, g, b, alpha);
  }

  /** Last colour passed to `setClearColor` (linear RGBA). */
  getClearColor(): [number, number, number, number] {
    const [r, g, b] = parseColor(this.lastClearColor);
    return [r, g, b, this.lastClearAlpha];
  }

  get toneMapping(): number {
    return this.toneMappingValue;
  }

  set toneMapping(value: number) {
    this.toneMappingValue = value;
    this.engine.set_tone_mapping?.(toneMappingName(value));
  }

  get toneMappingExposure(): number {
    return this.exposureValue;
  }

  set toneMappingExposure(value: number) {
    this.exposureValue = value;
    this.engine.set_exposure?.(value);
  }

  get outputColorSpace(): 'srgb' | 'srgb-linear' {
    return this.outputColorSpaceValue;
  }

  set outputColorSpace(value: 'srgb' | 'srgb-linear') {
    this.outputColorSpaceValue = value;
    this.engine.set_output_color_space?.(value === 'srgb-linear' ? 'linear' : 'srgb');
  }

  setShadowsEnabled(enabled: boolean): void {
    this.shadowsEnabled = enabled;
    this.engine.set_shadows_enabled?.(enabled);
  }

  // --- drawing -----------------------------------------------------------

  /**
   * Sync the scene graph to the engine and draw one frame.
   *
   * `scene.background` (a linear RGB array or a `Color`-like object) overrides
   * the clear colour, matching three.js precedence.
   */
  render(scene: Scene, camera: Camera): void {
    if (this.disposed) return;

    const background = scene.background;
    if (background) {
      const [r, g, b] = parseColor(background);
      const packed = `${r},${g},${b}`;
      if (packed !== this.backgroundPushed) {
        this.engine.set_clear_color(r, g, b, 1);
        this.backgroundPushed = packed;
      }
    } else if (this.backgroundPushed !== null) {
      // Scene background was removed: fall back to the renderer clear colour.
      const [r, g, b] = parseColor(this.lastClearColor);
      this.engine.set_clear_color(r, g, b, this.lastClearAlpha);
      this.backgroundPushed = null;
    }

    // onBeforeRender runs before sync so mutations apply in the same frame.
    scene.updateMatrixWorld();
    const afterHooks: Object3D[] = [];
    const defaultBefore = Object3D.prototype.onBeforeRender;
    const defaultAfter = Object3D.prototype.onAfterRender;
    scene.traverse((object) => {
      if (!isVisibleChain(object) || !camera.layers.test(object.layers)) return;
      // Video (and custom dynamic) textures refresh before the bridge sync.
      if (object instanceof Mesh) {
        const material = object.material;
        material.map?.update();
        material.normalMap?.update();
        material.roughnessMap?.update();
        material.metalnessMap?.update();
        material.aoMap?.update();
        material.emissiveMap?.update();
        material.alphaMap?.update();
      }
      if (object.onBeforeRender !== defaultBefore) {
        const mesh = object instanceof Mesh ? object : null;
        object.onBeforeRender(
          this,
          scene,
          camera,
          mesh ? mesh.geometry : null,
          mesh ? mesh.material : null,
          null,
        );
      }
      if (object.onAfterRender !== defaultAfter) afterHooks.push(object);
    });

    // Update distance LODs before the bridge pushes visibility to the engine.
    scene.traverse((object) => {
      if (object instanceof LOD && object.autoUpdate) object.update(camera);
    });

    this.bridge.sync(scene, camera);
    this.engine.render(now());

    const stats = this.engine.scene_stats?.();
    if (stats) this.info.render.calls = Number(stats[0] ?? 0);
    this.info.memory.textures = this.bridge.textureCount();
    this.info.render.frame += 1;

    for (const object of afterHooks) {
      const mesh = object instanceof Mesh ? object : null;
      object.onAfterRender(
        this,
        scene,
        camera,
        mesh ? mesh.geometry : null,
        mesh ? mesh.material : null,
        null,
      );
    }
  }

  /**
   * Start (or stop, with `null`) a requestAnimationFrame loop.
   *
   * The callback receives `(timeMs, frameIndex)` exactly like three.js.
   */
  setAnimationLoop(callback: ((time: number, frame?: number) => void) | null): void {
    this.animationCallback = callback;
    this.loopToken += 1;
    const token = this.loopToken;

    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    if (callback === null || this.disposed) return;

    const loop = (time: number): void => {
      this.rafId = null;
      if (this.disposed || token !== this.loopToken || !this.animationCallback) return;
      this.animationCallback(time, this.info.render.frame);
      if (token === this.loopToken) this.rafId = requestAnimationFrame(loop);
    };
    this.rafId = requestAnimationFrame(loop);
  }

  /** Release GPU resources; a pending animation frame becomes a no-op. */
  dispose(): void {
    if (this.disposed) return;
    this.setAnimationLoop(null);
    this.disposed = true;
    this.bridge.dispose();
    this.engine.dispose();
  }

  /** Whether `dispose()` has been called. */
  get isDisposed(): boolean {
    return this.disposed;
  }
}

function resolveCanvas(canvas?: HTMLCanvasElement | string): HTMLCanvasElement {
  if (canvas && typeof canvas !== 'string') return canvas;
  if (typeof document === 'undefined') {
    throw new Error('WebGLRenderer: no DOM available; pass a canvas element');
  }
  if (typeof canvas === 'string') {
    const found = document.querySelector<HTMLCanvasElement>(canvas);
    if (!found) throw new Error(`WebGLRenderer: canvas '${canvas}' not found`);
    return found;
  }
  const created = document.createElement('canvas');
  document.body.appendChild(created);
  return created;
}

/** three.js numeric tone mapping → engine preset name. */
function toneMappingName(value: number): string {
  switch (value) {
    case ReinhardToneMapping:
      return 'reinhard';
    case CineonToneMapping:
    case ACESFilmicToneMapping:
      return 'aces';
    case LinearToneMapping:
    case NoToneMapping:
    default:
      return 'none';
  }
}

function now(): number {
  return typeof performance !== 'undefined' ? performance.now() : Date.now();
}

/** Visible on this node and every ancestor. */
function isVisibleChain(object: Object3D): boolean {
  let node: Object3D | null = object;
  while (node) {
    if (!node.visible) return false;
    node = node.parent;
  }
  return true;
}

/**
 * Normalise a three.js colour into linear RGB.
 *
 * Numbers and CSS hex strings are sRGB-encoded (three.js converts them too);
 * arrays and `Color`-like objects are already linear, which is what
 * `Scene.background` and `Mesh.color` document.
 */
export function parseColor(color: ColorRepresentation): [number, number, number] {
  return toLinearRGB(color);
}
