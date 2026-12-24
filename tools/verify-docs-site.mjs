#!/usr/bin/env node
/**
 * Verify the generated static documentation site (`dist-docs/`).
 *
 * Checks required pages, data-driven row counts against the truth files, and
 * that every local href/src resolves. Run after `tools/build-docs-site.mjs`.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');
const outDir = path.join(repoRoot, 'dist-docs');

const errors = [];
const required = [
  'index.html',
  'matrix.html',
  'demos.html',
  'api-surface.html',
  'docs-index.html',
  'assets/docs.css',
  'assets/docs.js',
  'docs/QUICKSTART.html',
  'docs/API.html',
  'docs/BOXSCENE.html',
  'CHANGELOG.html',
];
for (const file of required) {
  if (!fs.existsSync(path.join(outDir, file))) errors.push(`missing ${file}`);
}

function read(file) {
  return fs.readFileSync(path.join(outDir, file), 'utf8');
}

function countMatches(text, regex) {
  return (text.match(regex) ?? []).length;
}

const matrix = JSON.parse(fs.readFileSync(path.join(repoRoot, 'capability-matrix.json'), 'utf8'));
const demos = JSON.parse(fs.readFileSync(path.join(repoRoot, 'demo-manifest.json'), 'utf8'));
const surface = JSON.parse(fs.readFileSync(path.join(repoRoot, 'api-surface.json'), 'utf8'));
const expectedApiRows =
  surface.surfaces.wasm.types.reduce((sum, type) => sum + (type.members?.length ?? 0), 0) +
  surface.surfaces.wasm.functions.length +
  surface.surfaces.gameplay.types.reduce((sum, type) => sum + (type.members?.length ?? 0), 0) +
  surface.surfaces.gameplay.functions.length +
  surface.surfaces.js.length +
  surface.surfaces.node.length +
  surface.surfaces.php.length;

if (fs.existsSync(path.join(outDir, 'matrix.html'))) {
  const html = read('matrix.html');
  const rows = countMatches(html, /<tr data-status=/g);
  if (rows !== matrix.capabilities.length) {
    errors.push(`matrix rows ${rows} != capabilities ${matrix.capabilities.length}`);
  }
  for (const entry of matrix.capabilities) {
    if (!html.includes(entry.id)) errors.push(`matrix is missing ${entry.id}`);
  }
}
if (fs.existsSync(path.join(outDir, 'demos.html'))) {
  const html = read('demos.html');
  const rows = countMatches(html, /<tr data-status=/g);
  if (rows !== demos.pages.length) errors.push(`demo rows ${rows} != pages ${demos.pages.length}`);
  for (const entry of demos.pages) {
    if (!html.includes(entry.path)) errors.push(`demos is missing ${entry.path}`);
  }
}
if (fs.existsSync(path.join(outDir, 'api-surface.html'))) {
  const html = read('api-surface.html');
  const rows = countMatches(html, /<tr data-search=/g);
  if (rows !== expectedApiRows) errors.push(`api rows ${rows} != expected ${expectedApiRows}`);
  for (const key of ['wasmMembers', 'jsExports', 'phpMethods']) {
    if (!html.includes(String(surface.totals[key]))) {
      errors.push(`api page is missing total ${key}=${surface.totals[key]}`);
    }
  }
}
if (fs.existsSync(path.join(outDir, 'index.html'))) {
  const html = read('index.html');
  for (const file of ['matrix.html', 'api-surface.html', 'demos.html', 'docs-index.html']) {
    if (!html.includes(`href="${file}"`)) errors.push(`nav is missing ${file}`);
  }
}

// Every local href/src must resolve to a file on disk (repo-relative links to
// examples/ are allowed because the site is served from the repository root).
function walkHtml(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return walkHtml(full);
    return entry.isFile() && entry.name.endsWith('.html') ? [full] : [];
  });
}

let checkedLinks = 0;
for (const file of walkHtml(outDir)) {
  const html = fs.readFileSync(file, 'utf8');
  if (!html.includes('</html>')) errors.push(`${path.relative(outDir, file)}: truncated HTML`);
  for (const match of html.matchAll(/(?:href|src)=(["'])(.*?)\1/g)) {
    const raw = match[2].trim();
    if (
      raw.length === 0 ||
      raw.startsWith('#') ||
      raw.startsWith('/') ||
      raw.startsWith('//') ||
      /^(?:https?|mailto|data|javascript):/i.test(raw)
    ) {
      continue;
    }
    const target = raw.split('#')[0].split('?')[0];
    if (target.toLowerCase().endsWith('.md')) {
      errors.push(`${path.relative(outDir, file)}: unrewritten Markdown link ${raw}`);
      continue;
    }
    let decoded = target;
    try {
      decoded = decodeURIComponent(target);
    } catch {
      // keep raw
    }
    const resolved = path.resolve(path.dirname(file), decoded);
    checkedLinks += 1;
    if (!fs.existsSync(resolved)) {
      errors.push(`${path.relative(outDir, file)}: broken link ${raw}`);
    }
  }
}

if (errors.length > 0) {
  console.error(`FAIL: docs site has ${errors.length} problem(s)`);
  for (const error of errors.slice(0, 40)) console.error(`  ${error}`);
  process.exit(1);
}
console.log(
  `OK: docs site verified (${walkHtml(outDir).length} pages, ${checkedLinks} local links, ` +
    `${matrix.capabilities.length} capabilities, ${demos.pages.length} demos, ${expectedApiRows} API rows)`,
);
