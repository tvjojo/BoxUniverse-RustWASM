import { afterEach, describe, expect, it } from 'vitest';
import {
  Cache,
  CanvasTexture,
  DataTexture,
  DefaultLoadingManager,
  FileLoader,
  LinearFilter,
  Loader,
  LoadingManager,
  Texture,
  TextureLoader,
  VideoTexture,
  texturePixels,
  uploadPixels,
} from '../src/compat';
import type { TextureImage } from '../src/compat';

afterEach(() => {
  Cache.enabled = false;
  Cache.clear();
});

describe('compat LoadingManager and Cache', () => {
  it('tracks loader items and dispatches the three.js callback protocol', () => {
    const events: string[] = [];
    const manager = new LoadingManager(
      () => events.push('load'),
      (url, loaded, total) => events.push(`progress:${url}:${loaded}/${total}`),
      (url) => events.push(`error:${url}`),
    );
    manager.onStart = (url, loaded, total) => events.push(`start:${url}:${loaded}/${total}`);

    expect(manager.itemsTotal).toBe(0);
    expect(manager.itemsLoaded).toBe(0);
    expect(manager.isLoading).toBe(false);

    manager.itemStart('a');
    expect(manager.itemsTotal).toBe(1);
    expect(manager.isLoading).toBe(true);
    manager.itemStart('b');
    expect(manager.itemsTotal).toBe(2);
    // onStart fires once when the batch begins (three.js LoadingManager).
    expect(events).toEqual(['start:a:0/1']);

    manager.itemEnd('a');
    expect(manager.itemsLoaded).toBe(1);
    expect(manager.isLoading).toBe(true);
    manager.itemError('bad');
    expect(manager.itemsLoaded).toBe(1);
    manager.itemEnd('b');
    expect(manager.itemsLoaded).toBe(2);
    expect(manager.isLoading).toBe(false);
    expect(events).toEqual([
      'start:a:0/1',
      'progress:a:1/2',
      'error:bad',
      'progress:b:2/2',
      'load',
    ]);
  });

  it('rewrites URLs and keeps regex handler registrations', () => {
    const manager = new LoadingManager();
    expect(manager.resolveURL('/a/file.json')).toBe('/a/file.json');
    const modifier = (url: string): string => url.replace('/a/', 'https://cdn.test/');
    expect(manager.setURLModifier(modifier)).toBe(manager);
    expect(manager.resolveURL('/a/file.json')).toBe('https://cdn.test/file.json');
    manager.setURLModifier(null);
    expect(manager.resolveURL('/a/file.json')).toBe('/a/file.json');

    const loader = { kind: 'json' };
    const regex = /\.json$/;
    expect(manager.addHandler(regex, loader)).toBe(manager);
    expect(manager.getHandler('/a/file.json')).toBe(loader);
    expect(manager.getHandler('/a/file.png')).toBeNull();
    expect(manager.removeHandler(regex)).toBe(manager);
    expect(manager.getHandler('/a/file.json')).toBeNull();

    expect(DefaultLoadingManager).toBeInstanceOf(LoadingManager);
  });

  it('gates the global Cache behind Cache.enabled', () => {
    expect(Cache.enabled).toBe(false);
    Cache.clear();
    Cache.add('k', 123);
    expect(Cache.get('k')).toBeUndefined();

    Cache.enabled = true;
    Cache.add('k', 123);
    expect(Cache.get('k')).toBe(123);
    Cache.add('other', 456);
    Cache.remove('k');
    expect(Cache.get('k')).toBeUndefined();
    expect(Cache.get('other')).toBe(456);
    Cache.clear();
    expect(Cache.get('other')).toBeUndefined();

    Cache.enabled = false;
    Cache.add('k', 7);
    expect(Cache.get('k')).toBeUndefined();
  });
});

describe('compat Loader and FileLoader', () => {
  it('exposes chained Loader configuration and loadAsync', async () => {
    const manager = new LoadingManager();
    const loader = new FileLoader(manager);
    expect(loader).toBeInstanceOf(Loader);
    expect(loader.manager).toBe(manager);
    expect(loader.setPath('/base/')).toBe(loader);
    expect(loader.path).toBe('/base/');
    expect(loader.setResourcePath('/res/')).toBe(loader);
    expect(loader.resourcePath).toBe('/res/');
    expect(loader.setRequestHeader({ 'X-Test': '1' })).toBe(loader);
    expect(loader.requestHeader).toEqual({ 'X-Test': '1' });
    expect(loader.setWithCredentials(true)).toBe(loader);
    expect(loader.withCredentials).toBe(true);
    expect(loader.setCrossOrigin('use-credentials')).toBe(loader);
    expect(loader.crossOrigin).toBe('use-credentials');
    expect(loader.setResponseType('text')).toBe(loader);
    expect(loader.responseType).toBe('text');
    expect(loader.setMimeType('text/plain')).toBe(loader);
    expect(loader.mimeType).toBe('text/plain');

    const textLoader = new FileLoader(manager);
    textLoader.responseType = 'text';
    textLoader.fetchImpl = async () => new Response('loaded text', { status: 200 });
    expect(await textLoader.loadAsync('file.txt')).toBe('loaded text');
  });

  it('loads arraybuffer/text/json/blob with progress, headers and credentials', async () => {
    const manager = new LoadingManager();
    const requests: Array<{ url: string; init?: RequestInit }> = [];
    const payload = new TextEncoder().encode('{"hello":"world"}');
    const loader = new FileLoader(manager);
    loader.fetchImpl = async (input, init) => {
      requests.push({ url: String(input), init });
      return new Response(payload, {
        status: 200,
        headers: {
          'content-length': String(payload.byteLength),
          'content-type': 'application/json',
        },
      });
    };
    loader.setPath('/data/');
    loader.setRequestHeader({ 'X-From': 'compat' });
    loader.setWithCredentials(true);
    manager.setURLModifier((url) => `https://cdn.test${url}`);

    const progress: Array<{ loaded: number; total: number; lengthComputable: boolean }> = [];
    const buffer = (await loader.loadAsync('/scene.bin', (event) => {
      progress.push({
        loaded: event.loaded,
        total: event.total,
        lengthComputable: event.lengthComputable,
      });
    })) as ArrayBuffer;
    expect(buffer).toBeInstanceOf(ArrayBuffer);
    expect(new TextDecoder().decode(new Uint8Array(buffer))).toBe('{"hello":"world"}');
    expect(requests).toHaveLength(1);
    expect(requests[0].url).toBe('https://cdn.test/data//scene.bin');
    expect(requests[0].init?.headers).toEqual({ 'X-From': 'compat' });
    expect(requests[0].init?.credentials).toBe('include');
    expect(progress.length).toBeGreaterThanOrEqual(1);
    expect(progress.at(-1)).toEqual({
      loaded: payload.byteLength,
      total: payload.byteLength,
      lengthComputable: true,
    });
    expect(manager.itemsTotal).toBe(1);
    expect(manager.itemsLoaded).toBe(1);

    loader.setResponseType('text');
    expect(await loader.loadAsync('/scene.bin')).toBe('{"hello":"world"}');
    loader.setResponseType('json');
    expect(await loader.loadAsync('/scene.bin')).toEqual({ hello: 'world' });
    loader.setResponseType('blob');
    const blob = (await loader.loadAsync('/scene.bin')) as Blob;
    expect(blob).toBeInstanceOf(Blob);
    expect(blob.type).toBe('application/json');
    expect(await blob.text()).toBe('{"hello":"world"}');
    expect(manager.itemsTotal).toBe(4);
    expect(manager.itemsLoaded).toBe(4);
  });

  it('uses Cache for repeated loads and reports HTTP/network errors through the manager', async () => {
    const manager = new LoadingManager();
    const events: string[] = [];
    manager.onError = (url) => events.push(`manager-error:${url}`);
    let calls = 0;
    const loader = new FileLoader(manager);
    loader.fetchImpl = async () => {
      calls += 1;
      return new Response('cached-body', { status: 200 });
    };
    loader.responseType = 'text';

    Cache.enabled = true;
    const first = await loader.loadAsync('/cached.txt');
    const second = await loader.loadAsync('/cached.txt');
    expect(first).toBe('cached-body');
    expect(second).toBe('cached-body');
    expect(calls).toBe(1);
    expect(manager.itemsTotal).toBe(2);
    expect(manager.itemsLoaded).toBe(2);

    const failing = new FileLoader(manager);
    const errorEvents: unknown[] = [];
    failing.addEventListener('error', (event) => errorEvents.push(event.error));
    failing.fetchImpl = async () => new Response('missing', { status: 404, statusText: 'Not Found' });
    await expect(failing.loadAsync('/missing.bin')).rejects.toThrow(/HTTP 404/);
    expect(events).toContain('manager-error:/missing.bin');
    expect(errorEvents).toHaveLength(1);
    expect(String(errorEvents[0])).toContain('HTTP 404');

    const network = new FileLoader(manager);
    network.fetchImpl = async () => {
      throw new Error('offline');
    };
    await expect(network.loadAsync('/offline.bin')).rejects.toThrow('offline');
    expect(events).toContain('manager-error:/offline.bin');
    expect(manager.itemsLoaded).toBe(2);
  });
});

describe('compat CanvasTexture and VideoTexture', () => {
  it('marks CanvasTexture for upload and reads painted pixels', () => {
    const pixels = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255]);
    const fakeCanvas = { width: 2, height: 2, data: pixels } as unknown as HTMLCanvasElement;
    const texture = new CanvasTexture(fakeCanvas);
    expect(texture.type).toBe('CanvasTexture');
    expect(texture.isCanvasTexture).toBe(true);
    expect(texture.image).toBe(fakeCanvas);
    expect(texture.version).toBe(1);
    expect(texturePixels(texture)!.width).toBe(2);
    expect(Array.from(uploadPixels(texture)!.data.slice(0, 4))).toEqual([255, 0, 0, 255]);
    texture.flipY = true;
    // The second row (blue, white) becomes the first row after flipping.
    expect(Array.from(uploadPixels(texture)!.data.slice(0, 4))).toEqual([0, 0, 255, 255]);

    texture.needsUpdate = true;
    expect(texture.version).toBe(2);
    texture.update();
    expect(texture.version).toBe(2);
    texture.dispose();
    expect(texture.image).toBeNull();
  });

  it('updates VideoTexture only when the video has a new frame ready', () => {
    const video = { readyState: 0, HAVE_CURRENT_DATA: 2, currentTime: 0 };
    const texture = new VideoTexture(video as unknown as TextureImage);
    expect(texture.type).toBe('VideoTexture');
    expect(texture.isVideoTexture).toBe(true);
    expect(texture.minFilter).toBe(LinearFilter);
    expect(texture.magFilter).toBe(LinearFilter);
    expect(texture.generateMipmaps).toBe(false);
    expect(texture.version).toBe(1);

    texture.update();
    expect(texture.version).toBe(1);
    video.readyState = 2;
    video.currentTime = 0.5;
    texture.update();
    expect(texture.version).toBe(2);
    // Same frame: no redundant upload.
    texture.update();
    expect(texture.version).toBe(2);
    video.currentTime = 1.0;
    texture.update();
    expect(texture.version).toBe(3);
    // Seeking while not ready waits for HAVE_CURRENT_DATA.
    video.readyState = 1;
    video.currentTime = 2.0;
    texture.update();
    expect(texture.version).toBe(3);

    const custom = new VideoTexture(video as unknown as TextureImage, {
      wrapS: 1000,
      wrapT: 1000,
      minFilter: 1003,
      magFilter: 1003,
    });
    expect(custom.wrapS).toBe(1000);
    expect(custom.minFilter).toBe(1003);
    expect(custom.magFilter).toBe(1003);

    // A plain object without currentTime still uploads whenever ready.
    const plainVideo = { readyState: 2 } as unknown as TextureImage;
    const plain = new VideoTexture(plainVideo);
    const before = plain.version;
    plain.update();
    expect(plain.version).toBe(before + 1);
  });

  it('keeps TextureLoader on the Loader surface and DataTexture/Texture unchanged', () => {
    const manager = new LoadingManager();
    const loader = new TextureLoader(manager);
    expect(loader).toBeInstanceOf(Loader);
    expect(loader).toBeInstanceOf(TextureLoader);
    expect(loader.manager).toBe(manager);
    expect(loader.crossOrigin).toBe('anonymous');
    expect(loader.setPath('/tex/')).toBe(loader);
    expect(loader.getCached('/missing.png')).toBeNull();
    expect(loader.isCached('/missing.png')).toBe(false);
    loader.dispose();

    const data = new DataTexture(new Uint8Array(4), 1, 1);
    expect(data.type).toBe('DataTexture');
    expect(data.flipY).toBe(false);
    const base = new Texture({ width: 1, height: 1, data: new Uint8Array(4) });
    const version = base.version;
    base.update();
    expect(base.version).toBe(version);
  });
});
