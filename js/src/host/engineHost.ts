/**
 * Framework-agnostic canvas/engine host shared by the React and Vue adapters.
 *
 * The host owns the side effects (engine factory, resize observer, rAF loop,
 * dispose) while the framework layer only wires lifecycle hooks and props.
 * Keeping it dependency-free also makes it unit-testable without a framework.
 */

export interface BoxEngineLike {
  initialize(): void;
  render(now: number): void;
  resize?(width: number, height: number): void;
  dispose?(): void;
}

export type BoxEngineFactory = (
  canvasId: string,
) => Promise<BoxEngineLike> | BoxEngineLike;

export interface EngineHostOptions {
  canvasId: string;
  getCanvas(): HTMLCanvasElement | null;
  createEngine?: BoxEngineFactory;
  setup?(engine: BoxEngineLike): void;
  onReady?(engine: BoxEngineLike): void;
  onFrame?(engine: BoxEngineLike, now: number): void;
  onError?(error: Error): void;
  /** Follow the canvas CSS size via `ResizeObserver` (default `true`). */
  autoResize?: boolean;
  /** Device-pixel multiplier; clamped to 0.5..3. */
  pixelRatio?: number;
  /** Drive `engine.render(now)` with requestAnimationFrame (default `true`). */
  renderLoop?: boolean;
}

/** Clamp a device-pixel ratio to a sane range; invalid values fall back. */
export function resolvePixelRatio(value?: number, fallback = 1): number {
  const ratio = value ?? fallback;
  if (!Number.isFinite(ratio) || ratio <= 0) return 1;
  return Math.min(3, Math.max(0.5, ratio));
}

/** Canvas backing-store size for a CSS size + pixel ratio. */
export function canvasSize(
  cssWidth: number,
  cssHeight: number,
  ratio: number,
): { width: number; height: number } {
  return {
    width: Math.max(1, Math.round((Number.isFinite(cssWidth) ? cssWidth : 1) * ratio)),
    height: Math.max(1, Math.round((Number.isFinite(cssHeight) ? cssHeight : 1) * ratio)),
  };
}

/** Lazily import the wasm package (never runs during SSR). */
export async function defaultEngineFactory(canvasId: string): Promise<BoxEngineLike> {
  const wasm = await import('@boxuniverse/boxengine/wasm');
  await wasm.default();
  return new wasm.BoxEngineWasm(canvasId) as unknown as BoxEngineLike;
}

function toError(value: unknown): Error {
  return value instanceof Error ? value : new Error(String(value));
}

function resizeEngine(
  engine: BoxEngineLike,
  canvas: HTMLCanvasElement,
  ratioValue?: number,
): void {
  const fallback = typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1;
  const ratio = resolvePixelRatio(ratioValue, fallback);
  const rect = typeof canvas.getBoundingClientRect === 'function'
    ? canvas.getBoundingClientRect()
    : { width: canvas.clientWidth, height: canvas.clientHeight };
  const cssWidth = rect.width || canvas.clientWidth || 640;
  const cssHeight = rect.height || canvas.clientHeight || 360;
  const { width, height } = canvasSize(cssWidth, cssHeight, ratio);
  if (engine.resize) {
    engine.resize(width, height);
  } else {
    canvas.width = width;
    canvas.height = height;
  }
}

/**
 * One engine attached to one canvas.
 *
 * `start()` is idempotent and asynchronous; `configure()` updates callbacks /
 * resize / loop options in place; `dispose()` is idempotent and safe while the
 * factory promise is still pending.
 */
export class EngineHost {
  private readonly options: EngineHostOptions;
  private engineValue: BoxEngineLike | null = null;
  private started = false;
  private disposed = false;
  private cancelLoop: (() => void) | null = null;
  private observer: ResizeObserver | null = null;

  constructor(options: EngineHostOptions) {
    this.options = { ...options };
  }

  get engine(): BoxEngineLike | null {
    return this.engineValue;
  }

  /** Create, initialize and start the engine (no-op when already started). */
  async start(): Promise<void> {
    if (this.started || this.disposed) return;
    this.started = true;
    const canvas = this.options.getCanvas();
    if (!canvas) return;
    try {
      const factory = this.options.createEngine ?? defaultEngineFactory;
      const engine = await factory(this.options.canvasId);
      if (this.disposed) {
        engine.dispose?.();
        return;
      }
      this.engineValue = engine;
      engine.initialize();
      this.options.setup?.(engine);
      this.options.onReady?.(engine);
      resizeEngine(engine, canvas, this.options.pixelRatio);
      this.observe(canvas);
      this.startLoop();
    } catch (error) {
      this.engineValue?.dispose?.();
      this.engineValue = null;
      this.options.onError?.(toError(error));
    }
  }

  /** Update lifecycle callbacks / resize / loop options in place. */
  configure(
    next: Partial<
      Pick<
        EngineHostOptions,
        'setup' | 'onReady' | 'onFrame' | 'onError' | 'autoResize' | 'pixelRatio' | 'renderLoop'
      >
    >,
  ): void {
    const previous = {
      autoResize: this.options.autoResize,
      pixelRatio: this.options.pixelRatio,
      renderLoop: this.options.renderLoop,
    };
    Object.assign(this.options, next);
    if (this.disposed) return;
    const canvas = this.options.getCanvas();
    if (!canvas) return;
    if (this.engineValue && next.pixelRatio !== undefined && next.pixelRatio !== previous.pixelRatio) {
      resizeEngine(this.engineValue, canvas, this.options.pixelRatio);
    }
    if (next.autoResize !== undefined && next.autoResize !== previous.autoResize) {
      this.observe(canvas);
    }
    if (next.renderLoop !== undefined && next.renderLoop !== previous.renderLoop) {
      this.startLoop();
    }
  }

  /** Stop the loop/observer and dispose the engine (idempotent). */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.stopLoop();
    this.observer?.disconnect();
    this.observer = null;
    const engine = this.engineValue;
    this.engineValue = null;
    engine?.dispose?.();
  }

  private observe(canvas: HTMLCanvasElement): void {
    this.observer?.disconnect();
    this.observer = null;
    if (this.options.autoResize === false || typeof ResizeObserver === 'undefined') return;
    this.observer = new ResizeObserver(() => {
      const engine = this.engineValue;
      if (engine) resizeEngine(engine, canvas, this.options.pixelRatio);
    });
    this.observer.observe(canvas);
  }

  private startLoop(): void {
    this.stopLoop();
    if (
      this.disposed ||
      this.options.renderLoop === false ||
      typeof requestAnimationFrame === 'undefined'
    ) {
      return;
    }
    let frame = 0;
    const tick = (now: number): void => {
      if (this.disposed) return;
      const engine = this.engineValue;
      if (engine) {
        try {
          engine.render(now);
          this.options.onFrame?.(engine, now);
        } catch (error) {
          this.options.onError?.(toError(error));
        }
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    this.cancelLoop = () => cancelAnimationFrame(frame);
  }

  private stopLoop(): void {
    this.cancelLoop?.();
    this.cancelLoop = null;
  }
}
