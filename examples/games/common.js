/**
 * Shared bootstrap for the game / 3D showcase pages under examples/games.
 *
 * `js/dist/compat/` and `js/dist/game/` are plain ESM produced by
 * `npm --prefix js run build:js`, and `pkg/` by the WASM build; these pages
 * import those artifacts directly so what the browser runs is exactly what
 * the package publishes. Only this module talks to the WASM constructor —
 * pages drive rendering through the compat facade (`WebGLRenderer`).
 */

import init, { BoxEngineWasm } from '../../pkg/boxengine_wasm.js';
import { setEngineFactory } from '../../js/dist/compat/index.js';

let booted = null;

/** Load the WASM module and register the Rust engine factory. */
export async function bootGame() {
  if (!booted) {
    booted = init().then(() => {
      setEngineFactory((canvas) => {
        const engine = new BoxEngineWasm(canvas.id);
        // Observability hook for e2e/bench; rendering stays in Rust.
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
