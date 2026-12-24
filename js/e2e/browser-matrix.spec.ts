import { expect, test, type Page } from '@playwright/test';

/**
 * P6-3 release browser matrix: a deliberately small, deterministic subset that
 * proves the Rust renderer, BatchedMesh and the three.js façade all produce
 * pixels with the browser that Playwright selected via `PW_BROWSER`.
 *
 *   PW_BROWSER=chromium npx playwright test e2e/browser-matrix.spec.ts
 *   PW_BROWSER=firefox  npx playwright test e2e/browser-matrix.spec.ts
 *   PW_BROWSER=webkit   npx playwright test e2e/browser-matrix.spec.ts
 *
 * The default local channel remains system Edge (`npm run test:e2e`).
 */

interface MatrixEngine {
  render(ms: number): void;
  renderer_name(): string;
  last_draw_ms(): number;
}

interface BatchReport {
  mode: string;
  draws: number;
  batchCount: number;
  instances: number;
  details: Record<string, { instances: number }>;
  error: string;
}

declare global {
  interface Window {
    __boxengine?: MatrixEngine;
    __batched?: { report(): BatchReport };
    __compat?: {
      renderer: {
        render(scene: unknown, camera: unknown): void;
        info: { render: { calls: number; frame: number } };
      };
      scene: unknown;
      camera: unknown;
    };
  }
}

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  return errors;
}

async function pixelStats(page: Page): Promise<{
  version: string;
  glRenderer: string;
  distinct: number;
  coverage: number;
  engineRenderer: string;
}> {
  return page.evaluate(() => {
    const engine = window.__boxengine;
    const canvas = document.getElementById('stage') as HTMLCanvasElement | null;
    if (!engine || !canvas) throw new Error('engine or #stage missing');
    engine.render(performance.now());
    const gl = canvas.getContext('webgl2');
    if (!gl) throw new Error('WebGL2 context unavailable');

    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const counts = new Map<number, number>();
    for (let i = 0; i < pixels.length; i += 4) {
      const key = (pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2];
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    let background = 0;
    for (const count of counts.values()) if (count > background) background = count;

    return {
      version: String(gl.getParameter(gl.VERSION)),
      glRenderer: String(gl.getParameter(gl.RENDERER)),
      distinct: counts.size,
      coverage: (width * height - background) / (width * height),
      engineRenderer: engine.renderer_name(),
    };
  });
}

test('browser matrix: Rust WebGL2 renders real pixels', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/triangle.html?fixed', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__boxengine), null, { timeout: 30_000 });

  const stats = await pixelStats(page);
  console.log(
    `[browser-matrix] ${stats.version} | ${stats.glRenderer} | engine=${stats.engineRenderer} ` +
      `distinct=${stats.distinct} coverage=${(stats.coverage * 100).toFixed(1)}%`,
  );
  expect(stats.version).toMatch(/WebGL 2/);
  expect(stats.engineRenderer.length).toBeGreaterThan(0);
  expect(stats.distinct).toBeGreaterThan(10);
  expect(stats.coverage).toBeGreaterThan(0.03);
  expect(errors, 'page must not log errors').toEqual([]);
});

test('browser matrix: BatchedMesh merges 256 instances into <= 10 draws', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/batched-mesh.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__batched), null, { timeout: 30_000 });

  const report = await page.evaluate(() => window.__batched!.report());
  const totalInstances = Object.values(report.details).reduce(
    (sum, detail) => sum + detail.instances,
    0,
  );
  console.log(
    `[browser-matrix] batched mode=${report.mode} batches=${report.batchCount} ` +
      `instances=${totalInstances} draws=${report.draws}`,
  );
  expect(report.mode).toBe('batched');
  expect(report.batchCount).toBe(4);
  expect(totalInstances).toBe(256);
  expect(report.draws).toBeLessThanOrEqual(10);
  expect(report.error).toBe('');

  const stats = await pixelStats(page);
  expect(stats.distinct).toBeGreaterThan(100);
  expect(errors, 'page must not log errors').toEqual([]);
});

test('browser matrix: three.js façade drives the Rust renderer', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/compat/pbr-room.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__compat), null, { timeout: 30_000 });

  const compat = await page.evaluate(() => {
    const handle = window.__compat!;
    handle.renderer.render(handle.scene, handle.camera);
    const canvas = document.getElementById('stage') as HTMLCanvasElement | null;
    const gl = canvas?.getContext('webgl2');
    return {
      calls: handle.renderer.info.render.calls,
      frame: handle.renderer.info.render.frame,
      webgl2: Boolean(gl),
      version: gl ? String(gl.getParameter(gl.VERSION)) : '',
    };
  });
  console.log(
    `[browser-matrix] compat calls=${compat.calls} frame=${compat.frame} webgl2=${compat.webgl2}`,
  );
  expect(compat.webgl2).toBe(true);
  expect(compat.version).toMatch(/WebGL 2/);
  expect(compat.calls).toBeGreaterThan(0);
  expect(compat.calls).toBeLessThan(100);
  expect(errors, 'page must not log errors').toEqual([]);
});
