import { afterEach, describe, expect, it } from 'vitest';
import {
  ACESFilmicToneMapping,
  AmbientLight,
  BatchedMesh,
  Camera,
  ClampToEdgeWrapping,
  Clock,
  CompatBridge,
  DataTexture,
  DirectionalLight,
  DoubleSide,
  Euler,
  Group,
  HemisphereLight,
  InstancedMesh,
  LinearFilter,
  LinearMipmapLinearFilter,
  Matrix4,
  MathUtils,
  Mesh,
  MeshBasicMaterial,
  MeshPhongMaterial,
  MeshStandardMaterial,
  MirroredRepeatWrapping,
  NearestFilter,
  Object3D,
  OrthographicCamera,
  PerspectiveCamera,
  PointLight,
  Quaternion,
  Raycaster,
  RepeatWrapping,
  Scene,
  SpotLight,
  Texture,
  Vector2,
  Vector3,
  WebGLRenderer,
  filterModeName,
  flipRows,
  parseColor,
  setEngineFactory,
  setRaycastEngine,
  texturePixels,
  uploadPixels,
  wrapModeName,
} from '../src/compat';
import type { BoxEngine, Intersection, RaycasterEngine, RendererEngine } from '../src/compat';

/** In-memory stand-in for `BoxEngineWasm`, recording every call. */
class FakeEngine implements BoxEngine {
  readonly calls: Array<[string, ...unknown[]]> = [];
  readonly objects = new Map<
    string,
    {
      meshType: string;
      position: [number, number, number];
      rotation: [number, number, number];
      scale: [number, number, number];
      color: [number, number, number, number];
      visible: boolean;
      parent: string | null;
    }
  >();

  create_mesh(name: string, meshType: string): number {
    this.calls.push(['create_mesh', name, meshType]);
    this.objects.set(name, {
      meshType,
      position: [0, 0, 0],
      rotation: [0, 0, 0],
      scale: [1, 1, 1],
      color: [1, 1, 1, 1],
      visible: true,
      parent: null,
    });
    return this.objects.size;
  }

  set_position(name: string, x: number, y: number, z: number): boolean {
    this.calls.push(['set_position', name, x, y, z]);
    const object = this.objects.get(name);
    if (!object) return false;
    object.position = [x, y, z];
    return true;
  }

  set_rotation(name: string, x: number, y: number, z: number): boolean {
    this.calls.push(['set_rotation', name, x, y, z]);
    const object = this.objects.get(name);
    if (!object) return false;
    object.rotation = [x, y, z];
    return true;
  }

  set_scale(name: string, x: number, y: number, z: number): boolean {
    this.calls.push(['set_scale', name, x, y, z]);
    const object = this.objects.get(name);
    if (!object) return false;
    object.scale = [x, y, z];
    return true;
  }

  set_color(name: string, r: number, g: number, b: number, a: number): boolean {
    this.calls.push(['set_color', name, r, g, b, a]);
    const object = this.objects.get(name);
    if (!object) return false;
    object.color = [r, g, b, a];
    return true;
  }

  set_visible(name: string, visible: boolean): boolean {
    this.calls.push(['set_visible', name, visible]);
    const object = this.objects.get(name);
    if (!object) return false;
    object.visible = visible;
    return true;
  }

  set_parent(child: string, parent: string): boolean {
    this.calls.push(['set_parent', child, parent]);
    const object = this.objects.get(child);
    if (!object) return false;
    object.parent = parent || null;
    return true;
  }

  remove_object(name: string): boolean {
    this.calls.push(['remove_object', name]);
    const object = this.objects.get(name);
    if (!object) return false;
    for (const other of this.objects.values()) {
      if (other.parent === name) other.parent = object.parent;
    }
    this.objects.delete(name);
    this.instanceGroups.delete(name);
    this.batches.delete(name);
    this.castShadows.delete(name);
    return true;
  }

  has_object(name: string): boolean {
    return this.objects.has(name);
  }

  set_camera(
    x: number,
    y: number,
    z: number,
    tx: number,
    ty: number,
    tz: number,
  ): void {
    this.calls.push(['set_camera', x, y, z, tx, ty, tz]);
  }

  set_camera_fov(fovDegrees: number): void {
    this.calls.push(['set_camera_fov', fovDegrees]);
  }

  create_light(name: string, kind: string): number {
    this.calls.push(['create_light', name, kind]);
    this.objects.set(name, {
      meshType: `light:${kind}`,
      position: [0, 0, 0],
      rotation: [0, 0, 0],
      scale: [1, 1, 1],
      color: [1, 1, 1, 1],
      visible: true,
      parent: null,
    });
    return this.objects.size;
  }

  set_light_intensity(name: string, intensity: number): boolean {
    this.calls.push(['set_light_intensity', name, intensity]);
    return this.objects.has(name);
  }

  set_light_range(name: string, range: number): boolean {
    this.calls.push(['set_light_range', name, range]);
    return this.objects.has(name);
  }

  set_light_cone_degrees(name: string, inner: number, outer: number): boolean {
    this.calls.push(['set_light_cone_degrees', name, inner, outer]);
    return this.objects.has(name);
  }

  set_light_direction(name: string, x: number, y: number, z: number): boolean {
    this.calls.push(['set_light_direction', name, x, y, z]);
    return this.objects.has(name);
  }

  set_light_ground(name: string, r: number, g: number, b: number): boolean {
    this.calls.push(['set_light_ground', name, r, g, b]);
    return this.objects.has(name);
  }

  set_ambient_color(r: number, g: number, b: number): void {
    this.calls.push(['set_ambient_color', r, g, b]);
  }

  set_material(name: string, shade: string): boolean {
    this.calls.push(['set_material', name, shade]);
    return this.objects.has(name);
  }

  set_material_roughness(name: string, roughness: number): boolean {
    this.calls.push(['set_material_roughness', name, roughness]);
    return this.objects.has(name);
  }

  set_material_metallic(name: string, metallic: number): boolean {
    this.calls.push(['set_material_metallic', name, metallic]);
    return this.objects.has(name);
  }

  set_material_shininess(name: string, shininess: number): boolean {
    this.calls.push(['set_material_shininess', name, shininess]);
    return this.objects.has(name);
  }

  set_material_emissive(name: string, r: number, g: number, b: number): boolean {
    this.calls.push(['set_material_emissive', name, r, g, b]);
    return this.objects.has(name);
  }

  set_material_double_sided(name: string, enabled: boolean): boolean {
    this.calls.push(['set_material_double_sided', name, enabled]);
    return this.objects.has(name);
  }

  set_material_normal_scale(name: string, x: number, y: number): boolean {
    this.calls.push(['set_material_normal_scale', name, x, y]);
    return this.objects.has(name);
  }

  set_material_occlusion_strength(name: string, strength: number): boolean {
    this.calls.push(['set_material_occlusion_strength', name, strength]);
    return this.objects.has(name);
  }

  /** Uploaded compat textures, keyed by engine name. */
  readonly textures = new Map<
    string,
    {
      width: number;
      height: number;
      pixels: Uint8Array;
      wrapS: string;
      wrapT: string;
      filter: string;
    }
  >();
  /** Mesh name → bound engine texture name. */
  readonly boundTextures = new Map<string, string>();

  upload_texture(
    name: string,
    width: number,
    height: number,
    pixels: Uint8Array,
    wrapS: string,
    wrapT: string,
    filter: string,
  ): number {
    this.calls.push(['upload_texture', name, width, height, wrapS, wrapT, filter]);
    this.textures.set(name, {
      width,
      height,
      pixels: new Uint8Array(pixels),
      wrapS,
      wrapT,
      filter,
    });
    return this.textures.size;
  }

  remove_texture(name: string): boolean {
    this.calls.push(['remove_texture', name]);
    return this.textures.delete(name);
  }

  set_material_texture(name: string, texture: string): boolean {
    this.calls.push(['set_material_texture', name, texture]);
    if (!this.objects.has(name) || !this.textures.has(texture)) return false;
    this.boundTextures.set(name, texture);
    return true;
  }

  clear_material_texture(name: string): boolean {
    this.calls.push(['clear_material_texture', name]);
    return this.boundTextures.delete(name);
  }

  /** `mesh:map` -> engine texture name for secondary material maps. */
  readonly boundMaps = new Map<string, string>();
  /** `mesh:map` -> last transform pushed by the bridge. */
  readonly mapTransforms = new Map<string, [number, number, number, number, number]>();

  set_material_map(name: string, map: string, texture: string): boolean {
    this.calls.push(['set_material_map', name, map, texture]);
    if (!this.objects.has(name) || !this.textures.has(texture)) return false;
    this.boundMaps.set(`${name}:${map}`, texture);
    return true;
  }

  clear_material_map(name: string, map: string): boolean {
    this.calls.push(['clear_material_map', name, map]);
    return this.boundMaps.delete(`${name}:${map}`);
  }

  set_material_map_transform(
    name: string,
    map: string,
    scaleX: number,
    scaleY: number,
    offsetX: number,
    offsetY: number,
    rotation: number,
  ): boolean {
    this.calls.push([
      'set_material_map_transform',
      name,
      map,
      scaleX,
      scaleY,
      offsetX,
      offsetY,
      rotation,
    ]);
    if (!this.objects.has(name)) return false;
    this.mapTransforms.set(`${name}:${map}`, [
      scaleX,
      scaleY,
      offsetX,
      offsetY,
      rotation,
    ]);
    return true;
  }

  set_alpha_cutoff(name: string, cutoff: number): boolean {
    this.calls.push(['set_alpha_cutoff', name, cutoff]);
    return this.objects.has(name);
  }

  /** Per-object UV transform last pushed by the bridge. */
  readonly uvTransforms = new Map<string, [number, number, number, number]>();

  set_uv_transform(
    name: string,
    repeatX: number,
    repeatY: number,
    offsetX: number,
    offsetY: number,
  ): boolean {
    this.calls.push(['set_uv_transform', name, repeatX, repeatY, offsetX, offsetY]);
    if (!this.objects.has(name)) return false;
    this.uvTransforms.set(name, [repeatX, repeatY, offsetX, offsetY]);
    return true;
  }

  /** Per-object UV rotation last pushed by the bridge. */
  readonly uvRotations = new Map<string, [number, number, number]>();

  set_uv_rotation(name: string, rotation: number, centerX: number, centerY: number): boolean {
    this.calls.push(['set_uv_rotation', name, rotation, centerX, centerY]);
    if (!this.objects.has(name)) return false;
    this.uvRotations.set(name, [rotation, centerX, centerY]);
    return true;
  }

  /** P3-3: batches collected by the bridge. */
  readonly batches = new Map<
    string,
    {
      capacity: number;
      geometries: string[];
      instances: Array<{ geometry: number; matrix: Float32Array; visible: boolean }>;
    }
  >();

  create_batched_mesh(name: string, capacity: number): number {
    this.calls.push(['create_batched_mesh', name, capacity]);
    if (this.objects.has(name)) return 0;
    this.objects.set(name, {
      meshType: 'batch',
      position: [0, 0, 0],
      rotation: [0, 0, 0],
      scale: [1, 1, 1],
      color: [1, 1, 1, 1],
      visible: true,
      parent: null,
    });
    this.batches.set(name, { capacity, geometries: [], instances: [] });
    return this.batches.size;
  }

  batch_add_geometry(name: string, sourceMesh: string): number {
    this.calls.push(['batch_add_geometry', name, sourceMesh]);
    const batch = this.batches.get(name);
    if (!batch) return -1;
    const id = batch.geometries.length;
    batch.geometries.push(sourceMesh);
    return id;
  }

  batch_add_instance(name: string, geometryId: number, matrix: Float32Array): number {
    this.calls.push(['batch_add_instance', name, geometryId, Array.from(matrix)]);
    const batch = this.batches.get(name);
    if (!batch) return -1;
    if (geometryId < 0 || geometryId >= batch.geometries.length) return -1;
    if (batch.instances.length >= batch.capacity) return -1;
    const id = batch.instances.length;
    batch.instances.push({
      geometry: geometryId,
      matrix: new Float32Array(matrix),
      visible: true,
    });
    return id;
  }

  batch_set_instance_matrix(name: string, instance: number, matrix: Float32Array): boolean {
    this.calls.push(['batch_set_instance_matrix', name, instance, Array.from(matrix)]);
    const entry = this.batches.get(name)?.instances[instance];
    if (!entry) return false;
    entry.matrix = new Float32Array(matrix);
    return true;
  }

  batch_set_instance_visible(name: string, instance: number, visible: boolean): boolean {
    this.calls.push(['batch_set_instance_visible', name, instance, visible]);
    const entry = this.batches.get(name)?.instances[instance];
    if (!entry) return false;
    entry.visible = visible;
    return true;
  }

  batch_build(name: string): boolean {
    this.calls.push(['batch_build', name]);
    return this.batches.has(name);
  }

  /** P6: per-object castShadow flag pushed by the bridge. */
  readonly castShadows = new Map<string, boolean>();

  set_cast_shadows(name: string, enabled: boolean): boolean {
    this.calls.push(['set_cast_shadows', name, enabled]);
    if (!this.objects.has(name)) return false;
    this.castShadows.set(name, enabled);
    return true;
  }

  /** GPU-instanced groups collected by the bridge. */
  readonly instanceGroups = new Map<
    string,
    {
      capacity: number;
      count: number;
      matrices: number[];
      colors: number[];
      castShadow: boolean;
    }
  >();
  lastInstanceError = '';

  create_instanced(name: string, meshType: string, capacity: number): number {
    this.calls.push(['create_instanced', name, meshType, capacity]);
    this.lastInstanceError = '';
    if (this.objects.has(name)) {
      this.lastInstanceError = `instance group '${name}' already exists`;
      return 0;
    }
    const clamped = Math.min(500_000, Math.max(1, Math.floor(capacity)));
    const matrices = new Array<number>(clamped * 16).fill(0);
    for (let i = 0; i < clamped; i += 1) {
      matrices[i * 16] = 1;
      matrices[i * 16 + 5] = 1;
      matrices[i * 16 + 10] = 1;
      matrices[i * 16 + 15] = 1;
    }
    this.objects.set(name, {
      meshType,
      position: [0, 0, 0],
      rotation: [0, 0, 0],
      scale: [1, 1, 1],
      color: [1, 1, 1, 1],
      visible: true,
      parent: null,
    });
    this.instanceGroups.set(name, {
      capacity: clamped,
      count: 0,
      matrices,
      colors: new Array<number>(clamped * 4).fill(1),
      castShadow: false,
    });
    return this.instanceGroups.size;
  }

  set_instance_matrices(name: string, matrices: Float32Array): boolean {
    this.calls.push(['set_instance_matrices', name, Array.from(matrices)]);
    this.lastInstanceError = '';
    const group = this.instanceGroups.get(name);
    if (!group) {
      this.lastInstanceError = `no instance group named '${name}'`;
      return false;
    }
    if (matrices.length % 16 !== 0) {
      this.lastInstanceError = 'matrices length must be a multiple of 16';
      return false;
    }
    const count = matrices.length / 16;
    group.count = count;
    for (let i = 0; i < matrices.length; i += 1) group.matrices[i] = matrices[i];
    return true;
  }

  set_instance_colors(name: string, colors: Float32Array): boolean {
    this.calls.push(['set_instance_colors', name, Array.from(colors)]);
    this.lastInstanceError = '';
    const group = this.instanceGroups.get(name);
    if (!group) {
      this.lastInstanceError = `no instance group named '${name}'`;
      return false;
    }
    if (colors.length % 4 !== 0) {
      this.lastInstanceError = 'colors length must be a multiple of 4';
      return false;
    }
    const count = colors.length / 4;
    for (let i = 0; i < colors.length; i += 1) group.colors[i] = colors[i];
    if (group.count === 0) group.count = count;
    return true;
  }

  set_instance_count(name: string, count: number): boolean {
    this.calls.push(['set_instance_count', name, count]);
    this.lastInstanceError = '';
    const group = this.instanceGroups.get(name);
    if (!group) {
      this.lastInstanceError = `no instance group named '${name}'`;
      return false;
    }
    group.count = count;
    return true;
  }

  set_instance_transform(
    name: string,
    index: number,
    px: number,
    py: number,
    pz: number,
    rx: number,
    ry: number,
    rz: number,
    sx: number,
    sy: number,
    sz: number,
  ): boolean {
    this.calls.push(['set_instance_transform', name, index, px, py, pz, rx, ry, rz, sx, sy, sz]);
    this.lastInstanceError = '';
    const group = this.instanceGroups.get(name);
    if (!group) {
      this.lastInstanceError = `no instance group named '${name}'`;
      return false;
    }
    if (index >= group.count) {
      this.lastInstanceError = `instance index ${index} is out of range (count ${group.count})`;
      return false;
    }
    const matrix = new Matrix4().compose(
      new Vector3(px, py, pz),
      new Quaternion().setFromEuler(new Euler(rx, ry, rz)),
      new Vector3(sx, sy, sz),
    );
    for (let i = 0; i < 16; i += 1) group.matrices[index * 16 + i] = matrix.elements[i];
    return true;
  }

  set_instance_color(name: string, index: number, r: number, g: number, b: number): boolean {
    this.calls.push(['set_instance_color', name, index, r, g, b]);
    this.lastInstanceError = '';
    const group = this.instanceGroups.get(name);
    if (!group) return false;
    if (index >= group.count) {
      this.lastInstanceError = `instance index ${index} is out of range (count ${group.count})`;
      return false;
    }
    group.colors[index * 4] = r;
    group.colors[index * 4 + 1] = g;
    group.colors[index * 4 + 2] = b;
    return true;
  }

  set_instance_visible(name: string, index: number, visible: boolean): boolean {
    this.calls.push(['set_instance_visible', name, index, visible]);
    this.lastInstanceError = '';
    const group = this.instanceGroups.get(name);
    if (!group) return false;
    if (index >= group.count) {
      this.lastInstanceError = `instance index ${index} is out of range (count ${group.count})`;
      return false;
    }
    group.colors[index * 4 + 3] = visible ? 1 : 0;
    return true;
  }

  set_instance_cast_shadows(name: string, enabled: boolean): boolean {
    this.calls.push(['set_instance_cast_shadows', name, enabled]);
    const group = this.instanceGroups.get(name);
    if (!group) return false;
    group.castShadow = enabled;
    return true;
  }

  instance_error(): string {
    return this.lastInstanceError;
  }
}

function expectVec3(actual: Vector3, x: number, y: number, z: number, digits = 5): void {
  expect(actual.x).toBeCloseTo(x, digits);
  expect(actual.y).toBeCloseTo(y, digits);
  expect(actual.z).toBeCloseTo(z, digits);
}

describe('compat math', () => {
  it('exposes a mutable Vector2 for texture repeat/offset', () => {
    const v = new Vector2().set(2, 3);
    expect(v.toArray()).toEqual([2, 3]);
    expect(v.clone().equals(v)).toBe(true);
    expect(v.width).toBe(2);
    v.width = 5;
    v.height = 7;
    expect([v.x, v.y]).toEqual([5, 7]);
  });

  it('composes T * R * S like three.js', () => {
    const position = new Vector3(1, 2, 3);
    const quaternion = new Quaternion().setFromEuler(new Euler(0.3, -0.7, 1.1));
    const scale = new Vector3(2, 0.5, 3);

    const composed = new Matrix4().compose(position, quaternion, scale);
    const expected = new Matrix4()
      .makeTranslation(1, 2, 3)
      .multiply(new Matrix4().makeRotationFromQuaternion(quaternion))
      .multiply(new Matrix4().makeScale(2, 0.5, 3));

    for (let i = 0; i < 16; i += 1) {
      expect(composed.elements[i]).toBeCloseTo(expected.elements[i], 5);
    }
  });

  it('decomposes back to translation, rotation and scale', () => {
    const position = new Vector3(1, -2, 0.5);
    const quaternion = new Quaternion().setFromEuler(new Euler(0.4, 0.2, -1.2));
    const scale = new Vector3(2, 0.5, 3);
    const matrix = new Matrix4().compose(position, quaternion, scale);

    const outPosition = new Vector3();
    const outQuaternion = new Quaternion();
    const outScale = new Vector3();
    matrix.decompose(outPosition, outQuaternion, outScale);

    expectVec3(outPosition, 1, -2, 0.5);
    expectVec3(outScale, 2, 0.5, 3);
    expect(Math.abs(outQuaternion.dot(quaternion))).toBeCloseTo(1, 5);
  });

  it('inverts a composed matrix', () => {
    const matrix = new Matrix4().compose(
      new Vector3(3, -1, 2),
      new Quaternion().setFromEuler(new Euler(0.5, 1.1, -0.3)),
      new Vector3(1, 2, 0.5),
    );
    const product = matrix.clone().multiply(matrix.clone().invert());

    for (let i = 0; i < 16; i += 1) {
      expect(product.elements[i]).toBeCloseTo(i % 5 === 0 ? 1 : 0, 5);
    }
  });

  it('maps the perspective frustum onto the GL clip range', () => {
    const projection = new Matrix4().makePerspective(60, 1, 0.1, 100);
    const near = new Vector3(0, 0, -0.1).applyMatrix4(projection);
    const far = new Vector3(0, 0, -100).applyMatrix4(projection);

    expect(near.z).toBeCloseTo(-1, 5);
    expect(far.z).toBeCloseTo(1, 5);
  });

  it('maps the orthographic frustum onto the GL clip range', () => {
    const projection = new Matrix4().makeOrthographic(-2, 2, 1, -1, 0.1, 100);
    const near = new Vector3(0, 0, -0.1).applyMatrix4(projection);
    const far = new Vector3(0, 0, -100).applyMatrix4(projection);

    expect(near.z).toBeCloseTo(-1, 5);
    expect(far.z).toBeCloseTo(1, 5);
    expect(new Vector3(2, 0, 0).applyMatrix4(projection).x).toBeCloseTo(1, 5);
  });

  it('builds a view matrix that looks down -Z', () => {
    const view = new Matrix4().lookAt(
      new Vector3(0, 0, 5),
      new Vector3(0, 0, 0),
      new Vector3(0, 1, 0),
    );
    expectVec3(new Vector3(0, 0, 0).applyMatrix4(view), 0, 0, -5);
    expectVec3(view.applyToDirection(new Vector3(0, 0, -1)), 0, 0, -1);
  });

  it('round-trips euler angles through quaternions for all supported orders', () => {
    const orders = ['XYZ', 'YXZ', 'ZYX'] as const;
    for (const order of orders) {
      const euler = new Euler(0.4, -0.6, 1.1, order);
      const quaternion = new Quaternion().setFromEuler(euler);
      const back = new Euler().setFromQuaternion(quaternion, order);
      expect(back.x).toBeCloseTo(euler.x, 5);
      expect(back.y).toBeCloseTo(euler.y, 5);
      expect(back.z).toBeCloseTo(euler.z, 5);
    }
  });

  it('handles XYZ gimbal lock without producing NaNs', () => {
    const euler = new Euler(0.3, Math.PI / 2, 0.7);
    const quaternion = new Quaternion().setFromEuler(euler);
    const back = new Euler().setFromQuaternion(quaternion, 'XYZ');
    const rebuilt = new Quaternion().setFromEuler(back);
    expect(Math.abs(rebuilt.dot(quaternion))).toBeCloseTo(1, 5);
  });

  it('slerps halfway between identity and a 90° turn', () => {
    const identity = new Quaternion();
    const quarter = new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2);
    const halfway = identity.clone().slerp(quarter, 0.5);
    const expected = new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 4);

    expect(Math.abs(halfway.dot(expected))).toBeCloseTo(1, 5);
  });

  it('rotates vectors consistently through quaternion and matrix', () => {
    const quaternion = new Quaternion().setFromEuler(new Euler(0.2, 0.9, -0.4));
    const matrix = new Matrix4().makeRotationFromQuaternion(quaternion);

    const byQuaternion = new Vector3(1, 2, 3).applyQuaternion(quaternion);
    const byMatrix = matrix.applyToDirection(new Vector3(1, 2, 3));
    expectVec3(byQuaternion, byMatrix.x, byMatrix.y, byMatrix.z, 5);
  });

  it('ticks a deterministic Clock in seconds', () => {
    let now = 1000;
    const clock = new Clock(true, () => now);
    expect(clock.running).toBe(false);
    expect(clock.getDelta()).toBe(0); // autoStart starts on the first call
    expect(clock.running).toBe(true);
    now = 2500;
    expect(clock.getDelta()).toBeCloseTo(1.5, 6);
    expect(clock.elapsedTime).toBeCloseTo(1.5, 6);
    expect(clock.getElapsedTime()).toBeCloseTo(1.5, 6);

    clock.stop();
    expect(clock.running).toBe(false);
    expect(clock.autoStart).toBe(false);
    now = 4000;
    expect(clock.getDelta()).toBe(0);
    clock.start();
    now = 4250;
    expect(clock.getElapsedTime()).toBeCloseTo(0.25, 6);

    const manual = new Clock(false, () => now);
    expect(manual.getDelta()).toBe(0);
    expect(manual.running).toBe(false);
  });

  it('exposes three.js MathUtils helpers', () => {
    expect(MathUtils.clamp(5, 0, 3)).toBe(3);
    expect(MathUtils.clamp(-1, 0, 3)).toBe(0);
    expect(MathUtils.lerp(10, 20, 0.25)).toBe(12.5);
    expect(MathUtils.inverseLerp(10, 20, 15)).toBe(0.5);
    expect(MathUtils.inverseLerp(10, 10, 15)).toBe(0);
    expect(MathUtils.euclideanModulo(-1, 5)).toBe(4);
    expect(MathUtils.degToRad(180)).toBeCloseTo(Math.PI, 6);
    expect(MathUtils.radToDeg(Math.PI / 2)).toBeCloseTo(90, 6);
    expect(MathUtils.mapLinear(5, 0, 10, 0, 100)).toBe(50);
    expect(MathUtils.smoothstep(-1, 0, 1)).toBe(0);
    expect(MathUtils.smoothstep(0.5, 0, 1)).toBeCloseTo(0.5, 6);
    expect(MathUtils.smoothstep(2, 0, 1)).toBe(1);
    expect(MathUtils.smootherstep(0.5, 0, 1)).toBeCloseTo(0.5, 6);
    expect(MathUtils.pingpong(1.5, 1)).toBeCloseTo(0.5, 6);
    expect(MathUtils.damp(0, 10, 1, 100)).toBeCloseTo(10, 5);
    expect(MathUtils.isPowerOfTwo(8)).toBe(true);
    expect(MathUtils.isPowerOfTwo(0)).toBe(false);
    expect(MathUtils.isPowerOfTwo(6)).toBe(false);
    expect(MathUtils.ceilPowerOfTwo(5)).toBe(8);
    expect(MathUtils.floorPowerOfTwo(7)).toBe(4);
    expect(MathUtils.randInt(3, 3)).toBe(3);
    const spread = MathUtils.randFloatSpread(2);
    expect(spread).toBeGreaterThanOrEqual(-1);
    expect(spread).toBeLessThanOrEqual(1);
    expect(MathUtils.seededRandom(1)).toBe(MathUtils.seededRandom(1));
    expect(MathUtils.generateUUID()).toMatch(
      /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/,
    );
  });
});

describe('compat Object3D', () => {
  it('parents, traverses and looks up nodes by name', () => {
    const scene = new Scene();
    const group = new Group();
    const mesh = new Mesh('box');
    group.name = 'group';
    mesh.name = 'mesh';
    scene.add(group);
    group.add(mesh);

    const visited: string[] = [];
    scene.traverse((object) => visited.push(object.type));

    expect(visited).toEqual(['Scene', 'Group', 'Mesh']);
    expect(scene.getObjectByName('mesh')).toBe(mesh);
    expect(mesh.parent).toBe(group);
  });

  it('composes world transforms through the parent chain', () => {
    const group = new Group();
    const mesh = new Mesh('box');
    group.position.set(10, 0, 0);
    mesh.position.set(0, 5, 0);
    group.add(mesh);

    expectVec3(mesh.getWorldPosition(), 10, 5, 0);
    expectVec3(mesh.worldToLocal(new Vector3(10, 5, 0)), 0, 0, 0);
    expectVec3(mesh.localToWorld(new Vector3(0, 0, 0)), 10, 5, 0);
  });

  it('keeps euler and quaternion in sync on direct assignment', () => {
    const mesh = new Mesh('box');
    mesh.rotation.y = Math.PI / 2;

    const expected = new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2);
    expect(Math.abs(mesh.quaternion.dot(expected))).toBeCloseTo(1, 6);

    mesh.quaternion.setFromAxisAngle(new Vector3(1, 0, 0), Math.PI / 2);
    expect(mesh.rotation.x).toBeCloseTo(Math.PI / 2, 6);
    expect(mesh.rotation.y).toBeCloseTo(0, 6);
  });

  it('detaches removed children', () => {
    const scene = new Scene();
    const mesh = new Mesh('box');
    scene.add(mesh);
    scene.remove(mesh);
    expect(mesh.parent).toBeNull();
    expect(scene.children).toHaveLength(0);
  });

  it('points a camera at its target', () => {
    const camera = new PerspectiveCamera(60, 1, 0.1, 100);
    camera.position.set(0, 0, 5);
    camera.lookAt(new Vector3(0, 0, 0));

    expectVec3(camera.getWorldDirection(), 0, 0, -1);
    expect(camera).toBeInstanceOf(Camera);
  });
});

describe('compat bridge', () => {
  function makeScene(): { scene: Scene; mesh: Mesh; group: Group; engine: FakeEngine } {
    const scene = new Scene();
    const group = new Group();
    const mesh = new Mesh('box', [0.8, 0.2, 0.1]);
    group.name = 'group';
    mesh.name = 'mesh';
    group.add(mesh);
    scene.add(group);
    return { scene, mesh, group, engine: new FakeEngine() };
  }

  it('creates meshes and hidden group proxies on the first sync', () => {
    const { scene, mesh, engine } = makeScene();
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    expect(engine.objects.get('Scene')?.visible).toBe(false);
    expect(engine.objects.get('group')?.visible).toBe(false);
    expect(engine.objects.get('mesh')).toMatchObject({
      meshType: 'box',
      parent: 'group',
      visible: true,
      color: [0.8, 0.2, 0.1, 1],
    });
    expect(bridge.syncedNames().sort()).toEqual(['Scene', 'group', 'mesh']);
  });

  it('sends nothing on an unchanged frame', () => {
    const { scene, engine } = makeScene();
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);
    engine.calls.length = 0;

    bridge.sync(scene);
    expect(engine.calls).toEqual([]);
  });

  it('pushes Mesh.castShadow and ignores lights and proxies', () => {
    const { scene, mesh, group, engine } = makeScene();
    const light = new DirectionalLight(0xffffff, 1);
    light.name = 'sun';
    light.castShadow = true;
    scene.add(light);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    expect(engine.castShadows.get('mesh')).toBe(false);
    expect(engine.castShadows.has('sun')).toBe(false);
    expect(engine.castShadows.has('group')).toBe(false);
    expect(engine.calls.filter(([call]) => call === 'set_cast_shadows')).toEqual([
      ['set_cast_shadows', 'mesh', false],
    ]);

    engine.calls.length = 0;
    mesh.castShadow = true;
    bridge.sync(scene);
    expect(engine.calls).toEqual([['set_cast_shadows', 'mesh', true]]);
    expect(engine.castShadows.get('mesh')).toBe(true);

    engine.calls.length = 0;
    mesh.castShadow = true;
    bridge.sync(scene);
    expect(engine.calls).toEqual([]);

    // receiveShadow is a three.js field only (no engine API yet).
    mesh.receiveShadow = true;
    bridge.sync(scene);
    expect(engine.calls).toEqual([]);
    expect(group.castShadow).toBeUndefined();
    expect(light.castShadow).toBe(true);
  });

  it('pushes direct position and rotation mutations', () => {
    const { scene, mesh, engine } = makeScene();
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);
    engine.calls.length = 0;

    mesh.position.x = 4;
    bridge.sync(scene);
    expect(engine.calls).toEqual([['set_position', 'mesh', 4, 0, 0]]);

    engine.calls.length = 0;
    mesh.rotation.y = Math.PI / 2;
    bridge.sync(scene);
    expect(engine.calls).toHaveLength(1);
    const call = engine.calls[0];
    expect(call[0]).toBe('set_rotation');
    expect(call[1]).toBe('mesh');
    expect(call[2]).toBeCloseTo(0, 5);
    expect(call[3]).toBeCloseTo(Math.PI / 2, 5);
    expect(call[4]).toBeCloseTo(0, 5);
  });

  it('inherits visibility from ancestors', () => {
    const { scene, group, engine } = makeScene();
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    engine.calls.length = 0;
    group.visible = false;
    bridge.sync(scene);
    expect(engine.calls).toEqual([['set_visible', 'mesh', false]]);

    engine.calls.length = 0;
    group.visible = true;
    bridge.sync(scene);
    expect(engine.calls).toEqual([['set_visible', 'mesh', true]]);
  });

  it('reparents and removes nodes', () => {
    const { scene, mesh, group, engine } = makeScene();
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    const other = new Group();
    other.name = 'other';
    scene.add(other);
    bridge.sync(scene);

    engine.calls.length = 0;
    other.add(mesh);
    bridge.sync(scene);
    expect(engine.calls).toContainEqual(['set_parent', 'mesh', 'other']);

    engine.calls.length = 0;
    scene.remove(other);
    bridge.sync(scene);
    expect(engine.objects.has('other')).toBe(false);
    expect(engine.objects.has('mesh')).toBe(false);
    expect(engine.calls).toContainEqual(['remove_object', 'mesh']);
  });

  it('handles renames by creating the new name and dropping the old one', () => {
    const { scene, mesh, engine } = makeScene();
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    mesh.name = 'renamed';
    engine.calls.length = 0;
    bridge.sync(scene);

    expect(engine.objects.has('renamed')).toBe(true);
    expect(engine.objects.has('mesh')).toBe(false);
    expect(engine.calls).toContainEqual(['remove_object', 'mesh']);
  });

  it('drives the engine camera from a perspective camera', () => {
    const { scene, engine } = makeScene();
    const camera = new PerspectiveCamera(55, 1, 0.1, 100);
    camera.position.set(0, 2, 5);
    camera.lookAt(new Vector3(0, 0, 0));

    const bridge = new CompatBridge(engine);
    bridge.sync(scene, camera);

    const call = engine.calls.find((entry) => entry[0] === 'set_camera');
    expect(call).toBeDefined();
    const [, x, y, z, tx, ty, tz] = call as [string, number, number, number, number, number, number];
    expect(x).toBeCloseTo(0, 5);
    expect(y).toBeCloseTo(2, 5);
    expect(z).toBeCloseTo(5, 5);

    const direction = new Vector3(tx - x, ty - y, tz - z).normalize();
    expectVec3(direction, 0, -2 / Math.sqrt(29), -5 / Math.sqrt(29), 5);
    expect(engine.calls).toContainEqual(['set_camera_fov', 55]);
  });

  it('works with orthographic cameras without touching fov', () => {
    const { scene, engine } = makeScene();
    const camera = new OrthographicCamera(-4, 4, 3, -3, 0.1, 100);
    camera.position.set(0, 0, 8);
    camera.lookAt(new Vector3(0, 0, 0));

    const bridge = new CompatBridge(engine);
    bridge.sync(scene, camera);

    expect(engine.calls.some((entry) => entry[0] === 'set_camera')).toBe(true);
    expect(engine.calls.some((entry) => entry[0] === 'set_camera_fov')).toBe(false);
  });
});

describe('compat materials and lights', () => {
  it('creates a directional light and points it at its target', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const sun = new DirectionalLight(0xffffff, 2);
    sun.name = 'sun';
    sun.position.set(0, 5, 0);
    sun.target.position.set(0, 0, 0);
    scene.add(sun);

    new CompatBridge(engine).sync(scene);

    expect(engine.objects.get('sun')?.meshType).toBe('light:directional');
    expect(engine.calls).toContainEqual(['create_light', 'sun', 'directional']);
    expect(engine.calls).toContainEqual(['set_light_intensity', 'sun', 2]);
    expect(engine.calls).toContainEqual(['set_light_direction', 'sun', 0, -1, 0]);
  });

  it('maps range and cone parameters for point and spot lights', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const point = new PointLight(0xff0000, 1, 12);
    point.name = 'point';
    const spot = new SpotLight(0x00ff00, 3, 8, Math.PI / 3, 0.5);
    spot.name = 'spot';
    spot.position.set(0, 4, 0);
    spot.target.position.set(0, 0, 0);
    scene.add(point, spot);

    new CompatBridge(engine).sync(scene);

    expect(engine.calls).toContainEqual(['set_light_range', 'point', 12]);
    expect(engine.calls).toContainEqual(['set_light_range', 'spot', 8]);
    const cone = engine.calls.find((entry) => entry[0] === 'set_light_cone_degrees');
    expect(cone?.[1]).toBe('spot');
    expect(cone?.[2] as number).toBeCloseTo(30, 4);
    expect(cone?.[3] as number).toBeCloseTo(60, 4);
  });

  it('sends hemisphere ground colour and sums ambient lights', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const hemi = new HemisphereLight(0xffffff, 0x223311, 0.6);
    hemi.name = 'hemi';
    const red = new AmbientLight(0xff0000, 2);
    const blue = new AmbientLight(0x0000ff, 0.5);
    scene.add(hemi, red, blue);

    new CompatBridge(engine).sync(scene);

    expect(engine.calls).toContainEqual(['create_light', 'hemi', 'hemisphere']);
    const ground = engine.calls.find((entry) => entry[0] === 'set_light_ground');
    const [gr, gg, gb] = parseColor(0x223311);
    expect(ground?.[2]).toBeCloseTo(gr, 6);
    expect(ground?.[3]).toBeCloseTo(gg, 6);
    expect(ground?.[4]).toBeCloseTo(gb, 6);

    const ambient = engine.calls.find((entry) => entry[0] === 'set_ambient_color');
    expect(ambient?.[1]).toBeCloseTo(2, 5);
    expect(ambient?.[2]).toBeCloseTo(0, 5);
    expect(ambient?.[3]).toBeCloseTo(0.5, 5);
  });

  it('pushes standard and phong material parameters', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const standard = new Mesh(
      'sphere',
      new MeshStandardMaterial({ color: 0x336699, roughness: 0.2, metalness: 0.8 }),
    );
    standard.name = 'ball';
    const phong = new Mesh('box', new MeshPhongMaterial({ shininess: 80 }));
    phong.name = 'box';
    scene.add(standard, phong);

    new CompatBridge(engine).sync(scene);

    expect(engine.calls).toContainEqual(['set_material', 'ball', 'standard']);
    expect(engine.calls).toContainEqual(['set_material_roughness', 'ball', 0.2]);
    expect(engine.calls).toContainEqual(['set_material_metallic', 'ball', 0.8]);
    expect(engine.calls).toContainEqual(['set_material', 'box', 'phong']);
    expect(engine.calls).toContainEqual(['set_material_shininess', 'box', 80]);
  });

  it('defaults meshes to the unlit basic material', () => {
    expect(new Mesh('box').material.shade).toBe('basic');
  });
});

describe('compat textures', () => {
  function checkerTexture(): DataTexture {
    // 2×2 RGBA8: red / green on the top row, blue / white below.
    return new DataTexture(
      new Uint8Array([
        255, 0, 0, 255,
        0, 255, 0, 255,
        0, 0, 255, 255,
        255, 255, 255, 255,
      ]),
      2,
      2,
    );
  }

  it('reads RGBA8 pixels and flips rows on demand', () => {
    const texture = checkerTexture();
    expect(texture.flipY).toBe(false);
    expect(texture.version).toBe(0);

    const pixels = texturePixels(texture);
    expect(pixels?.width).toBe(2);
    expect(pixels?.height).toBe(2);
    expect(Array.from(pixels!.data.slice(0, 4))).toEqual([255, 0, 0, 255]);

    const flipped = flipRows(pixels!);
    // The bottom row (blue / white) becomes the first row.
    expect(Array.from(flipped.data.slice(0, 4))).toEqual([0, 0, 255, 255]);
    expect(Array.from(flipped.data.slice(8, 12))).toEqual([255, 0, 0, 255]);

    texture.flipY = true;
    expect(Array.from(uploadPixels(texture)!.data.slice(0, 4))).toEqual([0, 0, 255, 255]);

    texture.needsUpdate = true;
    expect(texture.version).toBe(1);
    texture.needsUpdate = false;
    expect(texture.version).toBe(1);
  });

  it('maps three.js wrap and filter constants onto engine names', () => {
    expect(wrapModeName(RepeatWrapping)).toBe('repeat');
    expect(wrapModeName(MirroredRepeatWrapping)).toBe('mirror');
    expect(wrapModeName(ClampToEdgeWrapping)).toBe('clamp');
    expect(filterModeName(NearestFilter)).toBe('nearest');
    expect(filterModeName(LinearFilter)).toBe('linear');
    expect(filterModeName(LinearMipmapLinearFilter)).toBe('mipmap');
  });

  it('uploads a shared texture once and binds it to every mesh', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const texture = checkerTexture();
    const a = new Mesh('box', new MeshBasicMaterial({ map: texture }));
    const b = new Mesh('box', new MeshBasicMaterial({ map: texture }));
    a.name = 'a';
    b.name = 'b';
    scene.add(a, b);

    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    const name = `compat_tex_${texture.id}`;
    expect(engine.textures.size).toBe(1);
    expect(engine.textures.get(name)).toMatchObject({
      width: 2,
      height: 2,
      wrapS: 'clamp',
      wrapT: 'clamp',
      filter: 'mipmap',
    });
    expect(engine.boundTextures.get('a')).toBe(name);
    expect(engine.boundTextures.get('b')).toBe(name);
    expect(bridge.textureCount()).toBe(1);

    // An unchanged frame neither re-uploads nor re-binds.
    const uploads = engine.calls.filter((call) => call[0] === 'upload_texture').length;
    const binds = engine.calls.filter((call) => call[0] === 'set_material_texture').length;
    bridge.sync(scene);
    expect(engine.calls.filter((call) => call[0] === 'upload_texture')).toHaveLength(uploads);
    expect(engine.calls.filter((call) => call[0] === 'set_material_texture')).toHaveLength(binds);
  });

  it('re-uploads on needsUpdate without re-binding the slot', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const texture = checkerTexture();
    const mesh = new Mesh('sphere', new MeshStandardMaterial({ map: texture }));
    mesh.name = 'ball';
    scene.add(mesh);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);
    const name = `compat_tex_${texture.id}`;

    texture.wrapS = RepeatWrapping;
    texture.wrapT = MirroredRepeatWrapping;
    texture.minFilter = NearestFilter;
    texture.needsUpdate = true;
    bridge.sync(scene);

    expect(engine.textures.get(name)).toMatchObject({
      wrapS: 'repeat',
      wrapT: 'mirror',
      filter: 'nearest',
    });
    expect(engine.calls.filter((call) => call[0] === 'upload_texture')).toHaveLength(2);
    expect(engine.calls.filter((call) => call[0] === 'set_material_texture')).toHaveLength(1);
  });

  it('pushes repeat/offset per mesh and re-pushes only on change', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const texture = checkerTexture();
    texture.repeat.set(2, 3);
    texture.offset.set(0.25, 0.5);
    const a = new Mesh('box', new MeshBasicMaterial({ map: texture }));
    const b = new Mesh('sphere', new MeshBasicMaterial({ map: texture }));
    a.name = 'a';
    b.name = 'b';
    scene.add(a, b);

    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    // A shared texture drives the same values on every mesh that binds it.
    expect(engine.uvTransforms.get('a')).toEqual([2, 3, 0.25, 0.5]);
    expect(engine.uvTransforms.get('b')).toEqual([2, 3, 0.25, 0.5]);
    const pushes = engine.calls.filter((call) => call[0] === 'set_uv_transform').length;
    expect(pushes).toBe(2);

    // An unchanged frame sends nothing.
    bridge.sync(scene);
    expect(engine.calls.filter((call) => call[0] === 'set_uv_transform')).toHaveLength(pushes);

    // Mutating the texture inside its Vector2 re-pushes to every user.
    texture.repeat.set(4, 1);
    texture.offset.set(0, 0);
    bridge.sync(scene);
    expect(engine.uvTransforms.get('a')).toEqual([4, 1, 0, 0]);
    expect(engine.uvTransforms.get('b')).toEqual([4, 1, 0, 0]);
    expect(engine.calls.filter((call) => call[0] === 'set_uv_transform')).toHaveLength(pushes + 2);

    // A new map on one mesh pushes its own transform on the same sync.
    const other = checkerTexture();
    other.repeat.set(3, 3);
    a.material.map = other;
    bridge.sync(scene);
    expect(engine.uvTransforms.get('a')).toEqual([3, 3, 0, 0]);

    // Removing the map clears the slot and stops further UV pushes.
    const beforeRemoval = engine.calls.filter((call) => call[0] === 'set_uv_transform').length;
    a.material.map = null;
    bridge.sync(scene);
    expect(engine.boundTextures.has('a')).toBe(false);
    expect(engine.calls.filter((call) => call[0] === 'set_uv_transform')).toHaveLength(
      beforeRemoval,
    );
  });

  it('pushes UV rotation/center per mesh and re-pushes only on change', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const texture = checkerTexture();
    texture.rotation = Math.PI / 2;
    texture.center.set(0.5, 0.5);
    const mesh = new Mesh('box', new MeshBasicMaterial({ map: texture }));
    mesh.name = 'a';
    scene.add(mesh);

    const bridge = new CompatBridge(engine);
    bridge.sync(scene);
    expect(engine.uvRotations.get('a')).toEqual([Math.PI / 2, 0.5, 0.5]);
    const pushes = engine.calls.filter((call) => call[0] === 'set_uv_rotation').length;
    expect(pushes).toBe(1);

    // Unchanged frames send nothing.
    bridge.sync(scene);
    expect(engine.calls.filter((call) => call[0] === 'set_uv_rotation')).toHaveLength(pushes);

    // Changing the pivot or angle re-pushes on the same sync.
    texture.rotation = 0.25;
    texture.center.set(0, 1);
    bridge.sync(scene);
    expect(engine.uvRotations.get('a')).toEqual([0.25, 0, 1]);
    expect(engine.calls.filter((call) => call[0] === 'set_uv_rotation')).toHaveLength(pushes + 1);

    // Switching maps resets the cache so the new texture's rotation lands.
    const other = checkerTexture();
    other.rotation = 1;
    mesh.material.map = other;
    bridge.sync(scene);
    expect(engine.uvRotations.get('a')).toEqual([1, 0, 0]);
  });

  it('clears the material slot when the map is removed or disposed', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const texture = checkerTexture();
    const mesh = new Mesh('box', new MeshBasicMaterial({ map: texture }));
    mesh.name = 'box';
    scene.add(mesh);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);
    const name = `compat_tex_${texture.id}`;
    expect(engine.textures.has(name)).toBe(true);

    mesh.material.map = null;
    bridge.sync(scene);
    expect(engine.boundTextures.has('box')).toBe(false);
    expect(engine.textures.size).toBe(0);
    expect(bridge.textureCount()).toBe(0);
    expect(engine.calls).toContainEqual(['remove_texture', name]);
  });

  it('does not upload malformed pixels and keeps the flat colour', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const broken = new Texture({ width: 2, height: 2, data: [1, 2, 3] });
    const mesh = new Mesh('box', new MeshBasicMaterial({ map: broken }));
    mesh.name = 'box';
    scene.add(mesh);

    expect(() => new CompatBridge(engine).sync(scene)).not.toThrow();
    expect(engine.textures.size).toBe(0);
    expect(engine.boundTextures.has('box')).toBe(false);
  });

  it('binds secondary PBR maps with transforms, emissive and double-sided', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const map = checkerTexture();
    const normal = checkerTexture();
    const roughness = checkerTexture();
    const metalness = checkerTexture();
    const ao = checkerTexture();
    const emissive = checkerTexture();
    const alpha = checkerTexture();
    normal.repeat.set(2, 2);
    normal.offset.set(0.1, 0.2);
    normal.rotation = Math.PI / 2;
    normal.center.set(0.5, 0.5);

    const material = new MeshStandardMaterial({
      map,
      normalMap: normal,
      roughnessMap: roughness,
      metalnessMap: metalness,
      aoMap: ao,
      emissiveMap: emissive,
      alphaMap: alpha,
      normalScale: new Vector2(0.5, 0.25),
      aoMapIntensity: 0.4,
      emissive: 0xff8000,
      emissiveIntensity: 0.5,
      side: DoubleSide,
      alphaTest: 0.3,
    });
    const mesh = new Mesh('sphere', material);
    mesh.name = 'ball';
    scene.add(mesh);

    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    // Seven distinct textures upload once each and bind to their own slots.
    expect(engine.textures.size).toBe(7);
    expect(bridge.textureCount()).toBe(7);
    expect(engine.boundTextures.get('ball')).toBe(`compat_tex_${map.id}`);
    const expected: Array<[string, Texture]> = [
      ['normal', normal],
      ['roughness', roughness],
      ['metalness', metalness],
      ['occlusion', ao],
      ['emissive', emissive],
      ['alpha', alpha],
    ];
    for (const [kind, texture] of expected) {
      expect(engine.boundMaps.get(`ball:${kind}`), kind).toBe(
        `compat_tex_${texture.id}`,
      );
    }
    // Rotating around center is baked into the affine offset.
    const transform = engine.mapTransforms.get('ball:normal')!;
    expect(transform[0]).toBe(2);
    expect(transform[1]).toBe(2);
    expect(transform[2]).toBeCloseTo(-0.4, 6);
    expect(transform[3]).toBeCloseTo(1.7, 6);
    expect(transform[4]).toBeCloseTo(Math.PI / 2, 6);

    expect(engine.calls).toContainEqual(['set_material_normal_scale', 'ball', 0.5, 0.25]);
    expect(engine.calls).toContainEqual(['set_material_occlusion_strength', 'ball', 0.4]);
    expect(engine.calls).toContainEqual(['set_material_double_sided', 'ball', true]);
    expect(engine.calls).toContainEqual([
      'set_material_emissive',
      'ball',
      Math.max(0, material.emissive.r * 0.5) || 0,
      Math.max(0, material.emissive.g * 0.5) || 0,
      0,
    ]);
    expect(engine.calls).toContainEqual(['set_alpha_cutoff', 'ball', 0.3]);

    // A static frame sends no new bind/transform calls.
    const binds = engine.calls.filter((call) => call[0] === 'set_material_map').length;
    const transforms = engine.calls.filter(
      (call) => call[0] === 'set_material_map_transform',
    ).length;
    bridge.sync(scene);
    expect(engine.calls.filter((call) => call[0] === 'set_material_map')).toHaveLength(binds);
    expect(
      engine.calls.filter((call) => call[0] === 'set_material_map_transform'),
    ).toHaveLength(transforms);

    // Removing maps clears their slots and frees unreferenced uploads.
    material.normalMap = null;
    material.aoMap = null;
    bridge.sync(scene);
    expect(engine.boundMaps.has('ball:normal')).toBe(false);
    expect(engine.boundMaps.has('ball:occlusion')).toBe(false);
    expect(engine.calls).toContainEqual(['clear_material_map', 'ball', 'normal']);
    expect(engine.calls).toContainEqual(['clear_material_map', 'ball', 'occlusion']);
    expect(engine.textures.size).toBe(5);

    // Live transform edits re-push only that map's uniform.
    normal.repeat.set(1, 1);
    normal.offset.set(0, 0);
    normal.rotation = 0;
    normal.center.set(0, 0);
    const before = engine.calls.filter(
      (call) => call[0] === 'set_material_map_transform',
    ).length;
    material.normalMap = normal;
    bridge.sync(scene);
    expect(
      engine.calls.filter((call) => call[0] === 'set_material_map_transform'),
    ).toHaveLength(before + 1);
    expect(engine.mapTransforms.get('ball:normal')).toEqual([1, 1, 0, 0, 0]);
  });

  it('pushes opacity and alphaTest to the Rust material', () => {
    const engine = new FakeEngine();
    const scene = new Scene();
    const mesh = new Mesh(
      'box',
      new MeshBasicMaterial({ color: 0xff0000, opacity: 0.4, alphaTest: 0.35 }),
    );
    mesh.name = 'box';
    scene.add(mesh);

    new CompatBridge(engine).sync(scene);

    const color = engine.calls.find((call) => call[0] === 'set_color' && call[1] === 'box');
    expect(color?.[5]).toBeCloseTo(0.4, 6);
    expect(engine.objects.get('box')?.color[3]).toBeCloseTo(0.4, 6);
    expect(engine.calls).toContainEqual(['set_alpha_cutoff', 'box', 0.35]);
  });
});

describe('compat Object3D defaults', () => {
  it('uses stable engine names for unnamed objects', () => {
    const object = new Object3D();
    expect(object.name).toBe('');
    expect(object.id).toBeGreaterThan(0);
  });
});

/** `FakeEngine` plus the lifecycle surface `WebGLRenderer` drives. */
class FakeRendererEngine extends FakeEngine implements RendererEngine {
  initialized = 0;
  demo = '';
  disposed = false;
  frames: number[] = [];
  sizes: Array<[number, number]> = [];
  clear: Array<[number, number, number, number]> = [];
  tone = 'none';
  colorSpace = 'srgb';
  exposure = 1;
  shadows = false;
  stats: [number, number] = [3, 1];

  initialize(): void {
    this.initialized += 1;
  }

  render(timestamp: number): void {
    this.frames.push(timestamp);
  }

  resize(width: number, height: number): void {
    this.sizes.push([width, height]);
  }

  set_demo(demo: string): void {
    this.demo = demo;
  }

  dispose(): void {
    this.disposed = true;
  }

  set_clear_color(r: number, g: number, b: number, a: number): void {
    this.clear.push([r, g, b, a]);
  }

  set_tone_mapping(name: string): boolean {
    this.tone = name;
    return true;
  }

  set_output_color_space(name: string): boolean {
    this.colorSpace = name;
    return true;
  }

  set_exposure(value: number): void {
    this.exposure = value;
  }

  set_shadows_enabled(enabled: boolean): boolean {
    this.shadows = enabled;
    return true;
  }

  scene_stats(): ArrayLike<number> {
    return this.stats;
  }
}

function fakeCanvas(): HTMLCanvasElement {
  return { id: '', width: 300, height: 150, style: {} } as unknown as HTMLCanvasElement;
}

afterEach(() => {
  setEngineFactory(null);
});

describe('compat WebGLRenderer', () => {
  it('builds its engine through the registered factory', () => {
    const canvas = fakeCanvas();
    let built: FakeRendererEngine | undefined;
    setEngineFactory((element) => {
      expect(element).toBe(canvas);
      built = new FakeRendererEngine();
      return built;
    });

    const renderer = new WebGLRenderer({ canvas, antialias: true });
    expect(renderer.domElement).toBe(canvas);
    expect(canvas.id).not.toBe('');
    expect(built?.initialized).toBe(1);
    expect(built?.demo).toBe('scene');
  });

  it('fails loudly when no engine can be built', () => {
    expect(() => new WebGLRenderer({ canvas: fakeCanvas() })).toThrow(
      /no engine available/,
    );
  });

  it('scales the drawing buffer by the pixel ratio', () => {
    const canvas = fakeCanvas();
    const engine = new FakeRendererEngine();
    const renderer = new WebGLRenderer({ canvas, engine });

    renderer.setPixelRatio(2);
    renderer.setSize(320, 180);

    expect(canvas.width).toBe(640);
    expect(canvas.height).toBe(360);
    expect(canvas.style.width).toBe('320px');
    expect(canvas.style.height).toBe('180px');
    expect(engine.sizes.at(-1)).toEqual([640, 360]);
    expect(renderer.getSize()).toEqual({ width: 320, height: 180 });
    expect(renderer.getPixelRatio()).toBe(2);
  });

  it('converts sRGB colours to the linear clear colour', () => {
    const engine = new FakeRendererEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });

    renderer.setClearColor(0xff0000);
    expect(engine.clear.at(-1)).toEqual([1, 0, 0, 1]);

    renderer.setClearColor(0x808080);
    const [, grey] = engine.clear.at(-1)!;
    expect(grey).toBeCloseTo(0.21586, 4);

    renderer.setClearColor('#00ff00', 0.5);
    expect(engine.clear.at(-1)).toEqual([0, 1, 0, 0.5]);

    expect(parseColor([0.1, 0.2, 0.3])).toEqual([0.1, 0.2, 0.3]);
    expect(parseColor({ r: 0.4, g: 0.5, b: 0.6 })).toEqual([0.4, 0.5, 0.6]);
  });

  it('syncs the scene, draws once, and reports draw calls', () => {
    const engine = new FakeRendererEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const mesh = new Mesh('box', [1, 0, 0]);
    mesh.name = 'cube';
    mesh.position.set(1, 2, 3);
    scene.add(mesh);

    const camera = new PerspectiveCamera(60, 1, 0.1, 100);
    camera.position.set(0, 0, 5);
    camera.lookAt(new Vector3(0, 0, 0));

    renderer.render(scene, camera);

    expect(engine.objects.has('cube')).toBe(true);
    expect(engine.frames).toHaveLength(1);
    expect(engine.calls.some((entry) => entry[0] === 'set_camera')).toBe(true);
    expect(renderer.info.render.calls).toBe(3);
    expect(renderer.info.render.frame).toBe(1);
  });

  it('lets scene.background override the clear colour', () => {
    const engine = new FakeRendererEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const camera = new PerspectiveCamera();
    camera.position.set(0, 0, 5);

    renderer.setClearColor(0x000000);
    scene.background = [0.1, 0.2, 0.3];
    renderer.render(scene, camera);
    expect(engine.clear.at(-1)).toEqual([0.1, 0.2, 0.3, 1]);

    // Removing the background falls back to the renderer clear colour.
    scene.background = null;
    renderer.render(scene, camera);
    expect(engine.clear.at(-1)).toEqual([0, 0, 0, 1]);
  });

  it('maps tone mapping, colour space, exposure and shadows onto the engine', () => {
    const engine = new FakeRendererEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });

    renderer.toneMapping = ACESFilmicToneMapping;
    expect(engine.tone).toBe('aces');
    expect(renderer.toneMapping).toBe(ACESFilmicToneMapping);

    renderer.toneMappingExposure = 1.5;
    expect(engine.exposure).toBe(1.5);

    renderer.outputColorSpace = 'srgb-linear';
    expect(engine.colorSpace).toBe('linear');

    renderer.shadowMap.enabled = true;
    expect(engine.shadows).toBe(true);
    expect(renderer.shadowMap.enabled).toBe(true);
  });

  it('disposes the engine and makes later renders a no-op', () => {
    const engine = new FakeRendererEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const camera = new PerspectiveCamera();

    renderer.render(scene, camera);
    expect(engine.frames).toHaveLength(1);

    renderer.dispose();
    expect(renderer.isDisposed).toBe(true);
    expect(engine.disposed).toBe(true);

    renderer.render(scene, camera);
    expect(engine.frames).toHaveLength(1);
  });
});

describe('compat Raycaster', () => {
  /** Scripted stand-in for `BoxEngineWasm::raycast_scene`. */
  class FakeRayEngine implements RaycasterEngine {
    hits: Array<{ name: string; distance: number }> = [];
    queries: number[] = [];
    lastName: string | undefined;

    create_mesh(): number {
      return 1;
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
    set_visible(): boolean {
      return true;
    }
    set_parent(): boolean {
      return true;
    }
    remove_object(): boolean {
      return true;
    }
    has_object(): boolean {
      return false;
    }
    set_camera(): void {}
    set_camera_fov(): void {}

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
      this.queries.push(minDistance);
      const hit = this.hits
        .filter((candidate) => candidate.distance >= minDistance && candidate.distance <= maxDistance)
        .sort((a, b) => a.distance - b.distance)[0];
      if (!hit) {
        this.lastName = undefined;
        return null;
      }
      this.lastName = hit.name;
      return [hit.distance, 1, 2, 3, 0, 0, 1, 0];
    }

    raycast_hit_name(): string | undefined {
      return this.lastName;
    }

    object_count(): number {
      return this.hits.length;
    }
  }

  afterEach(() => setRaycastEngine(null));

  it('builds a world ray from NDC coordinates', () => {
    const raycaster = new Raycaster();
    const camera = new PerspectiveCamera(50, 1, 0.1, 100);
    camera.position.set(0, 0, 10);

    raycaster.setFromCamera({ x: 0, y: 0 }, camera);
    expect(raycaster.ray.origin.x).toBeCloseTo(0, 6);
    expect(raycaster.ray.origin.z).toBeCloseTo(10, 6);
    expect(raycaster.ray.direction.x).toBeCloseTo(0, 6);
    expect(raycaster.ray.direction.y).toBeCloseTo(0, 6);
    expect(raycaster.ray.direction.z).toBeCloseTo(-1, 6);

    // Off-centre NDC must steer the ray sideways (still normalised).
    raycaster.setFromCamera({ x: 1, y: 0 }, camera);
    expect(raycaster.ray.direction.x).toBeGreaterThan(0.1);
    expect(raycaster.ray.direction.length()).toBeCloseTo(1, 5);
  });

  it('starts orthographic rays on the near plane along the view direction', () => {
    const raycaster = new Raycaster();
    const camera = new OrthographicCamera(-1, 1, 1, -1, 0.1, 100);
    camera.position.set(0, 0, 5);

    raycaster.setFromCamera({ x: 0, y: 0 }, camera);
    expect(raycaster.ray.origin.z).toBeCloseTo(4.9, 4);
    expect(raycaster.ray.direction.z).toBeCloseTo(-1, 6);
  });

  it('returns wanted hits nearest-first and skips filtered objects', () => {
    const engine = new FakeRayEngine();
    // The scene also contains `wall` at distance 1, which this query filters
    // out; the engine must be asked again past it.
    engine.hits = [
      { name: 'wall', distance: 1 },
      { name: 'far_box', distance: 6 },
      { name: 'near_box', distance: 3 },
    ];

    const scene = new Scene();
    const near = new Mesh('box');
    near.name = 'near_box';
    const far = new Mesh('box');
    far.name = 'far_box';
    const wall = new Mesh('box');
    wall.name = 'wall';
    scene.add(wall, far, near);

    const raycaster = new Raycaster(engine);
    const hits = raycaster.intersectObjects([near, far]);

    expect(hits).toHaveLength(2);
    expect(hits.map((hit: Intersection) => hit.object.name)).toEqual(['near_box', 'far_box']);
    expect(hits[0].distance).toBe(3);
    expect(hits[0].point.x).toBe(1);
    expect(hits[0].face!.normal.z).toBe(1);
    expect(hits[0].faceIndex).toBe(0);
    // 0 (first hit), 1.0001 (past wall), 3.0001 (past near) then null.
    expect(engine.queries).toHaveLength(4);
  });

  it('honours near and far distances', () => {
    const engine = new FakeRayEngine();
    engine.hits = [
      { name: 'a', distance: 3 },
      { name: 'b', distance: 8 },
    ];
    const scene = new Scene();
    const a = new Mesh('box');
    a.name = 'a';
    const b = new Mesh('box');
    b.name = 'b';
    scene.add(a, b);

    const raycaster = new Raycaster(engine);
    raycaster.far = 5;
    expect(raycaster.intersectObjects([a, b]).map((hit) => hit.object.name)).toEqual(['a']);

    raycaster.far = Infinity;
    raycaster.near = 4;
    expect(raycaster.intersectObjects([a, b]).map((hit) => hit.object.name)).toEqual(['b']);
  });

  it('only considers the root object when recursive is false', () => {
    const engine = new FakeRayEngine();
    engine.hits = [
      { name: 'child', distance: 2 },
      { name: 'parent', distance: 4 },
    ];

    const parent = new Mesh('box');
    parent.name = 'parent';
    const child = new Mesh('box');
    child.name = 'child';
    parent.add(child);

    const raycaster = new Raycaster(engine);
    // Non-recursive: `child` is passed over (and skipped), `parent` is kept.
    expect(raycaster.intersectObject(parent, false).map((hit) => hit.object.name)).toEqual([
      'parent',
    ]);

    // Recursive: both are wanted, nearest first.
    expect(raycaster.intersectObject(parent, true).map((hit) => hit.object.name)).toEqual([
      'child',
      'parent',
    ]);
  });

  it('skips invisible subtrees without touching the engine', () => {
    const engine = new FakeRayEngine();
    engine.hits = [{ name: 'ghost', distance: 2 }];
    const parent = new Group();
    const child = new Mesh('box');
    child.name = 'ghost';
    parent.add(child);
    parent.visible = false;

    const raycaster = new Raycaster(engine);
    expect(raycaster.intersectObjects([parent])).toHaveLength(0);
    expect(engine.queries).toHaveLength(0);
  });

  it('uses the engine registered by the renderer when none is passed', () => {
    const engine = new FakeRayEngine();
    engine.hits = [{ name: 'box_1', distance: 4 }];
    setRaycastEngine(engine);

    const mesh = new Mesh('box');
    mesh.name = 'box_1';
    const raycaster = new Raycaster();
    const camera = new PerspectiveCamera();
    raycaster.setFromCamera({ x: 0, y: 0 }, camera);

    const hits = raycaster.intersectObject(mesh);
    expect(hits).toHaveLength(1);
    expect(hits[0].object).toBe(mesh);
  });

  it('fails loudly when no engine is available', () => {
    const raycaster = new Raycaster();
    expect(() => raycaster.intersectObjects([new Mesh('box')])).toThrow(/raycast_scene/);
  });
});

describe('compat BatchedMesh', () => {
  const batchCalls = (engine: FakeEngine, name: string): Array<[string, ...unknown[]]> =>
    engine.calls.filter(([call]) => call === name);

  it('forwards geometries and instances once, then only mutations', () => {
    const engine = new FakeEngine();
    const batch = new BatchedMesh(
      new MeshStandardMaterial({ color: 0xff0000, roughness: 0.4, metalness: 0.2 }),
      4,
    );
    batch.name = 'batch';
    expect(batch.type).toBe('BatchedMesh');
    expect(batch.isBatchedMesh).toBe(true);

    const box = batch.addGeometry('box');
    const sphere = batch.addGeometry('sphere');
    expect([box, sphere]).toEqual([0, 1]);
    const i0 = batch.addInstance(box, new Matrix4().makeTranslation(1, 2, 3));
    const i1 = batch.addInstance(sphere);
    expect([i0, i1]).toEqual([0, 1]);
    expect(batch.geometryCount).toBe(2);
    expect(batch.instanceCount).toBe(2);
    expect(batch.addInstance(9)).toBe(-1);
    expect(batch.addInstance(0, new Matrix4(new Array(16).fill(Number.NaN)))).toBe(-1);
    expect(batch.addGeometry('')).toBe(-1);

    const scene = new Scene();
    scene.add(batch);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    expect(engine.objects.get('batch')?.meshType).toBe('batch');
    expect(engine.calls).toContainEqual(['create_batched_mesh', 'batch', 4]);
    expect(batchCalls(engine, 'batch_add_geometry')).toEqual([
      ['batch_add_geometry', 'batch', 'box'],
      ['batch_add_geometry', 'batch', 'sphere'],
    ]);
    expect(batchCalls(engine, 'batch_add_instance')).toHaveLength(2);
    expect(engine.calls).toContainEqual(['set_material', 'batch', 'standard']);
    expect(engine.calls).toContainEqual(['set_material_roughness', 'batch', 0.4]);
    expect(engine.calls).toContainEqual(['set_material_metallic', 'batch', 0.2]);

    const stored = engine.batches.get('batch')!;
    expect(stored.instances).toHaveLength(2);
    expect(stored.instances[0].geometry).toBe(0);
    expect(stored.instances[0].matrix[12]).toBe(1);
    expect(stored.instances[0].matrix[13]).toBe(2);
    expect(stored.instances[0].matrix[14]).toBe(3);
    expect(stored.instances[1].matrix[0]).toBe(1);
    expect(stored.instances[1].geometry).toBe(1);
    expect(batch.lastError).toBe('');

    // Matrix and visibility readback returns copies / current values.
    const read = batch.getMatrixAt(0);
    expect(read.elements[12]).toBe(1);
    read.elements[12] = 99;
    expect(batch.getMatrixAt(0).elements[12]).toBe(1);
    expect(batch.getMatrixAt(7).elements[0]).toBe(1);
    expect(batch.getVisibleAt(0)).toBe(true);
    expect(batch.getVisibleAt(7)).toBe(false);

    // A static frame sends nothing at all.
    const settled = engine.calls.length;
    bridge.sync(scene);
    expect(engine.calls.length).toBe(settled);

    // Moving one instance sends one matrix update only.
    batch.setMatrixAt(0, new Matrix4().makeTranslation(4, 5, 6));
    bridge.sync(scene);
    const matrixCalls = batchCalls(engine, 'batch_set_instance_matrix');
    expect(matrixCalls).toHaveLength(1);
    expect(matrixCalls[0][2]).toBe(0);
    expect((matrixCalls[0][3] as number[])[12]).toBe(4);
    expect(batchCalls(engine, 'batch_set_instance_visible')).toHaveLength(0);
    expect(stored.instances[0].matrix[13]).toBe(5);

    // Hiding one instance sends one visibility update only.
    batch.setVisibleAt(1, false);
    bridge.sync(scene);
    expect(batchCalls(engine, 'batch_set_instance_visible')).toEqual([
      ['batch_set_instance_visible', 'batch', 1, false],
    ]);
    expect(stored.instances[1].visible).toBe(false);
    expect(batchCalls(engine, 'batch_set_instance_matrix')).toHaveLength(1);
    expect(batch.lastError).toBe('');

    // Repeating the same visibility is a no-op.
    const stable = engine.calls.length;
    batch.setVisibleAt(1, false);
    bridge.sync(scene);
    expect(engine.calls.length).toBe(stable);

    // New instances after the first sync append through `batch_add_instance`.
    const late = batch.addInstance(sphere, new Matrix4().makeTranslation(0, 2, 0));
    expect(late).toBe(2);
    batch.setVisibleAt(late, false);
    bridge.sync(scene);
    expect(batchCalls(engine, 'batch_add_instance')).toHaveLength(3);
    expect(stored.instances[2].matrix[13]).toBe(2);
    expect(stored.instances[2].visible).toBe(false);
  });

  it('supports the three.js constructor form and validates capacities', () => {
    const material = new MeshPhongMaterial({ shininess: 64 });
    const batch = new BatchedMesh(2, 1000, 3000, material);
    expect(batch.material).toBe(material);
    expect(batch.capacity).toBe(2);
    const id = batch.addGeometry('box');
    expect(batch.addInstance(id)).toBe(0);
    expect(batch.addInstance(id)).toBe(1);
    expect(batch.addInstance(id)).toBe(-1);
    expect(new BatchedMesh().capacity).toBe(16);
    expect(new BatchedMesh(material, 0).capacity).toBe(1);
  });

  it('dispose removes the engine object on the next sync', () => {
    const engine = new FakeEngine();
    const batch = new BatchedMesh(4);
    batch.name = 'disposable';
    const geometry = batch.addGeometry('box');
    batch.addInstance(geometry);
    const scene = new Scene();
    scene.add(batch);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);
    expect(engine.objects.has('disposable')).toBe(true);
    expect(engine.batches.has('disposable')).toBe(true);

    batch.dispose();
    batch.dispose();
    expect(batch.disposed).toBe(true);
    expect(batch.addGeometry('sphere')).toBe(-1);
    expect(batch.addInstance(0)).toBe(-1);
    expect(batch.setMatrixAt(0, new Matrix4().makeTranslation(1, 1, 1))).toBe(batch);

    bridge.sync(scene);
    expect(engine.objects.has('disposable')).toBe(false);
    expect(bridge.syncedNames()).not.toContain('disposable');
  });

  it('keeps a hidden proxy when the engine lacks the batch API', () => {
    const engine = new FakeEngine();
    (engine as Partial<FakeEngine>).create_batched_mesh = undefined;
    const batch = new BatchedMesh(4);
    batch.name = 'legacy';
    const geometry = batch.addGeometry('box');
    batch.addInstance(geometry);
    const scene = new Scene();
    scene.add(batch);
    const bridge = new CompatBridge(engine);

    bridge.sync(scene);
    expect(engine.calls).toContainEqual(['create_mesh', 'legacy', 'box']);
    expect(engine.objects.get('legacy')?.visible).toBe(false);

    bridge.sync(scene);
    expect(engine.objects.get('legacy')?.visible).toBe(false);
    expect(batch.lastError).toBe('engine does not implement the batch API');
  });
});


describe('compat InstancedMesh', () => {
  const callEntries = (engine: FakeEngine, name: string): Array<[string, ...unknown[]]> =>
    engine.calls.filter(([call]) => call === name);

  it('sets up capacity, matrices, colours and visibility with bounds checks', () => {
    const mesh = new InstancedMesh('box', 0x336699, 4);
    expect(mesh.type).toBe('InstancedMesh');
    expect(mesh.isInstancedMesh).toBe(true);
    expect(mesh.geometry).toBe('box');
    expect(mesh.capacity).toBe(4);
    expect(mesh.count).toBe(4);
    expect(mesh.material.shade).toBe('basic');

    const tiny = new InstancedMesh('sphere', new MeshPhongMaterial({ shininess: 12 }), 0);
    expect(tiny.capacity).toBe(1);
    expect(tiny.count).toBe(0);
    expect(tiny.geometry).toBe('sphere');
    expect(tiny.material).toBeInstanceOf(MeshPhongMaterial);
    expect(new InstancedMesh('box', 0xffffff, Number.NaN).count).toBe(16);
    expect(new InstancedMesh('box', 0xffffff, -3).count).toBe(0);

    const translation = new Matrix4().makeTranslation(1, 2, 3);
    mesh.setMatrixAt(1, translation);
    const read = mesh.getMatrixAt(1);
    expect(read.elements[12]).toBe(1);
    expect(read.elements[13]).toBe(2);
    expect(read.elements[14]).toBe(3);
    read.elements[12] = 99;
    expect(mesh.getMatrixAt(1).elements[12]).toBe(1);
    // Out of range / non-finite writes are ignored; reads return identity/white.
    mesh.setMatrixAt(-1, translation);
    mesh.setMatrixAt(4, translation);
    mesh.setMatrixAt(1.5, translation);
    mesh.setMatrixAt(2, new Matrix4(new Array(16).fill(Number.NaN)));
    expect(mesh.getMatrixAt(1).elements[12]).toBe(1);
    expect(mesh.getMatrixAt(2).elements[0]).toBe(1);
    expect(mesh.getMatrixAt(9).elements[0]).toBe(1);
    expect(mesh.getMatrixAt(9).elements[12]).toBe(0);

    mesh.setColorAt(2, [0.25, 0.5, 0.75]);
    const color = mesh.getColorAt(2);
    expect(color.r).toBeCloseTo(0.25, 6);
    expect(color.g).toBeCloseTo(0.5, 6);
    expect(color.b).toBeCloseTo(0.75, 6);
    mesh.setColorAt(9, [1, 0, 0]);
    const fallback = mesh.getColorAt(9);
    expect([fallback.r, fallback.g, fallback.b]).toEqual([1, 1, 1]);

    mesh.setVisibleAt(3, false);
    expect(mesh.getVisibleAt(3)).toBe(false);
    expect(mesh.getVisibleAt(0)).toBe(true);
    expect(mesh.getVisibleAt(99)).toBe(false);
    mesh.setVisibleAt(99, false);

    mesh.count = 2;
    expect(mesh.count).toBe(2);
    mesh.count = 999;
    expect(mesh.count).toBe(4);
    mesh.count = -5;
    expect(mesh.count).toBe(0);
    mesh.count = Number.NaN;
    expect(mesh.count).toBe(0);
    mesh.count = 4;
  });

  it('syncs instances incrementally and re-sends buffers on count changes', () => {
    const engine = new FakeEngine();
    const mesh = new InstancedMesh(
      'box',
      new MeshStandardMaterial({ color: 0xff0000, roughness: 0.4, metalness: 0.2 }),
      6,
    );
    mesh.count = 4;
    mesh.name = 'inst';
    const scene = new Scene();
    scene.add(mesh);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    expect(callEntries(engine, 'create_instanced')).toEqual([
      ['create_instanced', 'inst', 'box', 6],
    ]);
    expect(engine.objects.get('inst')?.meshType).toBe('box');
    expect(engine.calls).toContainEqual(['set_material', 'inst', 'standard']);
    expect(engine.calls).toContainEqual(['set_material_roughness', 'inst', 0.4]);
    expect(engine.calls).toContainEqual(['set_material_metallic', 'inst', 0.2]);
    const matrices = callEntries(engine, 'set_instance_matrices');
    expect(matrices).toHaveLength(1);
    expect((matrices[0][2] as number[]).length).toBe(4 * 16);
    const colors = callEntries(engine, 'set_instance_colors');
    expect(colors).toHaveLength(1);
    expect((colors[0][2] as number[]).length).toBe(4 * 4);
    expect(callEntries(engine, 'set_instance_cast_shadows')).toEqual([
      ['set_instance_cast_shadows', 'inst', false],
    ]);
    const group = engine.instanceGroups.get('inst')!;
    expect(group.count).toBe(4);
    expect(group.colors.slice(0, 4)).toEqual([1, 1, 1, 1]);
    expect(mesh.lastError).toBe('');

    // A static frame sends nothing.
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(engine.calls).toEqual([]);

    // One matrix edit uses the per-instance transform entry point.
    mesh.setMatrixAt(
      1,
      new Matrix4().compose(
        new Vector3(5, 6, 7),
        new Quaternion().setFromEuler(new Euler(0.3, 0.4, 0.5)),
        new Vector3(2, 3, 4),
      ),
    );
    engine.calls.length = 0;
    bridge.sync(scene);
    const transforms = callEntries(engine, 'set_instance_transform');
    expect(transforms).toHaveLength(1);
    const call = transforms[0];
    expect(call[1]).toBe('inst');
    expect(call[2]).toBe(1);
    expect(call[3]).toBeCloseTo(5, 5);
    expect(call[4]).toBeCloseTo(6, 5);
    expect(call[5]).toBeCloseTo(7, 5);
    expect(call[6]).toBeCloseTo(0.3, 5);
    expect(call[7]).toBeCloseTo(0.4, 5);
    expect(call[8]).toBeCloseTo(0.5, 5);
    expect(call[9]).toBeCloseTo(2, 5);
    expect(call[10]).toBeCloseTo(3, 5);
    expect(call[11]).toBeCloseTo(4, 5);
    expect(group.matrices[1 * 16 + 12]).toBeCloseTo(5, 4);
    expect(group.matrices[1 * 16 + 13]).toBeCloseTo(6, 4);
    expect(group.matrices[1 * 16 + 14]).toBeCloseTo(7, 4);
    expect(callEntries(engine, 'set_instance_matrices')).toHaveLength(0);

    // Colour tint only touches the requested instance.
    mesh.setColorAt(2, [0.25, 0.5, 0.75]);
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(engine.calls).toEqual([['set_instance_color', 'inst', 2, 0.25, 0.5, 0.75]]);
    expect(group.colors.slice(2 * 4, 2 * 4 + 4)).toEqual([0.25, 0.5, 0.75, 1]);

    // Visibility rides the tint alpha and never rewrites the matrix buffer.
    mesh.setVisibleAt(0, false);
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(engine.calls).toEqual([['set_instance_visible', 'inst', 0, false]]);
    expect(group.colors[3]).toBe(0);
    expect(callEntries(engine, 'set_instance_transform')).toHaveLength(0);

    // castShadow uses the group-level API.
    mesh.castShadow = true;
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(engine.calls).toEqual([['set_instance_cast_shadows', 'inst', true]]);
    expect(group.castShadow).toBe(true);

    // Growing the drawn count re-sends matrices and colours.
    mesh.count = 6;
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(callEntries(engine, 'set_instance_matrices')).toHaveLength(1);
    expect(callEntries(engine, 'set_instance_colors')).toHaveLength(1);
    expect(callEntries(engine, 'set_instance_transform')).toHaveLength(0);
    expect((callEntries(engine, 'set_instance_matrices')[0][2] as number[]).length).toBe(6 * 16);
    expect(group.count).toBe(6);
    expect(group.matrices[0 * 16 + 15]).toBe(1);
    expect(group.colors[3]).toBe(0); // hidden state survived the re-send
    expect(group.colors[2 * 4]).toBe(0.25);

    // Shrinking to zero sends an empty matrix buffer and no colour push.
    mesh.count = 0;
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(callEntries(engine, 'set_instance_matrices')).toHaveLength(1);
    expect(callEntries(engine, 'set_instance_matrices')[0][2]).toEqual([]);
    expect(callEntries(engine, 'set_instance_colors')).toHaveLength(0);
    expect(group.count).toBe(0);

    // Hidden while drawn count is zero: later index edits are dropped quietly.
    mesh.setMatrixAt(3, new Matrix4().makeTranslation(1, 1, 1));
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(engine.calls).toEqual([]);
    expect(mesh.lastError).toBe('');
  });

  it('falls back to full buffers when per-instance APIs are missing', () => {
    const engine = new FakeEngine();
    const partial = engine as Partial<FakeEngine>;
    partial.set_instance_transform = undefined;
    partial.set_instance_color = undefined;
    partial.set_instance_visible = undefined;
    const mesh = new InstancedMesh('sphere', 0xffffff, 2);
    mesh.name = 'coarse';
    const scene = new Scene();
    scene.add(mesh);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    mesh.setMatrixAt(0, new Matrix4().makeTranslation(9, 8, 7));
    mesh.setColorAt(1, [0.2, 0.4, 0.6]);
    mesh.setVisibleAt(1, false);
    engine.calls.length = 0;
    bridge.sync(scene);
    const matrices = callEntries(engine, 'set_instance_matrices');
    const colors = callEntries(engine, 'set_instance_colors');
    expect(matrices).toHaveLength(1);
    expect((matrices[0][2] as number[])[12]).toBe(9);
    expect(colors).toHaveLength(1);
    const storedColors = colors[0][2] as number[];
    expect(storedColors.length).toBe(2 * 4);
    expect(storedColors[4]).toBeCloseTo(0.2, 5);
    expect(storedColors[5]).toBeCloseTo(0.4, 5);
    expect(storedColors[6]).toBeCloseTo(0.6, 5);
    expect(storedColors[7]).toBe(0);
    expect(engine.instanceGroups.get('coarse')?.count).toBe(2);
    expect(mesh.lastError).toBe('');
  });

  it('reports engine failures and supports geometry replacement', () => {
    const engine = new FakeEngine();
    const mesh = new InstancedMesh('box', 0xffffff, 3);
    mesh.name = 'err';
    const scene = new Scene();
    scene.add(mesh);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    const original = engine.set_instance_matrices;
    engine.set_instance_matrices = () => {
      engine.lastInstanceError = 'matrix buffer rejected';
      return false;
    };
    mesh.count = 2;
    bridge.sync(scene);
    expect(mesh.lastError).toBe('matrix buffer rejected');
    expect(engine.instanceGroups.get('err')?.count).toBe(3);
    engine.set_instance_matrices = original;
    bridge.sync(scene);
    expect(mesh.lastError).toBe('');
    expect(engine.instanceGroups.get('err')?.count).toBe(2);

    // Replacing geometry recreates the engine group and re-sends buffers.
    engine.calls.length = 0;
    mesh.geometry = 'sphere';
    bridge.sync(scene);
    expect(callEntries(engine, 'remove_object')).toEqual([['remove_object', 'err']]);
    expect(callEntries(engine, 'create_instanced')).toEqual([
      ['create_instanced', 'err', 'sphere', 3],
    ]);
    expect(engine.objects.get('err')?.meshType).toBe('sphere');
    expect(engine.instanceGroups.get('err')?.count).toBe(2);
    expect(callEntries(engine, 'set_instance_matrices')).toHaveLength(1);
    expect(callEntries(engine, 'set_instance_cast_shadows')).toHaveLength(1);
    expect(mesh.lastError).toBe('');

    engine.calls.length = 0;
    bridge.sync(scene);
    expect(engine.calls).toEqual([]);
  });

  it('keeps a hidden proxy when the engine lacks the instancing API', () => {
    const engine = new FakeEngine();
    (engine as Partial<FakeEngine>).create_instanced = undefined;
    const mesh = new InstancedMesh('box', 0xffffff, 4);
    mesh.name = 'legacy';
    const scene = new Scene();
    scene.add(mesh);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);

    expect(engine.objects.get('legacy')?.visible).toBe(false);
    expect(engine.instanceGroups.has('legacy')).toBe(false);
    expect(mesh.lastError).toBe('engine does not implement the instancing API');

    mesh.setMatrixAt(0, new Matrix4().makeTranslation(1, 1, 1));
    mesh.castShadow = true;
    engine.calls.length = 0;
    bridge.sync(scene);
    expect(engine.calls).toEqual([]);
    expect(mesh.lastError).toBe('engine does not implement the instancing API');
  });

  it('disposes cleanly and drops the engine group on the next sync', () => {
    const engine = new FakeEngine();
    const mesh = new InstancedMesh('box', 0xffffff, 3);
    mesh.name = 'gone';
    const scene = new Scene();
    scene.add(mesh);
    const bridge = new CompatBridge(engine);
    bridge.sync(scene);
    expect(engine.instanceGroups.has('gone')).toBe(true);

    mesh.dispose();
    mesh.dispose();
    expect(mesh.disposed).toBe(true);
    const before = mesh.revision;
    mesh.setMatrixAt(0, new Matrix4().makeTranslation(2, 2, 2));
    mesh.setColorAt(0, [1, 0, 0]);
    mesh.setVisibleAt(0, false);
    mesh.count = 1;
    expect(mesh.revision).toBe(before);
    expect(mesh.count).toBe(3);
    expect(mesh.getVisibleAt(0)).toBe(true);

    bridge.sync(scene);
    expect(engine.objects.has('gone')).toBe(false);
    expect(engine.instanceGroups.has('gone')).toBe(false);
    expect(bridge.syncedNames()).not.toContain('gone');
  });
});
