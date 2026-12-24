/**
 * Client for the glTF preprocessing worker (P2-A10).
 *
 * The worker owns a separate WASM instance, parses the asset and decodes all
 * compressed buffers/images there. `prepare()` resolves with a prepared
 * document whose bytes go straight to `load_gltf_prepared`.
 */

export interface PreparedGltf {
  /** Serialized document ready for `BoxEngineWasm.load_gltf_prepared`. */
  bytes: ArrayBuffer;
  /** Time spent parsing/decoding inside the worker, in milliseconds. */
  decodeMs: number;
  /** Size of the original GLB/glTF. */
  sourceBytes: number;
}

export interface GltfWorkerLike {
  postMessage(message: unknown): void;
  addEventListener(type: 'message', listener: (event: MessageEvent) => void): void;
  removeEventListener(type: 'message', listener: (event: MessageEvent) => void): void;
  terminate(): void;
}

interface WorkerResponse {
  id: number;
  ok: boolean;
  bytes?: ArrayBuffer;
  decodeMs?: number;
  sourceBytes?: number;
  error?: string;
}

export class GltfWorkerClient {
  private readonly worker: GltfWorkerLike;
  private readonly pending = new Map<
    number,
    { resolve: (value: PreparedGltf) => void; reject: (error: Error) => void }
  >();
  private nextId = 1;
  private disposed = false;
  private readonly handleMessage = (event: MessageEvent): void => {
    const data = event.data as WorkerResponse | undefined;
    if (!data || typeof data.id !== 'number') {
      return;
    }
    const request = this.pending.get(data.id);
    if (!request) {
      return;
    }
    this.pending.delete(data.id);
    if (data.ok && data.bytes) {
      request.resolve({
        bytes: data.bytes,
        decodeMs: data.decodeMs ?? 0,
        sourceBytes: data.sourceBytes ?? 0,
      });
    } else {
      request.reject(new Error(data.error ?? 'glTF worker failed'));
    }
  };

  constructor(worker: GltfWorkerLike) {
    this.worker = worker;
    worker.addEventListener('message', this.handleMessage);
  }

  /** Ask the worker to fetch and preprocess `url`. */
  prepare(url: string): Promise<PreparedGltf> {
    if (this.disposed) {
      return Promise.reject(new Error('GltfWorkerClient has been disposed'));
    }
    const id = this.nextId++;
    return new Promise<PreparedGltf>((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.worker.postMessage({ id, url });
    });
  }

  get pendingCount(): number {
    return this.pending.size;
  }

  /** Reject pending requests and terminate the worker. */
  dispose(): void {
    if (this.disposed) {
      return;
    }
    this.disposed = true;
    this.worker.removeEventListener('message', this.handleMessage);
    for (const request of this.pending.values()) {
      request.reject(new Error('GltfWorkerClient has been disposed'));
    }
    this.pending.clear();
    this.worker.terminate();
  }
}