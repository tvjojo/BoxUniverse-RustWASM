import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { expect, test } from '@playwright/test';

/**
 * P5-5 acceptance: the packaged `bin/boxengine.mjs` entry point (not the TS
 * source) scaffolds, validates and exits with the documented status codes.
 * CLI behaviour itself is unit-tested in `js/tests/cli.test.ts`; this spec
 * proves the published `bin` → `dist/cli` wiring.
 */

const BIN = resolve('bin/boxengine.mjs');

function run(args: string[]) {
  return spawnSync(process.execPath, [BIN, ...args], {
    cwd: process.cwd(),
    encoding: 'utf8',
    timeout: 30_000,
  });
}

const temps: string[] = [];
function tempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), 'boxengine-cli-e2e-'));
  temps.push(dir);
  return dir;
}

test.afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

test('packaged CLI prints help and version', () => {
  const help = run(['--help']);
  expect(help.status).toBe(0);
  expect(help.stdout).toContain('Usage: boxengine <command>');
  expect(help.stdout).toContain('create <dir>');
  expect(help.stdout).toContain('validate <file>');
  expect(help.stdout).toContain('serve [dir]');

  const version = run(['version']);
  expect(version.status).toBe(0);
  expect(version.stdout.trim()).toMatch(/^boxengine \d+\.\d+\.\d+/);

  const unknown = run(['frobnicate']);
  expect(unknown.status).toBe(1);
  expect(unknown.stderr).toContain("unknown command 'frobnicate'");
});

test('packaged CLI scaffolds a project that validates cleanly', () => {
  const dir = join(tempDir(), 'starter');
  const created = run(['create', dir]);
  expect(created.status).toBe(0);
  expect(created.stdout).toContain('Created');
  expect(created.stdout).toContain('scene.boxscene');

  const scene = readFileSync(join(dir, 'scene.boxscene'), 'utf8');
  expect(scene).toContain('"version": "1.0"');
  expect(readFileSync(join(dir, 'main.js'), 'utf8')).toContain('boxscene_load(scene)');

  const validated = run(['validate', join(dir, 'scene.boxscene')]);
  expect(validated.status).toBe(0);
  expect(validated.stdout).toContain('OK');
  expect(validated.stdout).toContain('0 error(s)');

  const json = run(['validate', join(dir, 'scene.boxscene'), '--json']);
  expect(json.status).toBe(0);
  expect(JSON.parse(json.stdout)).toMatchObject({ ok: true, read: true, errors: [] });

  // A second create must refuse to clobber the generated files.
  const again = run(['create', dir]);
  expect(again.status).toBe(1);
  expect(again.stderr).toContain('not empty');
});

test('packaged CLI scaffolds game and showcase templates and rejects unknown templates', () => {
  const dir = tempDir();

  const game = run(['create', join(dir, 'orb-quest'), '--template', 'game']);
  expect(game.status, game.stderr).toBe(0);
  expect(game.stdout).toContain('Created');
  expect(game.stdout).toContain('(game template)');
  expect(readFileSync(join(dir, 'orb-quest', 'main.js'), 'utf8')).toContain(
    '@boxuniverse/boxengine/game',
  );

  const showcase = run(['create', join(dir, 'showcase-3d'), '--template=showcase']);
  expect(showcase.status, showcase.stderr).toBe(0);
  expect(showcase.stdout).toContain('(showcase template)');
  expect(readFileSync(join(dir, 'showcase-3d', 'main.js'), 'utf8')).toContain('OrbitControls');

  const bad = run(['create', join(dir, 'nope'), '--template', 'racing']);
  expect(bad.status).toBe(1);
  expect(bad.stderr).toContain("unknown template 'racing'");
});

test('packaged CLI migrates three.js imports with dry-run, write and strict modes', () => {
  const dir = tempDir();
  mkdirSync(join(dir, 'src'));
  const main = join(dir, 'src', 'main.js');
  const loader = join(dir, 'src', 'loader.js');
  writeFileSync(main, "import * as THREE from 'three';\nnew THREE.Scene();\n", 'utf8');
  writeFileSync(
    loader,
    "import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';\n",
    'utf8',
  );

  const dry = run(['migrate', dir, '--json']);
  expect(dry.status).toBe(0);
  const dryJson = JSON.parse(dry.stdout);
  expect(dryJson).toMatchObject({ write: false, files: 2, changedFiles: 1, importsRewritten: 1 });
  expect(dryJson.warnings[0]).toMatchObject({ code: 'unsupported_module' });
  expect(readFileSync(main, 'utf8')).toContain("from 'three'");

  expect(run(['migrate', dir, '--strict']).status).toBe(2);

  const write = run(['migrate', dir, '--write']);
  expect(write.status).toBe(0);
  expect(write.stdout).toContain('Migrated');
  expect(readFileSync(main, 'utf8')).toContain('@boxuniverse/boxengine/compat');
  expect(readFileSync(loader, 'utf8')).toContain("from 'three/examples/jsm/loaders/GLTFLoader.js'");

  // The rewritten project is stable: only the loader warning remains.
  const again = run(['migrate', dir, '--json', '--strict']);
  expect(again.status).toBe(2);
  expect(JSON.parse(again.stdout)).toMatchObject({
    changedFiles: 0,
    importsRewritten: 0,
    warnings: [expect.objectContaining({ code: 'unsupported_module' })],
  });
});

test('packaged CLI captures a screenshot and benchmarks a local demo', () => {
  const channel = process.env.PW_CHANNEL || 'msedge';
  const out = join(tempDir(), 'shot.png');

  const screenshot = run([
    'screenshot',
    '../examples/rust/triangle.html',
    '--out',
    out,
    '--width',
    '320',
    '--height',
    '240',
    '--wait',
    '50',
    '--channel',
    channel,
  ]);
  expect(screenshot.status, screenshot.stderr).toBe(0);
  expect(screenshot.stdout).toContain('Screenshot');
  const png = readFileSync(out);
  expect(png.subarray(0, 8).toString('hex')).toBe('89504e470d0a1a0a');
  expect(png.length, 'the demo must render a real frame, not an error page').toBeGreaterThan(1000);

  const bench = run([
    'bench',
    '../examples/rust/triangle.html',
    '--frames',
    '12',
    '--warmup',
    '3',
    '--width',
    '320',
    '--height',
    '240',
    '--channel',
    channel,
    '--json',
  ]);
  expect(bench.status, bench.stderr).toBe(0);
  const payload = JSON.parse(bench.stdout);
  expect(payload.url).toContain('127.0.0.1');
  expect(payload.summary).toMatchObject({ frames: 12 });
  expect(payload.summary.medianMs).toBeGreaterThan(0);
  expect(payload.summary.fps).toBeGreaterThan(0);
  expect(payload.engine, 'the page loaded the engine (relative pkg imports resolve)').not.toBeNull();
});

test('packaged CLI exits 2 for an invalid .boxscene and 1 for a missing file', () => {
  const dir = tempDir();
  const invalid = join(dir, 'broken.boxscene');
  writeFileSync(invalid, JSON.stringify({ version: '2.0', scene: {} }), 'utf8');

  const result = run(['validate', invalid]);
  expect(result.status).toBe(2);
  expect(result.stdout).toContain('FAIL');
  expect(result.stdout).toContain('unsupported_version');

  const missing = run(['validate', join(dir, 'does-not-exist.boxscene')]);
  expect(missing.status).toBe(1);
  expect(missing.stdout).toContain('FAIL');
});
