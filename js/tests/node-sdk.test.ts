import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import {
  AssetError,
  fetchAsset,
  isPrivateHost,
  readLocalAsset,
  readSceneAssets,
  resolveAssetPath,
} from '../src/node/assets';
import { buildSampleScene, SAMPLE_PAGE_OPTIONS } from '../src/sdk/demo-scene';
import { BoxSceneError, SceneBuilder, renderPage } from '../src/sdk/scene';
import { validateBoxScene } from '../src/format/boxscene';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function codeOf(run: () => unknown): string {
  try {
    run();
  } catch (error) {
    if (error instanceof AssetError) return error.code;
    throw error;
  }
  throw new Error('expected an AssetError, but nothing was thrown');
}

async function asyncCodeOf(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
  } catch (error) {
    if (error instanceof AssetError) return error.code;
    throw error;
  }
  throw new Error('expected an AssetError, but nothing was thrown');
}

// ---------------------------------------------------------------------------
// Scene builder
// ---------------------------------------------------------------------------

describe('SceneBuilder (Node SDK, P2-D3)', () => {
  it('builds the sample scene with a valid .boxscene document', () => {
    const builder = buildSampleScene();
    const report = builder.validate();
    expect(report.ok, JSON.stringify(report.errors, null, 2)).toBe(true);
    expect(report.warnings).toEqual([]);

    const document = builder.build();
    expect(document.version).toBe('1.0');
    expect(document.meta?.generator).toBe('boxengine-node/1.0');
    expect(document.scene.nodes).toHaveLength(9);
    expect(document.scene.lights).toHaveLength(3);
    expect(document.scene.cameras).toHaveLength(1);
    expect(document.assets?.files).toHaveLength(1);
    expect(document.scene.background).toBe('#0b1020');
  });

  it('links children through the parent option', () => {
    const document = buildSampleScene().build();
    const props = document.scene.nodes.find((node) => node.id === 'props')!;
    expect(props.type).toBe('Group');
    expect(props.children).toEqual(['cube', 'sphere', 'capsule', 'cylinder', 'cone']);

    const cube = document.scene.nodes.find((node) => node.id === 'cube')!;
    expect(cube.children).toBeUndefined();
    expect(cube.transform?.position).toEqual([-3.5, 1.6, 0]);
    expect(cube.material?.color).toBe('#ff8a3d');
  });

  it('carries castShadow and material alphaTest through the builder and validator', () => {
    const builder = new SceneBuilder().addBox('leaf', [1, 1, 1], {
      castShadow: false,
      material: { color: '#ffffff', alphaTest: 0.4 },
    });
    const document = builder.build();
    expect(document.scene.nodes[0].castShadow).toBe(false);
    expect(document.scene.nodes[0].material?.alphaTest).toBe(0.4);
    expect(builder.validate().errors).toEqual([]);

    const invalid = new SceneBuilder().addBox('bad', [1, 1, 1], {
      material: { alphaTest: 1.5 },
    });
    const report = invalid.validate();
    expect(report.ok).toBe(false);
    expect(report.errors[0]).toMatchObject({
      code: 'invalid_material',
      path: '$/scene/nodes/bad/material/alphaTest',
    });
  });

  it('carries texture map / UV and validates asset references', () => {
    const builder = new SceneBuilder()
      .baseUrl('assets/')
      .asset('checker.png', 'png', { id: 'checker', bytes: 4 })
      .addBox('pane', [1, 1, 1], {
        material: {
          color: '#ffffff',
          map: 'checker',
          uvRepeat: [2, 2],
          uvOffset: [0.25, 0.5],
          uvRotation: Math.PI / 2,
          uvCenter: [0.5, 0.5],
        },
      });
    const material = builder.build().scene.nodes[0].material!;
    expect(material.map).toBe('checker');
    expect(material.uvRepeat).toEqual([2, 2]);
    expect(material.uvOffset).toEqual([0.25, 0.5]);
    expect(material.uvRotation).toBeCloseTo(Math.PI / 2, 10);
    expect(material.uvCenter).toEqual([0.5, 0.5]);
    expect(builder.validate().errors).toEqual([]);

    const missing = new SceneBuilder().addBox('pane', [1, 1, 1], {
      material: { map: 'missing' },
    });
    expect(missing.validate().errors[0]).toMatchObject({
      code: 'unknown_asset',
      path: '$/scene/nodes/pane/material/map',
    });

    const badUv = new SceneBuilder().addBox('pane', [1, 1, 1], {
      material: { uvRepeat: [1] as unknown as [number, number] },
    });
    expect(badUv.validate().errors[0]).toMatchObject({
      code: 'invalid_texture',
      path: '$/scene/nodes/pane/material/uvRepeat',
    });

    const badRotation = new SceneBuilder().addBox('pane', [1, 1, 1], {
      material: { uvRotation: Number.NaN },
    });
    expect(badRotation.validate().errors[0]).toMatchObject({
      code: 'invalid_texture',
      path: '$/scene/nodes/pane/material/uvRotation',
    });

    const badCenter = new SceneBuilder().addBox('pane', [1, 1, 1], {
      material: { uvCenter: [0.5] as unknown as [number, number] },
    });
    expect(badCenter.validate().errors[0]).toMatchObject({
      code: 'invalid_texture',
      path: '$/scene/nodes/pane/material/uvCenter',
    });
  });

  it('rejects duplicate ids', () => {
    const builder = new SceneBuilder().addBox('a', [1, 1, 1]).addBox('a', [1, 1, 1]);
    expect(() => builder.build()).toThrow(BoxSceneError);
    expect(() => builder.build()).toThrow(/duplicate node id 'a'/);
  });

  it('rejects an unknown parent', () => {
    const builder = new SceneBuilder().addBox('child', [1, 1, 1], { parent: 'ghost' });
    expect(() => builder.build()).toThrow(/unknown parent 'ghost'/);
  });

  it('throws with structured issues when the document is invalid', () => {
    const builder = new SceneBuilder().addBox('a', [1, 1, 1], {
      material: { color: '#nope' },
    });
    let caught: BoxSceneError | undefined;
    try {
      builder.buildValidated();
    } catch (error) {
      caught = error as BoxSceneError;
    }
    expect(caught).toBeInstanceOf(BoxSceneError);
    expect(caught!.issues.some((issue) => issue.code === 'invalid_color')).toBe(true);
  });

  it('emits canonical pretty JSON that re-validates', () => {
    const text = buildSampleScene().toJSON(true);
    expect(text.endsWith('\n')).toBe(true);
    expect(validateBoxScene(JSON.parse(text)).ok).toBe(true);
    expect(text).toContain('"version": "1.0"');
  });
});

// ---------------------------------------------------------------------------
// Page generation
// ---------------------------------------------------------------------------

describe('renderPage', () => {
  const html = renderPage(buildSampleScene(), SAMPLE_PAGE_OPTIONS);

  it('wires the WASM module, the validator and the loader', () => {
    expect(html).toContain('<canvas id="boxscene-stage">');
    expect(html).toContain('../../pkg/boxengine_wasm.js');
    expect(html).toContain('boxscene_validate(');
    expect(html).toContain('boxscene_load(');
    expect(html).toContain('<meta name="generator" content="boxengine-node/1.0" />');
    expect(html).toContain('window.__boxscene');
  });

  it('inlines a JSON payload that cannot break out of the script tag', () => {
    const match = html.match(/const sceneData = (.*);\nconst canvasId/);
    expect(match, 'inline scene payload not found').not.toBeNull();
    const payload = match![1];
    expect(payload).not.toContain('</');
    expect(payload).not.toContain('<');
    const parsed = JSON.parse(payload);
    expect(validateBoxScene(parsed).ok).toBe(true);
    expect(parsed.scene.nodes).toHaveLength(9);
  });

  it('escapes the title and rejects an unsafe canvas id', () => {
    const hostile = renderPage(buildSampleScene(), {
      title: '<script>alert(1)</script>',
      canvasId: 'stage',
      wasmPath: './boxengine_wasm.js',
    });
    expect(hostile).not.toContain('<script>alert(1)</script>');
    expect(hostile).toContain('&lt;script&gt;alert(1)&lt;/script&gt;');

    expect(() =>
      renderPage(buildSampleScene(), { canvasId: 'stage" onload="x' }),
    ).toThrow(BoxSceneError);
  });

  it('refuses to render an invalid document', () => {
    const invalid = { version: '1.0', scene: { nodes: [{ id: '.bad', type: 'Mesh' }] } };
    expect(() => renderPage(invalid, { wasmPath: './boxengine_wasm.js' })).toThrow(
      BoxSceneError,
    );
  });

  it('matches the committed demo artefacts (drift guard)', () => {
    const sceneJson = fs.readFileSync(
      path.join(repoRoot, 'examples/rust/boxscene.scene.json'),
      'utf8',
    );
    expect(sceneJson).toBe(buildSampleScene().toJSON(true));

    const page = fs.readFileSync(path.join(repoRoot, 'examples/rust/boxscene.html'), 'utf8');
    expect(page).toBe(renderPage(buildSampleScene(), SAMPLE_PAGE_OPTIONS));
  });
});

// ---------------------------------------------------------------------------
// Asset security: path
// ---------------------------------------------------------------------------

describe('asset security — local path policy (P2-D4)', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'boxscene-assets-'));
  const outside = fs.mkdtempSync(path.join(os.tmpdir(), 'boxscene-outside-'));
  fs.mkdirSync(path.join(tmp, 'env'), { recursive: true });
  fs.writeFileSync(path.join(tmp, 'env', 'studio.hdr'), Buffer.alloc(64, 1));
  fs.writeFileSync(path.join(tmp, 'big.bin'), Buffer.alloc(2048, 2));
  fs.writeFileSync(path.join(tmp, 'note.txt'), 'not an asset');
  fs.writeFileSync(path.join(outside, 'secret.png'), Buffer.alloc(8, 9));

  let symlinkOk = false;
  beforeAll(() => {
    try {
      fs.symlinkSync(path.join(outside, 'secret.png'), path.join(tmp, 'link.png'));
      symlinkOk = true;
    } catch {
      symlinkOk = false; // Windows without developer mode / admin
    }
  });
  afterAll(() => {
    fs.rmSync(tmp, { recursive: true, force: true });
    fs.rmSync(outside, { recursive: true, force: true });
  });

  it('resolves a safe relative url inside the base directory', () => {
    const resolved = resolveAssetPath(tmp, 'env/studio.hdr');
    expect(resolved.startsWith(path.resolve(tmp))).toBe(true);
    expect(resolved.endsWith(path.join('env', 'studio.hdr'))).toBe(true);
  });

  it('rejects every traversal / scheme escape with a structured code', () => {
    for (const bad of [
      '../../etc/passwd',
      '%2e%2e/%2e%2e/secret',
      '..\\..\\secret',
      'http://evil.example/x.png',
      'file:///etc/passwd',
      'C:\\windows\\system32',
      '/etc/passwd',
      '//evil.example/x.png',
      'a\u0000b.png',
    ]) {
      expect(codeOf(() => resolveAssetPath(tmp, bad)), `url: ${bad}`).toMatch(
        /unsafe_asset_url|invalid_asset_url|remote_blocked/,
      );
    }
    // A scheme is reported as `remote_blocked` (the loader never fetches).
    expect(codeOf(() => resolveAssetPath(tmp, 'http://evil.example/x.png'))).toBe(
      'remote_blocked',
    );
  });

  it('refuses to read outside the base directory through a symlink', () => {
    if (!symlinkOk) return; // privilege-restricted on some Windows setups
    expect(codeOf(() => readLocalAsset(tmp, 'link.png'))).toBe('unsafe_asset_url');
  });

  it('enforces the per-file size cap before and after reading', () => {
    expect(readLocalAsset(tmp, 'env/studio.hdr').byteLength).toBe(64);
    expect(codeOf(() => readLocalAsset(tmp, 'big.bin', { maxBytes: 1024 }))).toBe(
      'asset_too_large',
    );
    expect(codeOf(() => readLocalAsset(tmp, 'env/studio.hdr', { maxBytes: 8 }))).toBe(
      'asset_too_large',
    );
  });

  it('enforces the extension allowlist and reports missing files', () => {
    expect(codeOf(() => readLocalAsset(tmp, 'note.txt'))).toBe('unsupported_asset_type');
    expect(codeOf(() => readLocalAsset(tmp, 'missing.png'))).toBe('asset_missing');
    // The allowlist is policy, not a hard restriction.
    expect(readLocalAsset(tmp, 'note.txt', { allowedExtensions: ['txt'] }).byteLength).toBe(
      'not an asset'.length,
    );
  });
});

// ---------------------------------------------------------------------------
// Asset security: manifest totals
// ---------------------------------------------------------------------------

describe('asset security — manifest totals', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'boxscene-manifest-'));
  fs.mkdirSync(path.join(tmp, 'env'), { recursive: true });
  fs.writeFileSync(path.join(tmp, 'env', 'studio.hdr'), Buffer.alloc(64, 1));
  afterAll(() => fs.rmSync(tmp, { recursive: true, force: true }));

  it('reads every declared asset', () => {
    const scene = {
      assets: {
        baseUrl: 'assets/',
        files: [{ id: 'env', url: 'env/studio.hdr', type: 'hdr', bytes: 64 }],
      },
    };
    const resolved = readSceneAssets(scene, { baseDir: tmp });
    expect(resolved).toHaveLength(1);
    expect(resolved[0].bytes).toBe(64);
    expect(resolved[0].buffer.byteLength).toBe(64);
  });

  it('rejects a file larger than the manifest declares', () => {
    const scene = {
      assets: { files: [{ id: 'env', url: 'env/studio.hdr', type: 'hdr', bytes: 8 }] },
    };
    expect(codeOf(() => readSceneAssets(scene, { baseDir: tmp }))).toBe('asset_too_large');
  });

  it('rejects a manifest whose total exceeds the cap', () => {
    const scene = {
      assets: {
        files: [
          { id: 'a', url: 'env/studio.hdr', type: 'hdr', bytes: 64 },
          { id: 'b', url: 'env/studio.hdr', type: 'hdr', bytes: 64 },
        ],
      },
    };
    expect(codeOf(() => readSceneAssets(scene, { baseDir: tmp, maxTotalBytes: 100 }))).toBe(
      'assets_too_large',
    );
  });

  it('requires a base directory', () => {
    const scene = { assets: { files: [{ id: 'a', url: 'a.png', type: 'png' }] } };
    expect(codeOf(() => readSceneAssets(scene))).toBe('base_dir_missing');
  });
});

// ---------------------------------------------------------------------------
// PHP SDK parity (P2-D2): the committed PHP artefacts must be valid for the
// TypeScript validator and structurally identical to the Node builder.
// ---------------------------------------------------------------------------

describe('PHP SDK cross-language parity', () => {
  const phpScenePath = path.join(repoRoot, 'examples/php/boxscene.scene.json');

  it('the PHP-generated .boxscene validates here too', () => {
    const document = JSON.parse(fs.readFileSync(phpScenePath, 'utf8'));
    const report = validateBoxScene(document);
    expect(report.ok, JSON.stringify(report.errors, null, 2)).toBe(true);
    expect(report.warnings).toEqual([]);
    expect(document.version).toBe('1.0');
    expect(document.meta.generator).toBe('boxengine-php/1.0');
    expect(document.scene.nodes).toHaveLength(9);
    expect(document.scene.lights).toHaveLength(3);
    expect(document.scene.cameras).toHaveLength(1);
  });

  it('PHP and Node build the same scene (ids, transforms, materials, lights)', () => {
    const php = JSON.parse(fs.readFileSync(phpScenePath, 'utf8'));
    const node = buildSampleScene().build();
    expect(php.scene).toEqual(node.scene);
    expect(php.assets).toEqual(node.assets);
    expect(php.version).toBe(node.version);
  });

  it('the committed PHP page boots through boxscene_load', () => {
    const html = fs.readFileSync(path.join(repoRoot, 'examples/php/boxscene.html'), 'utf8');
    expect(html).toContain('<meta name="generator" content="boxengine-php/1.0" />');
    expect(html).toContain('boxscene_validate(');
    expect(html).toContain('boxscene_load(');
    expect(html).toContain('../../pkg/boxengine_wasm.js');
    expect(html).toContain('window.__boxscene');
  });
});

// ---------------------------------------------------------------------------
// Asset security: remote (timeout / SSRF)
// ---------------------------------------------------------------------------

describe('asset security — remote fetch policy', () => {
  let server: http.Server;
  let origin = '';

  beforeAll(async () => {
    server = http.createServer((req, res) => {
      const url = req.url ?? '/';
      if (url.startsWith('/ok.png')) {
        res.writeHead(200, { 'content-type': 'image/png' });
        res.end(Buffer.alloc(32, 7));
      } else if (url.startsWith('/big.bin')) {
        res.writeHead(200, { 'content-length': String(8192) });
        res.end(Buffer.alloc(8192, 3));
      } else if (url.startsWith('/slow.bin')) {
        // Deliberately never responds: the client must hit its deadline.
      } else {
        res.writeHead(404, { 'content-type': 'text/plain' });
        res.end('not found');
      }
    });
    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
    const address = server.address();
    origin = `http://127.0.0.1:${typeof address === 'object' && address ? address.port : 0}`;
  });

  afterAll(async () => {
    server.closeAllConnections?.();
    await new Promise<void>((resolve) => server.close(() => resolve()));
  });

  it('blocks remote loading unless it is explicitly enabled', async () => {
    expect(await asyncCodeOf(() => fetchAsset(`${origin}/ok.png`))).toBe('remote_blocked');
  });

  it('requires a non-empty host allowlist', async () => {
    expect(
      await asyncCodeOf(() => fetchAsset(`${origin}/ok.png`, { allowRemote: true })),
    ).toBe('host_not_allowed');
    expect(
      await asyncCodeOf(() =>
        fetchAsset(`${origin}/ok.png`, { allowRemote: true, allowedHosts: ['example.com'] }),
      ),
    ).toBe('host_not_allowed');
  });

  it('blocks private / loopback hosts by default (SSRF guard)', async () => {
    expect(
      await asyncCodeOf(() =>
        fetchAsset(`${origin}/ok.png`, {
          allowRemote: true,
          allowedHosts: ['127.0.0.1'],
        }),
      ),
    ).toBe('private_host_blocked');
  });

  it('rejects non-http protocols', async () => {
    expect(
      await asyncCodeOf(() =>
        fetchAsset('ftp://127.0.0.1/ok.png', {
          allowRemote: true,
          allowedHosts: ['127.0.0.1'],
          allowPrivateHosts: true,
        }),
      ),
    ).toBe('unsafe_asset_url');
  });

  it('fetches an allowlisted host once private access is granted', async () => {
    const buffer = await fetchAsset(`${origin}/ok.png`, {
      allowRemote: true,
      allowedHosts: ['127.0.0.1'],
      allowPrivateHosts: true,
    });
    expect(buffer.byteLength).toBe(32);
  });

  it('aborts a stalled response at the deadline', async () => {
    expect(
      await asyncCodeOf(() =>
        fetchAsset(`${origin}/slow.bin`, {
          allowRemote: true,
          allowedHosts: ['127.0.0.1'],
          allowPrivateHosts: true,
          timeoutMs: 150,
        }),
      ),
    ).toBe('asset_timeout');
  }, 15_000);

  it('enforces the size cap on declared and streamed bodies', async () => {
    expect(
      await asyncCodeOf(() =>
        fetchAsset(`${origin}/big.bin`, {
          allowRemote: true,
          allowedHosts: ['127.0.0.1'],
          allowPrivateHosts: true,
          maxBytes: 1024,
        }),
      ),
    ).toBe('asset_too_large');
  });

  it('reports HTTP failures', async () => {
    expect(
      await asyncCodeOf(() =>
        fetchAsset(`${origin}/missing.png`, {
          allowRemote: true,
          allowedHosts: ['127.0.0.1'],
          allowPrivateHosts: true,
        }),
      ),
    ).toBe('asset_fetch_failed');
  });

  it('classifies private hosts', () => {
    for (const host of [
      'localhost',
      '127.0.0.1',
      '10.1.2.3',
      '192.168.1.1',
      '169.254.169.254',
      '172.20.0.5',
      '::1',
      'fd00::1',
    ]) {
      expect(isPrivateHost(host), host).toBe(true);
    }
    for (const host of ['example.com', '8.8.8.8', '172.15.0.1', '172.32.0.1', 'cdn.box']) {
      expect(isPrivateHost(host), host).toBe(false);
    }
  });
});