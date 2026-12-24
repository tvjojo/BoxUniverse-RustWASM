/**
 * React adapter for BoxEngine (`@boxuniverse/boxengine/react`).
 *
 * ```tsx
 * <BoxEngineCanvas
 *   style={{ width: '100%', height: '100%' }}
 *   setup={(engine) => {
 *     engine.create_mesh('cube', 'box');
 *     engine.set_color('cube', 0.4, 0.7, 1, 1);
 *   }}
 * />
 * ```
 *
 * The canvas/engine lifecycle lives in the framework-agnostic `EngineHost`,
 * which is shared with the Vue adapter. Engine creation is injectable
 * (`createEngine`) so tests and custom hosts can supply an instance.
 */

import {
  createElement,
  forwardRef,
  useEffect,
  useId,
  useImperativeHandle,
  useRef,
} from 'react';
import type { CanvasHTMLAttributes, ForwardedRef } from 'react';
import { EngineHost, defaultEngineFactory } from '../host/engineHost.js';
import type { BoxEngineFactory, BoxEngineLike } from '../host/engineHost.js';

export { canvasSize, defaultEngineFactory, resolvePixelRatio } from '../host/engineHost.js';
export type {
  BoxEngineFactory,
  BoxEngineLike,
  EngineHostOptions,
} from '../host/engineHost.js';

/** Imperative handle exposed through `ref`. */
export interface BoxEngineHandle {
  readonly engine: BoxEngineLike | null;
  readonly canvas: HTMLCanvasElement | null;
}

export interface BoxEngineCanvasProps
  extends Omit<CanvasHTMLAttributes<HTMLCanvasElement>, 'onError' | 'ref'> {
  /** Called once after `initialize()` (add meshes/lights/camera here). */
  setup?(engine: BoxEngineLike): void;
  /** Called once the engine is initialized (after `setup`). */
  onReady?(engine: BoxEngineLike): void;
  /** Called after every rendered frame. */
  onFrame?(engine: BoxEngineLike, now: number): void;
  /** Engine/factory failures; also render-loop exceptions. */
  onError?(error: Error): void;
  /** Follow the canvas CSS size via `ResizeObserver` (default `true`). */
  autoResize?: boolean;
  /** Device-pixel multiplier; clamped to 0.5..3 (default `devicePixelRatio`). */
  pixelRatio?: number;
  /** Drive `engine.render(now)` with requestAnimationFrame (default `true`). */
  renderLoop?: boolean;
  /** Override engine creation (tests, pre-booted engines). */
  createEngine?: BoxEngineFactory;
}

let engineCounter = 0;

/** Stable unique canvas id for one component instance. */
export function engineId(prefix = 'boxengine-react'): string {
  engineCounter += 1;
  return `${prefix}-${engineCounter}`;
}

/**
 * Canvas + BoxEngine lifecycle component.
 *
 * React 18 StrictMode mounts effects twice in development; the host is
 * disposed in the first cleanup and re-created on the second mount.
 */
export const BoxEngineCanvas = forwardRef(function BoxEngineCanvas(
  props: BoxEngineCanvasProps,
  ref: ForwardedRef<BoxEngineHandle>,
) {
  const {
    id,
    setup,
    onReady,
    onFrame,
    onError,
    autoResize = true,
    pixelRatio,
    renderLoop = true,
    createEngine,
    style,
    ...canvasProps
  } = props;

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const hostRef = useRef<EngineHost | null>(null);
  const reactId = useId();
  const idRef = useRef<string>(
    id ?? `boxengine-${reactId.replace(/[^A-Za-z0-9_-]/g, '')}`,
  );
  const propsRef = useRef(props);
  propsRef.current = props;

  useImperativeHandle(
    ref,
    () => ({
      get engine() {
        return hostRef.current?.engine ?? null;
      },
      get canvas() {
        return canvasRef.current;
      },
    }),
    [],
  );

  // --- engine lifecycle -------------------------------------------------
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const host = new EngineHost({
      canvasId: idRef.current,
      getCanvas: () => canvasRef.current,
      createEngine: (canvasId) => {
        const factory = propsRef.current.createEngine;
        return factory ? factory(canvasId) : defaultEngineFactory(canvasId);
      },
      setup: (engine) => propsRef.current.setup?.(engine),
      onReady: (engine) => propsRef.current.onReady?.(engine),
      onFrame: (engine, now) => propsRef.current.onFrame?.(engine, now),
      onError: (error) => propsRef.current.onError?.(error),
      autoResize: propsRef.current.autoResize ?? true,
      pixelRatio: propsRef.current.pixelRatio,
      renderLoop: propsRef.current.renderLoop ?? true,
    });
    hostRef.current = host;
    void host.start();
    return () => {
      host.dispose();
      if (hostRef.current === host) hostRef.current = null;
    };
    // Engine creation happens once per mounted canvas; callbacks read propsRef.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // --- live options -----------------------------------------------------
  useEffect(() => {
    hostRef.current?.configure({ autoResize, pixelRatio, renderLoop });
  }, [autoResize, pixelRatio, renderLoop]);

  return createElement('canvas', {
    ...canvasProps,
    id: idRef.current,
    ref: canvasRef,
    'data-boxengine-react': '',
    style: { display: 'block', ...style },
  });
});

BoxEngineCanvas.displayName = 'BoxEngineCanvas';
