import { describe, expect, it } from 'vitest';
import { Scene } from '../src/Scene';

describe('Scene', () => {
  it('creates and selects the first camera', () => {
    const scene = new Scene('test');
    const camera = scene.createCamera('main');
    expect(scene.getCamera('main')).toBe(camera);
    expect(scene.getActiveCamera()).toBe(camera);
  });

  it('creates a mesh and tracks it', () => {
    const scene = new Scene('test');
    const mesh = scene.createMesh('cube');
    expect(mesh).toBeDefined();
    expect(scene.getMesh('cube')).toBe(mesh);
  });

  it('removes a mesh', () => {
    const scene = new Scene('test');
    scene.createMesh('cube');
    scene.removeMesh('cube');
    expect(scene.getMesh('cube')).toBeNull();
  });
});
