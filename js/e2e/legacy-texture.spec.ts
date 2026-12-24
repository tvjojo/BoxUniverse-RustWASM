import { expect, test } from '@playwright/test';

/**
 * Pixel-level proof that the legacy TypeScript PBR shader binds albedo textures
 * and honours UV repeat/offset, rather than ignoring Material.map.
 */

const TEXTURE_DEMO = 'examples/wasm/texture-pbr.html';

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
  await page.goto('/' + TEXTURE_DEMO, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => !!(window as any).__textureDemo);
  return { errors, missing };
}

async function sampleFrame(page: import('@playwright/test').Page): Promise<{ mean: number; colors: number }> {
  return page.evaluate(() => {
    const canvas = document.querySelector('canvas') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const w = canvas.width;
    const h = canvas.height;
    const buf = new Uint8Array(w * h * 4);
    (window as any).__textureDemo.engine.render();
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

test('texture PBR demo boots with albedo textures, PBR and shadows', async ({ page }) => {
  const { errors, missing } = await boot(page);
  expect(missing).toEqual([]);
  expect(errors).toEqual([]);
  const stats = await page.evaluate(() => (window as any).__textureDemo.getStats());
  expect(stats.hasPbr).toBe(true);
  expect(stats.enabled).toBe(true);
  expect(stats.boundTextures).toBe(3);
  expect(stats.passes).toBe(1);
});

test('switching albedo textures and UV repeat changes rendered pixels', async ({ page }) => {
  await boot(page);

  const checker = await sampleFrame(page);
  await page.evaluate(() => (window as any).__textureDemo.setTexture('bricks'));
  const bricks = await sampleFrame(page);
  await page.evaluate(() => (window as any).__textureDemo.setTexture('stripes'));
  const stripes = await sampleFrame(page);
  await page.evaluate(() => (window as any).__textureDemo.setTexture(null));
  const solid = await sampleFrame(page);

  expect(checker.colors).toBeGreaterThan(200);
  expect(Math.abs(bricks.mean - checker.mean) + Math.abs(bricks.colors - checker.colors)).toBeGreaterThan(20);
  expect(Math.abs(stripes.mean - bricks.mean) + Math.abs(stripes.colors - bricks.colors)).toBeGreaterThan(20);
  expect(Math.abs(solid.mean - checker.mean)).toBeGreaterThan(0.5);

  await page.evaluate(() => (window as any).__textureDemo.setTexture('checker'));
  await page.evaluate(() => (window as any).__textureDemo.setRepeat(1));
  const repeat1 = await sampleFrame(page);
  await page.evaluate(() => (window as any).__textureDemo.setRepeat(5));
  const repeat5 = await sampleFrame(page);
  expect(Math.abs(repeat5.mean - repeat1.mean) + Math.abs(repeat5.colors - repeat1.colors)).toBeGreaterThan(5);
});

test('textures compose with PBR and directional shadows', async ({ page }) => {
  await boot(page);
  const baseline = await sampleFrame(page);

  await page.evaluate(() => (window as any).__textureDemo.setShadows(false));
  const noShadow = await sampleFrame(page);
  expect(Math.abs(noShadow.mean - baseline.mean)).toBeGreaterThan(0.3);

  await page.evaluate(() => (window as any).__textureDemo.setShadows(true));
  await page.evaluate(() => (window as any).__textureDemo.setPbr(false));
  const noPbr = await sampleFrame(page);
  expect(Math.abs(noPbr.mean - baseline.mean)).toBeGreaterThan(5);
});
