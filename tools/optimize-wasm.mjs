#!/usr/bin/env node
/**
 * Post-optimize a wasm-pack artifact with Binaryen `-Oz`.
 *
 * wasm-pack already runs wasm-opt with `-O`; `-Oz` favors size further. The
 * optimizer binary ships inside wasm-pack's cache, so contributors do not need
 * a separate install. When it cannot be found we keep the wasm-pack output and
 * print a warning instead of failing the build.
 *
 * Usage: node tools/optimize-wasm.mjs <file.wasm> [extra wasm-opt flags…]
 *
 * Extra flags are passed through to wasm-opt. The gameplay package needs them:
 * the bundled wasm-opt rejects its bulk-memory / saturating-conversion
 * instructions unless they are enabled explicitly, and wasm-pack offers no way
 * to pass flags to its own built-in pass (hence `wasm-opt = false` there).
 */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const input = process.argv[2];
const extraFlags = process.argv.slice(3);
if (!input) {
  console.error('usage: node tools/optimize-wasm.mjs <file.wasm> [extra wasm-opt flags…]');
  process.exit(1);
}
if (!fs.existsSync(input)) {
  console.error(`optimize-wasm: missing ${input}`);
  process.exit(1);
}

function onPath(name) {
  try {
    const finder = process.platform === 'win32' ? 'where.exe' : 'which';
    const out = execFileSync(finder, [name], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
    const first = out.split(/\r?\n/).map((line) => line.trim()).find(Boolean);
    return first && fs.existsSync(first) ? first : null;
  } catch {
    return null;
  }
}

function wasmPackCaches() {
  const roots = [
    process.env.LOCALAPPDATA ? path.join(process.env.LOCALAPPDATA, '.wasm-pack') : null,
    path.join(os.homedir(), '.cache', '.wasm-pack'),
    path.join(os.homedir(), '.wasm-pack'),
  ].filter(Boolean);
  const found = [];
  for (const root of roots) {
    if (!fs.existsSync(root)) continue;
    for (const entry of fs.readdirSync(root, { withFileTypes: true })) {
      if (!entry.isDirectory() || !entry.name.startsWith('wasm-opt')) continue;
      const exe = path.join(root, entry.name, 'bin', process.platform === 'win32' ? 'wasm-opt.exe' : 'wasm-opt');
      if (fs.existsSync(exe)) found.push(exe);
    }
  }
  return found;
}

const optimizer =
  (process.env.WASM_OPT && fs.existsSync(process.env.WASM_OPT) ? process.env.WASM_OPT : null) ||
  onPath('wasm-opt') ||
  wasmPackCaches()[0];

if (!optimizer) {
  console.warn('optimize-wasm: wasm-opt not found; keeping wasm-pack output');
  process.exit(0);
}

const before = fs.statSync(input).size;
const temp = `${input}.oz.tmp`;
try {
  execFileSync(optimizer, [...extraFlags, '-Oz', input, '-o', temp], { stdio: ['ignore', 'pipe', 'inherit'] });
  const after = fs.statSync(temp).size;
  if (after >= before) {
    fs.rmSync(temp, { force: true });
    console.log(
      `optimize-wasm: kept ${input} (${(before / 1024).toFixed(0)} KB; -Oz was not smaller)`,
    );
  } else {
    fs.renameSync(temp, input);
    console.log(
      `optimize-wasm: ${(before / 1024).toFixed(0)} KB -> ${(after / 1024).toFixed(0)} KB ` +
        `(-${((before - after) / 1024).toFixed(0)} KB)`,
    );
  }
} catch (error) {
  fs.rmSync(temp, { force: true });
  console.warn(`optimize-wasm: wasm-opt failed, keeping wasm-pack output (${error.message})`);
}
