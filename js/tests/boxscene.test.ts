import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import {
  BOXSCENE_VERSION,
  MAX_ASSET_BYTES,
  MAX_LIGHTS,
  codes,
  geometryMeshName,
  geometryScale,
  invalidId,
  parseHexColor,
  unsafeAssetUrl,
  validateBoxScene,
  validateBoxSceneJson,
} from '../src/format/boxscene';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const corpus = JSON.parse(
  fs.readFileSync(path.join(repoRoot, 'testdata/boxscene/cases.json'), 'utf8'),
) as {
  cases: Array<{
    name: string;
    ok: boolean;
    errors?: string[];
    warnings?: string[];
    json?: unknown;
    raw?: string;
  }>;
};

const sort = (list: string[] | undefined): string[] => [...(list ?? [])].sort();

describe('.boxscene fixture corpus (dual-end parity with the Rust validator)', () => {
  it('keeps a 41-case corpus in sync with crates/boxengine-format', () => {
    expect(corpus.cases.length).toBe(41);
    expect(corpus.cases.map((c) => c.name)).toContain('garden');
    expect(corpus.cases.map((c) => c.name)).toContain('asset-traversal');
    expect(corpus.cases.map((c) => c.name)).toContain('textured-material');
    expect(corpus.cases.map((c) => c.name)).toContain('texture-rotation');
  });

  for (const testCase of corpus.cases) {
    it(`${testCase.name} → ok=${testCase.ok}`, () => {
      const text = testCase.raw ?? JSON.stringify(testCase.json);
      const report = validateBoxSceneJson(text);

      expect(
        report.ok,
        `${testCase.name}: expected ok=${testCase.ok}, got ok=${report.ok} errors=${JSON.stringify(
          report.errors.map((e) => e.code),
        )}`,
      ).toBe(testCase.ok);

      expect(sort(report.errors.map((e) => e.code))).toEqual(sort(testCase.errors));
      expect(sort(report.warnings.map((w) => w.code))).toEqual(sort(testCase.warnings));

      for (const item of [...report.errors, ...report.warnings]) {
        expect(item.path, `${testCase.name}: issue without a path`).not.toBe('');
        expect(item.message, `${testCase.name}: issue without a message`).not.toBe('');
      }
    });
  }
});

describe('.boxscene helpers (parity with boxengine-format)', () => {
  it('accepts short and long hex colours', () => {
    expect(parseHexColor('#fff')).toEqual([1, 1, 1]);
    expect(parseHexColor('#FFFFFF')).toEqual([1, 1, 1]);
    const rgb = parseHexColor('#ff8a3d')!;
    expect(rgb[0]).toBeCloseTo(1, 6);
    expect(rgb[1]).toBeCloseTo(138 / 255, 5);
    expect(parseHexColor('fff')).toBeNull();
    expect(parseHexColor('#ff8a')).toBeNull();
    expect(parseHexColor('#zzzzzz')).toBeNull();
  });

  it('rejects every known asset-url escape', () => {
    for (const bad of [
      '../../etc/passwd',
      '%2e%2e/%2e%2e/secret',
      '..\\..\\secret',
      'http://169.254.169.254/latest/meta-data',
      'file:///etc/passwd',
      'C:\\windows\\system32',
      '/etc/passwd',
      '//evil.example/x.png',
      '',
      'a\u0000b.png',
      'x'.repeat(300),
    ]) {
      expect(unsafeAssetUrl(bad), `expected '${bad}' to be rejected`).not.toBeNull();
    }
    expect(unsafeAssetUrl('env/studio.hdr')).toBeNull();
    expect(unsafeAssetUrl('textures/wood.png')).toBeNull();
  });

  it('constrains ids but stays practical', () => {
    expect(invalidId('cube')).toBeNull();
    expect(invalidId('root_01')).toBeNull();
    expect(invalidId('a.b:c-d')).toBeNull();
    expect(invalidId('9lives')).toBeNull();
    expect(invalidId('.hidden')).toBe(codes.INVALID_ID);
    expect(invalidId('..')).toBe(codes.INVALID_ID);
    expect(invalidId('')).toBe(codes.INVALID_ID);
    expect(invalidId('x'.repeat(65))).toBe(codes.INVALID_ID);
    expect(invalidId('bad id')).toBe(codes.INVALID_ID);
    expect(invalidId('bad/id')).toBe(codes.INVALID_ID);
  });

  it('maps geometry params onto unit primitives', () => {
    expect(geometryMeshName('box')).toBe('box');
    expect(geometryMeshName('sphere')).toBe('sphere');
    expect(geometryMeshName('capsule')).toBe('capsule');
    expect(geometryMeshName('unknown')).toBe('box');

    expect(geometryScale('box', [2, 3, 4])).toEqual([2, 3, 4]);
    expect(geometryScale('sphere', [0.8])).toEqual([1.6, 1.6, 1.6]);
    expect(geometryScale('plane', [8, 6])).toEqual([8, 1, 6]);
    expect(geometryScale('cylinder', [0.5, 2])).toEqual([1, 2, 1]);
    expect(geometryScale('capsule', [0.35, 1.6])).toEqual([0.7, 1.6, 0.7]);
    expect(geometryScale('box', [])).toEqual([1, 1, 1]);
  });

  it('exports the shared limits and codes', () => {
    expect(BOXSCENE_VERSION).toBe('1.0');
    expect(MAX_ASSET_BYTES).toBe(64 * 1024 * 1024);
    expect(MAX_LIGHTS).toBe(8);
    expect(codes.UNSAFE_ASSET_URL).toBe('unsafe_asset_url');
    expect(codes.CYCLIC_HIERARCHY).toBe('cyclic_hierarchy');
    expect(codes.SHADOW_FLAGS_IGNORED).toBe('shadow_flags_ignored');
    expect(codes.ASSET_TOO_LARGE).toBe('asset_too_large');
  });

  it('rejects a non-object root', () => {
    const report = validateBoxScene([]);
    expect(report.ok).toBe(false);
    expect(report.errors[0].code).toBe(codes.INVALID_ROOT);
  });

  it('reports malformed JSON as invalid_json', () => {
    const report = validateBoxSceneJson('{"version": "1.0",');
    expect(report.ok).toBe(false);
    expect(report.errors[0].code).toBe(codes.INVALID_JSON);
    expect(report.errors[0].path).toBe('$');
  });

  it('accepts the garden scene without warnings (loader-ready)', () => {
    const garden = corpus.cases.find((c) => c.name === 'garden')!;
    const report = validateBoxScene(garden.json);
    expect(report.ok).toBe(true);
    expect(report.warnings).toEqual([]);
    const scene = garden.json as { scene: { nodes: unknown[]; lights: unknown[] } };
    expect(scene.scene.nodes).toHaveLength(7);
    expect(scene.scene.lights).toHaveLength(2);
  });
});