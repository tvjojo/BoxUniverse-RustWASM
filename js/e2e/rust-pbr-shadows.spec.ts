import { expect, test, type Page } from '@playwright/test';

/**
 * Pixel-level proof that the Rust/WASM WebGL2 renderer draws Cook-Torrance GGX
 * PBR and directional CSM shadows, and that both pipelines respond to runtime
 * toggles and material parameters.
 */

const PBR_DEMO = 'examples/rust/pbr-shadows.html';

type Sample = { width: number; height: number; mean: number; colors: number; dark: number };

async function boot(page: Page) {
  const errors: string[] = [];
  const missing: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error' && !m.location()?.url?.endsWith('/favicon.ico')) errors.push(m.text());
  });
  page.on('response', (r) => {
    if (r.status() >= 400 && !r.url().endsWith('/favicon.ico')) missing.push(`${r.status()} ${r.url()}`);
  });
  await page.goto('/' + PBR_DEMO, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => !!(window as any).__pbrShadows, null, { timeout: 30_000 });
  return { errors, missing };
}

/** Render one frame and read pixels back in the same synchronous task. */
async function sample(page: Page): Promise<Sample> {
  return page.evaluate(() => {
    const engine = (window as any).__boxengine;
    engine.render(performance.now());
    const canvas = document.getElementById('canvas3d') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const w = gl.drawingBufferWidth;
    const h = gl.drawingBufferHeight;
    const pixels = new Uint8Array(w * h * 4);
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    const colors = new Set<number>();
    let dark = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      sum += lum;
      if (lum < 60) dark += 1;
      if (i % 16 === 0) colors.add((pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2]);
    }
    return { width: w, height: h, mean: +(sum / (w * h)).toFixed(3), colors: colors.size, dark };
  });
}

test('Rust PBR/shadows demo boots with the real PBR + CSM pipeline', async ({ page }) => {
  const { errors, missing } = await boot(page);
  expect(missing).toEqual([]);
  expect(errors).toEqual([]);

  const stats = await page.evaluate(() => (window as any).__pbrShadows.getStats());
  expect(stats.shadows).toBe(true);
  expect(stats.shadowCascades).toBeGreaterThanOrEqual(1);
  expect(stats.pbr).toBe(true);
  expect(stats.heroShade).toBe('standard');
  expect(stats.toneMapping).toBe('aces');
  expect(stats.draws).toBeGreaterThan(0);
  expect(stats.metallic).toBeCloseTo(0.9, 2);
  expect(stats.roughness).toBeCloseTo(0.2, 2);
});

test('toggling Rust shadows and PBR changes rendered pixels', async ({ page }) => {
  await boot(page);
  const baseline = await sample(page);
  expect(baseline.colors).toBeGreaterThan(200);

  await page.evaluate(() => (window as any).__pbrShadows.setShadows(false));
  const noShadow = await sample(page);
  expect(noShadow.mean, 'disabling shadows must brighten the frame').toBeGreaterThan(baseline.mean + 0.5);
  expect(baseline.dark - noShadow.dark, 'shadows must darken a substantial pixel area').toBeGreaterThan(1000);
  expect(noShadow.colors).not.toBe(baseline.colors);

  await page.evaluate(() => (window as any).__pbrShadows.setShadows(true));
  await page.evaluate(() => (window as any).__pbrShadows.setPbr(false));
  const noPbr = await sample(page);
  expect(Math.abs(noPbr.mean - baseline.mean)).toBeGreaterThan(1);
  expect((await page.evaluate(() => (window as any).__pbrShadows.getStats())).heroShade).toBe('lambert');

  await page.evaluate(() => (window as any).__pbrShadows.setPbr(true));
  expect((await page.evaluate(() => (window as any).__pbrShadows.getStats())).heroShade).toBe('standard');
});

test('Rust PBR metallic and roughness parameters change rendered pixels', async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__pbrShadows.setHeroMaterial(0, 1));
  const rough = await sample(page);
  await page.evaluate(() => (window as any).__pbrShadows.setHeroMaterial(1, 0.05));
  const glossy = await sample(page);
  expect(Math.abs(glossy.mean - rough.mean)).toBeGreaterThan(0.5);
  expect(glossy.colors).not.toBe(rough.colors);
});
