/**
 * Fixed-timestep game loop for BoxEngine games.
 *
 * The loop separates deterministic simulation (`update` at a fixed step) from
 * presentation (`render` once per animation frame with an interpolation alpha).
 * Simulation time is clamped per frame and sub-steps are capped so a stalled
 * tab cannot spiral into an unbounded catch-up.
 *
 * Pure TypeScript: no WebGL, no engine dependency. Pass the renderer's
 * `render()` into `render` and any camera/input work into `update`.
 */

export interface GameLoopCallbacks {
  /** Deterministic simulation step in seconds (always `fixedStep`). */
  update(dt: number, tick: number): void;
  /** Called once per animation frame; `alpha` is the leftover accumulator. */
  render?(alpha: number, frameDelta: number): void;
}

export interface GameLoopScheduler {
  request(callback: (time: number) => void): number;
  cancel(handle: number): void;
  now(): number;
}

export interface GameLoopOptions {
  /** Simulation step in seconds (default 1/60). */
  fixedStep?: number;
  /** Longest frame delta simulated at once (default 0.25 s). */
  maxFrameTime?: number;
  /** Maximum fixed updates per frame; excess accumulator is dropped (default 5). */
  maxSubSteps?: number;
  /** Simulation speed multiplier (default 1). */
  timeScale?: number;
  /** Injectable scheduler for tests or custom hosts. */
  scheduler?: Partial<GameLoopScheduler>;
}

const DEFAULT_FIXED_STEP = 1 / 60;
const DEFAULT_MAX_FRAME = 0.25;
const DEFAULT_MAX_SUBSTEPS = 5;

function defaultScheduler(): GameLoopScheduler {
  return {
    request: (callback) =>
      typeof requestAnimationFrame === 'function'
        ? requestAnimationFrame(callback)
        : (setTimeout(() => callback(Date.now()), 16) as unknown as number),
    cancel: (handle) => {
      if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(handle);
      else clearTimeout(handle as unknown as ReturnType<typeof setTimeout>);
    },
    now: () => (typeof performance !== 'undefined' ? performance.now() : Date.now()),
  };
}

export class GameLoop {
  readonly fixedStep: number;
  readonly maxFrameTime: number;
  readonly maxSubSteps: number;

  private callbacks: GameLoopCallbacks | null;
  private readonly scheduler: GameLoopScheduler;

  private runningValue = false;
  private pausedValue = false;
  private disposedValue = false;
  private rafHandle: number | null = null;
  private lastTime = 0;
  private accumulator = 0;
  private elapsedValue = 0;
  private tickValue = 0;
  private frameValue = 0;
  private timeScaleValue = 1;

  constructor(callbacks: GameLoopCallbacks, options: GameLoopOptions = {}) {
    this.callbacks = callbacks;
    const fixedStep = options.fixedStep ?? DEFAULT_FIXED_STEP;
    this.fixedStep = Number.isFinite(fixedStep) && fixedStep > 0 ? fixedStep : DEFAULT_FIXED_STEP;
    const maxFrame = options.maxFrameTime ?? DEFAULT_MAX_FRAME;
    this.maxFrameTime = Number.isFinite(maxFrame) && maxFrame > 0 ? maxFrame : DEFAULT_MAX_FRAME;
    const maxSubSteps = options.maxSubSteps ?? DEFAULT_MAX_SUBSTEPS;
    this.maxSubSteps =
      Number.isFinite(maxSubSteps) && maxSubSteps >= 1 ? Math.floor(maxSubSteps) : DEFAULT_MAX_SUBSTEPS;
    if (options.timeScale !== undefined) this.timeScale = options.timeScale;

    const defaults = defaultScheduler();
    const provided = options.scheduler;
    this.scheduler = {
      request: provided?.request
        ? (callback) => provided.request!(callback)
        : defaults.request,
      cancel: provided?.cancel
        ? (handle) => provided.cancel!(handle)
        : defaults.cancel,
      now: provided?.now ? () => provided.now!() : defaults.now,
    };
  }

  get running(): boolean {
    return this.runningValue;
  }

  get paused(): boolean {
    return this.pausedValue;
  }

  get elapsed(): number {
    return this.elapsedValue;
  }

  get tick(): number {
    return this.tickValue;
  }

  get frame(): number {
    return this.frameValue;
  }

  get isDisposed(): boolean {
    return this.disposedValue;
  }

  get timeScale(): number {
    return this.timeScaleValue;
  }

  set timeScale(value: number) {
    if (Number.isFinite(value) && value >= 0) this.timeScaleValue = value;
  }

  /** Start the rAF-driven loop (resets the frame clock, keeps counters). */
  start(): this {
    if (this.disposedValue || this.runningValue) return this;
    this.runningValue = true;
    this.pausedValue = false;
    this.accumulator = 0;
    this.lastTime = this.scheduler.now();
    this.schedule();
    return this;
  }

  /** Stop scheduling frames; `elapsed`/`tick` keep their values. */
  stop(): this {
    if (this.rafHandle !== null) {
      this.scheduler.cancel(this.rafHandle);
      this.rafHandle = null;
    }
    this.runningValue = false;
    this.pausedValue = false;
    this.accumulator = 0;
    this.lastTime = 0;
    return this;
  }

  /** Freeze simulation while still rendering frames (overlays stay live). */
  pause(): this {
    if (!this.disposedValue) this.pausedValue = true;
    return this;
  }

  resume(): this {
    if (this.disposedValue) return this;
    if (this.pausedValue) {
      // Drop wall-clock time spent paused instead of catching it up.
      this.lastTime = this.scheduler.now();
      this.pausedValue = false;
    }
    return this;
  }

  /**
   * Advance deterministically by `dtSeconds` without waiting for rAF.
   *
   * Useful in tests, replays and headless tools. Respects pause/timeScale and
   * the same frame clamp as the rAF path.
   */
  advance(dtSeconds: number): this {
    if (this.disposedValue) return this;
    const clamped =
      Number.isFinite(dtSeconds) && dtSeconds > 0
        ? Math.min(dtSeconds, this.maxFrameTime)
        : 0;
    this.processFrame(clamped, false);
    return this;
  }

  /** Stop the loop, drop callbacks and prevent further scheduling. */
  dispose(): void {
    if (this.disposedValue) return;
    this.stop();
    this.disposedValue = true;
    this.callbacks = null;
  }

  private schedule(): void {
    this.rafHandle = this.scheduler.request((time) => {
      this.rafHandle = null;
      if (!this.runningValue || this.disposedValue) return;
      const current = Number.isFinite(time) ? time : this.scheduler.now();
      const delta = (current - this.lastTime) / 1000;
      this.lastTime = current;
      try {
        this.processFrame(
          Number.isFinite(delta) && delta > 0 ? Math.min(delta, this.maxFrameTime) : 0,
          true,
        );
      } finally {
        if (this.runningValue && !this.disposedValue && this.rafHandle === null) this.schedule();
      }
    });
  }

  private processFrame(frameDelta: number, countFrameWhenIdle: boolean): void {
    if (this.disposedValue || !this.callbacks) return;
    const callbacks = this.callbacks;

    if (this.pausedValue || this.timeScaleValue === 0) {
      callbacks.render?.(0, frameDelta);
      if (countFrameWhenIdle) this.frameValue += 1;
      return;
    }

    this.accumulator += frameDelta * this.timeScaleValue;
    let steps = 0;
    while (this.accumulator >= this.fixedStep && steps < this.maxSubSteps) {
      this.tickValue += 1;
      callbacks.update(this.fixedStep, this.tickValue);
      if (this.disposedValue) return;
      this.elapsedValue += this.fixedStep;
      this.accumulator -= this.fixedStep;
      steps += 1;
    }
    if (this.accumulator >= this.fixedStep) {
      // Drop excess catch-up time instead of running slower forever.
      this.accumulator %= this.fixedStep;
    }

    callbacks.render?.(this.accumulator / this.fixedStep, frameDelta);
    if (countFrameWhenIdle) this.frameValue += 1;
  }
}
