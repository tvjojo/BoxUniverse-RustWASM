/**
 * glTF preprocessing worker (P2-A10).
 *
 * Parses a GLB, decodes Draco/meshopt buffers and transcodes every image
 * (PNG/JPEG/KTX2) on a worker-owned WASM instance. The result is a
 * bincode-serialized document that the main thread can upload without any
 * synchronous asset decode.
 *
 * Protocol:
 *   in : { id, url }
 *   out: { id, ok: true, bytes: ArrayBuffer, decodeMs, sourceBytes }
 *      | { id, ok: false, error: string }
 */
import init, { preprocess_gltf } from '../pkg/boxengine_wasm.js';

let wasmReady = null;

self.onmessage = async (event) => {
  const { id, url } = event.data ?? {};
  if (typeof id !== 'number' || typeof url !== 'string') {
    return;
  }
  try {
    wasmReady ??= init();
    await wasmReady;

    const response = await fetch(url, { cache: 'no-store' });
    if (!response.ok) {
      throw new Error(`worker fetch ${url}: HTTP ${response.status}`);
    }
    const source = await response.arrayBuffer();
    const started = performance.now();
    const prepared = preprocess_gltf(new Uint8Array(source));
    const decodeMs = performance.now() - started;

    self.postMessage(
      {
        id,
        ok: true,
        bytes: prepared.buffer,
        decodeMs,
        sourceBytes: source.byteLength,
      },
      [prepared.buffer],
    );
  } catch (error) {
    self.postMessage({
      id,
      ok: false,
      error: String(error?.message ?? error),
    });
  }
};