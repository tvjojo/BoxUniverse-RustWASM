/**
 * Shared bootstrap for the compat (three.js-style) demo pages.
 *
 * `js/dist/compat/` is plain ESM produced by `npm --prefix js run build:js`;
 * the pages import it directly so the browser sees exactly what npm publishes.
 * The only job here is to register the Rust/WASM engine factory — no page ever
 * touches a GL context itself.
 */

import init, { BoxEngineWasm } from '../../pkg/boxengine_wasm.js';
import { setEngineFactory } from '../../js/dist/compat/index.js';

let booted = null;

/** Load the WASM module and register the engine factory. */
export async function bootCompat() {
  if (!booted) {
    booted = init().then(() => {
      setEngineFactory((canvas) => {
        const engine = new BoxEngineWasm(canvas.id);
        // Exposed for e2e/observability only; rendering stays in Rust.
        window.__boxengine = engine;
        return engine;
      });
    });
  }
  await booted;
}

/** Keep the drawing buffer and camera aspect in sync with the window. */
export function bindResize(renderer, camera) {
  const resize = () => {
    const width = window.innerWidth;
    const height = window.innerHeight;
    renderer.setSize(width, height);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
  };
  window.addEventListener('resize', resize);
  resize();
}

/** 2 Hz FPS readout shared by all compat pages. */
export function createHud(element, label) {
  let frames = 0;
  let last = performance.now();
  let fps = 0;
  return () => {
    frames += 1;
    const now = performance.now();
    if (now - last < 500) return;
    fps = (frames * 1000) / (now - last);
    frames = 0;
    last = now;
    element.textContent = `${label}\n${fps.toFixed(0)} fps`;
  };
}

/** Current FPS value shown by the HUD (e2e hook). */
export function readHudFps() {
  const text = document.getElementById('hud')?.textContent ?? '';
  const match = /(\d+)\s*fps/.exec(text);
  return match ? Number(match[1]) : 0;
}
