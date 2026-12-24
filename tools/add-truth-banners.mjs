import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');

const MARKER = '<!-- truth-banner:v1 -->';

/**
 * Historical documents that describe intent, not verified capability.
 * Links are made relative to each file's depth so they resolve correctly.
 */
const targets = [
  'PLAN.md',
  'PRODUCT_PLAN.md',
  'API_DOCUMENTATION.md',
  'UPGRADE-COMPLETE.md',
  'UPGRADE-SUMMARY.md',
  'UPGRADE-PLAN.md',
  'THREEJS_COMPARISON.md',
  'docs/API.md',
  'docs/QUICKSTART.md',
  'docs/TUTORIAL.md',
  'examples/wasm/README.md',
  'examples/wasm/SUMMARY.md',
  'examples/wasm/QUICKSTART.md',
  'examples/wasm/FIX-README.md',
  'examples/wasm/UPGRADE-GUIDE.md',
];

function bannerFor(relPath) {
  const depth = relPath.split('/').length - 1;
  const p = '../'.repeat(depth);
  return `${MARKER}
> ⚠️ **历史文档（2026-12 之前），内容未经验证**
>
> 本文件记录的是当时的设计意图与宣称能力。2026-12-01 的审计确认其中多项能力
> **尚未实现或从未接入渲染路径**（例如 WebGPU 后端、glTF、阴影）。请勿以本文档
> 作为实现状态的依据。
>
> - 当前真实能力：[README「已验证可用」](${p}README.md) ＋ [capability-matrix.json](${p}capability-matrix.json)
> - 完整差距：[与 three.js r187 的差距分析](${p}docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)
> - 执行计划：[2027 产品与工程升级计划 v2.2](${p}docs/plan/2027-ENGINE-PRODUCT-PLAN.md)
> - 已确认决策：[ENGINE-UPGRADE-2027.md](${p}ENGINE-UPGRADE-2027.md)

---
`;
}

let added = 0;
let skipped = 0;
for (const rel of targets) {
  const file = path.join(repoRoot, rel);
  if (!fs.existsSync(file)) {
    console.warn(`skip (missing): ${rel}`);
    continue;
  }
  const content = fs.readFileSync(file, 'utf8');
  if (content.includes(MARKER)) {
    skipped += 1;
    continue;
  }
  const lines = content.split('\n');
  let insertAt = 0;
  if (lines[0]?.startsWith('# ')) insertAt = 1;
  while (insertAt < lines.length && lines[insertAt].trim() === '') insertAt += 1;
  lines.splice(insertAt, 0, '', bannerFor(rel), '');
  fs.writeFileSync(file, lines.join('\n'));
  added += 1;
  console.log(`banner added: ${rel}`);
}

console.log(`truth-banner: ${added} added, ${skipped} already present`);
