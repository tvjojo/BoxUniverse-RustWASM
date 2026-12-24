// @vitest-environment jsdom
import { createApp, createSSRApp, nextTick } from 'vue';
import { renderToString } from 'vue/server-renderer';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BoxEngineCanvas } from '../src/vue';
import type { BoxEngineLike } from '../src/vue';

class FakeEngine implements BoxEngineLike {
  initialize = vi.fn();
  render = vi.fn();
  resize = vi.fn();
  dispose = vi.fn();
}

const apps: Array<{ app: ReturnType<typeof createApp>; container: HTMLElement }> = [];

function mount(props: Record<string, unknown>) {
  const container = document.createElement('div');
  document.body.appendChild(container);
  const app = createApp(BoxEngineCanvas, props);
  apps.push({ app, container });
  app.mount(container);
  return { app, container };
}

async function flush(): Promise<void> {
  await nextTick();
  await Promise.resolve();
  await nextTick();
}

afterEach(() => {
  for (const { app, container } of apps.splice(0)) {
    app.unmount();
    container.remove();
  }
});

describe('BoxEngineCanvas (Vue)', () => {
  it('renders a canvas during SSR without loading wasm', async () => {
    const html = await renderToString(
      createSSRApp(BoxEngineCanvas, { id: 'ssr-vue', class: 'view' }),
    );
    expect(html).toContain('id="ssr-vue"');
    expect(html).toContain('class="view"');
    expect(html).toContain('data-boxengine-vue');
  });

  it('initializes, resizes and disposes the injected engine', async () => {
    const engine = new FakeEngine();
    const setup = vi.fn();
    const ready = vi.fn();
    const { app, container } = mount({
      createEngine: () => engine,
      setup,
      onReady: ready,
      renderLoop: false,
      pixelRatio: 2,
    });
    await flush();

    const canvas = container.querySelector('canvas') as HTMLCanvasElement;
    expect(canvas.id).toMatch(/^boxengine-/);
    expect(canvas.getAttribute('data-boxengine-vue')).toBe('');
    expect(engine.initialize).toHaveBeenCalledTimes(1);
    expect(setup).toHaveBeenCalledWith(engine);
    expect(ready).toHaveBeenCalledWith(engine);
    // jsdom reports 0x0; the host falls back to 640x360 and applies DPR 2.
    expect(engine.resize).toHaveBeenCalledWith(1280, 720);

    app.unmount();
    apps.splice(0, 1);
    expect(engine.dispose).toHaveBeenCalledTimes(1);
  });

  it('reports factory failures through onError', async () => {
    const onError = vi.fn();
    mount({
      createEngine: () => Promise.reject(new Error('no vue wasm')),
      onError,
      renderLoop: false,
    });
    await flush();
    expect(onError).toHaveBeenCalledWith(expect.objectContaining({ message: 'no vue wasm' }));
  });
});
