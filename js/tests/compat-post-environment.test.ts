import { describe, expect, it } from 'vitest';
import { WebGLRenderer } from '../src/compat';
import type { RendererEngine } from '../src/compat';

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

class PostEnvEngine implements RendererEngine {
  readonly calls: string[] = [];
  readonly objects = new Set<string>();
  initialized = 0;
  frames = 0;
  disposed = false;

  hdr = true;
  bloom = { enabled: false, intensity: 1, threshold: 1, hdr: true };
  ssao = { enabled: false, strength: 1, radius: 0.5 };
  aoAlgorithm: 'ssao' | 'hdao' = 'ssao';
  dof = { enabled: false, focus: 10, range: 5, maxBlur: 8 };
  outline = { enabled: false, strength: 0.5, threshold: 0.05 };
  vignette = { enabled: false, strength: 0.5 };
  fxaa = false;
  grading = {
    enabled: false,
    temperature: 0,
    tint: 0,
    contrast: 1,
    saturation: 1,
    brightness: 0,
  };
  lut = {
    loaded: false,
    intensity: 0,
    error: '',
    presets: ['day', 'dusk', 'night', 'map_verdant', 'map_arid', 'indoor_warm', 'low_hp', 'boss_cold'],
  };
  chroma = 0;
  grain = 0;

  env = {
    supported: true,
    active: false,
    enabled: false,
    intensity: 1,
    background: false,
    width: 0,
    height: 0,
    error: '',
  };

  create_mesh(name: string): number {
    this.objects.add(name);
    return this.objects.size;
  }
  set_position(): boolean {
    return true;
  }
  set_rotation(): boolean {
    return true;
  }
  set_scale(): boolean {
    return true;
  }
  set_color(): boolean {
    return true;
  }
  set_visible(): boolean {
    return true;
  }
  set_parent(): boolean {
    return true;
  }
  remove_object(name: string): boolean {
    return this.objects.delete(name);
  }
  has_object(name: string): boolean {
    return this.objects.has(name);
  }
  set_camera(): void {}
  set_camera_fov(): void {}
  initialize(): void {
    this.initialized += 1;
  }
  render(): void {
    this.frames += 1;
  }
  resize(): void {}
  set_demo(): void {}
  dispose(): void {
    this.disposed = true;
  }
  set_clear_color(): void {}

  hdr_enabled(): boolean {
    return this.hdr;
  }
  set_hdr_enabled(enabled: boolean): boolean {
    this.calls.push(`hdr:${enabled}`);
    this.hdr = enabled;
    return this.hdr;
  }
  bloom_enabled(): boolean {
    return this.bloom.enabled;
  }
  set_bloom_enabled(enabled: boolean): boolean {
    this.calls.push(`bloom.enabled:${enabled}`);
    this.bloom.enabled = enabled;
    return this.bloom.enabled;
  }
  bloom_hdr_enabled(): boolean {
    return this.bloom.hdr;
  }
  set_bloom_hdr_enabled(enabled: boolean): boolean {
    this.calls.push(`bloom.hdr:${enabled}`);
    this.bloom.hdr = enabled;
    return this.bloom.hdr;
  }
  bloom_intensity(): number {
    return this.bloom.intensity;
  }
  set_bloom_intensity(value: number): number {
    this.calls.push(`bloom.intensity:${value}`);
    this.bloom.intensity = clamp(value, 0, 4);
    return this.bloom.intensity;
  }
  bloom_threshold(): number {
    return this.bloom.threshold;
  }
  set_bloom_threshold(value: number): number {
    this.calls.push(`bloom.threshold:${value}`);
    this.bloom.threshold = clamp(value, 0, 4);
    return this.bloom.threshold;
  }
  ssao_enabled(): boolean {
    return this.ssao.enabled;
  }
  set_ssao_enabled(enabled: boolean): boolean {
    this.calls.push(`ssao.enabled:${enabled}`);
    this.ssao.enabled = enabled;
    return this.ssao.enabled;
  }
  ssao_strength(): number {
    return this.ssao.strength;
  }
  set_ssao_strength(value: number): number {
    this.calls.push(`ssao.strength:${value}`);
    this.ssao.strength = clamp(value, 0, 1);
    return this.ssao.strength;
  }
  ssao_radius(): number {
    return this.ssao.radius;
  }
  set_ssao_radius(value: number): number {
    this.calls.push(`ssao.radius:${value}`);
    this.ssao.radius = clamp(value, 0.05, 4);
    return this.ssao.radius;
  }
  set_ao_mode(name: string): boolean {
    this.calls.push(`ao.mode:${name}`);
    if (name === 'off') {
      this.ssao.enabled = false;
      return false;
    }
    this.aoAlgorithm = name === 'hdao' ? 'hdao' : 'ssao';
    this.ssao.enabled = true;
    return true;
  }
  ao_mode(): string {
    return this.ssao.enabled ? this.aoAlgorithm : 'off';
  }
  set_color_grading(
    temperature: number,
    tint: number,
    contrast: number,
    saturation: number,
    brightness: number,
  ): number[] {
    this.calls.push(`grading:${temperature},${tint},${contrast},${saturation},${brightness}`);
    this.grading.temperature = clamp(temperature, -1, 1);
    this.grading.tint = clamp(tint, -1, 1);
    this.grading.contrast = clamp(contrast, 0, 2);
    this.grading.saturation = clamp(saturation, 0, 2);
    this.grading.brightness = clamp(brightness, -1, 1);
    return [
      this.grading.temperature,
      this.grading.tint,
      this.grading.contrast,
      this.grading.saturation,
      this.grading.brightness,
    ];
  }
  set_color_grading_enabled(enabled: boolean): boolean {
    this.calls.push(`grading.enabled:${enabled}`);
    this.grading.enabled = enabled;
    return enabled;
  }
  color_grading_enabled(): boolean {
    return this.grading.enabled;
  }
  color_grading_info(): number[] {
    return [
      this.grading.temperature,
      this.grading.tint,
      this.grading.contrast,
      this.grading.saturation,
      this.grading.brightness,
    ];
  }
  set_color_grading_preset(name: string): boolean {
    this.calls.push(`grading.preset:${name}`);
    const presets: Record<string, [number, number, number, number, number]> = {
      night: [-0.28, -0.1, 1.12, 0.88, -0.1],
      dawn: [0.15, 0.08, 0.92, 0.95, 0.02],
    };
    const preset = presets[name];
    if (!preset) return false;
    this.grading.temperature = preset[0];
    this.grading.tint = preset[1];
    this.grading.contrast = preset[2];
    this.grading.saturation = preset[3];
    this.grading.brightness = preset[4];
    this.grading.enabled = true;
    return true;
  }
  color_grading_presets(): string[] {
    return ['dawn', 'noon', 'dusk', 'night', 'dungeon', 'flashback'];
  }
  set_lut_preset(name: string): boolean {
    this.calls.push(`lut.preset:${name}`);
    if (!this.lut.presets.includes(name)) {
      this.lut.error = `unknown LUT preset '${name}'`;
      return false;
    }
    this.lut.loaded = true;
    this.lut.intensity = 1;
    this.lut.error = '';
    return true;
  }
  set_lut_cube(text: string): boolean {
    this.calls.push(`lut.cube:${text.length}`);
    if (!text.startsWith('LUT_3D_SIZE')) {
      this.lut.error = 'missing LUT_3D_SIZE';
      return false;
    }
    this.lut.loaded = true;
    this.lut.intensity = 1;
    this.lut.error = '';
    return true;
  }
  set_lut_rgba8(size: number, rgba: Uint8Array): boolean {
    this.calls.push(`lut.rgba8:${size}:${rgba.length}`);
    if (size < 2 || size > 64 || rgba.length !== size * size * size * 4) {
      this.lut.error = 'bad LUT size';
      return false;
    }
    this.lut.loaded = true;
    this.lut.error = '';
    return true;
  }
  clear_lut(): void {
    this.calls.push('lut.clear');
    this.lut.loaded = false;
    this.lut.intensity = 0;
    this.lut.error = '';
  }
  set_lut_intensity(value: number): number {
    this.calls.push(`lut.intensity:${value}`);
    this.lut.intensity = clamp(value, 0, 1);
    return this.lut.intensity;
  }
  lut_intensity(): number {
    return this.lut.intensity;
  }
  lut_active(): boolean {
    return this.lut.loaded && this.lut.intensity > 0;
  }
  lut_error(): string {
    return this.lut.error;
  }
  lut_presets(): string[] {
    return this.lut.presets;
  }
  set_chromatic_aberration(amount: number): number {
    this.calls.push(`chroma:${amount}`);
    this.chroma = clamp(amount, 0, 0.01);
    return this.chroma;
  }
  chromatic_aberration(): number {
    return this.chroma;
  }
  set_film_grain(intensity: number): number {
    this.calls.push(`grain:${intensity}`);
    this.grain = clamp(intensity, 0, 1);
    return this.grain;
  }
  film_grain(): number {
    return this.grain;
  }
  dof_enabled(): boolean {
    return this.dof.enabled;
  }
  set_dof_enabled(enabled: boolean): boolean {
    this.calls.push(`dof.enabled:${enabled}`);
    this.dof.enabled = enabled;
    return this.dof.enabled;
  }
  dof_focus(): number {
    return this.dof.focus;
  }
  set_dof_focus(value: number): number {
    this.calls.push(`dof.focus:${value}`);
    this.dof.focus = clamp(value, 0.1, 10000);
    return this.dof.focus;
  }
  dof_range(): number {
    return this.dof.range;
  }
  set_dof_range(value: number): number {
    this.calls.push(`dof.range:${value}`);
    this.dof.range = clamp(value, 0.1, 10000);
    return this.dof.range;
  }
  dof_max_blur(): number {
    return this.dof.maxBlur;
  }
  set_dof_max_blur(value: number): number {
    this.calls.push(`dof.maxBlur:${value}`);
    this.dof.maxBlur = clamp(value, 0, 32);
    return this.dof.maxBlur;
  }
  outline_enabled(): boolean {
    return this.outline.enabled;
  }
  set_outline_enabled(enabled: boolean): boolean {
    this.calls.push(`outline.enabled:${enabled}`);
    this.outline.enabled = enabled;
    return this.outline.enabled;
  }
  outline_strength(): number {
    return this.outline.strength;
  }
  set_outline_strength(value: number): number {
    this.calls.push(`outline.strength:${value}`);
    this.outline.strength = clamp(value, 0, 1);
    return this.outline.strength;
  }
  outline_threshold(): number {
    return this.outline.threshold;
  }
  set_outline_threshold(value: number): number {
    this.calls.push(`outline.threshold:${value}`);
    this.outline.threshold = clamp(value, 0.0001, 0.5);
    return this.outline.threshold;
  }
  vignette_enabled(): boolean {
    return this.vignette.enabled;
  }
  set_vignette_enabled(enabled: boolean): boolean {
    this.calls.push(`vignette.enabled:${enabled}`);
    this.vignette.enabled = enabled;
    return this.vignette.enabled;
  }
  vignette_strength(): number {
    return this.vignette.strength;
  }
  set_vignette_strength(value: number): number {
    this.calls.push(`vignette.strength:${value}`);
    this.vignette.strength = clamp(value, 0, 1);
    return this.vignette.strength;
  }
  fxaa_enabled(): boolean {
    return this.fxaa;
  }
  set_fxaa_enabled(enabled: boolean): boolean {
    this.calls.push(`fxaa:${enabled}`);
    this.fxaa = enabled;
    return this.fxaa;
  }

  environment_supported(): boolean {
    return this.env.supported;
  }
  environment_active(): boolean {
    return this.env.active;
  }
  environment_enabled(): boolean {
    return this.env.enabled;
  }
  set_environment_enabled(enabled: boolean): boolean {
    this.calls.push(`env.enabled:${enabled}`);
    this.env.enabled = enabled;
    return this.env.enabled;
  }
  environment_intensity(): number {
    return this.env.intensity;
  }
  set_environment_intensity(value: number): number {
    this.calls.push(`env.intensity:${value}`);
    this.env.intensity = clamp(value, 0, 32);
    return this.env.intensity;
  }
  environment_background(): boolean {
    return this.env.background;
  }
  set_environment_background(enabled: boolean): boolean {
    this.calls.push(`env.background:${enabled}`);
    this.env.background = enabled;
    return this.env.background;
  }
  set_environment_preset(name: string, width: number, height: number): boolean {
    this.calls.push(`env.preset:${name}:${width}x${height}`);
    if (!['studio', 'sunset', 'night'].includes(name)) {
      this.env.error = `unknown environment preset '${name}' (expected studio, sunset or night)`;
      return false;
    }
    this.env.active = true;
    this.env.enabled = true;
    this.env.width = width;
    this.env.height = height;
    this.env.error = '';
    return true;
  }
  load_environment_image(bytes: Uint8Array, filename: string): boolean {
    this.calls.push(`env.image:${filename}:${bytes.length}`);
    if (bytes.length < 4) {
      this.env.error = `failed to decode environment image '${filename}'`;
      return false;
    }
    this.env.active = true;
    this.env.enabled = true;
    this.env.error = '';
    return true;
  }
  clear_environment(): void {
    this.calls.push('env.clear');
    this.env.active = false;
    this.env.error = '';
  }
  environment_info(): number[] {
    return [
      this.env.supported ? 1 : 0,
      this.env.active ? 1 : 0,
      this.env.enabled ? 1 : 0,
      this.hdr ? 1 : 0,
      this.env.width,
      this.env.height,
      this.env.background ? 1 : 0,
      Math.round(this.env.intensity * 1000),
    ];
  }
  environment_error(): string {
    return this.env.error;
  }
}

function fakeCanvas(): HTMLCanvasElement {
  return { id: 'stage', width: 300, height: 150, style: {} } as unknown as HTMLCanvasElement;
}

describe('compat WebGLRenderer post-processing facade', () => {
  it('reads initial state from the engine and forwards clamped setters', () => {
    const engine = new PostEnvEngine();
    engine.bloom = { enabled: true, intensity: 2, threshold: 0.7, hdr: false };
    engine.ssao = { enabled: true, strength: 0.6, radius: 1.2 };
    engine.dof = { enabled: true, focus: 8, range: 3, maxBlur: 12 };
    engine.outline = { enabled: true, strength: 0.4, threshold: 0.02 };
    engine.vignette = { enabled: true, strength: 0.3 };
    engine.fxaa = true;
    engine.hdr = false;
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const post = renderer.postProcessing;

    expect(post.hdr).toBe(false);
    expect(post.bloom).toMatchObject({ enabled: true, intensity: 2, threshold: 0.7, hdr: false });
    expect(post.ssao).toMatchObject({ enabled: true, strength: 0.6, radius: 1.2 });
    expect(post.dof).toMatchObject({ enabled: true, focus: 8, range: 3, maxBlur: 12 });
    expect(post.outline).toMatchObject({ enabled: true, strength: 0.4, threshold: 0.02 });
    expect(post.vignette).toMatchObject({ enabled: true, strength: 0.3 });
    expect(post.fxaa.enabled).toBe(true);

    post.hdr = true;
    expect(post.hdr).toBe(true);
    post.bloom.enabled = false;
    post.bloom.intensity = 99;
    expect(post.bloom.intensity).toBe(4);
    expect(engine.bloom.intensity).toBe(4);
    post.bloom.threshold = -1;
    expect(post.bloom.threshold).toBe(0);
    post.bloom.hdr = true;
    expect(post.bloom.hdr).toBe(true);

    post.ssao.enabled = false;
    post.ssao.strength = 5;
    expect(post.ssao.strength).toBe(1);
    post.ssao.radius = 0;
    expect(post.ssao.radius).toBe(0.05);

    post.dof.enabled = false;
    post.dof.focus = 0;
    expect(post.dof.focus).toBe(0.1);
    post.dof.range = -2;
    expect(post.dof.range).toBe(0.1);
    post.dof.maxBlur = 99;
    expect(post.dof.maxBlur).toBe(32);

    post.outline.enabled = false;
    post.outline.strength = 2;
    expect(post.outline.strength).toBe(1);
    post.outline.threshold = 0;
    expect(post.outline.threshold).toBe(0.0001);

    post.vignette.enabled = false;
    post.vignette.strength = 9;
    expect(post.vignette.strength).toBe(1);

    post.fxaa.enabled = false;
    expect(post.fxaa.enabled).toBe(false);

    expect(engine.calls).toContain('hdr:true');
    expect(engine.calls).toContain('bloom.enabled:false');
    expect(engine.calls).toContain('bloom.intensity:99');
    expect(engine.calls).toContain('ssao.strength:5');
    expect(engine.calls).toContain('dof.maxBlur:99');
    expect(engine.calls).toContain('outline.threshold:0');
    expect(engine.calls).toContain('vignette.strength:9');
    expect(engine.calls).toContain('fxaa:false');
  });

  it('forwards AO mode, color grading, LUT, chromatic aberration and film grain', () => {
    const engine = new PostEnvEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const post = renderer.postProcessing;

    expect(post.ssao.mode).toBe('ssao');
    expect(post.colorGrading.enabled).toBe(false);
    expect(post.colorGrading).toMatchObject({
      temperature: 0,
      tint: 0,
      contrast: 1,
      saturation: 1,
      brightness: 0,
    });
    expect(post.lut.active).toBe(false);
    expect(post.lut.intensity).toBe(0);
    expect(post.chromaticAberration).toBe(0);
    expect(post.filmGrain).toBe(0);

    // AO algorithm switching (HDAO enables AO and remembers the algorithm).
    post.ssao.enabled = false;
    post.ssao.mode = 'hdao';
    expect(engine.calls).toContain('ao.mode:hdao');
    expect(post.ssao.mode).toBe('hdao');
    expect(post.ssao.enabled).toBe(true);
    expect(engine.ao_mode()).toBe('hdao');
    post.ssao.enabled = false;
    expect(engine.ao_mode()).toBe('off');
    expect(post.ssao.enabled).toBe(false);

    // Color grading preset + clamped property update.
    expect(post.colorGrading.preset('night')).toBe(true);
    expect(post.colorGrading.enabled).toBe(true);
    expect(post.colorGrading.temperature).toBeCloseTo(-0.28, 5);
    expect(post.colorGrading.contrast).toBeCloseTo(1.12, 5);
    post.colorGrading.temperature = 99;
    expect(post.colorGrading.temperature).toBe(1);
    expect(engine.calls).toContain('grading.preset:night');
    post.colorGrading.enabled = false;
    expect(post.colorGrading.enabled).toBe(false);
    expect(post.colorGrading.preset('bogus')).toBe(false);

    // LUT presets, .cube import, raw RGBA8 upload, intensity clamp and clear.
    expect(post.lut.presets.length).toBeGreaterThanOrEqual(8);
    expect(post.lut.preset('dusk')).toBe(true);
    expect(post.lut.active).toBe(true);
    expect(post.lut.intensity).toBe(1);
    expect(post.lut.preset('bogus')).toBe(false);
    expect(post.lut.error).toContain("unknown LUT preset 'bogus'");
    expect(post.lut.loadCube('LUT_3D_SIZE 2\n0 0 0\n')).toBe(true);
    expect(post.lut.loadCube('nope')).toBe(false);
    expect(post.lut.error).toContain('LUT_3D_SIZE');
    expect(post.lut.loadRgba8(2, new Uint8Array(2 * 2 * 2 * 4))).toBe(true);
    expect(post.lut.loadRgba8(1, new Uint8Array(4))).toBe(false);
    post.lut.intensity = 99;
    expect(post.lut.intensity).toBe(1);
    expect(engine.lut_intensity()).toBe(1);
    post.lut.clear();
    expect(post.lut.active).toBe(false);
    expect(post.lut.error).toBe('');

    // Chromatic aberration + film grain clamp ranges.
    post.chromaticAberration = 0.05;
    expect(post.chromaticAberration).toBeCloseTo(0.01, 6);
    post.filmGrain = 5;
    expect(post.filmGrain).toBe(1);
    expect(engine.calls).toContain('chroma:0.05');
    expect(engine.calls).toContain('grain:5');
  });

  it('stays usable when the engine implements none of the post APIs', () => {
    const engine = new PostEnvEngine();
    const optional = [
      'hdr_enabled',
      'set_hdr_enabled',
      'bloom_enabled',
      'set_bloom_enabled',
      'bloom_hdr_enabled',
      'set_bloom_hdr_enabled',
      'bloom_intensity',
      'set_bloom_intensity',
      'bloom_threshold',
      'set_bloom_threshold',
      'ssao_enabled',
      'set_ssao_enabled',
      'ssao_strength',
      'set_ssao_strength',
      'ssao_radius',
      'set_ssao_radius',
      'set_ao_mode',
      'ao_mode',
      'set_color_grading',
      'set_color_grading_enabled',
      'color_grading_enabled',
      'color_grading_info',
      'set_color_grading_preset',
      'color_grading_presets',
      'set_lut_rgba8',
      'set_lut_cube',
      'set_lut_preset',
      'clear_lut',
      'set_lut_intensity',
      'lut_intensity',
      'lut_active',
      'lut_error',
      'lut_presets',
      'set_chromatic_aberration',
      'chromatic_aberration',
      'set_film_grain',
      'film_grain',
      'dof_enabled',
      'set_dof_enabled',
      'dof_focus',
      'set_dof_focus',
      'dof_range',
      'set_dof_range',
      'dof_max_blur',
      'set_dof_max_blur',
      'outline_enabled',
      'set_outline_enabled',
      'outline_strength',
      'set_outline_strength',
      'outline_threshold',
      'set_outline_threshold',
      'vignette_enabled',
      'set_vignette_enabled',
      'vignette_strength',
      'set_vignette_strength',
      'fxaa_enabled',
      'set_fxaa_enabled',
      'environment_supported',
      'environment_active',
      'environment_enabled',
      'set_environment_enabled',
      'environment_intensity',
      'set_environment_intensity',
      'environment_background',
      'set_environment_background',
      'set_environment_preset',
      'load_environment_image',
      'clear_environment',
      'environment_info',
      'environment_error',
    ];
    for (const name of optional) {
      (engine as unknown as Record<string, unknown>)[name] = undefined;
    }
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const post = renderer.postProcessing;
    expect(post.hdr).toBe(true);
    expect(post.bloom.enabled).toBe(false);
    post.bloom.enabled = true;
    post.bloom.intensity = 2.5;
    expect(post.bloom.enabled).toBe(true);
    expect(post.bloom.intensity).toBe(2.5);
    post.ssao.enabled = true;
    post.dof.enabled = true;
    post.outline.enabled = true;
    post.vignette.enabled = true;
    post.fxaa.enabled = true;
    expect(post.ssao.enabled && post.dof.enabled && post.outline.enabled).toBe(true);
    expect(post.vignette.enabled && post.fxaa.enabled).toBe(true);

    expect(renderer.environment.supported).toBe(false);
    expect(renderer.environment.active).toBe(false);
    expect(renderer.environment.loadPreset('studio')).toBe(false);
    expect(renderer.environment.error).toContain('does not implement');
    expect(renderer.environment.loadImage(new Uint8Array([1, 2, 3]), 'a.hdr')).toBe(false);
    expect(renderer.environment.info).toEqual([]);
    expect(() => renderer.environment.clear()).not.toThrow();
    renderer.environment.intensity = 2;
    renderer.environment.background = true;
    renderer.environment.enabled = true;
    expect(renderer.environment.intensity).toBe(2);
    expect(renderer.environment.background).toBe(true);
    expect(renderer.environment.enabled).toBe(true);
  });
});

describe('compat WebGLRenderer environment facade', () => {
  it('loads presets/images, clamps intensity, exposes info and clears', () => {
    const engine = new PostEnvEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const env = renderer.environment;

    expect(env.supported).toBe(true);
    expect(env.active).toBe(false);
    expect(env.enabled).toBe(false);
    expect(env.intensity).toBe(1);
    expect(env.background).toBe(false);

    expect(env.loadPreset('studio')).toBe(true);
    expect(engine.calls).toContain('env.preset:studio:0x0');
    expect(env.active).toBe(true);
    expect(env.enabled).toBe(true);
    expect(env.error).toBe('');

    expect(env.loadPreset('sunset', 256, 128)).toBe(true);
    expect(engine.calls).toContain('env.preset:sunset:256x128');
    env.intensity = 99;
    expect(env.intensity).toBe(32);
    env.background = true;
    expect(env.background).toBe(true);
    env.enabled = false;
    expect(env.enabled).toBe(false);
    expect(env.info[0]).toBe(1);
    expect(env.info[1]).toBe(1);
    expect(env.info[2]).toBe(0);
    expect(env.info[5]).toBe(128);
    expect(env.info[6]).toBe(1);
    expect(env.info[7]).toBe(32000);

    expect(env.loadPreset('bogus')).toBe(false);
    expect(env.error).toContain("unknown environment preset 'bogus'");
    expect(env.active).toBe(true);

    expect(env.loadImage(new Uint8Array([1, 2]), 'bad.hdr')).toBe(false);
    expect(env.error).toContain('bad.hdr');
    expect(env.loadImage(new Uint8Array([1, 2, 3, 4]), 'good.hdr')).toBe(true);
    expect(engine.calls).toContain('env.image:good.hdr:4');
    expect(env.error).toBe('');
    expect(env.loadImage(new Uint8Array([5, 6, 7, 8]).buffer, 'buffer.exr')).toBe(true);
    expect(engine.calls).toContain('env.image:buffer.exr:4');
    expect(env.active).toBe(true);

    env.clear();
    expect(engine.calls).toContain('env.clear');
    expect(env.active).toBe(false);
    expect(env.error).toBe('');
  });
});
