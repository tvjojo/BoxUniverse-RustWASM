/**
 * Namespaced JSON save store for browser games.
 *
 * Uses `localStorage` when available (injectable for tests / custom hosts),
 * and falls back to an in-memory storage so the same API works in Node, SSR
 * and private browsing where storage may throw. Every key is prefixed with
 * the namespace (`<namespace>:<key>`). Failures never throw: they return a
 * fallback / `false` and record `lastError`.
 *
 * Call `dispose()` to drop the storage reference and make further calls
 * no-ops; pass `storage: createMemoryStorage()` if you want a private fake.
 */

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export interface SaveStoreOptions {
  /** Key prefix (default `'boxengine'`). */
  namespace?: string;
  /**
   * Backing storage. `undefined` auto-detects `localStorage`; `null` forces
   * the in-memory fallback.
   */
  storage?: StorageLike | null;
}

/** Simple in-memory `StorageLike` (tests, SSR, quota-free fallback). */
export function createMemoryStorage(): StorageLike {
  const data = new Map<string, string>();
  return {
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => {
      data.set(key, String(value));
    },
    removeItem: (key) => {
      data.delete(key);
    },
  };
}

const INDEX_KEY = '__index__';

function namespaceOf(value: string | undefined): string {
  const trimmed = typeof value === 'string' ? value.trim() : '';
  if (!trimmed) return 'boxengine';
  return trimmed.replace(/:/g, '-');
}

function detectStorage(): StorageLike | null {
  try {
    if (typeof localStorage !== 'undefined') return localStorage;
  } catch {
    // Access to localStorage itself can throw under strict privacy settings.
  }
  return null;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export class SaveStore {
  readonly namespace: string;
  lastError = '';

  private storage: StorageLike | null;
  private readonly memory = createMemoryStorage();
  private readonly index = new Set<string>();
  private disposedValue = false;

  constructor(options: SaveStoreOptions = {}) {
    this.namespace = namespaceOf(options.namespace);
    const detected =
      options.storage === undefined ? detectStorage() : options.storage;
    this.storage = detected ?? this.memory;
    this.loadIndex();
  }

  get isDisposed(): boolean {
    return this.disposedValue;
  }

  /** Whether this store fell back to memory instead of a persistent backend. */
  get persistent(): boolean {
    return this.storage !== null && this.storage !== this.memory;
  }

  /** Read and parse JSON; returns `fallback` when missing, corrupt or disposed. */
  read<T>(key: string, fallback: T): T {
    if (this.disposedValue || !this.storage || !this.validKey(key)) return fallback;
    try {
      const raw = this.storage.getItem(this.fullKey(key));
      if (raw === null || raw === undefined) return fallback;
      return JSON.parse(raw) as T;
    } catch (error) {
      this.lastError = `read(${key}): ${errorMessage(error)}`;
      return fallback;
    }
  }

  /** Serialize and persist JSON; returns `false` on quota / storage errors. */
  write(key: string, value: unknown): boolean {
    if (this.disposedValue || !this.storage || !this.validKey(key)) return false;
    try {
      const serialized = JSON.stringify(value);
      if (serialized === undefined) {
        this.lastError = `write(${key}): value is not JSON-serializable`;
        return false;
      }
      this.storage.setItem(this.fullKey(key), serialized);
      this.index.add(key);
      this.persistIndex();
      this.lastError = '';
      return true;
    } catch (error) {
      this.lastError = `write(${key}): ${errorMessage(error)}`;
      return false;
    }
  }

  /** Remove one saved key; returns whether it existed. */
  remove(key: string): boolean {
    if (this.disposedValue || !this.storage || !this.validKey(key)) return false;
    try {
      const existed = this.storage.getItem(this.fullKey(key)) !== null;
      this.storage.removeItem(this.fullKey(key));
      this.index.delete(key);
      this.persistIndex();
      this.lastError = '';
      return existed;
    } catch (error) {
      this.lastError = `remove(${key}): ${errorMessage(error)}`;
      return false;
    }
  }

  has(key: string): boolean {
    if (this.disposedValue || !this.storage || !this.validKey(key)) return false;
    try {
      return this.storage.getItem(this.fullKey(key)) !== null;
    } catch {
      return false;
    }
  }

  /** Keys previously written through this namespace. */
  keys(): string[] {
    return [...this.index].sort();
  }

  /** Remove every tracked key in this namespace. */
  clear(): boolean {
    if (this.disposedValue || !this.storage) return false;
    try {
      for (const key of [...this.index]) {
        this.storage.removeItem(this.fullKey(key));
      }
      this.index.clear();
      this.persistIndex();
      this.lastError = '';
      return true;
    } catch (error) {
      this.lastError = `clear(): ${errorMessage(error)}`;
      return false;
    }
  }

  /** Drop the storage reference and make later calls no-ops. */
  dispose(): void {
    if (this.disposedValue) return;
    this.disposedValue = true;
    this.index.clear();
    this.storage = null;
  }

  private fullKey(key: string): string {
    return `${this.namespace}:${key}`;
  }

  private validKey(key: string): boolean {
    return typeof key === 'string' && key.length > 0 && key !== INDEX_KEY;
  }

  private loadIndex(): void {
    if (!this.storage) return;
    try {
      const raw = this.storage.getItem(this.fullKey(INDEX_KEY));
      if (!raw) return;
      const parsed: unknown = JSON.parse(raw);
      if (Array.isArray(parsed)) {
        for (const entry of parsed) {
          if (typeof entry === 'string' && this.validKey(entry)) this.index.add(entry);
        }
      }
    } catch {
      // A corrupt index only affects `keys()` / `clear()`, never saved values.
    }
  }

  private persistIndex(): void {
    if (!this.storage) return;
    try {
      this.storage.setItem(this.fullKey(INDEX_KEY), JSON.stringify([...this.index]));
    } catch (error) {
      // The value itself is stored; surface the index failure via lastError.
      this.lastError = `index: ${errorMessage(error)}`;
    }
  }
}
