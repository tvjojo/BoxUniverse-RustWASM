import fs from 'node:fs';
import path from 'node:path';
import { buildManifest, repoRoot, walkHtml } from './demo-manifest-lib.mjs';

const manifestPath = path.join(repoRoot, 'demo-manifest.json');
if (!fs.existsSync(manifestPath)) {
  console.error('FAIL: demo-manifest.json is missing. Run: node tools/build-demo-manifest.mjs');
  process.exit(1);
}

const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
const actual = walkHtml(path.join(repoRoot, 'examples'))
  .map((p) => path.relative(repoRoot, p).replaceAll('\\', '/'))
  .sort();
const listed = manifest.pages.map((p) => p.path).sort();

const errors = [];
if (JSON.stringify(actual) !== JSON.stringify(listed)) {
  const missing = actual.filter((p) => !listed.includes(p));
  const extra = listed.filter((p) => !actual.includes(p));
  if (missing.length) errors.push(`missing from manifest: ${missing.join(', ')}`);
  if (extra.length) errors.push(`manifest lists missing files: ${extra.join(', ')}`);
}

const demos = manifest.pages.filter((p) => p.kind === 'demo').length;
if (demos < 119) errors.push(`expected at least 119 demo pages, got ${demos}`);
if (manifest.pages.some((p) => p.status === 'unknown')) errors.push('unknown status remains');
if (manifest.pages.some((p) => !p.evidence)) errors.push('every page must carry evidence');

if (errors.length) {
  console.error('FAIL: demo manifest verification');
  for (const e of errors) console.error(` - ${e}`);
  process.exit(1);
}

console.log(`OK: ${manifest.pages.length} pages (${demos} demos) verified; no unknown status.`);
