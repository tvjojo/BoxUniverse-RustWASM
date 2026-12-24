import { describe, expect, it, vi } from 'vitest';
import { GltfWorkerClient, type GltfWorkerLike } from '../src/GltfWorkerClient';

class FakeWorker implements GltfWorkerLike {
  listener: ((event: MessageEvent) => void) | null = null;
  sent: unknown[] = [];
  terminated = false;
  respond: (message: { id: number; url: string }) => unknown = (message) => ({
    id: message.id,
    ok: true,
    bytes: new Uint8Array([1, 2, 3]).buffer,
    decodeMs: 4.5,
    sourceBytes: 12,
  });

  postMessage(message: unknown): void {
    this.sent.push(message);
    queueMicrotask(() => {
      const response = this.respond(message as { id: number; url: string });
      this.listener?.({ data: response } as MessageEvent);
    });
  }

  addEventListener(_type: 'message', listener: (event: MessageEvent) => void): void {
    this.listener = listener;
  }

  removeEventListener(_type: 'message', listener: (event: MessageEvent) => void): void {
    if (this.listener === listener) this.listener = null;
  }

  terminate(): void {
    this.terminated = true;
  }

  emit(data: unknown): void {
    this.listener?.({ data } as MessageEvent);
  }
}

describe('GltfWorkerClient', () => {
  it('resolves prepared bytes and timing', async () => {
    const worker = new FakeWorker();
    const client = new GltfWorkerClient(worker);

    const prepared = await client.prepare('/model.glb');
    expect(new Uint8Array(prepared.bytes)).toEqual(new Uint8Array([1, 2, 3]));
    expect(prepared.decodeMs).toBeCloseTo(4.5);
    expect(prepared.sourceBytes).toBe(12);
    expect(worker.sent).toEqual([{ id: 1, url: '/model.glb' }]);
    expect(client.pendingCount).toBe(0);
  });

  it('rejects worker errors', async () => {
    const worker = new FakeWorker();
    worker.respond = (message) => ({ id: message.id, ok: false, error: 'bad glTF' });
    const client = new GltfWorkerClient(worker);

    await expect(client.prepare('/broken.glb')).rejects.toThrow(/bad glTF/);
    expect(client.pendingCount).toBe(0);
  });

  it('ignores messages for unknown ids', async () => {
    const worker = new FakeWorker();
    const client = new GltfWorkerClient(worker);
    expect(() => worker.emit({ id: 99, ok: true, bytes: new ArrayBuffer(0) })).not.toThrow();
    expect(client.pendingCount).toBe(0);
  });

  it('rejects pending work and terminates on dispose', async () => {
    const worker = new FakeWorker();
    // A worker that never answers keeps the request pending.
    worker.respond = () => undefined;
    const client = new GltfWorkerClient(worker);

    const pending = client.prepare('/never.glb');
    expect(client.pendingCount).toBe(1);
    client.dispose();
    await expect(pending).rejects.toThrow(/disposed/);
    expect(worker.terminated).toBe(true);
    expect(client.pendingCount).toBe(0);
    await expect(client.prepare('/after.glb')).rejects.toThrow(/disposed/);
  });

  it('does not resolve twice', async () => {
    const worker = new FakeWorker();
    const client = new GltfWorkerClient(worker);
    const pending = client.prepare('/model.glb');
    const resolve = vi.fn();
    pending.then(resolve);
    await pending;
    worker.emit({ id: 1, ok: true, bytes: new ArrayBuffer(1), decodeMs: 1, sourceBytes: 1 });
    await Promise.resolve();
    expect(resolve).toHaveBeenCalledTimes(1);
  });
});