/**
 * Browser capture/benchmark helpers for the CLI.
 *
 * Playwright is an **optional** dependency: the CLI loads it lazily and prints
 * an actionable error when it is not installed. Keeping the import dynamic
 * means `boxengine create/validate/serve/migrate` never pay for it.
 */

import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

export interface FrameSummary {
  frames: number;
  medianMs: number;
  p95Ms: number;
  minMs: number;
  maxMs: number;
  fps: number;
}

/** Median / p95 / fps from requestAnimationFrame deltas (ms). */
export function summarizeFrames(samples: readonly number[]): FrameSummary {
  const sorted = samples.filter((value) => Number.isFinite(value) && value >= 0).sort((a, b) => a - b);
  if (sorted.length === 0) {
    return { frames: 0, medianMs: 0, p95Ms: 0, minMs: 0, maxMs: 0, fps: 0 };
  }
  const pick = (quantile: number): number => {
    const index = Math.min(sorted.length - 1, Math.max(0, Math.ceil(quantile * sorted.length) - 1));
    return sorted[index];
  };
  const median = pick(0.5);
  return {
    frames: sorted.length,
    medianMs: median,
    p95Ms: pick(0.95),
    minMs: sorted[0],
    maxMs: sorted[sorted.length - 1],
    fps: median > 0 ? 1000 / median : 0,
  };
}

interface BrowserLike {
  newPage(): Promise<PageLike>;
  close(): Promise<void>;
}
interface PageLike {
  setViewportSize(size: { width: number; height: number }): Promise<void>;
  goto(url: string, options?: { waitUntil?: string; timeout?: number }): Promise<unknown>;
  waitForSelector(selector: string, options?: { timeout?: number }): Promise<unknown>;
  waitForTimeout(ms: number): Promise<void>;
  screenshot(options: { path: string; fullPage?: boolean }): Promise<Uint8Array | Buffer>;
  evaluate<R, A>(fn: (arg: A) => R | Promise<R>, arg?: A): Promise<R>;
  close(): Promise<void>;
}
interface ChromiumLike {
  launch(options?: { channel?: string; headless?: boolean }): Promise<BrowserLike>;
}

export interface PlaywrightRuntime {
  chromium: ChromiumLike;
  specifier: string;
}

/** Load Playwright from either package name; returns `null` when absent. */
export async function loadPlaywright(): Promise<PlaywrightRuntime | null> {
  for (const specifier of ['playwright', '@playwright/test']) {
    try {
      const module = (await import(specifier)) as { chromium?: ChromiumLike };
      if (module.chromium) return { chromium: module.chromium, specifier };
    } catch {
      // try the next package name
    }
  }
  return null;
}

/** Launch with the requested channel, falling back to the bundled browser. */
export async function launchBrowser(
  runtime: PlaywrightRuntime,
  channel?: string,
): Promise<BrowserLike> {
  const attempts: Array<{ channel?: string; headless: boolean }> = [];
  if (channel) attempts.push({ channel, headless: true });
  attempts.push({ headless: true });
  let lastError: unknown;
  for (const options of attempts) {
    try {
      return await runtime.chromium.launch(options);
    } catch (error) {
      lastError = error;
    }
  }
  throw lastError instanceof Error
    ? lastError
    : new Error(`could not launch a browser via ${runtime.specifier}`);
}

export interface ScreenshotOptions {
  url: string;
  out: string;
  width: number;
  height: number;
  waitMs?: number;
  selector?: string;
  channel?: string;
  fullPage?: boolean;
}

export interface ScreenshotResult {
  path: string;
  bytes: number;
  width: number;
  height: number;
}

/** Navigate to `url` and write a PNG screenshot. */
export async function captureScreenshot(options: ScreenshotOptions): Promise<ScreenshotResult> {
  const runtime = await loadPlaywright();
  if (!runtime) {
    throw new Error(
      'screenshot needs Playwright: install it with `npm i -D playwright` (or `@playwright/test`)',
    );
  }
  const browser = await launchBrowser(runtime, options.channel);
  try {
    const page = await browser.newPage();
    await page.setViewportSize({ width: options.width, height: options.height });
    await page.goto(options.url, { waitUntil: 'load', timeout: 30_000 });
    if (options.selector) await page.waitForSelector(options.selector, { timeout: 15_000 });
    await page.waitForTimeout(Math.max(0, options.waitMs ?? 250));
    const out = resolve(options.out);
    mkdirSync(dirname(out), { recursive: true });
    const buffer = await page.screenshot({ path: out, fullPage: options.fullPage === true });
    return {
      path: out,
      bytes: buffer.byteLength,
      width: options.width,
      height: options.height,
    };
  } finally {
    await browser.close();
  }
}

export interface BenchOptions {
  url: string;
  frames?: number;
  warmup?: number;
  width: number;
  height: number;
  waitMs?: number;
  channel?: string;
}

export interface BenchEngine {
  renderer?: string;
  draws?: number;
  culled?: number;
  instances?: number;
  objects?: number;
  programs?: number;
  textures?: number;
  drawMs?: number;
}

export interface BenchResult {
  url: string;
  summary: FrameSummary;
  engine: BenchEngine | null;
}

/** Measure requestAnimationFrame cadence for `frames` frames. */
export async function benchUrl(options: BenchOptions): Promise<BenchResult> {
  const runtime = await loadPlaywright();
  if (!runtime) {
    throw new Error(
      'bench needs Playwright: install it with `npm i -D playwright` (or `@playwright/test`)',
    );
  }
  const browser = await launchBrowser(runtime, options.channel);
  try {
    const page = await browser.newPage();
    await page.setViewportSize({ width: options.width, height: options.height });
    await page.goto(options.url, { waitUntil: 'load', timeout: 30_000 });
    await page.waitForTimeout(Math.max(0, options.waitMs ?? 100));

    const samples = await page.evaluate(
      async ({ frames, warmup }) => {
        return await new Promise<number[]>((resolveSamples) => {
          const deltas: number[] = [];
          let seen = 0;
          let last = performance.now();
          const step = (now: number): void => {
            seen += 1;
            const delta = now - last;
            last = now;
            if (seen > warmup) deltas.push(delta);
            if (deltas.length >= frames) resolveSamples(deltas);
            else requestAnimationFrame(step);
          };
          requestAnimationFrame(step);
        });
      },
      { frames: Math.max(1, options.frames ?? 120), warmup: Math.max(0, options.warmup ?? 20) },
    );

    const engine = await page.evaluate(() => {
      const instance = (window as Window & {
        __boxengine?: {
          renderer_name?(): string;
          scene_stats?(): ArrayLike<number>;
          state_stats?(): ArrayLike<number>;
          object_count?(): number;
          shader_program_count?(): number;
          texture_count?(): number;
          last_draw_ms?(): number;
        };
      }).__boxengine;
      if (!instance) return null;
      const scene = instance.scene_stats?.() ?? [];
      const result: BenchEngine = {};
      try {
        result.renderer = instance.renderer_name?.();
      } catch {
        // renderer not initialized
      }
      result.draws = scene[0] ?? 0;
      result.culled = scene[1] ?? 0;
      result.instances = scene[2] ?? 0;
      result.objects = instance.object_count?.() ?? 0;
      result.programs = instance.shader_program_count?.() ?? 0;
      result.textures = instance.texture_count?.() ?? 0;
      result.drawMs = instance.last_draw_ms?.() ?? 0;
      return result;
    });

    return { url: options.url, summary: summarizeFrames(samples), engine };
  } finally {
    await browser.close();
  }
}
