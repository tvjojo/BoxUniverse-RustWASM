import { describe, expect, it } from 'vitest';
import {
  AmbientLight,
  Box3,
  BufferGeometry,
  Camera,
  CompatBridge,
  Euler,
  EventDispatcher,
  Group,
  Layers,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  Object3D,
  PerspectiveCamera,
  Quaternion,
  Raycaster,
  Scene,
  Texture,
  Vector3,
  WebGLRenderer,
} from '../src/compat';
import type { BoxEngine, RendererEngine } from '../src/compat';

type FakeObject = {
  meshType: string;
  position: [number, number, number];
  visible: boolean;
  layers: number;
  renderOrder: number;
};

class SceneEngine implements RendererEngine, BoxEngine {
  readonly objects = new Map<string, FakeObject>();
  readonly calls: string[] = [];
  readonly layersCalls: Array<[string, number]> = [];
  readonly orderCalls: Array<[string, number]> = [];
  readonly ambientCalls: Array<[number, number, number]> = [];
  activeLayers = 0xffffffff;
  activeLayersCalls: number[] = [];
  frames = 0;
  initialized = 0;
  disposed = false;

  create_mesh(name: string, meshType: string): number {
    this.objects.set(name, {
      meshType,
      position: [0, 0, 0],
      visible: true,
      layers: 1,
      renderOrder: 0,
    });
    this.calls.push(`create:${name}`);
    return this.objects.size;
  }
  create_light(name: string, kind: string): number {
    this.objects.set(name, {
      meshType: `light:${kind}`,
      position: [0, 0, 0],
      visible: true,
      layers: 1,
      renderOrder: 0,
    });
    return this.objects.size;
  }
  set_position(name: string, x: number, y: number, z: number): boolean {
    const object = this.objects.get(name);
    if (!object) return false;
    object.position = [x, y, z];
    this.calls.push(`position:${name}:${x},${y},${z}`);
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
    this.calls.push(`visible:${name}:${visible}`);
    return Boolean(object);
  }
  set_parent(): boolean {
    return true;
  }
  remove_object(name: string): boolean {
    this.calls.push(`remove:${name}`);
    return this.objects.delete(name);
  }
  has_object(name: string): boolean {
    return this.objects.has(name);
  }
  set_camera(): void {}
  set_camera_fov(): void {}
  set_layers(name: string, layers: number): boolean {
    this.layersCalls.push([name, layers]);
    const object = this.objects.get(name);
    if (!object) return false;
    object.layers = layers;
    return true;
  }
  set_active_layers(layers: number): void {
    this.activeLayers = layers;
    this.activeLayersCalls.push(layers);
  }
  active_layers(): number {
    return this.activeLayers;
  }
  set_render_order(name: string, order: number): boolean {
    this.orderCalls.push([name, order]);
    const object = this.objects.get(name);
    if (!object) return false;
    object.renderOrder = order;
    return true;
  }
  set_ambient_color(r: number, g: number, b: number): void {
    this.ambientCalls.push([r, g, b]);
  }
  set_light_intensity(): boolean {
    return true;
  }
  set_light_range(): boolean {
    return true;
  }
  set_light_cone_degrees(): boolean {
    return true;
  }
  set_light_direction(): boolean {
    return true;
  }
  set_light_ground(): boolean {
    return true;
  }
  initialize(): void {
    this.initialized += 1;
  }
  render(): void {
    this.frames += 1;
    this.calls.push('render');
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

class PickEngine extends SceneEngine {
  hits: Array<{ name: string; distance: number }> = [];
  private cursor = 0;
  private lastName: string | null = null;

  raycast_scene(
    _ox: number,
    _oy: number,
    _oz: number,
    _dx: number,
    _dy: number,
    _dz: number,
    minDistance: number,
    maxDistance: number,
  ): number[] | null {
    while (this.cursor < this.hits.length && this.hits[this.cursor].distance < minDistance) {
      this.cursor += 1;
    }
    const hit = this.hits[this.cursor];
    if (!hit || hit.distance > maxDistance) {
      this.lastName = null;
      return null;
    }
    this.cursor += 1;
    this.lastName = hit.name;
    return [hit.distance, 0, 0, hit.distance, 0, 0, 1, 3];
  }
  raycast_hit_name(): string | null {
    return this.lastName;
  }
  reset(): void {
    this.cursor = 0;
    this.lastName = null;
  }
}

function fakeCanvas(): HTMLCanvasElement {
  return { id: 'stage', width: 300, height: 150, style: {} } as unknown as HTMLCanvasElement;
}

describe('compat Layers and EventDispatcher', () => {
  it('implements the 32-bit Layers mask API', () => {
    const layers = new Layers();
    expect(layers.mask).toBe(1);
    expect(new Layers(2).mask).toBe(4);
    expect(layers.test(new Layers(0))).toBe(true);
    expect(layers.test(new Layers(1))).toBe(false);

    layers.enable(1);
    expect(layers.mask).toBe(3);
    expect(layers.test(new Layers(1))).toBe(true);
    layers.disable(0);
    expect(layers.mask).toBe(2);
    layers.toggle(2);
    expect(layers.mask).toBe(6);
    layers.toggle(2);
    expect(layers.mask).toBe(2);
    layers.set(4);
    expect(layers.mask).toBe(16);
    expect(layers.test(new Layers(4))).toBe(true);
    expect(layers.test(new Layers(2))).toBe(false);
    layers.enableAll();
    expect(layers.mask).toBe(0xffffffff);
    expect(layers.test(new Layers(31))).toBe(true);
    layers.disableAll();
    expect(layers.mask).toBe(0);
    expect(layers.test(new Layers(0))).toBe(false);

    expect(new Layers().enable(31).mask).toBe(0x80000001);
    const high = new Layers();
    high.set(31);
    expect(high.mask).toBe(0x80000000);
    expect(high.mask).toBeGreaterThan(0);
    expect(high.test(new Layers(31))).toBe(true);
  });

  it('dispatches events to listeners in order and supports removal/queries', () => {
    const dispatcher = new EventDispatcher();
    const log: string[] = [];
    let firstThis: unknown;
    const first = function (
      this: unknown,
      event: { type: string; target?: unknown; value?: unknown },
    ) {
      firstThis = this;
      log.push(`first:${String(event.value)}:${String((event.target as EventDispatcher) === dispatcher)}`);
    };
    const second = function (this: unknown, event: { type: string; target?: unknown }) {
      log.push(`second:${event.type}:${String(this === dispatcher)}`);
    };
    dispatcher.addEventListener('ping', first);
    dispatcher.addEventListener('ping', first);
    dispatcher.addEventListener('ping', second);
    expect(dispatcher.hasEventListener('ping')).toBe(true);
    expect(dispatcher.hasEventListener('ping', first)).toBe(true);
    expect(dispatcher.hasEventListener('ping', () => {})).toBe(false);

    const event = { type: 'ping', value: 7 };
    dispatcher.dispatchEvent(event);
    expect(event.target).toBe(dispatcher);
    expect(firstThis).toBe(dispatcher);
    expect(log).toEqual(['first:7:true', 'second:ping:true']);

    // A provided target is preserved; unknown events are no-ops.
    const explicit = { type: 'ping', target: 'custom', value: 1 };
    dispatcher.dispatchEvent(explicit);
    expect(explicit.target).toBe('custom');
    log.length = 0;
    dispatcher.dispatchEvent({ type: 'unknown' });
    expect(log).toEqual([]);

    dispatcher.removeEventListener('ping', first);
    dispatcher.removeEventListener('ping', () => {});
    expect(dispatcher.hasEventListener('ping', first)).toBe(false);
    log.length = 0;
    dispatcher.dispatchEvent({ type: 'ping', value: 2 });
    expect(log).toEqual(['second:ping:true']);
    dispatcher.removeEventListener('ping', second);
    expect(dispatcher.hasEventListener('ping')).toBe(false);
  });

  it('mixes EventDispatcher into Object3D, Material, Texture and BufferGeometry', () => {
    const scene = new Scene();
    const mesh = new Mesh('box', 0xffffff);
    const material = new MeshBasicMaterial();
    const texture = new Texture();
    const geometry = new BufferGeometry();
    for (const target of [scene, mesh, material, texture, geometry]) {
      expect(typeof target.addEventListener).toBe('function');
      expect(typeof target.removeEventListener).toBe('function');
      expect(typeof target.dispatchEvent).toBe('function');
    }
    let materialHits = 0;
    material.addEventListener('compile', (event) => {
      materialHits += 1;
      expect(event.target).toBe(material);
    });
    material.dispatchEvent({ type: 'compile' });
    expect(materialHits).toBe(1);

    let nodeHits = 0;
    mesh.addEventListener('custom', () => {
      nodeHits += 1;
    });
    mesh.dispatchEvent({ type: 'custom' });
    expect(nodeHits).toBe(1);
    expect(mesh.layers.mask).toBe(1);
    expect(mesh.renderOrder).toBe(0);
  });
});

describe('compat Object3D layers, renderOrder and bridge sync', () => {
  it('pushes layers, active layers and renderOrder once per change', () => {
    const engine = new SceneEngine();
    const bridge = new CompatBridge(engine);
    const scene = new Scene();
    const mesh = new Mesh('box', 0xff0000);
    mesh.name = 'mesh';
    mesh.layers.set(2);
    mesh.renderOrder = 4;
    scene.add(mesh);
    const camera = new PerspectiveCamera();
    camera.layers.set(1);
    camera.layers.enable(3);

    bridge.sync(scene, camera);
    expect(engine.objects.get('mesh')!.layers).toBe(4);
    expect(engine.objects.get('mesh')!.renderOrder).toBe(4);
    expect(engine.activeLayers).toBe(0b1010);
    expect(engine.layersCalls.filter(([name]) => name === 'mesh')).toEqual([['mesh', 4]]);
    expect(engine.orderCalls.filter(([name]) => name === 'mesh')).toEqual([['mesh', 4]]);
    expect(engine.activeLayersCalls).toEqual([0b1010]);

    // Static frames do not resend layers/order/active layers.
    const layerCalls = engine.layersCalls.length;
    const orderCalls = engine.orderCalls.length;
    bridge.sync(scene, camera);
    expect(engine.layersCalls.length).toBe(layerCalls);
    expect(engine.orderCalls.length).toBe(orderCalls);
    expect(engine.activeLayersCalls).toHaveLength(1);

    // Changes sync on the next frame.
    mesh.layers.set(0);
    mesh.renderOrder = 9;
    camera.layers.enable(2);
    bridge.sync(scene, camera);
    expect(engine.objects.get('mesh')!.layers).toBe(1);
    expect(engine.objects.get('mesh')!.renderOrder).toBe(9);
    expect(engine.activeLayers).toBe(0b1110);
    expect(engine.activeLayersCalls.at(-1)).toBe(0b1110);
  });

  it('filters ambient light accumulation by camera active layers', () => {
    const engine = new SceneEngine();
    const bridge = new CompatBridge(engine);
    const scene = new Scene();
    const ambient = new AmbientLight(0xffffff, 0.5);
    ambient.name = 'ambient';
    scene.add(ambient);
    const camera = new PerspectiveCamera();

    camera.layers.set(1);
    bridge.sync(scene, camera);
    expect(engine.ambientCalls.at(-1)).toEqual([0, 0, 0]);

    ambient.layers.set(1);
    bridge.sync(scene, camera);
    const last = engine.ambientCalls.at(-1)!;
    expect(last[0]).toBeCloseTo(0.5, 6);
    expect(last[1]).toBeCloseTo(0.5, 6);
    expect(last[2]).toBeCloseTo(0.5, 6);

    camera.layers.set(0);
    bridge.sync(scene, camera);
    expect(engine.ambientCalls.at(-1)).toEqual([0, 0, 0]);
  });

  it('filters Raycaster hits with Raycaster.layers and restores engine active layers', () => {
    const scene = new Scene();
    const camera = new PerspectiveCamera();
    camera.position.set(0, 0, 5);
    const meshA = new Mesh('box', 0xff0000);
    meshA.name = 'meshA';
    meshA.layers.set(0);
    const meshB = new Mesh('box', 0x00ff00);
    meshB.name = 'meshB';
    meshB.layers.set(1);
    scene.add(meshA, meshB);

    const engine = new PickEngine();
    engine.activeLayers = 1;
    engine.hits = [
      { name: 'meshA', distance: 1 },
      { name: 'meshB', distance: 2 },
    ];
    const raycaster = new Raycaster(engine);
    raycaster.setFromCamera({ x: 0, y: 0 }, camera);

    const defaultHits = raycaster.intersectObjects([scene]);
    expect(defaultHits.map((hit) => hit.object.name)).toEqual(['meshA']);
    expect(engine.activeLayers).toBe(1);
    expect(engine.activeLayersCalls).toEqual([0xffffffff, 1]);

    engine.hits = [
      { name: 'meshA', distance: 1 },
      { name: 'meshB', distance: 2 },
    ];
    engine.reset();
    raycaster.layers.set(1);
    const layerOneHits = raycaster.intersectObjects([scene]);
    expect(layerOneHits.map((hit) => hit.object.name)).toEqual(['meshB']);
    expect(layerOneHits[0].distance).toBe(2);
    expect(engine.activeLayers).toBe(1);

    engine.hits = [
      { name: 'meshA', distance: 1 },
      { name: 'meshB', distance: 2 },
    ];
    engine.reset();
    raycaster.layers.enable(0);
    const both = raycaster.intersectObjects([scene]);
    expect(both.map((hit) => hit.object.name)).toEqual(['meshA', 'meshB']);
    expect(engine.activeLayers).toBe(1);

    // Subtree filter still applies before the layer filter.
    engine.hits = [
      { name: 'meshA', distance: 1 },
      { name: 'meshB', distance: 2 },
    ];
    engine.reset();
    raycaster.layers.set(0);
    const onlyB = raycaster.intersectObject(meshB, false);
    expect(onlyB).toEqual([]);
    expect(engine.activeLayers).toBe(1);
  });
});

describe('compat Object3D transform helpers and traversal', () => {
  it('exposes world direction/scale and applies matrix/quaternion updates', () => {
    const node = new Object3D();
    expect(node.getWorldDirection().toArray()).toEqual([0, 0, 1]);
    const parent = new Group();
    parent.scale.set(2, 2, 2);
    node.scale.set(3, 1, 1);
    parent.add(node);
    expect(node.getWorldScale().toArray()).toEqual([6, 2, 2]);

    node.rotation.y = Math.PI / 2;
    const direction = node.getWorldDirection();
    expect(direction.x).toBeCloseTo(1, 6);
    expect(direction.y).toBeCloseTo(0, 6);
    expect(direction.z).toBeCloseTo(0, 6);
    const camera = new PerspectiveCamera();
    expect(camera.getWorldDirection().z).toBeCloseTo(-1, 6);

    const moved = new Object3D();
    moved.applyMatrix4(new Matrix4().makeTranslation(2, 3, 4));
    expect(moved.position.toArray()).toEqual([2, 3, 4]);
    moved.applyQuaternion(new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2));
    expect(moved.getWorldDirection().x).toBeCloseTo(1, 6);
  });

  it('rotates and translates on local/world axes', () => {
    const node = new Object3D();
    node.rotateY(Math.PI / 2);
    expect(node.rotation.y).toBeCloseTo(Math.PI / 2, 6);
    node.translateX(2);
    expect(node.position.x).toBeCloseTo(0, 6);
    expect(node.position.z).toBeCloseTo(-2, 6);

    const other = new Object3D();
    other.rotateOnAxis(new Vector3(1, 0, 0), Math.PI / 2);
    const otherDirection = other.getWorldDirection();
    expect(otherDirection.x).toBeCloseTo(0, 6);
    expect(otherDirection.y).toBeCloseTo(-1, 6);
    expect(otherDirection.z).toBeCloseTo(0, 6);

    const world = new Object3D();
    world.rotateX(Math.PI / 2);
    world.rotateOnWorldAxis(new Vector3(0, 1, 0), Math.PI / 2);
    const q = world.quaternion;
    expect(q.dot(q)).toBeCloseTo(1, 5);
    // World-Y rotation leaves the X-rotated +Z direction (along -Y) unchanged.
    expect(world.getWorldDirection().y).toBeCloseTo(-1, 5);

    const translated = new Object3D();
    translated.translateY(1.5).translateZ(2).translateOnAxis(new Vector3(1, 0, 0), 3);
    expect(translated.position.toArray()).toEqual([3, 1.5, 2]);
  });

  it('sets rotation from axis angle, Euler, quaternion and matrix', () => {
    const node = new Object3D();
    node.setRotationFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2);
    expect(node.rotation.y).toBeCloseTo(Math.PI / 2, 6);
    node.setRotationFromEuler(new Euler(0, 0, Math.PI / 2));
    expect(node.rotation.z).toBeCloseTo(Math.PI / 2, 6);
    const quaternion = new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2);
    node.setRotationFromQuaternion(quaternion);
    expect(node.quaternion.y).toBeCloseTo(Math.SQRT1_2, 6);
    expect(node.rotation.y).toBeCloseTo(Math.PI / 2, 6);
    expect(node.quaternion.equals(quaternion, 1e-6)).toBe(true);

    const matrix = new Matrix4().makeRotationFromQuaternion(quaternion);
    const fromMatrix = new Object3D();
    fromMatrix.setRotationFromMatrix(matrix);
    expect(fromMatrix.quaternion.equals(quaternion, 1e-6)).toBe(true);
    const fromArray = new Object3D();
    const e = matrix.elements;
    // Row-major 3×3 rotation extracted from the column-major Matrix4.
    fromArray.setRotationFromMatrix([
      e[0], e[4], e[8],
      e[1], e[5], e[9],
      e[2], e[6], e[10],
    ]);
    expect(fromArray.quaternion.equals(quaternion, 1e-6)).toBe(true);
  });

  it('attaches nodes while preserving world transforms and traverses helpers', () => {
    const scene = new Scene();
    const source = new Group();
    source.name = 'source';
    source.position.set(10, 0, 0);
    const target = new Group();
    target.name = 'target';
    target.position.set(1, 2, 3);
    target.rotation.y = Math.PI / 2;
    scene.add(source, target);

    const child = new Mesh('box', 0xffffff);
    child.name = 'child';
    child.position.set(2, 1, 0);
    source.add(child);
    scene.updateMatrixWorld(true);
    const worldBefore = child.getWorldPosition().toArray();
    expect(worldBefore).toEqual([12, 1, 0]);

    target.attach(child);
    expect(child.parent).toBe(target);
    expect(source.children).not.toContain(child);
    const worldAfter = child.getWorldPosition();
    expect(worldAfter.x).toBeCloseTo(worldBefore[0], 5);
    expect(worldAfter.y).toBeCloseTo(worldBefore[1], 5);
    expect(worldAfter.z).toBeCloseTo(worldBefore[2], 5);

    // Traversal helpers.
    const names: string[] = [];
    scene.traverseVisible((object) => names.push(object.name));
    expect(names).toContain('source');
    expect(names).toContain('target');
    expect(names).toContain('child');
    source.visible = false;
    const visibleNames: string[] = [];
    scene.traverseVisible((object) => visibleNames.push(object.name));
    expect(visibleNames).not.toContain('source');
    source.visible = true;

    const ancestors: string[] = [];
    child.traverseAncestors((object) => ancestors.push(object.name));
    expect(ancestors).toEqual(['target', 'Scene']);
    expect(scene.getObjectByProperty('name', 'child')).toBe(child);
    expect(scene.getObjectByName('missing')).toBeUndefined();

    const box = new Box3().setFromObject(child);
    expect(box.isEmpty()).toBe(false);

    expect(child.removeFromParent()).toBe(child);
    expect(child.parent).toBeNull();
    expect(target.children).toHaveLength(0);
    target.add(child);
    target.clear();
    expect(target.children).toHaveLength(0);
    expect(child.parent).toBeNull();
  });
});

describe('compat WebGLRenderer render hooks', () => {
  it('runs onBeforeRender before sync and onAfterRender after the draw', () => {
    const engine = new SceneEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const camera = new PerspectiveCamera();
    camera.position.set(0, 0, 5);
    const mesh = new Mesh('sphere', 0x00ff00);
    mesh.name = 'hooked';
    scene.add(mesh);

    const steps: string[] = [];
    let beforeArgs: unknown[] = [];
    let afterArgs: unknown[] = [];
    let afterCalls = 0;
    mesh.onBeforeRender = (r, s, c, geometry, material, group) => {
      steps.push('before');
      beforeArgs = [r, s, c, geometry, material, group];
      mesh.position.x = 4;
      mesh.position.y = 2;
    };
    mesh.onAfterRender = (r, s, c, geometry, material, group) => {
      steps.push('after');
      afterArgs = [r, s, c, geometry, material, group];
      afterCalls += 1;
    };

    renderer.render(scene, camera);
    expect(steps).toEqual(['before', 'after']);
    expect(engine.calls.indexOf('position:hooked:4,2,0')).toBeLessThan(engine.calls.indexOf('render'));
    expect(engine.calls.filter((call) => call === 'render')).toHaveLength(1);
    expect(beforeArgs[0]).toBe(renderer);
    expect(beforeArgs[1]).toBe(scene);
    expect(beforeArgs[2]).toBe(camera);
    expect(beforeArgs[3]).toBe('sphere');
    expect(beforeArgs[4]).toBe(mesh.material);
    expect(beforeArgs[5]).toBeNull();
    expect(afterArgs[0]).toBe(renderer);
    expect(afterArgs[1]).toBe(scene);
    expect(afterArgs[2]).toBe(camera);
    expect(afterArgs[3]).toBe('sphere');
    expect(afterArgs[4]).toBe(mesh.material);
    expect(afterArgs[5]).toBeNull();
    expect(afterCalls).toBe(1);
    expect(engine.objects.get('hooked')!.position).toEqual([4, 2, 0]);

    // Hooks are skipped for invisible or layer-excluded objects.
    mesh.visible = false;
    renderer.render(scene, camera);
    expect(afterCalls).toBe(1);
    mesh.visible = true;
    camera.layers.set(3);
    renderer.render(scene, camera);
    expect(afterCalls).toBe(1);
    camera.layers.set(0);
    renderer.render(scene, camera);
    expect(afterCalls).toBe(2);

    // Plain Object3D/Group hooks receive null geometry and material.
    const group = new Group();
    group.name = 'hookGroup';
    let groupGeometry: unknown = 'unset';
    let groupMaterial: unknown = 'unset';
    group.onBeforeRender = (_r, _s, _c, geometry, material) => {
      groupGeometry = geometry;
      groupMaterial = material;
    };
    scene.add(group);
    renderer.render(scene, camera);
    expect(groupGeometry).toBeNull();
    expect(groupMaterial).toBeNull();
  });

  it('exposes layers through a real bridge round-trip on the fake engine', () => {
    const engine = new SceneEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const camera = new PerspectiveCamera();
    camera.position.set(0, 0, 5);
    const red = new Mesh('box', 0xff0000);
    red.name = 'red';
    const blue = new Mesh('box', 0x0000ff);
    blue.name = 'blue';
    blue.layers.set(2);
    scene.add(red, blue);

    renderer.render(scene, camera);
    expect(engine.objects.get('red')!.layers).toBe(1);
    expect(engine.objects.get('blue')!.layers).toBe(4);
    expect(engine.activeLayers).toBe(1);

    camera.layers.set(2);
    renderer.render(scene, camera);
    expect(engine.activeLayers).toBe(4);
    expect(engine.activeLayersCalls).toEqual([1, 4]);
  });
});
