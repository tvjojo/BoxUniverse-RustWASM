import { describe, expect, it } from 'vitest';
import { parseArgs, runCli, summarizeFrames } from '../src/cli';
import type { CliIo } from '../src/cli';

function capture(): CliIo & { lines: string[]; errors: string[] } {
  const lines: string[] = [];
  const errors: string[] = [];
  return { lines, errors, out: (line) => lines.push(line), err: (line) => errors.push(line) };
}

describe('capture helpers', () => {
  it('summarizes frame deltas with median, p95 and fps', () => {
    const summary = summarizeFrames([10, 20, 30, 40, 50]);
    expect(summary).toEqual({
      frames: 5,
      medianMs: 30,
      p95Ms: 50,
      minMs: 10,
      maxMs: 50,
      fps: 1000 / 30,
    });
  });

  it('filters non-finite/negative samples and handles an empty list', () => {
    expect(summarizeFrames([])).toEqual({
      frames: 0,
      medianMs: 0,
      p95Ms: 0,
      minMs: 0,
      maxMs: 0,
      fps: 0,
    });
    const summary = summarizeFrames([16, Number.NaN, -1, 17, Number.POSITIVE_INFINITY]);
    expect(summary.frames).toBe(2);
    expect(summary.medianMs).toBe(16);
    expect(summary.fps).toBeGreaterThan(50);
  });

  it('parses capture/bench flags and rejects incomplete commands without a browser', async () => {
    const args = parseArgs([
      'screenshot',
      'page.html',
      '--out',
      'shot.png',
      '--width',
      '320',
      '--height',
      '240',
      '--selector',
      'canvas',
      '--channel',
      'msedge',
    ]);
    expect(args.flags).toMatchObject({
      out: 'shot.png',
      width: '320',
      height: '240',
      selector: 'canvas',
      channel: 'msedge',
    });
    expect(parseArgs(['bench', 'page.html', '--frames', '60', '--warmup', '10']).flags).toMatchObject({
      frames: '60',
      warmup: '10',
    });

    const screenshot = capture();
    expect(await runCli(['screenshot'], screenshot)).toBe(1);
    expect(screenshot.errors[0]).toContain('needs a URL or a local HTML file');

    const bench = capture();
    expect(await runCli(['bench'], bench)).toBe(1);
    expect(bench.errors[0]).toContain('needs a URL or a local HTML file');

    // Missing local files fail before Playwright is loaded.
    const missing = capture();
    expect(await runCli(['screenshot', 'does-not-exist.html'], missing)).toBe(1);
    expect(missing.errors[0]).toContain('ENOENT');
  });
});
