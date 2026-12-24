import fs from 'node:fs';
import path from 'node:path';
import { buildManifest, repoRoot } from './demo-manifest-lib.mjs';

const manifest = buildManifest();
const out = path.join(repoRoot, 'demo-manifest.json');
fs.writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`demo-manifest.json: ${manifest.totals.pages} pages, ${manifest.totals.demos} demos, ${manifest.totals.aux} aux`);
console.log(`  real=${manifest.totals.real} partial=${manifest.totals.partial} canvas2d=${manifest.totals.canvas2d} broken=${manifest.totals.broken} uiMock=${manifest.totals.uiMock} legacy=${manifest.totals.legacy}`);
