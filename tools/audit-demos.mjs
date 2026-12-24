#!/usr/bin/env node
/**
 * Real-browser audit of every example page.
 *
 * Launches the repository static server and opens each page listed in
 * demo-manifest.json with Playwright/Edge, collecting:
 *   - uncaught page errors
 *   - console errors
 *   - failed / 4xx-5xx network requests
 *   - canvas presence and whether rendered pixels are non-uniform
 *
 * Usage:
 *   node tools/audit-demos.mjs [--limit N] [--filter substr] [--out report.json] [--timeout ms]
 */
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const require = createRequire(path.join(root, 'js/package.json'));
const { chromium } = require(path.join(root, 'js/node_modules/playwright-core'));

const args = process.argv.slice(2);
const opt = (name, def) => {
  const i = args.indexOf('--' + name);
  return i >= 0 ? args[i + 1] : def;
};
const limit = Number(opt('limit', '0'));
const filter = opt('filter', '');
const out = opt('out', '');
const settleMs = Number(opt('settle', '1800'));
const withPixels = args.includes('--pixels');
const port = Number(opt('port', '4180'));
const base = `http://127.0.0.1:${port}`;

const manifest = JSON.parse(fs.readFileSync(path.join(root, 'demo-manifest.json'), 'utf8'));
let pages = manifest.pages.map((p) => p.path);
if (filter) pages = pages.filter((p) => p.includes(filter));
if (limit > 0) pages = pages.slice(0, limit);

const server = spawn(process.execPath, [path.join(root, 'tools/serve.mjs')], {
  cwd: root,
  env: { ...process.env, PORT: String(port) },
  stdio: ['ignore', 'pipe', 'pipe'],
});

async function waitServer() {
  for (let i = 0; i < 60; i++) {
    try {
      const r = await fetch(base + '/');
      if (r.ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error('static server did not start');
}

const browser = await chromium.launch({ channel: 'msedge', headless: true });

async function auditOne(context, pagePath) {
  const page = await context.newPage();
  const errors = [];
  const netErrors = [];
  page.on('pageerror', (e) => errors.push(String(e.message || e).slice(0, 400)));
  page.on('console', (m) => {
    if (m.type() !== 'error') return;
    if (m.location()?.url?.endsWith('/favicon.ico')) return;
    errors.push('console: ' + m.text().slice(0, 400));
  });
  page.on('response', (r) => {
    if (r.status() >= 400 && !r.url().endsWith('/favicon.ico')) netErrors.push(`${r.status()} ${r.url().replace(base, '')}`);
  });
  page.on('requestfailed', (r) => {
    if (!r.url().endsWith('/favicon.ico')) netErrors.push(`FAILED ${r.url().replace(base, '')} (${r.failure()?.errorText || ''})`);
  });
  let canvasInfo = null;
  try {
    await page.goto(base + '/' + pagePath, { waitUntil: 'domcontentloaded', timeout: 20000 });
    await page.waitForTimeout(settleMs);
    canvasInfo = await page.evaluate(() => {
      let owner = document;
      let frameIndex = -1;
      if (!document.querySelector('canvas')) {
        const frames = [...document.querySelectorAll('iframe')];
        for (let i = 0; i < frames.length; i++) {
          try {
            const doc = frames[i].contentDocument;
            if (doc && doc.querySelector('canvas')) {
              owner = doc;
              frameIndex = i;
              break;
            }
          } catch {}
        }
      }
      const canvases = [...owner.querySelectorAll('canvas')];
      if (!canvases.length) return { count: 0 };
      const c = canvases[0];
      const r = c.getBoundingClientRect();
      const win = owner.defaultView || window;
      return {
        count: canvases.length,
        width: c.width,
        height: c.height,
        frameIndex,
        box: { x: Math.max(0, r.left), y: Math.max(0, r.top), width: Math.min(r.width, 960), height: Math.min(r.height, 540) },
        hasEngine: Boolean(win.__boxengine || win.BoxEngine || win.engine || win.THREE),
      };
    });
    if (withPixels && canvasInfo?.box && canvasInfo.box.width > 8 && canvasInfo.box.height > 8) {
      let shot;
      if (canvasInfo.frameIndex >= 0) {
        const frameHandles = await page.$$('iframe');
        const frame = frameHandles[canvasInfo.frameIndex] && await frameHandles[canvasInfo.frameIndex].contentFrame();
        const handle = frame && await frame.$('canvas');
        shot = handle ? await handle.screenshot() : await page.screenshot({ clip: canvasInfo.box });
      } else {
        shot = await page.screenshot({ clip: canvasInfo.box });
      }
      canvasInfo.pixels = await page.evaluate(async (b64) => {
        const bin = atob(b64);
        const arr = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
        const bmp = await createImageBitmap(new Blob([arr], { type: 'image/png' }));
        const c = document.createElement('canvas');
        c.width = 64; c.height = 36;
        const ctx = c.getContext('2d');
        ctx.drawImage(bmp, 0, 0, 64, 36);
        const d = ctx.getImageData(0, 0, 64, 36).data;
        const colors = new Set();
        let sum = 0;
        for (let i = 0; i < d.length; i += 4) {
          colors.add((d[i] << 16) | (d[i + 1] << 8) | d[i + 2]);
          sum += (d[i] + d[i + 1] + d[i + 2]) / 3;
        }
        return { colors: colors.size, mean: Math.round(sum / (d.length / 4)) };
      }, shot.toString('base64'));
      delete canvasInfo.box;
    }
  } catch (e) {
    errors.push('navigation: ' + String(e.message || e).slice(0, 300));
  }
  await page.close();
  return {
    path: pagePath,
    errors: [...new Set(errors)],
    netErrors: [...new Set(netErrors)],
    canvas: canvasInfo,
  };
}

try {
  await waitServer();
  const context = await browser.newContext({ viewport: { width: 960, height: 540 } });
  const results = [];
  const concurrency = 2;
  let idx = 0;
  async function worker() {
    while (idx < pages.length) {
      const p = pages[idx++];
      const r = await auditOne(context, p);
      results.push(r);
      const blank = withPixels && r.canvas?.pixels && r.canvas.pixels.colors < 4;
      const bad = r.errors.length || r.netErrors.length || !r.canvas?.count || blank;
      if (bad) {
        console.log(`[${results.length}/${pages.length}] ${p}  ERR=${r.errors.length} NET=${r.netErrors.length} CANVAS=${r.canvas?.count || 0}${blank ? ' BLANK' : ''}${r.canvas?.pixels ? ' COLORS=' + r.canvas.pixels.colors : ''}`);
        if (r.errors[0]) console.log('    ' + r.errors[0]);
        if (r.netErrors[0]) console.log('    NET ' + r.netErrors[0]);
      } else {
        console.log(`[${results.length}/${pages.length}] OK ${p}`);
      }
    }
  }
  await Promise.all(Array.from({ length: concurrency }, worker));
  const clean = results.filter((r) => !r.errors.length && !r.netErrors.length && r.canvas?.count);
  const broken = results.filter((r) => r.errors.length || r.netErrors.length || !r.canvas?.count);
  console.log(`\nAUDIT: ${results.length} pages, ${clean.length} clean, ${broken.length} with issues`);
  if (out) {
    fs.writeFileSync(out, JSON.stringify({ total: results.length, clean: clean.length, broken: broken.length, results }, null, 2));
    console.log('report -> ' + out);
  }
} finally {
  await browser.close();
  server.kill();
}
