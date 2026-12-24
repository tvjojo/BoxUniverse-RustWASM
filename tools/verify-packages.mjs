#!/usr/bin/env node
/**
 * Installability smoke test for the npm package (P5-8).
 *
 * Packs `js/`, installs the tarball into a throwaway consumer project, then
 * imports every public entry point with Node's native ESM resolver. This is
 * deliberately different from Vitest: Vitest/Vite resolves extensionless
 * specifiers, so it cannot catch a package whose emitted `dist/*.js` imports
 * only work inside the bundler. The real consumer is plain `node`.
 *
 * PHP has no Composer binary on the reference Windows host; the PHP side of
 * P5-8 is covered by `php/tests/run.php` (autoloader + SDK behavior) and a
 * static `composer.json` check here.
 *
 * Usage: node tools/verify-packages.mjs [--skip-build]
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..');
const jsDir = path.join(repoRoot, 'js');
const skipBuild = process.argv.includes('--skip-build');

function run(command, args, options = {}) {
  const line = [command, ...args]
    .map((part) => (/\s/.test(part) ? `"${part.replaceAll('"', '\\"')}"` : part))
    .join(' ');
  const result = spawnSync(line, {
    cwd: options.cwd ?? repoRoot,
    encoding: 'utf8',
    env: process.env,
    shell: true,
    timeout: options.timeout ?? 180_000,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    const detail = [result.stdout, result.stderr].filter(Boolean).join('\n').trim();
    throw new Error(`${command} ${args.join(' ')} failed (${result.status})\n${detail}`);
  }
  return result.stdout;
}

function jsonFrom(text, label) {
  const start = text.indexOf('[');
  const end = text.lastIndexOf(']');
  if (start < 0 || end < start) throw new Error(`${label}: no JSON array in output\n${text}`);
  return JSON.parse(text.slice(start, end + 1));
}

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

function findComposer() {
  const phar = process.env.COMPOSER_PHAR;
  if (phar && fs.existsSync(phar)) {
    return { command: 'php', prefix: [phar] };
  }
  const probe = spawnSync('composer --version', {
    cwd: repoRoot,
    encoding: 'utf8',
    env: process.env,
    shell: true,
    timeout: 30_000,
  });
  return probe.status === 0 ? { command: 'composer', prefix: [] } : null;
}

function checkComposerManifest() {
  const manifestPath = path.join(repoRoot, 'php', 'composer.json');
  const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  assert(manifest.name === 'boxuniverse/boxengine', 'composer.json: unexpected package name');
  assert(manifest.type === 'library', 'composer.json: type must be library');
  const jsManifest = JSON.parse(fs.readFileSync(path.join(repoRoot, 'js', 'package.json'), 'utf8'));
  assert(
    manifest.version === jsManifest.version,
    `composer.json: version ${manifest.version} != js/package.json ${jsManifest.version}`,
  );
  assert(manifest.require?.php, 'composer.json: missing php requirement');
  assert(manifest.require?.['ext-json'], 'composer.json: missing ext-json requirement');
  assert(manifest.autoload?.['psr-4']?.['BoxEngine\\'] === 'src/', 'composer.json: BoxEngine PSR-4 map must be src/');
  for (const file of ['autoload.php', 'src/SceneBuilder.php', 'src/Engine.php', 'src/AssetLoader.php']) {
    assert(fs.existsSync(path.join(repoRoot, 'php', file)), `composer package missing ${file}`);
  }
  return `${manifest.name}@${manifest.version ?? 'unversioned'}`;
}

function main() {
  if (!skipBuild) {
    console.log('[packages] npm run build:js');
    run('npm', ['run', 'build:js'], { cwd: jsDir });
  }

  const tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'boxengine-pack-'));
  const consumerDir = path.join(tempRoot, 'consumer');
  fs.mkdirSync(consumerDir);
  try {
    console.log('[packages] npm pack');
    const packOutput = run('npm', ['pack', '--json', '--pack-destination', tempRoot], { cwd: jsDir });
    const packed = jsonFrom(packOutput, 'npm pack')[0];
    const tarball = path.join(tempRoot, packed.filename);
    const files = new Set(packed.files.map((entry) => entry.path));
    const requiredFiles = [
      'package.json',
      'README.md',
      'dist/index.js',
      'dist/compat/index.js',
      'dist/game/index.js',
      'dist/format/boxscene.js',
      'dist/node/index.js',
      'dist/cli/index.js',
      'dist/inspector/index.js',
      'dist/react/index.js',
      'dist/vue/index.js',
      'bin/boxengine.mjs',
      'pkg/boxengine_wasm.js',
      'pkg/boxengine_wasm_bg.wasm',
      'pkg/package.json',
      'gameplay-pkg/boxengine_gameplay_wasm.js',
      'gameplay-pkg/boxengine_gameplay_wasm_bg.wasm',
      'gameplay-pkg/package.json',
    ];
    for (const file of requiredFiles) {
      assert(files.has(file), `tarball is missing ${file}`);
    }
    assert(packed.size < 8 * 1024 * 1024, `tarball is unexpectedly large: ${packed.size} bytes`);

    fs.writeFileSync(
      path.join(consumerDir, 'package.json'),
      JSON.stringify({ name: 'boxengine-package-smoke', private: true, type: 'module' }, null, 2),
    );
    console.log('[packages] npm install tarball');
    run('npm', ['install', '--no-audit', '--no-fund', '--omit=dev', '--omit=peer', tarball], {
      cwd: consumerDir,
      timeout: 180_000,
    });

    const smoke = `
import assert from 'node:assert/strict';

const root = await import('@boxuniverse/boxengine');
assert.equal(typeof root.BoxEngine, 'function', 'root: BoxEngine');
assert.equal(typeof root.Scene, 'function', 'root: Scene');
assert.equal(typeof root.BatchedMesh, 'function', 'root: BatchedMesh');
assert.equal(typeof root.BOXSCENE_VERSION, 'string', 'root: BOXSCENE_VERSION');

const compat = await import('@boxuniverse/boxengine/compat');
assert.equal(typeof compat.Scene, 'function', 'compat: Scene');
assert.equal(typeof compat.BatchedMesh, 'function', 'compat: BatchedMesh');
assert.equal(typeof compat.InstancedMesh, 'function', 'compat: InstancedMesh');
assert.equal(typeof compat.Clock, 'function', 'compat: Clock');
assert.equal(typeof compat.MeshStandardMaterial, 'function', 'compat: MeshStandardMaterial');

const game = await import('@boxuniverse/boxengine/game');
assert.equal(typeof game.GameLoop, 'function', 'game: GameLoop');
assert.equal(typeof game.ActionInput, 'function', 'game: ActionInput');
assert.equal(typeof game.GameSession, 'function', 'game: GameSession');
assert.equal(typeof game.FollowCamera, 'function', 'game: FollowCamera');

const format = await import('@boxuniverse/boxengine/format');
assert.equal(typeof format.BOXSCENE_VERSION, 'string', 'format: BOXSCENE_VERSION');
assert.equal(typeof format.validateBoxSceneJson, 'function', 'format: validateBoxSceneJson');

const nodeSdk = await import('@boxuniverse/boxengine/node');
assert.equal(typeof nodeSdk.SceneBuilder, 'function', 'node: SceneBuilder');
assert.equal(typeof nodeSdk.readLocalAsset, 'function', 'node: readLocalAsset');
assert.equal(typeof nodeSdk.loadBoxScene, 'function', 'node: loadBoxScene');
const builder = new nodeSdk.SceneBuilder();
builder.addBox('box', [1, 1, 1]);
const doc = builder.build();
assert.equal(doc.scene.nodes[0].id, 'box', 'node: SceneBuilder round-trip');

const inspector = await import('@boxuniverse/boxengine/inspector');
assert.equal(typeof inspector.Inspector, 'function', 'inspector: Inspector');
assert.equal(typeof inspector.collectInspector, 'function', 'inspector: collectInspector');

const cli = await import('@boxuniverse/boxengine/cli');
assert.equal(typeof cli.runCli, 'function', 'cli: runCli');
assert.ok(Array.isArray(cli.SUPPORTED_COMPAT_SYMBOLS), 'cli: SUPPORTED_COMPAT_SYMBOLS');

const wasm = await import('@boxuniverse/boxengine/wasm');
assert.equal(typeof wasm.BoxEngineWasm, 'function', 'wasm: BoxEngineWasm');
assert.equal(typeof wasm.default, 'function', 'wasm: default init');

const gameplay = await import('@boxuniverse/boxengine/gameplay');
assert.equal(typeof gameplay.SeededRng, 'function', 'gameplay: SeededRng');
assert.equal(typeof gameplay.NavGrid, 'function', 'gameplay: NavGrid');
assert.equal(typeof gameplay.Physics2d, 'function', 'gameplay: Physics2d');

console.log('OK package smoke: root / compat / game / format / node / inspector / cli / wasm / gameplay');
`;
    fs.writeFileSync(path.join(consumerDir, 'smoke.mjs'), smoke);
    console.log('[packages] node smoke.mjs');
    const smokeOut = run(process.execPath, ['smoke.mjs'], { cwd: consumerDir, timeout: 60_000 });
    process.stdout.write(smokeOut);

    const version = run(
      process.execPath,
      [path.join('node_modules', '@boxuniverse', 'boxengine', 'bin', 'boxengine.mjs'), '--version'],
      { cwd: consumerDir, timeout: 30_000 },
    ).trim();
    assert(version.includes('0.4.0-p2'), `CLI --version mismatch: ${version}`);

    const phpProbe = spawnSync('php -v', {
      cwd: repoRoot,
      encoding: 'utf8',
      env: process.env,
      shell: true,
      timeout: 30_000,
    });
    let phpCommand = null;
    if (phpProbe.status === 0) {
      phpCommand = { command: 'php', prefix: [] };
      console.log('[packages] php autoload smoke');
      const phpDir = path.join(tempRoot, 'php-package');
      fs.cpSync(path.join(repoRoot, 'php'), phpDir, { recursive: true });
      fs.writeFileSync(
        path.join(phpDir, 'smoke.php'),
        `<?php
declare(strict_types=1);
require __DIR__ . '/autoload.php';

use BoxEngine\\Engine;
use BoxEngine\\SceneBuilder;

$builder = (new SceneBuilder())
    ->addBox('box', [1, 1, 1])
    ->addDirectionalLight('sun', ['position' => [2, 3, 4]])
    ->setCamera('main', ['position' => [3, 3, 6], 'target' => [0, 0, 0]]);
$builder->buildValidated();
$html = Engine::page($builder, ['title' => 'package smoke', 'wasmPath' => './boxengine_wasm.js']);
if (!str_contains($html, 'boxscene_load') || !str_contains($html, 'box')) {
    fwrite(STDERR, "PHP page smoke failed\\n");
    exit(1);
}
echo "OK php package smoke: SceneBuilder + Engine::page\\n";
`,
      );
      process.stdout.write(run('php', ['smoke.php'], { cwd: phpDir, timeout: 30_000 }));
    } else {
      console.log('[packages] skip PHP autoload smoke: php not found');
    }

    const composerCmd = phpCommand ? findComposer() : null;
    if (composerCmd) {
      console.log('[packages] composer validate + path-repository install');
      const phpManifest = JSON.parse(fs.readFileSync(path.join(repoRoot, 'php', 'composer.json'), 'utf8'));
      run(
        composerCmd.command,
        [...composerCmd.prefix, 'validate', '--no-check-publish', '--no-interaction'],
        { cwd: path.join(repoRoot, 'php'), timeout: 60_000 },
      );
      const composerDir = path.join(tempRoot, 'composer-consumer');
      fs.mkdirSync(composerDir);
      fs.writeFileSync(
        path.join(composerDir, 'composer.json'),
        JSON.stringify(
          {
            name: 'boxengine/composer-smoke',
            private: true,
            repositories: [
              {
                type: 'path',
                url: path.join(repoRoot, 'php').replaceAll('\\', '/'),
                options: { symlink: false },
              },
            ],
            require: { [phpManifest.name]: phpManifest.version ?? '*' },
            'minimum-stability': 'dev',
            'prefer-stable': true,
          },
          null,
          2,
        ),
      );
      run(
        composerCmd.command,
        [
          ...composerCmd.prefix,
          'install',
          '--no-interaction',
          '--no-progress',
          '--no-dev',
        ],
        { cwd: composerDir, timeout: 180_000 },
      );
      fs.writeFileSync(
        path.join(composerDir, 'smoke.php'),
        `<?php
declare(strict_types=1);
require __DIR__ . '/vendor/autoload.php';

use BoxEngine\\Engine;
use BoxEngine\\SceneBuilder;

$builder = (new SceneBuilder())
    ->addBox('box', [1, 1, 1])
    ->addDirectionalLight('sun', ['position' => [2, 3, 4]])
    ->setCamera('main', ['position' => [3, 3, 6], 'target' => [0, 0, 0]]);
$builder->buildValidated();
$html = Engine::page($builder, ['title' => 'composer smoke', 'wasmPath' => './boxengine_wasm.js']);
if (!str_contains($html, 'boxscene_load')) {
    fwrite(STDERR, "Composer page smoke failed\\n");
    exit(1);
}
echo "OK composer install: PSR-4 autoload + Engine::page\\n";
`,
      );
      process.stdout.write(run('php', ['smoke.php'], { cwd: composerDir, timeout: 30_000 }));
    } else {
      console.log('[packages] skip Composer install smoke: composer not found');
    }

    const composer = checkComposerManifest();
    console.log(`OK packages: npm ${packed.filename} (${(packed.size / 1024).toFixed(0)} KB), PHP ${composer}`);
  } finally {
    fs.rmSync(tempRoot, { recursive: true, force: true });
  }
}

try {
  main();
} catch (error) {
  console.error(`FAIL packages: ${error.message}`);
  process.exit(1);
}
