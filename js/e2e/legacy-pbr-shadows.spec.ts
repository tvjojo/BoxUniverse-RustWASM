import { expect, test } from '@playwright/test';

/**
 * Pixel-level proof that the legacy TypeScript path renders Cook-Torrance GGX
 * PBR and a directional shadow map, not the old unlit basic shader.
 */

const PBR_DEMO = 'examples/wasm/pbr-shadows.html';

async function boot(page: import('@playwright/test').Page, rel: string) {
  const errors: string[] = [];
  const missing: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error' && !m.location()?.url?.endsWith('/favicon.ico')) {
      errors.push(m.text());
    }
  });
  page.on('response', (r) => {
    if (r.status() >= 400 && !r.url().endsWith('/favicon.ico')) missing.push(`${r.status()} ${r.url()}`);
  });
  await page.goto('/' + rel, { waitUntil: 'domcontentloaded' });
  await page.waitForTimeout(700);
  return { errors, missing };
}

/** Render one frame and read back canvas pixels in the same synchronous task. */
async function sampleFrame(page: import('@playwright/test').Page): Promise<{ mean: number; colors: number }> {
  return page.evaluate(() => {
    const canvas = document.querySelector('canvas') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const w = canvas.width;
    const h = canvas.height;
    const buf = new Uint8Array(w * h * 4);
    const engine = (window as any).__pbrDemo.engine;
    engine.render();
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
    let sum = 0;
    const colors = new Set<number>();
    for (let i = 0; i < buf.length; i += 4) {
      sum += buf[i] + buf[i + 1] + buf[i + 2];
      if (i % 16 === 0) colors.add((buf[i] << 16) | (buf[i + 1] << 8) | buf[i + 2]);
    }
    return { mean: sum / (w * h * 3), colors: colors.size };
  });
}

test('legacy TS PBR/shadows demo boots with a real PBR + shadow pipeline', async ({ page }) => {
  const { errors, missing } = await boot(page, PBR_DEMO);
  expect(missing).toEqual([]);
  expect(errors).toEqual([]);
  await page.waitForFunction(() => !!(window as any).__pbrDemo);

  const stats = await page.evaluate(() => (window as any).__pbrDemo.getStats());
  expect(stats.hasPbr).toBe(true);
  expect(stats.enabled).toBe(true);
  expect(stats.size).toBe(1024);
  expect(stats.passes).toBe(1);
  expect(stats.lightIndex).toBeGreaterThanOrEqual(0);
});

test('toggling shadows and PBR changes rendered pixels', async ({ page }) => {
  await boot(page, PBR_DEMO);
  await page.waitForFunction(() => !!(window as any).__pbrDemo);

  const baseline = await sampleFrame(page);
  expect(baseline.colors).toBeGreaterThan(200);

  await page.evaluate(() => (window as any).__pbrDemo.setShadows(false));
  const noShadow = await sampleFrame(page);
  expect(Math.abs(noShadow.mean - baseline.mean)).toBeGreaterThan(0.5);
  expect(noShadow.colors).not.toBe(baseline.colors);

  await page.evaluate(() => (window as any).__pbrDemo.setShadows(true));
  await page.evaluate(() => (window as any).__pbrDemo.setPbr(false));
  const noPbr = await sampleFrame(page);
  expect(Math.abs(noPbr.mean - baseline.mean)).toBeGreaterThan(5);

  await page.evaluate(() => (window as any).__pbrDemo.setPbr(true));
  await page.evaluate(() => (window as any).__pbrDemo.setHeroMaterial(0, 1));
  const rough = await sampleFrame(page);
  await page.evaluate(() => (window as any).__pbrDemo.setHeroMaterial(1, 0.05));
  const metallic = await sampleFrame(page);
  expect(Math.abs(metallic.mean - rough.mean)).toBeGreaterThan(0.5);
});

test('existing historical demos render through PBR + shadows without errors', async ({ page }) => {
  for (const rel of [
    'examples/wasm/basic.html',
    'examples/wasm/materials.html',
    'examples/wasm/shadows.html',
    'examples/wasm/material-system.html',
    'examples/wasm/lighting-models.html',
  ]) {
    const { errors, missing } = await boot(page, rel);
    expect(missing, `network failures on ${rel}`).toEqual([]);
    expect(errors, `console/page errors on ${rel}`).toEqual([]);
    const stats = await page.evaluate(() => {
      const ns = (window as any).BoxEngine;
      const engine = ns?.BoxEngine?.lastInstance || ns?.lastInstance || (window as any).engine;
      return engine && engine.getShadowStats ? engine.getShadowStats() : null;
    });
    expect(stats, `shadow stats on ${rel}`).not.toBeNull();
    expect(stats!.hasPbr, `PBR shader on ${rel}`).toBe(true);
    expect(stats!.enabled, `shadow map on ${rel}`).toBe(true);
  }
});
