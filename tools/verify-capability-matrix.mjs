import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');
const matrixPath = path.join(repoRoot, 'capability-matrix.json');

// Regenerate, then compare, so a stale committed matrix fails CI.
const existed = fs.existsSync(matrixPath);
const before = existed ? fs.readFileSync(matrixPath, 'utf8') : '';
spawnSync(process.execPath, [path.join(__dirname, 'build-capability-matrix.mjs')], {
  stdio: 'inherit',
  cwd: repoRoot,
});
const after = fs.readFileSync(matrixPath, 'utf8');

const errors = [];
if (existed && before !== after) {
  errors.push('capability-matrix.json is stale; commit the regenerated file');
}

const matrix = JSON.parse(after);
const missing = matrix.capabilities.filter((c) => c.missingEvidence.length > 0);
if (missing.length) {
  for (const c of missing) {
    errors.push(`capability ${c.id} references missing evidence: ${c.missingEvidence.join(', ')}`);
  }
}

// P0 baseline invariants: these must hold or the reset has not happened.
const byId = new Map(matrix.capabilities.map((c) => [c.id, c]));
const mustBeReal = ['math.vec3', 'math.mat4', 'scene.graph', 'demo.manifest', 'demo.badges'];
for (const id of mustBeReal) {
  const cap = byId.get(id);
  if (!cap) errors.push(`required capability ${id} is missing`);
  else if (cap.status !== 'real') errors.push(`required capability ${id} must be real, got ${cap.status}`);
}

if (matrix.totals.real === 0) {
  errors.push('no capability is backed by an automated test; the matrix is decorative');
}

if (errors.length) {
  console.error('FAIL: capability matrix verification');
  for (const e of errors) console.error(` - ${e}`);
  process.exit(1);
}

console.log(
  `OK: capability matrix verified (${matrix.totals.real} real / ${matrix.totals.partial} partial / ${matrix.totals.none} none).`,
);
