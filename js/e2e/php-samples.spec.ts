import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import net from 'node:net';
import path from 'node:path';
import { expect, test, type Page } from '@playwright/test';

/**
 * PHP SDK samples end-to-end:
 *
 *   php -S 127.0.0.1:<port> php/examples/router.php
 *
 * Every PHP-generated sample page (basic / boxscene / showcase) must boot the
 * Rust/WASM engine, load its inline `.boxscene` document and put real pixels on
 * its canvas. The gallery must link to working pages in both router and static
 * file modes. The dynamic showcase page additionally drives an inline script
 * that rotates its display group through the engine API.
 */

type PhpWindow = Window & {
  __boxscene?: {
    ok: boolean;
    source?: string;
    errors: Array<{ code: string; path: string; message: string }>;
    warnings: unknown[];
    loadedWarnings: unknown[];
    objectCount: number;
    lightCount: number;
    cameraPosition: number[];
    shadows: boolean;
  };
  __showcase?: { rotationY: number; elapsed: number };
  __boxengine?: {
    render(now: number): void;
    renderer_name(): string;
    last_draw_ms(): number;
    demo(): string;
    scene_stats(): ArrayLike<number>;
    object_count(): number;
    light_count(): number;
  };
};

type PixelStats = {
  width: number;
  height: number;
  distinct: number;
  foreground: number;
  renderer: string;
  drawMs: number;
  demo: string;
};

const repoRoot = path.resolve(__dirname, '..', '..');
const phpAvailable = (() => {
  const probe = spawnSync('php', ['-v'], { encoding: 'utf8', windowsHide: true });
  return !probe.error && probe.status === 0;
})();

async function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      const port = typeof address === 'object' && address ? address.port : 0;
      server.close(() => resolve(port));
    });
  });
}

async function waitForServer(url: string, timeoutMs = 15_000): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  let lastError: unknown = null;
  while (Date.now() < deadline) {
    try {
      const response = await fetch(url);
      if (response.ok) return;
      lastError = new Error(`HTTP ${response.status}`);
    } catch (error) {
      lastError = error;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`PHP server did not become ready: ${String(lastError)}`);
}

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
  });
  return errors;
}

async function readPixelStats(page: Page, canvasId: string): Promise<PixelStats> {
  return page.evaluate((id) => {
    const win = window as PhpWindow;
    const engine = win.__boxengine!;
    const canvas = document.getElementById(id) as HTMLCanvasElement;
    if (!engine || !canvas) throw new Error('engine or canvas missing');

    engine.render(performance.now());
    const gl = canvas.getContext('webgl2');
    if (!gl) throw new Error('no webgl2 context');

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
    for (const n of counts.values()) if (n > background) background = n;

    return {
      width,
      height,
      distinct: counts.size,
      foreground: (width * height - background) / (width * height),
      renderer: engine.renderer_name(),
      drawMs: engine.last_draw_ms(),
      demo: engine.demo(),
    };
  }, canvasId);
}

async function waitForSample(page: Page): Promise<NonNullable<PhpWindow['__boxscene']>> {
  await page.waitForFunction(() => Boolean((window as PhpWindow).__boxscene), null, {
    timeout: 30_000,
  });
  return page.evaluate(() => (window as PhpWindow).__boxscene!);
}

test.describe('PHP SDK samples (router + committed pages)', () => {
  test.skip(!phpAvailable, 'php CLI is not available on PATH');

  let server: ChildProcess | null = null;
  let baseUrl = '';
  let serverLog = '';

  test.beforeAll(async () => {
    const port = await freePort();
    baseUrl = `http://127.0.0.1:${port}`;
    server = spawn('php', ['-S', `127.0.0.1:${port}`, 'php/examples/router.php'], {
      cwd: repoRoot,
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
    });
    server.stdout?.on('data', (chunk) => {
      serverLog += String(chunk);
    });
    server.stderr?.on('data', (chunk) => {
      serverLog += String(chunk);
    });
    await waitForServer(`${baseUrl}/health`);
  });

  test.afterAll(async () => {
    if (!server) return;
    const active = server;
    server = null;
    await new Promise<void>((resolve) => {
      active.once('exit', () => resolve());
      active.kill();
      setTimeout(resolve, 2000);
    });
  });

  const samples = [
    { route: '/basic', canvas: 'basic-stage', objects: 8, lights: 2 },
    { route: '/boxscene', canvas: 'boxscene-stage', objects: 12, lights: 3 },
    { route: '/showcase', canvas: 'showcase-stage', objects: 12, lights: 3 },
  ] as const;

  for (const sample of samples) {
    test(`dynamic PHP page boots and draws: ${sample.route}`, async ({ page }) => {
      const errors = collectErrors(page);
      await page.goto(`${baseUrl}${sample.route}`, { waitUntil: 'load' });
      const hook = await waitForSample(page);

      expect(hook.ok, JSON.stringify(hook.errors, null, 2)).toBe(true);
      expect(hook.source).toBe('php');
      expect(hook.errors).toEqual([]);
      expect(hook.warnings).toEqual([]);
      expect(hook.loadedWarnings).toEqual([]);
      expect(hook.objectCount).toBe(sample.objects);
      expect(hook.lightCount).toBe(sample.lights);
      expect(hook.cameraPosition.every((value) => Number.isFinite(value))).toBe(true);

      const pixels = await readPixelStats(page, sample.canvas);
      console.log(
        `[php:${sample.route}] objects=${hook.objectCount} lights=${hook.lightCount} ` +
          `distinct=${pixels.distinct} foreground=${(pixels.foreground * 100).toFixed(1)}% ` +
          `draw=${pixels.drawMs.toFixed(3)}ms renderer=${pixels.renderer}`,
      );
      expect(pixels.demo).toBe('scene');
      expect(pixels.distinct).toBeGreaterThanOrEqual(8);
      expect(pixels.foreground).toBeGreaterThanOrEqual(0.03);
      expect(pixels.drawMs).toBeLessThan(100);
      expect(errors, `${sample.route} must not log errors`).toEqual([]);
    });
  }

  test('dynamic showcase runs its PHP-injected animation script', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto(`${baseUrl}/showcase`, { waitUntil: 'load' });
    await waitForSample(page);
    await page.waitForFunction(() => Boolean((window as PhpWindow).__showcase), null, {
      timeout: 10_000,
    });
    const first = await page.evaluate(() => (window as PhpWindow).__showcase!.rotationY);
    await page.waitForTimeout(450);
    const second = await page.evaluate(() => (window as PhpWindow).__showcase!.rotationY);
    expect(second).toBeGreaterThan(first + 0.05);
    expect(errors, 'animated showcase must not log errors').toEqual([]);
  });

  test('router gallery links to every sample and serves JSON metadata', async ({ page, request }) => {
    const errors = collectErrors(page);
    await page.goto(`${baseUrl}/`, { waitUntil: 'load' });
    await expect(page.locator('h1')).toHaveText('PHP 生成样例画廊');
    const links = await page.locator('article.card a.open').evaluateAll((nodes) =>
      nodes.map((node) => node.getAttribute('href')),
    );
    expect(links).toEqual(['basic.html', 'boxscene.html', 'showcase.html']);

    // Follow the first card through the router (no client-side router involved).
    await page.locator('a.open').first().click();
    await page.waitForURL('**/basic.html');
    const hook = await waitForSample(page);
    expect(hook.ok).toBe(true);
    expect(hook.objectCount).toBe(8);

    const health = await request.get(`${baseUrl}/health`);
    expect(health.status()).toBe(200);
    const healthJson = await health.json();
    expect(healthJson.ok).toBe(true);
    expect(healthJson.samples).toEqual(['basic', 'boxscene', 'showcase']);

    const samplesResponse = await request.get(`${baseUrl}/samples.json`);
    expect(samplesResponse.status()).toBe(200);
    const samplesJson = await samplesResponse.json();
    expect(samplesJson.samples.map((entry: { id: string }) => entry.id)).toEqual([
      'basic',
      'boxscene',
      'showcase',
    ]);

    const missing = await request.get(`${baseUrl}/does-not-exist`);
    expect(missing.status()).toBe(404);
    expect(errors, 'gallery page must not log errors').toEqual([]);
  });

  test('committed static PHP pages work through the static server', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/examples/php/index.html', { waitUntil: 'load' });
    await expect(page.locator('meta[name="boxengine-gallery"]')).toHaveAttribute(
      'content',
      'php-samples',
    );
    await expect(page.locator('article.card')).toHaveCount(3);
    await expect(page.locator('a.open')).toHaveCount(3);

    // Static gallery link resolves inside examples/php/ and boots the engine.
    await page.locator('a.open').nth(1).click();
    await page.waitForURL('**/examples/php/boxscene.html');
    const hook = await waitForSample(page);
    expect(hook.ok).toBe(true);
    expect(hook.source).toBe('php');
    expect(hook.objectCount).toBe(12);
    expect(hook.lightCount).toBe(3);

    const pixels = await readPixelStats(page, 'boxscene-stage');
    expect(pixels.distinct).toBeGreaterThanOrEqual(10);
    expect(pixels.foreground).toBeGreaterThanOrEqual(0.05);
    expect(pixels.drawMs).toBeLessThan(100);

    // The standalone static showcase page animates as well.
    await page.goto('/examples/php/showcase.html', { waitUntil: 'load' });
    await waitForSample(page);
    await page.waitForFunction(() => Boolean((window as PhpWindow).__showcase), null, {
      timeout: 10_000,
    });
    const first = await page.evaluate(() => (window as PhpWindow).__showcase!.rotationY);
    await page.waitForTimeout(400);
    const second = await page.evaluate(() => (window as PhpWindow).__showcase!.rotationY);
    expect(second).toBeGreaterThan(first + 0.05);
    expect(errors, 'static PHP pages must not log errors').toEqual([]);
  });
});
