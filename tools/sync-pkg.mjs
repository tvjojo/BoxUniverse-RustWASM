import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');

const source = path.join(repoRoot, 'pkg');
const target = path.join(repoRoot, 'js', 'pkg');

if (!fs.existsSync(path.join(source, 'boxengine_wasm.js'))) {
  console.error('sync-pkg: root pkg/ has no boxengine_wasm.js — run the wasm build first.');
  process.exit(1);
}

fs.rmSync(target, { recursive: true, force: true });
fs.cpSync(source, target, { recursive: true });
// wasm-pack writes pkg/.gitignore (`*`). In the npm mirror that would make
// npm pack drop the whole directory, so the mirror intentionally has no
// ignore file: `files` in package.json is the allowlist there.
fs.rmSync(path.join(target, '.gitignore'), { force: true });

const wasm = fs.statSync(path.join(target, 'boxengine_wasm_bg.wasm'));
console.log(`sync-pkg: pkg/ -> js/pkg/ (boxengine_wasm_bg.wasm ${(wasm.size / 1024).toFixed(0)} KB)`);

// The gameplay package is optional: mirror it only when it has been built, so
// a core-only build (`--skip-wasm` workflows, CI artifacts) still syncs.
const gameplaySource = path.join(repoRoot, 'gameplay-pkg');
if (fs.existsSync(path.join(gameplaySource, 'boxengine_gameplay_wasm.js'))) {
  const gameplayTarget = path.join(repoRoot, 'js', 'gameplay-pkg');
  fs.rmSync(gameplayTarget, { recursive: true, force: true });
  fs.cpSync(gameplaySource, gameplayTarget, { recursive: true });
  fs.rmSync(path.join(gameplayTarget, '.gitignore'), { force: true });
  const gameplayWasm = fs.statSync(path.join(gameplayTarget, 'boxengine_gameplay_wasm_bg.wasm'));
  console.log(
    `sync-pkg: gameplay-pkg/ -> js/gameplay-pkg/ (boxengine_gameplay_wasm_bg.wasm ${(gameplayWasm.size / 1024).toFixed(0)} KB)`,
  );
}
