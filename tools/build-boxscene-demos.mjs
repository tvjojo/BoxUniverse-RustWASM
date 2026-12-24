/**
 * Regenerate the committed `.boxscene` demo artefacts:
 *
 *   - examples/rust/boxscene.scene.json  (the .boxscene document)
 *   - examples/rust/boxscene.html        (renderPage output)
 *
 * Both are also asserted by js/tests/node-sdk.test.ts, so a drift between the
 * builder and the committed pages fails the test suite.
 *
 * Usage (requires a built `js/dist`):
 *   npm --prefix js run build:js
 *   node tools/build-boxscene-demos.mjs
 */

import fs from 'node:fs';
import path from 'node:path';
import { register } from 'node:module';
import { fileURLToPath } from 'node:url';

// tsc emits extensionless ESM imports (moduleResolution: bundler); register a
// tiny resolve hook so Node can load js/dist directly.
register('./esm-ext-loader.mjs', import.meta.url);

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const distNode = path.join(repoRoot, 'js', 'dist', 'node', 'index.js');
const distScene = path.join(repoRoot, 'js', 'dist', 'sdk', 'demo-scene.js');

if (!fs.existsSync(distNode) || !fs.existsSync(distScene)) {
  console.error('js/dist is missing. Run `npm --prefix js run build:js` first.');
  process.exit(1);
}

const { renderPage } = await import(`file://${distNode}`);
const { SAMPLE_PAGE_OPTIONS, buildSampleScene } = await import(`file://${distScene}`);

const builder = buildSampleScene();
const document = builder.buildValidated();

const scenePath = path.join(repoRoot, 'examples', 'rust', 'boxscene.scene.json');
fs.writeFileSync(scenePath, builder.toJSON(true));

const pagePath = path.join(repoRoot, 'examples', 'rust', 'boxscene.html');
fs.writeFileSync(pagePath, renderPage(builder, SAMPLE_PAGE_OPTIONS));

console.log(
  `boxscene demos: ${document.scene.nodes.length} nodes, ` +
    `${document.scene.lights.length} lights, ${document.scene.cameras.length} camera(s)`,
);
console.log(`  ${path.relative(repoRoot, scenePath).replaceAll('\\', '/')}`);
console.log(`  ${path.relative(repoRoot, pagePath).replaceAll('\\', '/')}`);