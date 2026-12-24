/**
 * Canonical sample scene for the `.boxscene` demos.
 *
 * Shared by `tools/build-boxscene-demos.mjs` (which regenerates
 * `examples/rust/boxscene.html` + `examples/rust/boxscene.scene.json`) and
 * `js/tests/node-sdk.test.ts` (which fails if the committed artefacts drift
 * from this builder).
 */

import { SceneBuilder, type PageOptions } from './scene.js';

/** Page options shared by the generator tool and the drift test. */
export const SAMPLE_PAGE_OPTIONS: PageOptions = {
  title: 'P2-D · .boxscene v1 · Node SDK',
  canvasId: 'boxscene-stage',
  wasmPath: '../../pkg/boxengine_wasm.js',
};

export function buildSampleScene(): SceneBuilder {
  return new SceneBuilder({ generator: 'boxengine-node/1.0' })
    .background('#0b1020')
    .baseUrl('assets/')
    .asset('env/studio.hdr', 'hdr', {
      id: 'env',
      bytes: 1048576,
      sha256: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    })
    // Ground + plinth -------------------------------------------------------
    .addBox('ground', [24, 0.5, 16], {
      position: [0, -0.25, 0],
      material: { kind: 'standard', color: '#2a3446', roughness: 0.9 },
    })
    .addBox('plinth', [6, 1, 4], {
      position: [-2, 0.5, 0],
      material: { kind: 'standard', color: '#3c4a63', roughness: 0.7 },
    })
    // A Group node carries the little props (hierarchy proof) ---------------
    .addGroup('props', { position: [0, 0, 0] })
    .addBox('cube', [1.2, 1.2, 1.2], {
      position: [-3.5, 1.6, 0],
      rotation: [0, 0.5, 0],
      parent: 'props',
      material: { kind: 'standard', color: '#ff8a3d', roughness: 0.35, metalness: 0.1 },
    })
    .addSphere('sphere', 0.8, {
      position: [-1.2, 1.8, 0.2],
      parent: 'props',
      material: { kind: 'standard', color: '#3aa0ff', roughness: 0.2 },
    })
    .addCapsule('capsule', [0.35, 1.6], {
      position: [1.2, 1.8, -0.3],
      parent: 'props',
      material: { kind: 'standard', color: '#58d68d', roughness: 0.5 },
    })
    .addCylinder('cylinder', [0.45, 1.4], {
      position: [3.2, 1.7, 0],
      parent: 'props',
      material: { kind: 'standard', color: '#d2b4ff', roughness: 0.45 },
    })
    .addCone('cone', [0.6, 1.5], {
      position: [4.8, 1.75, -1.6],
      parent: 'props',
      material: { kind: 'standard', color: '#ffd166', roughness: 0.4 },
    })
    .addPlane('carpet', [8, 6], {
      position: [0, 0.02, 5],
      material: { kind: 'basic', color: '#1b2433' },
    })
    // Lights ---------------------------------------------------------------
    .addDirectionalLight('sun', {
      color: '#fff4e0',
      intensity: 2.6,
      position: [5, 10, 6],
      castShadow: true,
    })
    .addPointLight('rim', {
      color: '#7fb7ff',
      intensity: 1.4,
      position: [-5, 4, -4],
      range: 20,
    })
    .addSpotLight('spot', {
      color: '#ffe0a3',
      intensity: 2.0,
      position: [2, 6, 4],
      direction: [-0.3, -1, -0.4],
      range: 30,
      angle: 35,
    })
    // Camera ---------------------------------------------------------------
    .setCamera('main', {
      position: [9, 6, 13],
      target: [0, 1, 0],
      fov: 48,
      near: 0.1,
      far: 200,
    });
}