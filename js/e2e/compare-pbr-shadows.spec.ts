import { expect, test, type Page } from '@playwright/test';

/**
 * Verifies the side-by-side Rust WASM vs legacy TS WebGL2 comparison page:
 * both paths boot, share the same controls, and respond with real pixel changes.
 */

const COMPARE = 'examples/compare/pbr-shadows.html';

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
  await page.goto('/' + COMPARE, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => !!(window as any).__compare && (window as any).__compare.ready(), null, {
    timeout: 30_000,
  });
  return { errors, missing };
}

test('Rust vs TS compare page boots both WebGL2 paths cleanly', async ({ page }) => {
  const { errors, missing } = await boot(page);
  expect(missing).toEqual([]);
  expect(errors).toEqual([]);

  const s = await page.evaluate(() => (window as any).__compare.sampleBoth());
  expect(s.rust.width).toBe(s.ts.width);
  expect(s.rust.height).toBe(s.ts.height);
  expect(s.rust.colors).toBeGreaterThan(200);
  expect(s.ts.colors).toBeGreaterThan(200);
  expect(s.rustStats.shadows).toBe(true);
  expect(s.rustStats.pbr).toBe(true);
  expect(s.tsStats.hasPbr).toBe(true);
  expect(s.tsStats.enabled).toBe(true);
  expect(s.rustStats.shadowCascades).toBeGreaterThanOrEqual(1);
  expect(s.tsStats.size).toBe(1024);
});

test('controls synchronize both paths and change rendered pixels', async ({ page }) => {
  await boot(page);
  const baseline = await page.evaluate(() => (window as any).__compare.sampleBoth());

  await page.getByRole('button', { name: '方向光阴影：开启' }).click();
  const noShadow = await page.evaluate(() => (window as any).__compare.sampleBoth());
  expect(noShadow.rustStats.shadows).toBe(false);
  expect(noShadow.tsStats.enabled).toBe(false);
  expect(noShadow.rust.mean).toBeGreaterThan(baseline.rust.mean + 0.5);
  expect(noShadow.ts.mean).toBeGreaterThan(baseline.ts.mean + 0.5);

  await page.getByRole('button', { name: '方向光阴影：关闭' }).click();
  await page.getByRole('button', { name: 'PBR：开启' }).click();
  const noPbr = await page.evaluate(() => (window as any).__compare.sampleBoth());
  expect(noPbr.rustStats.pbr).toBe(false);
  // TS hasPbr reports shader availability, not the runtime toggle; prove the
  // toggle through rendered pixels instead.
  expect(Math.abs(noPbr.rust.mean - baseline.rust.mean)).toBeGreaterThan(0.5);
  expect(Math.abs(noPbr.ts.mean - baseline.ts.mean)).toBeGreaterThan(5);

  await page.getByRole('button', { name: 'PBR：关闭' }).click();
  await page.evaluate(() => (window as any).__compare.apply({ metallic: 0, roughness: 1 }));
  const rough = await page.evaluate(() => (window as any).__compare.sampleBoth());
  await page.evaluate(() => (window as any).__compare.apply({ metallic: 1, roughness: 0.05 }));
  const glossy = await page.evaluate(() => (window as any).__compare.sampleBoth());
  expect(Math.abs(glossy.rust.mean - rough.rust.mean)).toBeGreaterThan(0.2);
  expect(Math.abs(glossy.ts.mean - rough.ts.mean)).toBeGreaterThan(0.2);
});

test('benchmark button measures both paths and restores state', async ({ page }) => {
  await boot(page);
  const before = await page.evaluate(() => (window as any).__compare.getState());
  await page.getByRole('button', { name: '运行量化对比' }).click();
  const rows = await page.locator('#benchTable tr').count();
  expect(rows).toBe(5);
  expect(await page.evaluate(() => (window as any).__compare.getState())).toEqual(before);
});
