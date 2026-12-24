/**
 * LoadingManager (P2-A9): fetch with progress, cancellation and caching.
 *
 * The manager is deliberately engine-agnostic: it yields bytes, and callers
 * decide whether those bytes go to `BoxEngineWasm.load_gltf`, a texture or a
 * JSON parser. It never touches WebGL.
 *
 * Features:
 * - byte-accurate progress when the server sends `Content-Length`, item
 *   progress otherwise;
 * - in-flight de-duplication (two concurrent `load(url)` share one request);
 * - resolved-URL cache with explicit eviction (`clearCache`, `delete`);
 * - per-URL and global cancellation via `AbortController`;
 * - injectable `fetch` for tests and throttled demos.
 */

export interface LoadingProgress {
  /** URL currently being downloaded. */
  url: string;
  /** Bytes received for this item. */
  loaded: number;
  /** Bytes expected for this item, or 0 when unknown. */
  total: number;
  /** `true` when `total` came from `Content-Length`. */
  lengthComputable: boolean;
  /** Items that have settled (success, error or abort). */
  itemsLoaded: number;
  /** Items started, including cached hits excluded from this count. */
  itemsTotal: number;
  /** Total bytes received across all items. */
  bytesLoaded: number;
  /** Sum of known item sizes, plus completed bytes for unknown sizes. */
  bytesTotal: number;
}

export type LoadingFetch = (input: string, init?: RequestInit) => Promise<Response>;

export interface LoadingManagerOptions {
  /** Fetch implementation; defaults to `globalThis.fetch`. */
  fetchImpl?: LoadingFetch;
  /** Disable the resolved-URL cache (default: cache enabled). */
  cache?: boolean;
  onStart?: (url: string) => void;
  onProgress?: (progress: LoadingProgress) => void;
  onLoad?: (url: string, bytes: number, cached: boolean) => void;
  onError?: (url: string, error: unknown) => void;
  onAbort?: (url: string) => void;
  onComplete?: (summary: LoadingSummary) => void;
}

export interface LoadingSummary {
  loaded: number;
  failed: number;
  aborted: number;
  bytesLoaded: number;
  bytesTotal: number;
}

export class LoadingManager {
  private readonly fetchImpl: LoadingFetch;
  private readonly useCache: boolean;

  onStart?: (url: string) => void;
  onProgress?: (progress: LoadingProgress) => void;
  onLoad?: (url: string, bytes: number, cached: boolean) => void;
  onError?: (url: string, error: unknown) => void;
  onAbort?: (url: string) => void;
  onComplete?: (summary: LoadingSummary) => void;

  private readonly cache = new Map<string, ArrayBuffer>();
  private readonly inflight = new Map<string, Promise<ArrayBuffer>>();
  private readonly controllers = new Map<string, AbortController>();

  private itemsTotal = 0;
  private itemsLoaded = 0;
  private failed = 0;
  private aborted = 0;
  private bytesLoaded = 0;
  private bytesTotal = 0;
  private cacheHits = 0;
  private disposed = false;

  constructor(options: LoadingManagerOptions = {}) {
    const globalFetch = (globalThis as { fetch?: LoadingFetch }).fetch;
    const fetchImpl = options.fetchImpl ?? globalFetch;
    if (!fetchImpl) {
      throw new Error('LoadingManager: no fetch implementation available');
    }
    this.fetchImpl = fetchImpl;
    this.useCache = options.cache ?? true;
    this.onStart = options.onStart;
    this.onProgress = options.onProgress;
    this.onLoad = options.onLoad;
    this.onError = options.onError;
    this.onAbort = options.onAbort;
    this.onComplete = options.onComplete;
  }

  /** Number of items started (cached hits are not counted). */
  get totalItems(): number {
    return this.itemsTotal;
  }

  /** Number of items settled. */
  get loadedItems(): number {
    return this.itemsLoaded;
  }

  get isBusy(): boolean {
    return this.inflight.size > 0;
  }

  get cachedCount(): number {
    return this.cache.size;
  }

  get cacheHitsCount(): number {
    return this.cacheHits;
  }

  get bytesReceived(): number {
    return this.bytesLoaded;
  }

  get bytesExpected(): number {
    return this.bytesTotal;
  }

  /** Fetch `url`, reusing the cache and any in-flight request. */
  load(url: string, init?: RequestInit): Promise<ArrayBuffer> {
    if (this.disposed) {
      return Promise.reject(new Error('LoadingManager has been disposed'));
    }

    const cached = this.cache.get(url);
    if (cached) {
      this.cacheHits += 1;
      this.onLoad?.(url, cached.byteLength, true);
      return Promise.resolve(cached);
    }

    const existing = this.inflight.get(url);
    if (existing) {
      return existing;
    }

    const controller = new AbortController();
    this.controllers.set(url, controller);
    this.itemsTotal += 1;

    const externalSignal = init?.signal;
    const forwardAbort = () => controller.abort();
    if (externalSignal) {
      if (externalSignal.aborted) {
        controller.abort();
      } else {
        externalSignal.addEventListener('abort', forwardAbort, { once: true });
      }
    }

    this.onStart?.(url);

    const request: RequestInit = { ...init, signal: controller.signal };
    const promise = this.perform(url, request, controller)
      .then((buffer) => {
        if (this.useCache) {
          this.cache.set(url, buffer);
        }
        this.itemsLoaded += 1;
        if (!this.bytesTotal) {
          this.bytesTotal += buffer.byteLength;
        }
        this.onLoad?.(url, buffer.byteLength, false);
        return buffer;
      })
      .catch((error: unknown) => {
        this.itemsLoaded += 1;
        if (controller.signal.aborted || isAbortError(error)) {
          this.aborted += 1;
          this.onAbort?.(url);
        } else {
          this.failed += 1;
          this.onError?.(url, error);
        }
        throw error;
      })
      .finally(() => {
        externalSignal?.removeEventListener('abort', forwardAbort);
        this.inflight.delete(url);
        this.controllers.delete(url);
        this.emitComplete();
      });

    this.inflight.set(url, promise);
    return promise;
  }

  /** Load multiple URLs concurrently. Rejects if any item rejects. */
  loadAll(urls: readonly string[], init?: RequestInit): Promise<ArrayBuffer[]> {
    return Promise.all(urls.map((url) => this.load(url, init)));
  }

  /** Decode a fetched resource as UTF-8 text. */
  async loadText(url: string, init?: RequestInit): Promise<string> {
    const buffer = await this.load(url, init);
    return new TextDecoder('utf-8').decode(buffer);
  }

  /** Decode a fetched resource as JSON. */
  async loadJson<T = unknown>(url: string, init?: RequestInit): Promise<T> {
    return JSON.parse(await this.loadText(url, init)) as T;
  }

  hasCache(url: string): boolean {
    return this.cache.has(url);
  }

  getCached(url: string): ArrayBuffer | undefined {
    return this.cache.get(url);
  }

  /** Drop one cached resource. Returns `false` when it was not cached. */
  deleteCache(url: string): boolean {
    return this.cache.delete(url);
  }

  clearCache(): void {
    this.cache.clear();
  }

  /** Abort one in-flight request. Returns `false` when nothing was running. */
  abort(url: string): boolean {
    const controller = this.controllers.get(url);
    if (!controller) {
      return false;
    }
    controller.abort();
    return true;
  }

  /** Abort every in-flight request. */
  abortAll(): number {
    const controllers = [...this.controllers.values()];
    for (const controller of controllers) {
      controller.abort();
    }
    return controllers.length;
  }

  /** Abort everything and drop the cache. */
  dispose(): void {
    this.disposed = true;
    this.abortAll();
    this.clearCache();
  }

  private async perform(
    url: string,
    init: RequestInit,
    controller: AbortController,
  ): Promise<ArrayBuffer> {
    const response = await this.fetchImpl(url, init);
    if (!response.ok) {
      throw new Error(`LoadingManager: ${url} returned HTTP ${response.status}`);
    }

    const header = response.headers.get('content-length');
    const declared = header === null ? 0 : Number(header);
    const total = Number.isFinite(declared) && declared > 0 ? declared : 0;
    if (total > 0) {
      this.bytesTotal += total;
    }

    const body = response.body;
    if (!body) {
      const buffer = await response.arrayBuffer();
      this.bytesLoaded += buffer.byteLength;
      if (total === 0) {
        this.bytesTotal += buffer.byteLength;
      }
      this.emitProgress(url, buffer.byteLength, total);
      return buffer;
    }

    const reader = body.getReader();
    const chunks: Uint8Array[] = [];
    let received = 0;
    let resolvedTotal = total;
    this.emitProgress(url, 0, total);

    while (true) {
      if (controller.signal.aborted) {
        await reader.cancel().catch(() => undefined);
        throw new DOMException('LoadingManager aborted', 'AbortError');
      }
      const { done, value } = await reader.read();
      if (done) {
        break;
      }
      if (!value || value.byteLength === 0) {
        continue;
      }
      chunks.push(value);
      received += value.byteLength;
      this.bytesLoaded += value.byteLength;
      if (resolvedTotal > 0 && received > resolvedTotal) {
        // A compressed response can expose the decoded length larger than
        // `Content-Length`; keep the bar monotonic rather than overshooting.
        this.bytesTotal += received - resolvedTotal;
        resolvedTotal = received;
      }
      this.emitProgress(url, received, resolvedTotal);
    }

    const output = new Uint8Array(received);
    let offset = 0;
    for (const chunk of chunks) {
      output.set(chunk, offset);
      offset += chunk.byteLength;
    }
    if (resolvedTotal === 0) {
      this.bytesTotal += received;
    }
    return output.buffer;
  }

  private emitProgress(url: string, loaded: number, total: number): void {
    this.onProgress?.({
      url,
      loaded,
      total,
      lengthComputable: total > 0,
      itemsLoaded: this.itemsLoaded,
      itemsTotal: this.itemsTotal,
      bytesLoaded: this.bytesLoaded,
      bytesTotal: this.bytesTotal,
    });
  }

  private emitComplete(): void {
    if (this.inflight.size === 0 && this.itemsLoaded >= this.itemsTotal) {
      this.onComplete?.({
        loaded: this.itemsLoaded,
        failed: this.failed,
        aborted: this.aborted,
        bytesLoaded: this.bytesLoaded,
        bytesTotal: this.bytesTotal,
      });
    }
  }
}

function isAbortError(error: unknown): boolean {
  return (
    typeof error === 'object' &&
    error !== null &&
    'name' in error &&
    (error as { name?: unknown }).name === 'AbortError'
  );
}
