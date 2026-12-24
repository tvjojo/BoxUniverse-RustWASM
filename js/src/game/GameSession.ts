/**
 * Game session state: score, best score persistence and run lifecycle.
 *
 * Pure state (no rendering, no timers). Drive it from a `GameLoop` update:
 * `restart()` on start, `addScore()` on pickups, `pause()`/`resume()` on the
 * pause action and `finish()` when the run ends. The best score lives in a
 * `SaveStore` (auto-created under `options.namespace` when no store is given).
 */

import { SaveStore } from './SaveStore.js';

export type GameStatus = 'ready' | 'running' | 'paused' | 'over';

export interface GameSessionOptions {
  /** Shared save store; `undefined` auto-creates one, `null` disables saving. */
  store?: SaveStore | null;
  /** Key inside the store for the best score (default `'best'`). */
  bestKey?: string;
  /** Namespace used only when the session creates its own store. */
  namespace?: string;
  /** Starting score (default 0). */
  score?: number;
  /** Starting best when nothing is saved (default 0). */
  best?: number;
  /** Starting status (default `'ready'`). */
  status?: GameStatus;
}

const STATUSES: readonly GameStatus[] = ['ready', 'running', 'paused', 'over'];

function finiteNonNegative(value: number | undefined, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0
    ? value
    : fallback;
}

function normalizeStatus(value: GameStatus | undefined, fallback: GameStatus): GameStatus {
  return value && STATUSES.includes(value) ? value : fallback;
}

export class GameSession {
  readonly bestKey: string;
  score: number;
  best: number;
  status: GameStatus;

  private store: SaveStore | null;
  private readonly ownedStore: boolean;
  private disposedValue = false;

  constructor(options: GameSessionOptions = {}) {
    this.bestKey = options.bestKey ?? 'best';
    this.ownedStore = options.store === undefined;
    this.store = this.ownedStore
      ? new SaveStore({ namespace: options.namespace ?? 'boxengine-game' })
      : (options.store ?? null);

    const saved = this.store?.read<unknown>(this.bestKey, undefined);
    const storedBest = typeof saved === 'number' && Number.isFinite(saved) && saved >= 0 ? saved : 0;
    this.best = Math.max(finiteNonNegative(options.best, 0), storedBest);
    this.score = finiteNonNegative(options.score, 0);
    this.status = normalizeStatus(options.status, 'ready');
  }

  get isDisposed(): boolean {
    return this.disposedValue;
  }

  get paused(): boolean {
    return this.status === 'paused';
  }

  get over(): boolean {
    return this.status === 'over';
  }

  get active(): boolean {
    return this.status === 'running';
  }

  /** Begin a fresh run (same as `restart()`). */
  start(): this {
    return this.restart();
  }

  /** Reset score to 0 and enter `running`. */
  restart(): this {
    if (this.disposedValue) return this;
    this.score = 0;
    this.status = 'running';
    return this;
  }

  pause(): this {
    if (!this.disposedValue && this.status === 'running') this.status = 'paused';
    return this;
  }

  resume(): this {
    if (!this.disposedValue && this.status === 'paused') this.status = 'running';
    return this;
  }

  /** Toggle between running/paused; returns whether the session is now paused. */
  togglePause(): boolean {
    if (this.disposedValue) return false;
    if (this.status === 'running') {
      this.status = 'paused';
      return true;
    }
    if (this.status === 'paused') {
      this.status = 'running';
      return false;
    }
    return false;
  }

  /** Add positive points during a run; updates and persists the best score. */
  addScore(points: number): number {
    if (this.disposedValue) return this.score;
    if (!Number.isFinite(points) || points <= 0) return this.score;
    this.score += points;
    if (this.score > this.best) {
      this.best = this.score;
      this.saveBest();
    }
    return this.score;
  }

  setScore(value: number): this {
    if (this.disposedValue || !Number.isFinite(value) || value < 0) return this;
    this.score = value;
    if (this.score > this.best) {
      this.best = this.score;
      this.saveBest();
    }
    return this;
  }

  /** Mark the run finished and persist the best score. */
  finish(): this {
    if (this.disposedValue) return this;
    this.status = 'over';
    this.saveBest();
    return this;
  }

  /** Reset the current score; best score is kept. */
  reset(status: GameStatus = 'ready'): this {
    if (this.disposedValue) return this;
    this.score = 0;
    this.status = normalizeStatus(status, 'ready');
    return this;
  }

  /** Persist the current best score; returns `false` when saving is disabled. */
  saveBest(): boolean {
    if (this.disposedValue || !this.store) return false;
    return this.store.write(this.bestKey, this.best);
  }

  /** Release the store (only if it was auto-created); later mutations no-op. */
  dispose(): void {
    if (this.disposedValue) return;
    this.disposedValue = true;
    if (this.ownedStore) this.store?.dispose();
    this.store = null;
  }
}
