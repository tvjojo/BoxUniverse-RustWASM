/**
 * three.js-compatible loaders and loading manager for the compat layer.
 *
 * Pure JS/fetch/DOM plumbing: nothing here creates WebGL objects or touches
 * the engine. `FileLoader` streams bytes with progress and Cache support,
 * `ImageLoader` decodes an `<img>`, and `TextureLoader` (in `textures.ts`)
 * builds on `Loader`/`LoadingManager` to feed compat textures.
 */

import { EventDispatcher } from './events.js';

/** three.js `Cache` global (disabled by default). */
export class Cache {
  static enabled = false;
  static readonly files = new Map<string, unknown>();

  static add(key: string, file: unknown): void {
    if (!Cache.enabled) return;
    Cache.files.set(key, file);
  }

  static get(key: string): unknown {
    if (!Cache.enabled) return undefined;
    return Cache.files.get(key);
  }

  static remove(key: string): void {
    if (!Cache.enabled) return;
    Cache.files.delete(key);
  }

  static clear(): void {
    Cache.files.clear();
  }
}

export type LoadingManagerURLModifier = (url: string) => string;

/**
 * Tracks loader items and turns them into the three.js callback protocol:
 * `onStart(url, loaded, total)`, `onProgress(url, loaded, total)`,
 * `onLoad()` (once all items settle) and `onError(url)`.
 */
export class LoadingManager {
  onStart?: (url: string, itemsLoaded: number, itemsTotal: number) => void;
  onLoad?: () => void;
  onProgress?: (url: string, itemsLoaded: number, itemsTotal: number) => void;
  onError?: (url: string) => void;
  itemsTotal = 0;
  itemsLoaded = 0;
  isLoading = false;
  private urlModifier: LoadingManagerURLModifier | null = null;
  private readonly handlers: Array<{ test: RegExp; loader: unknown }> = [];

  constructor(
    onLoad?: () => void,
    onProgress?: (url: string, itemsLoaded: number, itemsTotal: number) => void,
    onError?: (url: string) => void,
  ) {
    this.onLoad = onLoad;
    this.onProgress = onProgress;
    this.onError = onError;
  }

  /** Register a loader handler for URLs matching `regex` (e.g. `.glb`). */
  addHandler(regex: RegExp, loader: unknown): this {
    this.handlers.push({ test: regex, loader });
    return this;
  }

  /** First registered handler whose regex matches `url`, or `null`. */
  getHandler(url: string): unknown {
    for (const entry of this.handlers) {
      if (entry.test.test(url)) return entry.loader;
    }
    return null;
  }

  removeHandler(regex: RegExp): this {
    const index = this.handlers.findIndex((entry) => entry.test === regex || String(entry.test) === String(regex));
    if (index !== -1) this.handlers.splice(index, 1);
    return this;
  }

  /** Install a URL rewrite hook used by `resolveURL`. */
  setURLModifier(transform: LoadingManagerURLModifier | null): this {
    this.urlModifier = transform;
    return this;
  }

  /** Apply the URL modifier when present. */
  resolveURL(url: string): string {
    if (this.urlModifier) return this.urlModifier(url);
    return url;
  }

  itemStart(url: string): void {
    this.itemsTotal += 1;
    if (!this.isLoading) {
      this.isLoading = true;
      this.onStart?.(url, this.itemsLoaded, this.itemsTotal);
    }
  }

  itemEnd(url: string): void {
    this.itemsLoaded += 1;
    this.onProgress?.(url, this.itemsLoaded, this.itemsTotal);
    if (this.itemsLoaded === this.itemsTotal) {
      this.isLoading = false;
      this.onLoad?.();
    }
  }

  itemError(url: string): void {
    this.onError?.(url);
  }
}

/** Shared singleton manager used by loaders when none is supplied. */
export const DefaultLoadingManager = new LoadingManager();

export type LoaderResponseType = 'arraybuffer' | 'text' | 'json' | 'blob';

/** Base class for compat loaders (`path`, `manager`, `loadAsync`, events). */
export abstract class Loader extends EventDispatcher {
  manager: LoadingManager;
  path = '';
  resourcePath = '';
  requestHeader: Record<string, string> = {};
  crossOrigin = 'anonymous';
  withCredentials = false;

  protected constructor(manager: LoadingManager = DefaultLoadingManager) {
    super();
    this.manager = manager;
  }

  abstract load(
    url: string,
    onLoad: (result: any) => void,
    onProgress?: (event: ProgressEvent) => void,
    onError?: (error: unknown) => void,
  ): void;

  /** Promise wrapper around `load()` (rejects with the error object). */
  loadAsync(url: string, onProgress?: (event: ProgressEvent) => void): Promise<unknown> {
    return new Promise<unknown>((resolve, reject) => {
      this.load(
        url,
        (result) => resolve(result),
        onProgress,
        (error) => reject(error instanceof Error ? error : new Error(String(error))),
      );
    });
  }

  setPath(path: string): this {
    this.path = path;
    return this;
  }

  setResourcePath(resourcePath: string): this {
    this.resourcePath = resourcePath;
    return this;
  }

  setRequestHeader(requestHeader: Record<string, string>): this {
    this.requestHeader = requestHeader;
    return this;
  }

  setWithCredentials(value: boolean): this {
    this.withCredentials = value;
    return this;
  }

  setCrossOrigin(value: string): this {
    this.crossOrigin = value;
    return this;
  }
}

function makeProgressEvent(loaded: number, total: number, lengthComputable: boolean): ProgressEvent {
  if (typeof ProgressEvent !== 'undefined') {
    return new ProgressEvent('progress', { lengthComputable, loaded, total });
  }
  return {
    type: 'progress',
    lengthComputable,
    loaded,
    total,
  } as unknown as ProgressEvent;
}

function decodeBytes(
  bytes: Uint8Array,
  responseType: LoaderResponseType,
  mimeType: string,
): unknown {
  if (responseType === 'text') {
    return new TextDecoder().decode(bytes);
  }
  if (responseType === 'json') {
    return JSON.parse(new TextDecoder().decode(bytes));
  }
  if (responseType === 'blob') {
    return new Blob([bytes as unknown as BlobPart], { type: mimeType });
  }
  return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
}

/** Fetches bytes/text/JSON/blobs with streaming progress and `Cache` support. */
export class FileLoader extends Loader {
  responseType: LoaderResponseType = 'arraybuffer';
  mimeType = '';
  /** Optional fetch override (useful in tests); defaults to `globalThis.fetch`. */
  fetchImpl: typeof fetch | null = null;

  constructor(manager: LoadingManager = DefaultLoadingManager) {
    super(manager);
  }

  setResponseType(responseType: LoaderResponseType): this {
    this.responseType = responseType;
    return this;
  }

  setMimeType(mimeType: string): this {
    this.mimeType = mimeType;
    return this;
  }

  override load(
    url: string,
    onLoad: (result: any) => void,
    onProgress?: (event: ProgressEvent) => void,
    onError?: (error: unknown) => void,
  ): void {
    const resolved = this.manager.resolveURL(`${this.path}${url}`);
    this.manager.itemStart(url);

    const cached = Cache.get(resolved);
    if (cached !== undefined) {
      Promise.resolve().then(() => {
        this.dispatchEvent({ type: 'load', url: resolved, response: cached });
        onLoad(cached);
        this.manager.itemEnd(url);
      });
      return;
    }

    const fetchImpl = this.fetchImpl ?? (globalThis as { fetch?: typeof fetch }).fetch;
    if (!fetchImpl) {
      const error = new Error('FileLoader: fetch is not available');
      this.dispatchEvent({ type: 'error', error });
      this.manager.itemError(url);
      onError?.(error);
      return;
    }

    void (async () => {
      try {
        const init: RequestInit = {
          method: 'GET',
          headers: { ...this.requestHeader },
        };
        if (this.withCredentials) init.credentials = 'include';
        const response = await fetchImpl(resolved, init);
        if (!response.ok) {
          throw new Error(
            `FileLoader: HTTP ${response.status} ${response.statusText} for ${resolved}`,
          );
        }
        const contentLength = Number(response.headers?.get?.('content-length') ?? 0);
        const total = Number.isFinite(contentLength) && contentLength > 0 ? contentLength : 0;
        let bytes: Uint8Array;
        if (response.body && typeof response.body.getReader === 'function') {
          const reader = response.body.getReader();
          const chunks: Uint8Array[] = [];
          let loaded = 0;
          let lastReported = -1;
          for (;;) {
            const { done, value } = await reader.read();
            if (done) break;
            if (value && value.byteLength > 0) {
              chunks.push(value);
              loaded += value.byteLength;
              if (onProgress && loaded !== lastReported) {
                lastReported = loaded;
                onProgress(makeProgressEvent(loaded, total, total > 0));
              }
            }
          }
          bytes = new Uint8Array(loaded);
          let offset = 0;
          for (const chunk of chunks) {
            bytes.set(chunk, offset);
            offset += chunk.byteLength;
          }
          if (onProgress && loaded !== lastReported) {
            onProgress(makeProgressEvent(loaded, total, total > 0));
          }
        } else {
          const buffer = await response.arrayBuffer();
          bytes = new Uint8Array(buffer);
          if (onProgress) {
            onProgress(makeProgressEvent(bytes.byteLength, total, total > 0));
          }
        }
        const mimeType =
          this.mimeType ||
          response.headers?.get?.('content-type') ||
          '';
        const result = decodeBytes(bytes, this.responseType, mimeType);
        Cache.add(resolved, result);
        this.dispatchEvent({ type: 'load', url: resolved, response: result });
        onLoad(result);
        this.manager.itemEnd(url);
      } catch (error) {
        this.dispatchEvent({ type: 'error', error });
        this.manager.itemError(url);
        onError?.(error);
      }
    })();
  }
}

/** Loads an image URL into an `HTMLImageElement` (three.js `ImageLoader`). */
export class ImageLoader extends Loader {
  constructor(manager: LoadingManager = DefaultLoadingManager) {
    super(manager);
  }

  override load(
    url: string,
    onLoad: (image: HTMLImageElement) => void,
    _onProgress?: (event: ProgressEvent) => void,
    onError?: (error: unknown) => void,
  ): void {
    const resolved = this.manager.resolveURL(`${this.path}${url}`);
    const cached = Cache.get(resolved) as HTMLImageElement | undefined;
    if (cached !== undefined) {
      this.manager.itemStart(url);
      Promise.resolve().then(() => {
        onLoad(cached);
        this.manager.itemEnd(url);
      });
      return;
    }
    if (typeof document === 'undefined') {
      const error = new Error('ImageLoader: document is not available');
      this.manager.itemStart(url);
      this.manager.itemError(url);
      onError?.(error);
      return;
    }
    this.manager.itemStart(url);
    const image = document.createElementNS('http://www.w3.org/1999/xhtml', 'img') as HTMLImageElement;
    const cleanup = (): void => {
      image.removeEventListener('load', handleLoad);
      image.removeEventListener('error', handleError);
    };
    const handleLoad = (): void => {
      cleanup();
      Cache.add(resolved, image);
      this.dispatchEvent({ type: 'load', url: resolved, image });
      onLoad(image);
      this.manager.itemEnd(url);
    };
    const handleError = (): void => {
      cleanup();
      const error = new Error(`ImageLoader: failed to load ${resolved}`);
      this.dispatchEvent({ type: 'error', error, url: resolved });
      this.manager.itemError(url);
      onError?.(error);
    };
    image.addEventListener('load', handleLoad);
    image.addEventListener('error', handleError);
    image.crossOrigin = this.crossOrigin;
    image.src = resolved;
  }
}
