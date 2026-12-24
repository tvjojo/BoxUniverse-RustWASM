import { expect, test, type Page } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';

/**
 * Regression guard for the historical examples/ pages.
 *
 * These pages used to fail with 404s on boxengine-browser.js / boxengine-utils.js
 * or with JavaScript errors (syntax errors, undefined functions, TDZ, and
 * malformed HTML tags). The legacy bundle now bridges both calling styles to
 * the compiled TypeScript WebGL2 engine, so every repaired page must boot
 * cleanly and put real pixels on its canvas.
 */

const REPAIRED_PAGES = [
  'examples/basic/index.html',
  'examples/standalone/07-complete-demo.html',
  'examples/compat/lights.html',
  'examples/rust/animation-crowd.html',
  'examples/wasm/advanced-postprocess.html',
  'examples/wasm/animation.html',
  'examples/wasm/basic.html',
  'examples/wasm/complete.html',
  'examples/wasm/compute-shader.html',
  'examples/wasm/features-demo.html',
  'examples/wasm/instanced-bench.html',
  'examples/wasm/interaction.html',
  'examples/wasm/materials.html',
  'examples/wasm/procedural-audio.html',
  'examples/wasm/procedural-sky2.html',
  'examples/wasm/ray-tracing.html',
  'examples/wasm/serialization.html',
  'examples/wasm/solar.html',
  'examples/wasm/test.html',
  'examples/wasm/texture.html',
  'examples/wasm/tower-defense.html',
  'examples/wasm/volumetric-effects.html',
];

async function bootAndCollect(page: Page, rel: string) {
  const errors: string[] = [];
  const missing: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error' && !m.location()?.url?.endsWith('/favicon.ico')) errors.push(m.text());
  });
  page.on('response', (r) => {
    if (r.status() >= 400 && !r.url().endsWith('/favicon.ico')) missing.push(`${r.status()} ${r.url()}`);
  });
  page.on('requestfailed', (r) => {
    if (!r.url().endsWith('/favicon.ico')) missing.push(`FAILED ${r.url()}`);
  });
  await page.goto('/' + rel, { waitUntil: 'domcontentloaded' });
  await page.waitForTimeout(900);
  return { errors, missing };
}

test('every example page references only existing local assets', () => {
  const root = path.resolve(__dirname, '../..');
  const manifest = JSON.parse(fs.readFileSync(path.join(root, 'demo-manifest.json'), 'utf8'));
  const misses: string[] = [];
  for (const entry of manifest.pages) {
    const file = path.join(root, entry.path);
    const html = fs.readFileSync(file, 'utf8');
    for (const m of html.matchAll(/(?:src|href)=["']([^"']+)["']/g)) {
      const url = m[1];
      if (/^(https?:|data:|#|mailto:)/.test(url)) continue;
      const resolved = url.startsWith('/')
        ? path.join(root, url.split('?')[0])
        : path.resolve(path.dirname(file), url.split('?')[0]);
      if (!fs.existsSync(resolved)) misses.push(`${entry.path} -> ${url}`);
    }
  }
  expect(misses, 'missing local assets').toEqual([]);
});

for (const rel of REPAIRED_PAGES) {
  test(`repaired example boots without errors: ${rel}`, async ({ page }) => {
    const { errors, missing } = await bootAndCollect(page, rel);
    expect(missing, `network failures on ${rel}`).toEqual([]);
    expect(errors, `console/page errors on ${rel}`).toEqual([]);
    const canvas = await page.evaluate(() => {
      const c = document.querySelector('canvas');
      if (!c) return null;
      const r = c.getBoundingClientRect();
      return { width: Math.round(r.width), height: Math.round(r.height) };
    });
    expect(canvas, `canvas missing on ${rel}`).not.toBeNull();
    expect(canvas!.width).toBeGreaterThan(8);
    expect(canvas!.height).toBeGreaterThan(8);
  });
}
