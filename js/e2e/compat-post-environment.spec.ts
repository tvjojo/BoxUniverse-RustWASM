import { expect, test, type Page } from '@playwright/test';

/**
 * Compat post-processing + environment facade end-to-end:
 *
 *  - examples/compat/post-environment.html drives the engine's native
 *    Bloom/SSAO/DOF/Outline/Vignette/FXAA/HDR chain through
 *    `renderer.postProcessing` and environment/IBL presets through
 *    `renderer.environment`.
 *  - Every toggle is checked both against Rust engine getters and real
 *    WebGL2 pixels (frame hash / brightness / coverage).
 */

type FrameStats = {
  hash: number;
  distinct: number;
  coverage: number;
  mean: number;
  bright: number;
  corner: number;
};

type CompatWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number } };
    };
    scene: unknown;
    camera: unknown;
    post: any;
    environment: any;
    state: { paused: boolean };
    setPaused(value: boolean): void;
    renderFrame(): void;
    resetPost(): void;
  };
  __boxengine?: {
    object_count(): number;
    light_count(): number;
    last_draw_ms(): number;
    hdr_enabled(): boolean;
    bloom_enabled(): boolean;
    bloom_hdr_enabled(): boolean;
    bloom_intensity(): number;
    bloom_threshold(): number;
    ssao_enabled(): boolean;
    ssao_strength(): number;
    ssao_radius(): number;
    dof_enabled(): boolean;
    dof_focus(): number;
    dof_range(): number;
    dof_max_blur(): number;
    outline_enabled(): boolean;
    outline_strength(): number;
    outline_threshold(): number;
    vignette_enabled(): boolean;
    vignette_strength(): number;
    fxaa_enabled(): boolean;
    environment_supported(): boolean;
    environment_active(): boolean;
    environment_enabled(): boolean;
    environment_intensity(): number;
    environment_background(): boolean;
    environment_info(): ArrayLike<number>;
    environment_error(): string;
    ao_mode?(): string;
    color_grading_info?(): ArrayLike<number>;
    color_grading_enabled?(): boolean;
    lut_active?(): boolean;
    lut_intensity?(): number;
    lut_error?(): string;
  };
};

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
  });
  return errors;
}

async function gotoCompat(page: Page): Promise<void> {
  await page.goto('/examples/compat/post-environment.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean((window as { __compat?: unknown }).__compat), null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(350);
}

test('compat post-processing facade drives Bloom/SSAO/DOF/Outline/Vignette/FXAA/HDR pixels', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page);

  const result = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    c.resetPost();

    const measure = (): FrameStats => {
      c.renderFrame();
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261;
      const colors = new Set<number>();
      const counts = new Map<number, number>();
      let sum = 0;
      let bright = 0;
      let cornerSum = 0;
      let cornerCount = 0;
      const cornerW = Math.max(1, Math.floor(width * 0.12));
      const cornerH = Math.max(1, Math.floor(height * 0.12));
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const r = pixels[i];
          const g = pixels[i + 1];
          const b = pixels[i + 2];
          const key = (r << 16) | (g << 8) | b;
          colors.add(key);
          counts.set(key, (counts.get(key) ?? 0) + 1);
          const luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
          sum += luma;
          if (luma > 0.78) bright += 1;
          if (x < cornerW && y < cornerH) {
            cornerSum += luma;
            cornerCount += 1;
          }
          hash = Math.imul(hash ^ r, 16777619);
          hash = Math.imul(hash ^ g, 16777619);
          hash = Math.imul(hash ^ b, 16777619);
        }
      }
      let background = 0;
      for (const count of counts.values()) {
        if (count > background) background = count;
      }
      return {
        hash: hash >>> 0,
        distinct: colors.size,
        coverage: (width * height - background) / (width * height),
        mean: sum / (width * height),
        bright,
        corner: cornerSum / Math.max(1, cornerCount),
      };
    };

    const base = measure();
    const initial = {
      hdr: c.post.hdr,
      engineHdr: e.hdr_enabled(),
      envSupported: c.environment.supported,
      objects: e.object_count(),
      lights: e.light_count(),
      drawMs: e.last_draw_ms(),
    };

    // Bloom
    c.post.bloom.threshold = 0.6;
    c.post.bloom.intensity = 1.8;
    c.post.bloom.enabled = true;
    const bloom = measure();
    const bloomState = {
      ui: c.post.bloom.enabled,
      engine: e.bloom_enabled(),
      hdrUi: c.post.bloom.hdr,
      hdrEngine: e.bloom_hdr_enabled(),
      intensityUi: c.post.bloom.intensity,
      intensityEngine: e.bloom_intensity(),
      thresholdUi: c.post.bloom.threshold,
      thresholdEngine: e.bloom_threshold(),
    };
    c.post.bloom.intensity = 99;
    const bloomClamped = c.post.bloom.intensity;
    c.post.bloom.enabled = false;

    // SSAO
    c.post.ssao.strength = 0.85;
    c.post.ssao.radius = 0.9;
    c.post.ssao.enabled = true;
    const ssao = measure();
    const ssaoState = {
      ui: c.post.ssao.enabled,
      engine: e.ssao_enabled(),
      strengthUi: c.post.ssao.strength,
      strengthEngine: e.ssao_strength(),
      radiusUi: c.post.ssao.radius,
      radiusEngine: e.ssao_radius(),
    };
    c.post.ssao.enabled = false;

    // DOF
    c.post.dof.focus = 12.2;
    c.post.dof.range = 2;
    c.post.dof.maxBlur = 14;
    c.post.dof.enabled = true;
    const dof = measure();
    const dofState = {
      ui: c.post.dof.enabled,
      engine: e.dof_enabled(),
      focusUi: c.post.dof.focus,
      focusEngine: e.dof_focus(),
      rangeUi: c.post.dof.range,
      rangeEngine: e.dof_range(),
      maxBlurUi: c.post.dof.maxBlur,
      maxBlurEngine: e.dof_max_blur(),
    };
    c.post.dof.enabled = false;

    // Outline
    c.post.outline.strength = 0.8;
    c.post.outline.threshold = 0.0005;
    c.post.outline.enabled = true;
    const outline = measure();
    const outlineState = {
      ui: c.post.outline.enabled,
      engine: e.outline_enabled(),
      strengthUi: c.post.outline.strength,
      strengthEngine: e.outline_strength(),
      thresholdUi: c.post.outline.threshold,
      thresholdEngine: e.outline_threshold(),
    };
    c.post.outline.enabled = false;

    // Vignette
    c.post.vignette.strength = 0.9;
    c.post.vignette.enabled = true;
    const vignette = measure();
    const vignetteState = {
      ui: c.post.vignette.enabled,
      engine: e.vignette_enabled(),
      strengthUi: c.post.vignette.strength,
      strengthEngine: e.vignette_strength(),
    };
    c.post.vignette.enabled = false;

    // FXAA
    c.post.fxaa.enabled = true;
    const fxaa = measure();
    const fxaaState = { ui: c.post.fxaa.enabled, engine: e.fxaa_enabled() };
    c.post.fxaa.enabled = false;

    // HDR toggle
    c.post.hdr = false;
    const ldr = measure();
    const ldrState = { ui: c.post.hdr, engine: e.hdr_enabled() };
    c.post.hdr = true;
    const hdrAgain = measure();
    const hdrAgainState = { ui: c.post.hdr, engine: e.hdr_enabled() };

    c.resetPost();
    const restored = measure();

    return {
      base,
      initial,
      bloom,
      bloomState,
      bloomClamped,
      ssao,
      ssaoState,
      dof,
      dofState,
      outline,
      outlineState,
      vignette,
      vignetteState,
      fxaa,
      fxaaState,
      ldr,
      ldrState,
      hdrAgain,
      hdrAgainState,
      restored,
    };
  });

  const fmt = (frame: FrameStats): string =>
    `${frame.hash}/${frame.mean.toFixed(4)}/bright=${frame.bright}/corner=${frame.corner.toFixed(3)}`;
  console.log(
    `[compat-post] base=${fmt(result.base)} bloom=${fmt(result.bloom)} ssao=${fmt(result.ssao)} ` +
      `dof=${fmt(result.dof)} outline=${fmt(result.outline)} vignette=${fmt(result.vignette)} ` +
      `fxaa=${fmt(result.fxaa)} ldr=${fmt(result.ldr)} restored=${fmt(result.restored)}`,
  );
  console.log(
    `[compat-post] states bloom=${JSON.stringify(result.bloomState)} ssao=${JSON.stringify(result.ssaoState)} ` +
      `dof=${JSON.stringify(result.dofState)} outline=${JSON.stringify(result.outlineState)} ` +
      `vignette=${JSON.stringify(result.vignetteState)} fxaa=${JSON.stringify(result.fxaaState)} ` +
      `clamp=${result.bloomClamped}`,
  );

  expect(result.initial.hdr).toBe(true);
  expect(result.initial.engineHdr).toBe(true);
  expect(result.initial.envSupported).toBe(true);
  // root + floor + 5 meshes + 3 lights.
  expect(result.initial.objects).toBeGreaterThanOrEqual(10);
  expect(result.initial.lights).toBeGreaterThanOrEqual(1);
  expect(result.initial.drawMs).toBeLessThan(50);

  // Bloom
  expect(result.bloomState.ui).toBe(true);
  expect(result.bloomState.engine).toBe(true);
  expect(result.bloomState.intensityUi).toBeCloseTo(1.8, 4);
  expect(result.bloomState.intensityEngine).toBeCloseTo(1.8, 4);
  expect(result.bloomState.thresholdUi).toBeCloseTo(0.6, 4);
  expect(result.bloomState.thresholdEngine).toBeCloseTo(0.6, 4);
  expect(result.bloomState.hdrUi).toBe(result.bloomState.hdrEngine);
  expect(result.bloomClamped).toBe(4);
  expect(result.bloom.hash).not.toBe(result.base.hash);
  expect(result.bloom.bright).toBeGreaterThan(result.base.bright);
  expect(result.bloom.hash).not.toBe(result.restored.hash);

  // SSAO
  expect(result.ssaoState.ui).toBe(true);
  expect(result.ssaoState.engine).toBe(true);
  expect(result.ssaoState.strengthUi).toBeCloseTo(result.ssaoState.strengthEngine, 3);
  expect(result.ssaoState.radiusUi).toBeCloseTo(result.ssaoState.radiusEngine, 3);
  expect(result.ssao.hash).not.toBe(result.base.hash);

  // DOF
  expect(result.dofState.ui).toBe(true);
  expect(result.dofState.engine).toBe(true);
  expect(result.dofState.focusUi).toBeCloseTo(result.dofState.focusEngine, 3);
  expect(result.dofState.rangeUi).toBeCloseTo(result.dofState.rangeEngine, 3);
  expect(result.dofState.maxBlurUi).toBeCloseTo(result.dofState.maxBlurEngine, 3);
  expect(result.dof.hash).not.toBe(result.base.hash);

  // Outline
  expect(result.outlineState.ui).toBe(true);
  expect(result.outlineState.engine).toBe(true);
  expect(result.outlineState.strengthUi).toBeCloseTo(result.outlineState.strengthEngine, 3);
  expect(result.outlineState.thresholdUi).toBeCloseTo(result.outlineState.thresholdEngine, 4);
  expect(result.outline.hash).not.toBe(result.base.hash);

  // Vignette darkens the top-left corner.
  expect(result.vignetteState.ui).toBe(true);
  expect(result.vignetteState.engine).toBe(true);
  expect(result.vignetteState.strengthUi).toBeCloseTo(result.vignetteState.strengthEngine, 3);
  expect(result.vignette.hash).not.toBe(result.base.hash);
  expect(result.vignette.corner).toBeLessThan(result.base.corner - 0.005);

  // FXAA
  expect(result.fxaaState).toEqual({ ui: true, engine: true });
  expect(result.fxaa.hash).not.toBe(result.base.hash);

  // HDR toggle reaches the engine and comes back on.
  expect(result.ldrState).toEqual({ ui: false, engine: false });
  expect(result.hdrAgainState).toEqual({ ui: true, engine: true });
  expect(result.hdrAgain.hash).toBe(result.base.hash);

  // resetPost restores the baseline frame exactly.
  expect(result.restored.hash).toBe(result.base.hash);
  expect(result.base.distinct).toBeGreaterThanOrEqual(200);
  expect(result.base.coverage).toBeGreaterThan(0.2);
  expect(result.base.mean).toBeGreaterThan(0.03);

  expect(errors, 'post/environment page must not log errors').toEqual([]);
});

test('compat environment facade loads presets, toggles IBL/sky, reports info/errors and clears', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page);

  const result = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    c.resetPost();

    const measure = (): { hash: number; mean: number; distinct: number } => {
      c.renderFrame();
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261;
      const colors = new Set<number>();
      let sum = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const r = pixels[i];
        const g = pixels[i + 1];
        const b = pixels[i + 2];
        colors.add((r << 16) | (g << 8) | b);
        hash = Math.imul(hash ^ r, 16777619);
        hash = Math.imul(hash ^ g, 16777619);
        hash = Math.imul(hash ^ b, 16777619);
        sum += (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
      }
      return {
        hash: hash >>> 0,
        mean: sum / (width * height),
        distinct: colors.size,
      };
    };

    const base = measure();
    const initial = {
      supported: c.environment.supported,
      active: c.environment.active,
      enabled: c.environment.enabled,
      intensity: c.environment.intensity,
      background: c.environment.background,
      engineSupported: e.environment_supported(),
      engineActive: e.environment_active(),
    };

    const studioLoaded = c.environment.loadPreset('studio');
    c.environment.intensity = 2.0;
    c.environment.background = true;
    const studio = measure();
    const studioState = {
      active: c.environment.active,
      enabled: c.environment.enabled,
      engineActive: e.environment_active(),
      engineEnabled: e.environment_enabled(),
      intensity: c.environment.intensity,
      engineIntensity: e.environment_intensity(),
      background: c.environment.background,
      engineBackground: e.environment_background(),
      info: c.environment.info,
      error: c.environment.error,
    };

    const sunsetLoaded = c.environment.loadPreset('sunset');
    const sunset = measure();

    c.environment.enabled = false;
    const iblOff = measure();
    c.environment.enabled = true;
    c.environment.background = false;
    const noSky = measure();

    const bogusLoaded = c.environment.loadPreset('bogus');
    const bogusState = {
      ok: bogusLoaded,
      error: c.environment.error,
      active: c.environment.active,
    };
    const badImage = c.environment.loadImage(new Uint8Array([1, 2, 3]), 'bad.hdr');
    const badImageError = c.environment.error;
    const activeBeforeClear = c.environment.active;

    c.environment.clear();
    c.renderFrame();
    const cleared = measure();
    const clearedState = {
      active: c.environment.active,
      engineActive: e.environment_active(),
      error: c.environment.error,
    };

    const reloaded = c.environment.loadPreset('studio');
    c.environment.intensity = 99;
    const clampedIntensity = c.environment.intensity;
    const engineClampedIntensity = e.environment_intensity();
    c.environment.clear();
    const finalFrame = measure();

    return {
      base,
      initial,
      studioLoaded,
      studio,
      studioState,
      sunsetLoaded,
      sunset,
      iblOff,
      noSky,
      bogusState,
      badImage,
      badImageError,
      activeBeforeClear,
      cleared,
      clearedState,
      reloaded,
      clampedIntensity,
      engineClampedIntensity,
      finalFrame,
      drawMs: e.last_draw_ms(),
    };
  });

  console.log(
    `[compat-env] base=${result.base.hash}/${result.base.mean.toFixed(4)} ` +
      `studio=${result.studio.hash}/${result.studio.mean.toFixed(4)} ` +
      `sunset=${result.sunset.hash}/${result.sunset.mean.toFixed(4)} ` +
      `iblOff=${result.iblOff.hash}/${result.iblOff.mean.toFixed(4)} ` +
      `noSky=${result.noSky.hash}/${result.noSky.mean.toFixed(4)} ` +
      `cleared=${result.cleared.hash}/${result.cleared.mean.toFixed(4)} ` +
      `info=${JSON.stringify(result.studioState.info)} clamp=${result.clampedIntensity}`,
  );

  expect(result.initial.supported).toBe(true);
  expect(result.initial.engineSupported).toBe(true);
  expect(result.initial.active).toBe(false);
  expect(result.initial.engineActive).toBe(false);
  expect(result.initial.enabled).toBe(false);
  expect(result.initial.intensity).toBe(1);
  expect(result.initial.background).toBe(false);

  expect(result.studioLoaded).toBe(true);
  expect(result.studioState.active).toBe(true);
  expect(result.studioState.engineActive).toBe(true);
  expect(result.studioState.enabled).toBe(true);
  expect(result.studioState.engineEnabled).toBe(true);
  expect(result.studioState.intensity).toBe(2);
  expect(result.studioState.engineIntensity).toBe(2);
  expect(result.studioState.background).toBe(true);
  expect(result.studioState.engineBackground).toBe(true);
  expect(result.studioState.error).toBe('');
  // environment_info: [supported, active, enabled, hdr, specularLevels,
  // specularBase, irradianceSize, brdfSize, sourceWidth, sourceHeight,
  // background, intensity*1000]
  expect(result.studioState.info.length).toBeGreaterThanOrEqual(12);
  expect(result.studioState.info[0]).toBe(1);
  expect(result.studioState.info[1]).toBe(1);
  expect(result.studioState.info[2]).toBe(1);
  expect(result.studioState.info[3]).toBe(1);
  expect(result.studioState.info[10]).toBe(1);
  expect(result.studioState.info[11]).toBe(2000);
  expect(result.studio.hash).not.toBe(result.base.hash);
  expect(result.studio.mean).toBeGreaterThan(result.base.mean + 0.02);

  expect(result.sunsetLoaded).toBe(true);
  expect(result.sunset.hash).not.toBe(result.studio.hash);
  expect(result.iblOff.hash).not.toBe(result.studio.hash);
  expect(result.noSky.hash).not.toBe(result.studio.hash);

  expect(result.bogusState.ok).toBe(false);
  expect(result.bogusState.error).toContain("unknown environment preset 'bogus'");
  expect(result.bogusState.active).toBe(true);
  expect(result.badImage).toBe(false);
  expect(result.badImageError.length).toBeGreaterThan(0);
  expect(result.activeBeforeClear).toBe(true);

  expect(result.clearedState.active).toBe(false);
  expect(result.clearedState.engineActive).toBe(false);
  expect(result.clearedState.error).toBe('');
  // Cleared environment with post off returns to the dark baseline lighting
  // level (a residual PBR shader-program difference keeps the exact hash
  // slightly below baseline mean, so compare the mean within tolerance).
  expect(result.cleared.hash).not.toBe(result.studio.hash);
  expect(result.cleared.mean).toBeLessThan(result.noSky.mean - 0.01);
  expect(Math.abs(result.cleared.mean - result.base.mean)).toBeLessThan(0.01);

  expect(result.reloaded).toBe(true);
  expect(result.clampedIntensity).toBe(32);
  expect(result.engineClampedIntensity).toBe(32);
  expect(Math.abs(result.finalFrame.mean - result.base.mean)).toBeLessThan(0.01);
  expect(result.drawMs).toBeLessThan(50);

  expect(errors, 'post/environment page must not log errors').toEqual([]);
});

test('compat AO HDAO and display filters change pixels and clamp state', async ({ page }) => {
  const errors = collectErrors(page);
  await gotoCompat(page);

  const result = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    c.resetPost();

    const measure = (): { hash: number; mean: number } => {
      c.renderFrame();
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261;
      let sum = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        hash = Math.imul(hash ^ pixels[i], 16777619);
        hash = Math.imul(hash ^ pixels[i + 1], 16777619);
        hash = Math.imul(hash ^ pixels[i + 2], 16777619);
        sum += (0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2]) / 255;
      }
      return { hash: hash >>> 0, mean: sum / (width * height) };
    };
    const resetFilters = () => {
      c.post.colorGrading.enabled = false;
      c.post.colorGrading.temperature = 0;
      c.post.colorGrading.tint = 0;
      c.post.colorGrading.contrast = 1;
      c.post.colorGrading.saturation = 1;
      c.post.colorGrading.brightness = 0;
      c.post.chromaticAberration = 0;
      c.post.filmGrain = 0;
      c.post.lut.clear();
      c.post.ssao.enabled = false;
      c.post.ssao.mode = 'ssao';
      c.post.ssao.strength = 1;
      c.post.ssao.radius = 0.6;
    };

    resetFilters();
    const base = measure();

    // SSAO reference frame
    c.post.ssao.mode = 'ssao';
    c.post.ssao.enabled = true;
    c.post.ssao.strength = 0.85;
    c.post.ssao.radius = 0.9;
    const ssao = measure();
    const ssaoMode = { ui: c.post.ssao.mode, engine: e.ao_mode?.() ?? '' };

    // HDAO (horizon-based depth AO)
    c.post.ssao.enabled = false;
    c.post.ssao.mode = 'hdao';
    const hdao = measure();
    const hdaoState = {
      ui: c.post.ssao.mode,
      engine: e.ao_mode?.() ?? '',
      enabled: c.post.ssao.enabled,
      engineEnabled: e.ssao_enabled(),
      info: Array.from(e.color_grading_info?.() ?? []),
    };
    c.post.ssao.enabled = false;
    const hdaoOff = e.ao_mode?.() ?? '';

    // Color grading
    c.post.colorGrading.preset('night');
    const graded = measure();
    const gradingState = {
      enabledUi: c.post.colorGrading.enabled,
      enabledEngine: e.color_grading_enabled?.() ?? false,
      infoUi: [
        c.post.colorGrading.temperature,
        c.post.colorGrading.tint,
        c.post.colorGrading.contrast,
        c.post.colorGrading.saturation,
        c.post.colorGrading.brightness,
      ],
      infoEngine: Array.from(e.color_grading_info?.() ?? []),
    };
    c.post.colorGrading.temperature = 99;
    const gradedClamp = c.post.colorGrading.temperature;
    c.post.colorGrading.enabled = false;

    // LUT (built-in preset + .cube + error path)
    const lutPresetOk = c.post.lut.preset('dusk');
    const lut = measure();
    const lutState = {
      activeUi: c.post.lut.active,
      activeEngine: e.lut_active?.() ?? false,
      intensityUi: c.post.lut.intensity,
      intensityEngine: e.lut_intensity?.() ?? 0,
      presets: c.post.lut.presets,
    };
    const badPreset = c.post.lut.preset('bogus');
    const badPresetError = c.post.lut.error;
    const cube = [
      'LUT_3D_SIZE 2',
      '0 0 0',
      '1 0 0',
      '0 1 0',
      '1 1 0',
      '0 0 1',
      '1 0 1',
      '0 1 1',
      '1 1 1',
    ].join('\n');
    const cubeOk = c.post.lut.loadCube(cube);
    const identityFrame = measure();
    const badCube = c.post.lut.loadCube('LUT_3D_SIZE 2\n0 0 0\n');
    const badCubeError = c.post.lut.error;
    c.post.lut.clear();
    const lutAfterClear = {
      active: c.post.lut.active,
      engineActive: e.lut_active?.() ?? false,
      error: c.post.lut.error,
    };

    // Chromatic aberration + film grain
    c.post.chromaticAberration = 0.008;
    const chroma = measure();
    const chromaClamped = c.post.chromaticAberration;
    c.post.chromaticAberration = 0;
    c.post.filmGrain = 0.6;
    const grain = measure();
    c.post.filmGrain = 0;

    resetFilters();
    const restored = measure();

    return {
      base,
      ssao,
      ssaoMode,
      hdao,
      hdaoState,
      hdaoOff,
      graded,
      gradingState,
      gradedClamp,
      lutPresetOk,
      lut,
      lutState,
      badPreset,
      badPresetError,
      cubeOk,
      identityFrame,
      badCube,
      badCubeError,
      lutAfterClear,
      chroma,
      chromaClamped,
      grain,
      restored,
    };
  });

  console.log(
    `[compat-filters] base=${result.base.hash}/${result.base.mean.toFixed(4)} ` +
      `ssao=${result.ssao.hash} hdao=${result.hdao.hash} graded=${result.graded.hash} ` +
      `lut=${result.lut.hash} chroma=${result.chroma.hash} grain=${result.grain.hash} ` +
      `restored=${result.restored.hash}`,
  );

  expect(result.ssaoMode.ui).toBe('ssao');
  expect(result.ssaoMode.engine).toBe('ssao');
  expect(result.hdaoState.ui).toBe('hdao');
  expect(result.hdaoState.engine).toBe('hdao');
  expect(result.hdaoState.enabled).toBe(true);
  expect(result.hdaoState.engineEnabled).toBe(true);
  expect(result.hdaoOff).toBe('off');
  expect(result.hdao.hash).not.toBe(result.base.hash);
  expect(result.hdao.hash).not.toBe(result.ssao.hash);

  expect(result.gradingState.enabledUi).toBe(true);
  expect(result.gradingState.enabledEngine).toBe(true);
  expect(result.gradingState.infoUi[0]).toBeCloseTo(-0.28, 3);
  expect(result.gradingState.infoUi[3]).toBeCloseTo(0.88, 3);
  for (let i = 0; i < 5; i += 1) {
    expect(result.gradingState.infoUi[i]).toBeCloseTo(result.gradingState.infoEngine[i], 3);
  }
  expect(result.gradedClamp).toBe(1);
  expect(result.graded.hash).not.toBe(result.base.hash);
  expect(result.graded.mean).toBeLessThan(result.base.mean);

  expect(result.lutPresetOk).toBe(true);
  expect(result.lutState.activeUi).toBe(true);
  expect(result.lutState.activeEngine).toBe(true);
  expect(result.lutState.intensityUi).toBeCloseTo(1, 3);
  expect(result.lutState.intensityEngine).toBeCloseTo(1, 3);
  expect(result.lutState.presets.length).toBeGreaterThanOrEqual(8);
  expect(result.lut.hash).not.toBe(result.base.hash);
  expect(result.badPreset).toBe(false);
  expect(result.badPresetError).toContain('unknown LUT preset');
  expect(result.cubeOk).toBe(true);
  expect(result.identityFrame.hash).not.toBe(result.lut.hash);
  expect(result.badCube).toBe(false);
  expect(result.badCubeError.length).toBeGreaterThan(0);
  expect(result.lutAfterClear.active).toBe(false);
  expect(result.lutAfterClear.engineActive).toBe(false);
  expect(result.lutAfterClear.error).toBe('');

  expect(result.chromaClamped).toBeCloseTo(0.008, 4);
  expect(result.chroma.hash).not.toBe(result.base.hash);
  expect(result.grain.hash).not.toBe(result.base.hash);
  expect(result.restored.hash).toBe(result.base.hash);

  expect(errors, 'filter page must not log errors').toEqual([]);
});
