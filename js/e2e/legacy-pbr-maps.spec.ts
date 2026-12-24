import { expect, test } from '@playwright/test';

/**
 * Pixel-level proof that the legacy TypeScript PBR path binds every material
 * map slot (albedo, normal, roughness, metallic, emissive, occlusion) with
 * independent UV transforms, normalScale and occlusionStrength.
 */

const DEMO = 'examples/wasm/pbr-maps.html';
const SLOTS = ['albedo', 'normal', 'roughness', 'metallic', 'emissive', 'occlusion'] as const;

async function boot(page: import('@playwright/test').Page) {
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
  await page.goto('/' + DEMO, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => !!(window as any).__pbrMapsDemo);
  return { errors, missing };
}

interface Sample {
  mean: number;
  colors: number;
  sum: number;
}

async function sampleFrame(page: import('@playwright/test').Page): Promise<Sample> {
  return page.evaluate(() => {
    const canvas = document.querySelector('canvas') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const w = canvas.width;
    const h = canvas.height;
    const buf = new Uint8Array(w * h * 4);
    (window as any).__pbrMapsDemo.engine.render();
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
    let sum = 0;
    const colors = new Set<number>();
    for (let i = 0; i < buf.length; i += 4) {
      sum += buf[i] + buf[i + 1] + buf[i + 2];
      if (i % 16 === 0) colors.add((buf[i] << 16) | (buf[i + 1] << 8) | buf[i + 2]);
    }
    return { mean: sum / (w * h * 3), colors: colors.size, sum };
  });
}

function delta(a: Sample, b: Sample): number {
  return Math.abs(a.mean - b.mean) + Math.abs(a.colors - b.colors);
}

test('all six PBR texture slots bind without errors', async ({ page }) => {
  const { errors, missing } = await boot(page);
  expect(missing).toEqual([]);
  expect(errors).toEqual([]);

  const stats = await page.evaluate(() => (window as any).__pbrMapsDemo.getStats());
  expect(stats.shadow.hasPbr).toBe(true);
  expect(stats.shadow.enabled).toBe(true);
  expect(stats.shadow.passes).toBe(1);
  // 6 hero maps + ground albedo + pillar albedo/normal (all distinct instances).
  expect(stats.texture.boundTextures).toBe(9);
  for (const slot of SLOTS) {
    expect(stats.texture.slots[slot], `${slot} should be bound`).toBe(true);
  }
});

test('each PBR map slot measurably changes rendered pixels when toggled', async ({ page }) => {
  await boot(page);
  const baseline = await sampleFrame(page);

  for (const slot of SLOTS) {
    await page.evaluate((s) => (window as any).__pbrMapsDemo.toggleSlot(s, false), slot);
    const off = await sampleFrame(page);
    expect(delta(baseline, off), `${slot} toggle should alter pixels`).toBeGreaterThan(1);

    const stats = await page.evaluate(() => (window as any).__pbrMapsDemo.getStats());
    expect(stats.texture.slots[slot], `${slot} should unbind`).toBe(false);

    await page.evaluate((s) => (window as any).__pbrMapsDemo.toggleSlot(s, true), slot);
    const back = await sampleFrame(page);
    expect(delta(baseline, back), `${slot} should restore the baseline`).toBeLessThan(1);
  }
});

test('UV repeat, normalScale and occlusionStrength drive the PBR maps', async ({ page }) => {
  await boot(page);
  const baseline = await sampleFrame(page);

  await page.evaluate(() => (window as any).__pbrMapsDemo.setRepeat(1));
  const repeat1 = await sampleFrame(page);
  await page.evaluate(() => (window as any).__pbrMapsDemo.setRepeat(4));
  const repeat4 = await sampleFrame(page);
  expect(delta(repeat1, repeat4)).toBeGreaterThan(2);

  await page.evaluate(() => (window as any).__pbrMapsDemo.setRepeat(2));
  await page.evaluate(() => (window as any).__pbrMapsDemo.setNormalScale(0));
  const flatNormal = await sampleFrame(page);
  expect(delta(baseline, flatNormal)).toBeGreaterThan(1);

  await page.evaluate(() => (window as any).__pbrMapsDemo.setNormalScale(1));
  await page.evaluate(() => (window as any).__pbrMapsDemo.setOcclusionStrength(0));
  const noAo = await sampleFrame(page);
  expect(delta(baseline, noAo)).toBeGreaterThan(0.5);
});

test('multi-map PBR composes with shadows and PBR toggles', async ({ page }) => {
  await boot(page);
  const baseline = await sampleFrame(page);

  await page.evaluate(() => (window as any).__pbrMapsDemo.setShadows(false));
  const noShadow = await sampleFrame(page);
  expect(Math.abs(noShadow.mean - baseline.mean)).toBeGreaterThan(0.3);

  await page.evaluate(() => (window as any).__pbrMapsDemo.setShadows(true));
  await page.evaluate(() => (window as any).__pbrMapsDemo.setPbr(false));
  const noPbr = await sampleFrame(page);
  expect(Math.abs(noPbr.mean - baseline.mean)).toBeGreaterThan(5);
});
