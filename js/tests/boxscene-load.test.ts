import { createHash } from 'node:crypto';
import { describe, expect, it, vi } from 'vitest';

import {
  BoxSceneLoadError,
  loadBoxScene,
  resolveBoxSceneAssetUrl,
  type BoxSceneLoadEngine,
  type TexturePixels,
} from '../src/sdk/load';
import type { BoxSceneData } from '../src/sdk/scene';

const BYTES = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x01, 0x02, 0x03, 0x04]);
const SHA = createHash('sha256').update(BYTES).digest('hex');
const PIXELS: TexturePixels = {
  width: 2,
  height: 2,
  data: new Uint8Array(16).fill(0x7f),
};

function buildScene(overrides: Partial<BoxSceneData['assets']> = {}): BoxSceneData {
  return {
    version: '1.0',
    scene: {
      nodes: [
        {
          id: 'pane',
          type: 'Mesh',
          geometry: { kind: 'plane', params: [2, 2] },
          material: { kind: 'standard', color: '#ffffff', opacity: 1, map: 'checker' },
        },
      ],
      lights: [],
      cameras: [],
    },
    assets: {
      baseUrl: 'assets/',
      files: [
        { id: 'checker', url: 'checker.png', type: 'png', bytes: BYTES.length, sha256: SHA },
        { id: 'unused', url: 'unused.png', type: 'png', bytes: 1 },
      ],
      ...overrides,
    },
  };
}

class FakeEngine implements BoxSceneLoadEngine {
  readonly uploaded = new Map<string, { width: number; height: number; bytes: number }>();
  loadedJson: string | null = null;
  loadError: Error | null = null;
  missing: string[] = [];
  warnings: string[] = [];
  uploadError: Error | null = null;

  upload_texture(
    name: string,
    width: number,
    height: number,
    pixels: Uint8Array,
  ): number {
    if (this.uploadError) throw this.uploadError;
    this.uploaded.set(name, { width, height, bytes: pixels.length });
    return this.uploaded.size - 1;
  }

  texture_slot(name: string): number | undefined {
    return this.uploaded.has(name) ? 0 : undefined;
  }

  remove_texture(name: string): boolean {
    return this.uploaded.delete(name);
  }

  boxscene_load(json: string): void {
    if (this.loadError) throw this.loadError;
    this.loadedJson = json;
  }

  boxscene_warnings(): string[] {
    return this.warnings;
  }

  boxscene_missing_textures(): string[] {
    return this.missing;
  }
}

function okFetch(bytes: Uint8Array = BYTES): typeof fetch {
  return vi.fn(async () => new Response(bytes, { status: 200 })) as unknown as typeof fetch;
}

function loadOptions(fetchImpl: typeof fetch = okFetch()) {
  return {
    fetch: fetchImpl,
    decode: vi.fn(async () => PIXELS),
  };
}

describe('loadBoxScene texture pipeline', () => {
  it('uploads referenced textures before loading and reports them', async () => {
    const engine = new FakeEngine();
    const decode = vi.fn(async () => PIXELS);
    const fetchImpl = okFetch();

    const report = await loadBoxScene(engine, buildScene(), { fetch: fetchImpl, decode });

    expect(fetchImpl).toHaveBeenCalledTimes(1);
    expect(String((fetchImpl as unknown as ReturnType<typeof vi.fn>).mock.calls[0][0])).toBe(
      'assets/checker.png',
    );
    expect(decode).toHaveBeenCalledWith(BYTES, expect.objectContaining({ id: 'checker' }));
    expect(engine.uploaded.get('checker')).toEqual({ width: 2, height: 2, bytes: 16 });
    expect(engine.loadedJson).toBe(JSON.stringify(buildScene()));
    expect(report.textures).toEqual([
      {
        id: 'checker',
        url: 'assets/checker.png',
        width: 2,
        height: 2,
        decodedBytes: BYTES.length,
        reused: false,
      },
    ]);
    expect(report.missingTextures).toEqual([]);
  });

  it('does not fetch assets that no material references', async () => {
    const engine = new FakeEngine();
    const fetchImpl = okFetch();
    await loadBoxScene(engine, buildScene(), loadOptions(fetchImpl));
    const urls = (fetchImpl as unknown as ReturnType<typeof vi.fn>).mock.calls.map((c) =>
      String(c[0]),
    );
    expect(urls).toEqual(['assets/checker.png']);
    expect(engine.uploaded.has('unused')).toBe(false);
  });

  it('honours an explicit baseUrl override', async () => {
    const engine = new FakeEngine();
    const fetchImpl = okFetch();
    await loadBoxScene(engine, buildScene(), {
      ...loadOptions(fetchImpl),
      baseUrl: '/cdn/scenes/',
    });
    expect(resolveBoxSceneAssetUrl('/cdn/scenes/', 'checker.png')).toBe(
      '/cdn/scenes/checker.png',
    );
    expect(String((fetchImpl as unknown as ReturnType<typeof vi.fn>).mock.calls[0][0])).toBe(
      '/cdn/scenes/checker.png',
    );
  });

  it('accepts a raw JSON string and validates it first', async () => {
    const engine = new FakeEngine();
    await loadBoxScene(engine, JSON.stringify(buildScene()), loadOptions());
    expect(engine.loadedJson).not.toBeNull();

    await expect(loadBoxScene(engine, '{"version":"1.0",', loadOptions())).rejects.toMatchObject({
      code: 'invalid_scene',
    });
  });

  it('rejects an invalid document before fetching', async () => {
    const engine = new FakeEngine();
    const fetchImpl = okFetch();
    const scene = buildScene();
    scene.scene.nodes[0].material!.map = 'missing';

    await expect(loadBoxScene(engine, scene, loadOptions(fetchImpl))).rejects.toMatchObject({
      code: 'invalid_scene',
    });
    expect(fetchImpl).not.toHaveBeenCalled();
  });

  it('verifies sha256 when declared and rejects a mismatch', async () => {
    const engine = new FakeEngine();
    await expect(loadBoxScene(engine, buildScene(), loadOptions())).resolves.toBeTruthy();

    const bad = buildScene();
    bad.assets!.files[0].sha256 = '0'.repeat(64);
    const fresh = new FakeEngine();
    await expect(loadBoxScene(fresh, bad, loadOptions())).rejects.toMatchObject({
      code: 'asset_hash_mismatch',
    });
    expect(fresh.uploaded.size).toBe(0);
  });

  it('rejects a declared byte-size mismatch', async () => {
    const scene = buildScene();
    scene.assets!.files[0].bytes = 999;
    const engine = new FakeEngine();
    await expect(loadBoxScene(engine, scene, loadOptions())).rejects.toMatchObject({
      code: 'asset_size_mismatch',
    });
  });

  it('surfaces HTTP failures with the asset id', async () => {
    const engine = new FakeEngine();
    const fetchImpl = vi.fn(async () => new Response('nope', { status: 404 })) as unknown as typeof fetch;
    await expect(loadBoxScene(engine, buildScene(), loadOptions(fetchImpl))).rejects.toMatchObject({
      code: 'asset_fetch_failed',
      assetId: 'checker',
    });
  });

  it('reuses an already uploaded texture unless reuseTextures is false', async () => {
    const engine = new FakeEngine();
    engine.uploaded.set('checker', { width: 1, height: 1, bytes: 4 });
    const fetchImpl = okFetch();
    const report = await loadBoxScene(engine, buildScene(), loadOptions(fetchImpl));
    expect(fetchImpl).not.toHaveBeenCalled();
    expect(report.textures[0]).toMatchObject({ id: 'checker', reused: true });

    const fresh = new FakeEngine();
    const fetchAgain = okFetch();
    await loadBoxScene(fresh, buildScene(), {
      ...loadOptions(fetchAgain),
      reuseTextures: false,
    });
    expect(fetchAgain).toHaveBeenCalledTimes(1);
  });

  it('removes newly uploaded textures when boxscene_load fails', async () => {
    const engine = new FakeEngine();
    engine.loadError = new Error('boom');
    await expect(loadBoxScene(engine, buildScene(), loadOptions())).rejects.toThrow('boom');
    expect(engine.uploaded.size).toBe(0);
  });

  it('reports a texture that the runtime failed to bind', async () => {
    const engine = new FakeEngine();
    engine.missing = ['checker'];
    await expect(loadBoxScene(engine, buildScene(), loadOptions())).rejects.toBeInstanceOf(
      BoxSceneLoadError,
    );
    expect(engine.uploaded.size).toBe(0);
  });

  it('wraps decoder failures with the asset id', async () => {
    const engine = new FakeEngine();
    const decode = vi.fn(async () => {
      throw new Error('bad png');
    });
    await expect(
      loadBoxScene(engine, buildScene(), { fetch: okFetch(), decode }),
    ).rejects.toMatchObject({ code: 'asset_decode_failed', assetId: 'checker' });
  });

  it('rejects decoders that return malformed RGBA8 data', async () => {
    const engine = new FakeEngine();
    const decode = vi.fn(async () => ({ width: 2, height: 2, data: new Uint8Array(3) }));
    await expect(
      loadBoxScene(engine, buildScene(), { fetch: okFetch(), decode }),
    ).rejects.toMatchObject({ code: 'asset_decode_failed' });
  });

  it('wraps upload failures and cleans up', async () => {
    const engine = new FakeEngine();
    engine.uploadError = new Error('no GPU');
    await expect(loadBoxScene(engine, buildScene(), loadOptions())).rejects.toMatchObject({
      code: 'texture_upload_failed',
      assetId: 'checker',
    });
    expect(engine.uploaded.size).toBe(0);
  });
});
