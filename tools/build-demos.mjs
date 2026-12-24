import fs from 'node:fs';
import path from 'node:path';
import { buildManifest, repoRoot, walkHtml } from './demo-manifest-lib.mjs';

const manifest = buildManifest();
const manifestPath = path.join(repoRoot, 'demo-manifest.json');
fs.writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);

const srcDir = path.join(repoRoot, 'examples');
const outDir = path.join(repoRoot, 'dist-demos');
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });
fs.cpSync(srcDir, outDir, { recursive: true });

const badgeStyle = [
  'position:fixed',
  'right:10px',
  'bottom:10px',
  'z-index:2147483647',
  'padding:4px 9px',
  'border-radius:4px',
  'font:12px/1.4 -apple-system,Segoe UI,sans-serif',
  'color:#fff',
  'background:#334155',
  'box-shadow:0 2px 8px rgba(0,0,0,.35)',
  'pointer-events:auto',
  'text-decoration:none',
  'opacity:.92',
].join(';');

const badgeColor = {
  real: '#15803d',
  partial: '#b45309',
  canvas2d: '#1d4ed8',
  broken: '#b91c1c',
  'ui-mock': '#6b7280',
  legacy: '#4b5563',
};
const badgeLabel = {
  real: 'Real',
  partial: 'Partial',
  canvas2d: 'Canvas2D',
  broken: 'Broken (P0)',
  'ui-mock': 'UI Mock',
  legacy: 'Legacy',
};

const byRel = new Map(manifest.pages.map((p) => [p.path.replaceAll('\\', '/'), p]));
let injected = 0;
for (const file of walkHtml(outDir)) {
  const rel = path.relative(outDir, file).replaceAll('\\', '/');
  const info = byRel.get(`examples/${rel}`);
  if (!info) continue;
  let html = fs.readFileSync(file, 'utf8');
  if (html.includes('data-boxengine-demo-badge')) continue;
  const label = badgeLabel[info.status] ?? info.status;
  const color = badgeColor[info.status] ?? '#334155';
  const badge = `<div data-boxengine-demo-badge data-status="${info.status}" data-renderer="${info.renderer}" title="${info.evidence.replaceAll('"', '&quot;')}" style="${badgeStyle};background:${color}">${label} · ${info.renderer}</div>\n`;
  if (/<\/body>/i.test(html)) html = html.replace(/<\/body>/i, `${badge}</body>`);
  else html += `\n${badge}`;
  fs.writeFileSync(file, html);
  injected += 1;
}

fs.copyFileSync(manifestPath, path.join(outDir, 'demo-manifest.json'));
console.log(`dist-demos: copied ${manifest.totals.pages} pages, injected ${injected} badges`);
console.log(`  demos=${manifest.totals.demos} aux=${manifest.totals.aux}`);
