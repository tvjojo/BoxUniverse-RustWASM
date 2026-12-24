// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest';
import {
  CSS2DObject,
  CSS2DRenderer,
  Group,
  LOD,
  Mesh,
  PerspectiveCamera,
  Scene,
  Vector3,
  WebGLRenderer,
} from '../src/compat';
import type { BoxEngine, RendererEngine } from '../src/compat';

/** Minimal recording engine used to verify what the renderer pushes. */
class RecordingEngine implements RendererEngine, BoxEngine {
  readonly objects = new Map<string, { visible: boolean; type: string }>();
  readonly visibilityLog: Array<[string, boolean]> = [];
  readonly engineCalls: string[] = [];
  frames = 0;
  initialized = 0;
  disposed = false;

  create_mesh(name: string, meshType: string): number {
    this.objects.set(name, { visible: true, type: meshType });
    return this.objects.size;
  }
  set_position(): boolean {
    return true;
  }
  set_rotation(): boolean {
    return true;
  }
  set_scale(): boolean {
    return true;
  }
  set_color(): boolean {
    return true;
  }
  set_visible(name: string, visible: boolean): boolean {
    const object = this.objects.get(name);
    if (object) object.visible = visible;
    this.visibilityLog.push([name, visible]);
    return Boolean(object);
  }
  set_parent(): boolean {
    return true;
  }
  remove_object(name: string): boolean {
    return this.objects.delete(name);
  }
  has_object(name: string): boolean {
    return this.objects.has(name);
  }
  set_camera(): void {
    this.engineCalls.push('set_camera');
  }
  set_camera_fov(): void {
    this.engineCalls.push('set_camera_fov');
  }
  initialize(): void {
    this.initialized += 1;
  }
  render(): void {
    this.frames += 1;
  }
  resize(): void {}
  set_demo(): void {}
  dispose(): void {
    this.disposed = true;
  }
  set_clear_color(): void {}
  scene_stats(): [number, number] {
    return [1, 0];
  }
}

function fakeCanvas(): HTMLCanvasElement {
  return { id: 'stage', width: 300, height: 150, style: {} } as unknown as HTMLCanvasElement;
}

function makeCamera(position: [number, number, number] = [0, 0, 20]): PerspectiveCamera {
  const camera = new PerspectiveCamera(60, 1, 0.1, 200);
  camera.position.set(...position);
  camera.lookAt(new Vector3(0, 0, 0));
  return camera;
}

afterEach(() => {
  document.body.innerHTML = '';
});

describe('compat LOD', () => {
  it('sorts levels by distance and shows only the nearest initially', () => {
    const lod = new LOD();
    const far = new Mesh('box', 0x0000ff);
    far.name = 'far';
    const near = new Mesh('box', 0xff0000);
    near.name = 'near';
    const medium = new Mesh('box', 0x00ff00);
    medium.name = 'medium';

    expect(lod.type).toBe('LOD');
    expect(lod.getCurrentLevel()).toBe(-1);

    lod.addLevel(far, 30);
    expect(lod.getCurrentLevel()).toBe(0);
    expect(lod.children).toEqual([far]);
    expect(far.visible).toBe(true);

    lod.addLevel(near, 5);
    lod.addLevel(medium, 15);

    expect(lod.levels.map((level) => level.object)).toEqual([near, medium, far]);
    expect(lod.levels.map((level) => level.distance)).toEqual([5, 15, 30]);
    expect(lod.levels.map((level) => level.hysteresis)).toEqual([0, 0, 0]);
    expect(lod.children).toHaveLength(3);
    expect(lod.children.every((child) => child.parent === lod)).toBe(true);
    // The already-visible level stays active while other levels are added;
    // the next update(camera) picks the level for the camera distance.
    expect(lod.getCurrentLevel()).toBe(2);
    expect([near.visible, medium.visible, far.visible]).toEqual([false, false, true]);
    lod.update(makeCamera([0, 0, 2]));
    expect(lod.getCurrentLevel()).toBe(0);
    expect([near.visible, medium.visible, far.visible]).toEqual([true, false, false]);

    expect(lod.getObjectForDistance(0)).toBe(near);
    expect(lod.getObjectForDistance(4.9)).toBe(near);
    expect(lod.getObjectForDistance(5)).toBe(near);
    expect(lod.getObjectForDistance(14.9)).toBe(near);
    expect(lod.getObjectForDistance(15)).toBe(medium);
    expect(lod.getObjectForDistance(29.9)).toBe(medium);
    expect(lod.getObjectForDistance(30)).toBe(far);
    expect(lod.getObjectForDistance(1000)).toBe(far);
    expect(new LOD().getObjectForDistance(1)).toBeNull();

    // Hysteresis is stored as an absolute distance band.
    const withBand = new LOD();
    withBand.addLevel(new Mesh('box'), 10, -3);
    expect(withBand.levels[0].hysteresis).toBe(3);
  });

  it('switches levels from camera distance with hysteresis bands', () => {
    const lod = new LOD();
    const near = new Mesh('box', 0xff0000);
    near.name = 'lod-near';
    const far = new Mesh('box', 0x0000ff);
    far.name = 'lod-far';
    const band = new Mesh('box', 0x00ff00);
    band.name = 'lod-band';
    lod.addLevel(near, 5, 1);
    lod.addLevel(band, 10, 1);
    lod.addLevel(far, 20, 2);
    const scene = new Scene();
    scene.add(lod);

    const camera = makeCamera([0, 0, 4]);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(0);

    // Switching to level 1 needs distance >= 10 + hysteresis(1) = 11.
    camera.position.set(0, 0, 10.5);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(0);
    camera.position.set(0, 0, 11.1);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(1);

    // Inside the hysteresis band around 10: staying at level 1 is sticky.
    camera.position.set(0, 0, 9.5);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(1);
    camera.position.set(0, 0, 8.9);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(0);
    expect([near.visible, band.visible, far.visible]).toEqual([true, false, false]);

    // Switching to level 2 needs distance >= 20 + hysteresis(2) = 22.
    camera.position.set(0, 0, 21.5);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(1);
    camera.position.set(0, 0, 22.5);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(2);
    expect([near.visible, band.visible, far.visible]).toEqual([false, false, true]);

    // Switching back to level 1 needs distance < 20 - hysteresis(2) = 18.
    camera.position.set(0, 0, 18.5);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(2);
    camera.position.set(0, 0, 17.5);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(1);
    expect([near.visible, band.visible, far.visible]).toEqual([false, true, false]);

    // Distance is measured from the LOD's world position, not the origin.
    lod.position.set(0, 0, 20);
    camera.position.set(0, 0, 26);
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(0);
  });

  it('respects autoUpdate, removeLevel and dispose', () => {
    const lod = new LOD();
    const a = new Mesh('box');
    a.name = 'a';
    const b = new Mesh('box');
    b.name = 'b';
    lod.addLevel(a, 10);
    lod.addLevel(b, 20);
    const camera = makeCamera([0, 0, 100]);

    lod.autoUpdate = false;
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(0);
    expect(a.visible).toBe(true);

    lod.autoUpdate = true;
    lod.update(camera);
    expect(lod.getCurrentLevel()).toBe(1);

    lod.removeLevel(b);
    expect(lod.levels).toHaveLength(1);
    expect(lod.children).toEqual([a]);
    expect(b.parent).toBeNull();
    expect(lod.getCurrentLevel()).toBe(0);
    expect(a.visible).toBe(true);

    // Removing an unknown object is a harmless no-op.
    lod.removeLevel(new Mesh('box'));
    expect(lod.levels).toHaveLength(1);

    lod.dispose();
    expect(lod.levels).toHaveLength(0);
    expect(lod.children).toHaveLength(0);
    expect(lod.getCurrentLevel()).toBe(-1);
    lod.dispose();
    expect(lod.levels).toHaveLength(0);
  });

  it('updates LOD visibility before syncing in WebGLRenderer.render', () => {
    const engine = new RecordingEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const lod = new LOD();
    const near = new Mesh('box', 0xff0000);
    near.name = 'lod-near';
    const far = new Mesh('box', 0x0000ff);
    far.name = 'lod-far';
    lod.addLevel(near, 6);
    lod.addLevel(far, 12);
    scene.add(lod);

    const camera = makeCamera([0, 0, 3]);
    renderer.render(scene, camera);
    expect(engine.objects.get('lod-near')?.visible).toBe(true);
    expect(engine.objects.get('lod-far')?.visible).toBe(false);

    camera.position.set(0, 0, 13);
    renderer.render(scene, camera);
    expect(lod.getCurrentLevel()).toBe(1);
    expect(engine.objects.get('lod-near')?.visible).toBe(false);
    expect(engine.objects.get('lod-far')?.visible).toBe(true);

    // A far-away camera drops through both thresholds into the far level.
    camera.position.set(0, 0, 50);
    renderer.render(scene, camera);
    expect(engine.objects.get('lod-near')?.visible).toBe(false);
    expect(engine.objects.get('lod-far')?.visible).toBe(true);
    expect(engine.frames).toBe(3);
  });
});

describe('compat CSS2D', () => {
  it('creates CSS2DObject with sensible defaults and disposes its element', () => {
    const fallback = new CSS2DObject();
    expect(fallback.type).toBe('CSS2DObject');
    expect(fallback.isCSS2DObject).toBe(true);
    expect(fallback.center.x).toBe(0.5);
    expect(fallback.center.y).toBe(0.5);
    expect(fallback.element.style.position).toBe('absolute');
    expect(fallback.element.style.userSelect).toBe('none');
    expect(fallback.element.getAttribute('draggable')).toBe('false');

    const element = document.createElement('div');
    element.textContent = 'label';
    document.body.appendChild(element);
    const label = new CSS2DObject(element);
    expect(label.element).toBe(element);
    label.dispose();
    expect(label.disposed).toBe(true);
    expect(element.parentNode).toBeNull();
    expect(element.style.display).toBe('none');
    label.dispose();
    expect(label.disposed).toBe(true);

    const withElement = new CSS2DObject(document.createElement('span'));
    expect(withElement.element.tagName).toBe('SPAN');
  });

  it('projects labels to screen space and applies center pivot and depth order', () => {
    const container = document.createElement('div');
    document.body.appendChild(container);
    const renderer = new CSS2DRenderer({ element: container });
    expect(renderer.domElement).toBe(container);
    expect(container.style.overflow).toBe('hidden');
    renderer.setSize(200, 200);
    expect(renderer.getSize()).toEqual({ width: 200, height: 200 });

    const scene = new Scene();
    const camera = makeCamera([0, 0, 5]);

    const centerLabel = new CSS2DObject(document.createElement('div'));
    centerLabel.position.set(0, 0, 0);
    const rightLabel = new CSS2DObject(document.createElement('div'));
    rightLabel.position.set(1, 0, 0);
    const topLabel = new CSS2DObject(document.createElement('div'));
    topLabel.position.set(0, 1, 0);
    topLabel.center.set(0, 1);
    const nearLabel = new CSS2DObject(document.createElement('div'));
    nearLabel.position.set(0, 0, 2);
    scene.add(centerLabel, rightLabel, topLabel, nearLabel);

    renderer.render(scene, camera);

    expect(centerLabel.element.parentNode).toBe(container);
    expect(centerLabel.element.style.display).toBe('');
    expect(centerLabel.element.style.transform).toBe(
      'translate(-50%,-50%) translate(100px,100px)',
    );
    expect(rightLabel.element.style.transform).toContain('px,100px)');
    const rightX = Number(/translate\(([-\d.]+)px,/.exec(rightLabel.element.style.transform)?.[1]);
    expect(rightX).toBeGreaterThan(100);
    const topY = Number(/translate\([^,]+,([-\d.]+)px\)/.exec(topLabel.element.style.transform)?.[1]);
    expect(topY).toBeLessThan(100);
    expect(topLabel.element.style.transform.startsWith('translate(0%,-100%)')).toBe(true);

    const centerZ = Number(centerLabel.element.style.zIndex);
    const nearZ = Number(nearLabel.element.style.zIndex);
    expect(nearZ).toBeGreaterThan(centerZ);
    expect(centerZ).toBeGreaterThan(0);
  });

  it('hides labels behind the camera, outside clip planes or under invisible nodes', () => {
    const container = document.createElement('div');
    document.body.appendChild(container);
    const renderer = new CSS2DRenderer({ element: container });
    renderer.setSize(200, 200);
    const scene = new Scene();
    const camera = makeCamera([0, 0, 5]);

    const behind = new CSS2DObject(document.createElement('div'));
    behind.position.set(0, 0, 10);
    const tooFar = new CSS2DObject(document.createElement('div'));
    tooFar.position.set(0, 0, -250);
    const tooClose = new CSS2DObject(document.createElement('div'));
    tooClose.position.set(0, 0, 4.99);
    const hiddenNode = new CSS2DObject(document.createElement('div'));
    const group = new Group();
    group.visible = false;
    const hiddenChild = new CSS2DObject(document.createElement('div'));
    group.add(hiddenChild);
    const removed = new CSS2DObject(document.createElement('div'));
    removed.position.set(0, 0, 0);

    scene.add(behind, tooFar, tooClose, hiddenNode, group, removed);
    hiddenNode.visible = false;
    renderer.render(scene, camera);

    expect(behind.element.style.display).toBe('none');
    expect(tooFar.element.style.display).toBe('none');
    expect(tooClose.element.style.display).toBe('none');
    expect(hiddenNode.element.style.display).toBe('none');
    expect(hiddenChild.element.style.display).toBe('none');
    expect(removed.element.style.display).toBe('');

    // Removing a label from the scene hides it on the next render.
    scene.remove(removed);
    renderer.render(scene, camera);
    expect(removed.element.style.display).toBe('none');

    // A label under a hidden LOD level follows LOD visibility.
    const lod = new LOD();
    const near = new Mesh('box', 0xff0000);
    near.name = 'lod-with-label';
    const nearLabel = new CSS2DObject(document.createElement('div'));
    near.add(nearLabel);
    const far = new Mesh('box', 0x0000ff);
    far.name = 'lod-with-label-far';
    const farLabel = new CSS2DObject(document.createElement('div'));
    far.add(farLabel);
    lod.addLevel(near, 4);
    lod.addLevel(far, 10);
    scene.add(lod);
    lod.update(camera);
    renderer.render(scene, camera);
    expect(nearLabel.element.style.display).toBe('');
    expect(farLabel.element.style.display).toBe('none');
    camera.position.set(0, 0, 20);
    lod.update(camera);
    renderer.render(scene, camera);
    expect(nearLabel.element.style.display).toBe('none');
    expect(farLabel.element.style.display).toBe('');
  });

  it('disposes tracked labels and containers', () => {
    const external = document.createElement('div');
    document.body.appendChild(external);
    const externalRenderer = new CSS2DRenderer({ element: external });
    const externalScene = new Scene();
    const externalLabel = new CSS2DObject(document.createElement('div'));
    externalScene.add(externalLabel);
    externalRenderer.setSize(100, 100);
    externalRenderer.render(externalScene, makeCamera([0, 0, 5]));
    expect(externalLabel.element.parentNode).toBe(external);
    externalRenderer.dispose();
    expect(externalRenderer.isDisposed).toBe(true);
    expect(externalLabel.element.parentNode).toBeNull();
    expect(externalLabel.element.style.display).toBe('none');
    expect(external.parentNode).toBe(document.body);
    // Rendering after dispose is a no-op and dispose is idempotent.
    externalRenderer.render(externalScene, makeCamera([0, 0, 5]));
    expect(externalLabel.element.style.display).toBe('none');
    externalRenderer.dispose();

    // An auto-created container is appended to the document... only if caller
    // attaches it; disposing removes it from whatever parent it has.
    const auto = new CSS2DRenderer();
    expect(auto.domElement.tagName).toBe('DIV');
    document.body.appendChild(auto.domElement);
    auto.dispose();
    expect(auto.domElement.parentNode).toBeNull();

    // The bridge does not create engine objects for DOM-only labels.
    const engine = new RecordingEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const mesh = new Mesh('box', 0xffffff);
    mesh.name = 'mesh-with-label';
    const label = new CSS2DObject(document.createElement('div'));
    mesh.add(label);
    scene.add(mesh);
    renderer.render(scene, makeCamera([0, 0, 5]));
    expect(engine.objects.has('mesh-with-label')).toBe(true);
    // Only the scene root proxy and the mesh exist; the CSS2DObject is DOM-only.
    expect(engine.objects.size).toBe(2);
  });
});
