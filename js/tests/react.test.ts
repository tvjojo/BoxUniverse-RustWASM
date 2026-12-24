// @vitest-environment jsdom
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BoxEngineCanvas, canvasSize, engineId, resolvePixelRatio } from '../src/react';
import type { BoxEngineLike } from '../src/react';

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT =
  true;

class FakeEngine implements BoxEngineLike {
  initialize = vi.fn();
  render = vi.fn();
  resize = vi.fn();
  dispose = vi.fn();
}

const roots: Array<{ root: ReturnType<typeof createRoot>; container: HTMLElement }> = [];

function mount(element: ReturnType<typeof createElement>) {
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  roots.push({ root, container });
  return { root, container };
}

afterEach(async () => {
  vi.unstubAllGlobals();
  for (const { root, container } of roots.splice(0)) {
    await act(async () => root.unmount());
    container.remove();
  }
});

describe('react helper functions', () => {
  it('clamps pixel ratios and computes integer backing-store sizes', () => {
    expect(resolvePixelRatio(undefined, 2)).toBe(2);
    expect(resolvePixelRatio(5)).toBe(3);
    expect(resolvePixelRatio(0.1)).toBe(0.5);
    expect(resolvePixelRatio(Number.NaN)).toBe(1);
    expect(canvasSize(320.4, 180.6, 2)).toEqual({ width: 641, height: 361 });
    expect(canvasSize(0, Number.NaN, 1)).toEqual({ width: 1, height: 1 });
  });

  it('generates unique canvas ids', () => {
    const ids = new Set([engineId(), engineId(), engineId('custom')]);
    expect(ids.size).toBe(3);
  });
});

describe('BoxEngineCanvas', () => {
  it('renders a canvas during server-side rendering without loading wasm', () => {
    const html = renderToStaticMarkup(
      createElement(BoxEngineCanvas, {
        id: 'ssr-canvas',
        className: 'view',
        style: { width: '320px' },
      }),
    );
    expect(html).toContain('id="ssr-canvas"');
    expect(html).toContain('class="view"');
    expect(html).toContain('data-boxengine-react');
    expect(html).toContain('display:block');
    expect(html).toContain('width:320px');
  });

  it('initializes, resizes and disposes the injected engine', async () => {
    const engine = new FakeEngine();
    const setup = vi.fn();
    const ready = vi.fn();
    const { root, container } = mount(
      createElement(BoxEngineCanvas, {
        id: 'lifecycle',
        createEngine: () => engine,
        setup,
        onReady: ready,
        renderLoop: false,
      }),
    );

    await act(async () => {
      root.render(
        createElement(BoxEngineCanvas, {
          id: 'lifecycle',
          createEngine: () => engine,
          setup,
          onReady: ready,
          renderLoop: false,
        }),
      );
      await Promise.resolve();
    });

    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    expect(canvas.id).toBe('lifecycle');
    expect(engine.initialize).toHaveBeenCalledTimes(1);
    expect(setup).toHaveBeenCalledWith(engine);
    expect(ready).toHaveBeenCalledWith(engine);
    // jsdom reports a 0x0 rect; the component falls back to 640x360.
    expect(engine.resize).toHaveBeenCalledWith(640, 360);

    await act(async () => root.unmount());
    roots.splice(0, 1);
    expect(engine.dispose).toHaveBeenCalledTimes(1);
  });

  it('reports factory failures through onError', async () => {
    const onError = vi.fn();
    const { root } = mount(
      createElement(BoxEngineCanvas, {
        createEngine: () => Promise.reject(new Error('no wasm')),
        onError,
        renderLoop: false,
      }),
    );
    await act(async () => {
      root.render(
        createElement(BoxEngineCanvas, {
          createEngine: () => Promise.reject(new Error('no wasm')),
          onError,
          renderLoop: false,
        }),
      );
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(onError).toHaveBeenCalledWith(expect.objectContaining({ message: 'no wasm' }));
  });

  it('drives engine.render with requestAnimationFrame', async () => {
    const callbacks: FrameRequestCallback[] = [];
    vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
      callbacks.push(callback);
      return callbacks.length;
    });
    vi.stubGlobal('cancelAnimationFrame', vi.fn());

    const engine = new FakeEngine();
    const frames = vi.fn();
    const { root } = mount(
      createElement(BoxEngineCanvas, {
        createEngine: () => engine,
        onFrame: frames,
        renderLoop: true,
      }),
    );
    await act(async () => {
      root.render(
        createElement(BoxEngineCanvas, {
          createEngine: () => engine,
          onFrame: frames,
          renderLoop: true,
        }),
      );
      await Promise.resolve();
    });

    expect(callbacks.length).toBe(1);
    callbacks[0](16);
    expect(engine.render).toHaveBeenCalledWith(16);
    expect(frames).toHaveBeenCalledWith(engine, 16);
    expect(callbacks.length).toBe(2);

    await act(async () => root.unmount());
    roots.splice(0, 1);
  });

  it('follows ResizeObserver updates with the configured pixel ratio', async () => {
    let observed: ResizeObserverCallback | null = null;
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(callback: ResizeObserverCallback) {
          observed = callback;
        }
        observe = vi.fn();
        disconnect = vi.fn();
      },
    );

    const engine = new FakeEngine();
    const { root, container } = mount(
      createElement(BoxEngineCanvas, {
        createEngine: () => engine,
        pixelRatio: 2,
        renderLoop: false,
      }),
    );
    await act(async () => {
      root.render(
        createElement(BoxEngineCanvas, {
          createEngine: () => engine,
          pixelRatio: 2,
          renderLoop: false,
        }),
      );
      await Promise.resolve();
    });

    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    canvas.getBoundingClientRect = () =>
      ({ width: 200, height: 100, top: 0, left: 0, bottom: 100, right: 200 }) as DOMRect;
    expect(observed).not.toBeNull();
    observed!([], {} as ResizeObserver);
    expect(engine.resize).toHaveBeenLastCalledWith(400, 200);
  });
});
