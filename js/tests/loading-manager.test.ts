import { describe, expect, it, vi } from 'vitest';
import { LoadingManager, type LoadingFetch, type LoadingProgress } from '../src/LoadingManager';

function streamResponse(bytes: Uint8Array, chunks: number[]): Response {
  const stream = new ReadableStream<Uint8Array>({
    start(controller) {
      let offset = 0;
      for (const size of chunks) {
        controller.enqueue(bytes.slice(offset, offset + size));
        offset += size;
      }
      if (offset < bytes.length) {
        controller.enqueue(bytes.slice(offset));
      }
      controller.close();
    },
  });
  return new Response(stream, {
    headers: { 'content-length': String(bytes.byteLength) },
  });
}

function stubFetch(payload: Uint8Array = new Uint8Array([1, 2, 3, 4])): {
  fetchImpl: LoadingFetch;
  calls: string[];
} {
  const calls: string[] = [];
  const fetchImpl: LoadingFetch = async (url) => {
    calls.push(url);
    return streamResponse(payload, [1, 2, 1]);
  };
  return { fetchImpl, calls };
}

describe('LoadingManager', () => {
  it('streams progress and caches the resolved bytes', async () => {
    const payload = new Uint8Array([10, 20, 30, 40, 50, 60]);
    const { fetchImpl, calls } = stubFetch(payload);
    const progress: LoadingProgress[] = [];
    const complete = vi.fn();
    const manager = new LoadingManager({
      fetchImpl,
      onProgress: (event) => progress.push(event),
      onComplete: complete,
    });

    const first = await manager.load('/asset.bin');
    expect(new Uint8Array(first)).toEqual(payload);
    expect(calls).toEqual(['/asset.bin']);
    expect(progress.length).toBeGreaterThan(1);
    expect(progress.at(-1)?.loaded).toBe(payload.byteLength);
    expect(progress.at(-1)?.total).toBe(payload.byteLength);
    expect(progress.at(-1)?.lengthComputable).toBe(true);
    expect(complete).toHaveBeenCalledTimes(1);
    expect(complete).toHaveBeenLastCalledWith(
      expect.objectContaining({ loaded: 1, failed: 0, aborted: 0 }),
    );
    expect(manager.bytesReceived).toBe(payload.byteLength);
    expect(manager.bytesExpected).toBe(payload.byteLength);
    expect(manager.cachedCount).toBe(1);

    const second = await manager.load('/asset.bin');
    expect(second).toBe(first);
    expect(calls).toEqual(['/asset.bin']);
    expect(manager.cacheHitsCount).toBe(1);
    expect(complete).toHaveBeenCalledTimes(1);
  });

  it('deduplicates concurrent requests for the same URL', async () => {
    const { fetchImpl, calls } = stubFetch();
    const manager = new LoadingManager({ fetchImpl });

    const a = manager.load('/same.bin');
    const b = manager.load('/same.bin');
    expect(a).toBe(b);
    const [first, second] = await Promise.all([a, b]);
    expect(first).toBe(second);
    expect(calls).toEqual(['/same.bin']);
    expect(manager.isBusy).toBe(false);
  });

  it('aborts one request and reports it separately from errors', async () => {
    const onAbort = vi.fn();
    const onError = vi.fn();
    const fetchImpl: LoadingFetch = (_url, init) => {
      return new Promise<Response>((resolve, reject) => {
        const stream = new ReadableStream<Uint8Array>({
          start(controller) {
            controller.enqueue(new Uint8Array([1, 2]));
            // Never close: the manager must abort through the signal.
          },
        });
        init?.signal?.addEventListener('abort', () => {
          reject(new DOMException('aborted', 'AbortError'));
        });
        resolve(new Response(stream, { headers: { 'content-length': '100' } }));
      });
    };
    const manager = new LoadingManager({
      fetchImpl,
      onAbort,
      onError,
    });

    const request = manager.load('/slow.bin');
    await Promise.resolve();
    expect(manager.isBusy).toBe(true);
    expect(manager.abort('/slow.bin')).toBe(true);
    await expect(request).rejects.toMatchObject({ name: 'AbortError' });
    expect(onAbort).toHaveBeenCalledWith('/slow.bin');
    expect(onError).not.toHaveBeenCalled();
    expect(manager.isBusy).toBe(false);
    expect(manager.abort('/slow.bin')).toBe(false);
  });

  it('reports HTTP failures without caching the result', async () => {
    const onError = vi.fn();
    const fetchImpl: LoadingFetch = async () => new Response('missing', { status: 404 });
    const manager = new LoadingManager({ fetchImpl, onError });

    await expect(manager.load('/missing.glb')).rejects.toThrow(/HTTP 404/);
    expect(onError).toHaveBeenCalledTimes(1);
    expect(manager.hasCache('/missing.glb')).toBe(false);
    expect(manager.isBusy).toBe(false);
  });

  it('loads text and JSON through the same cache', async () => {
    const bytes = new TextEncoder().encode('{"answer":42}');
    const { fetchImpl, calls } = stubFetch(bytes);
    const manager = new LoadingManager({ fetchImpl });

    expect(await manager.loadText('/scene.json')).toBe('{"answer":42}');
    expect(await manager.loadJson<{ answer: number }>('/scene.json')).toEqual({ answer: 42 });
    expect(calls).toEqual(['/scene.json']);
    expect(manager.cacheHitsCount).toBe(1);
  });

  it('aborts everything and refuses new loads after dispose', async () => {
    const fetchImpl: LoadingFetch = (_url, init) =>
      new Promise<Response>((_resolve, reject) => {
        init?.signal?.addEventListener('abort', () => {
          reject(new DOMException('aborted', 'AbortError'));
        });
      });
    const manager = new LoadingManager({ fetchImpl });
    const first = manager.load('/a');
    const second = manager.load('/b');
    first.catch(() => undefined);
    second.catch(() => undefined);
    await Promise.resolve();

    expect(manager.abortAll()).toBe(2);
    await expect(first).rejects.toMatchObject({ name: 'AbortError' });
    await expect(second).rejects.toMatchObject({ name: 'AbortError' });

    manager.dispose();
    await expect(manager.load('/later')).rejects.toThrow(/disposed/);
  });

  it('supports explicit cache eviction and signals', async () => {
    const { fetchImpl, calls } = stubFetch();
    const manager = new LoadingManager({ fetchImpl });
    const controller = new AbortController();

    await manager.load('/keep.bin');
    expect(manager.hasCache('/keep.bin')).toBe(true);
    expect(manager.deleteCache('/keep.bin')).toBe(true);
    expect(manager.hasCache('/keep.bin')).toBe(false);

    const aborted = manager.load('/external.bin', { signal: controller.signal });
    controller.abort();
    await expect(aborted).rejects.toMatchObject({ name: 'AbortError' });
    // The failed request was never cached; a later load fetches it again.
    await manager.load('/external.bin');
    expect(calls).toEqual(['/keep.bin', '/external.bin', '/external.bin']);
  });
});