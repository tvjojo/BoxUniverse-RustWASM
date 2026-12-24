/**
 * Commits the compat scene graph to `BoxEngineWasm` (P1-E1/E2/E5).
 *
 * The JS layer keeps the three.js-style tree locally; once per frame this
 * bridge walks it and pushes only what changed — new nodes, reparenting, and
 * dirty local transforms — so a static scene costs nothing after the first
 * frame. The GL context stays entirely inside the engine (see the
 * `arch.no-js-gl` architecture test).
 *
 * The engine is accepted structurally (`BoxEngine`) rather than as the
 * generated WASM class, so `src/` stays free of `../../pkg` imports that
 * would break `rootDir`.
 */

import { BatchedMesh } from './BatchedMesh.js';
import { Camera } from './cameras.js';
import { CSS2DObject } from './css2d.js';
import { BufferGeometry } from './geometries.js';
import { InstancedMesh } from './InstancedMesh.js';
import {
  AmbientLight,
  DirectionalLight,
  HemisphereLight,
  Light,
  PointLight,
  SpotLight,
} from './lights.js';
import { DoubleSide, MeshPhongMaterial, MeshStandardMaterial } from './materials.js';
import { Euler, Matrix4, Quaternion, Vector3 } from './math.js';
import { Mesh, Object3D } from './Object3D.js';
import {
  filterModeName,
  uploadPixels,
  wrapModeName,
  type Texture,
} from './textures.js';

/** The subset of `BoxEngineWasm` the bridge relies on. */
export interface BoxEngine {
  create_mesh(name: string, meshType: string): number;
  set_position(name: string, x: number, y: number, z: number): boolean;
  set_rotation(name: string, x: number, y: number, z: number): boolean;
  set_scale(name: string, x: number, y: number, z: number): boolean;
  set_color(name: string, r: number, g: number, b: number, a: number): boolean;
  set_visible(name: string, visible: boolean): boolean;
  set_parent(child: string, parent: string): boolean;
  remove_object(name: string): boolean;
  has_object(name: string): boolean;
  set_camera(x: number, y: number, z: number, tx: number, ty: number, tz: number): void;
  set_camera_fov(fovDegrees: number): void;

  // Optional so lightweight fakes (and older engines) keep compiling; the
  // real `BoxEngineWasm` implements every one of them.
  create_light?(name: string, kind: string): number;
  set_light_intensity?(name: string, intensity: number): boolean;
  set_light_range?(name: string, range: number): boolean;
  set_light_cone_degrees?(name: string, innerDegrees: number, outerDegrees: number): boolean;
  set_light_direction?(name: string, x: number, y: number, z: number): boolean;
  set_light_ground?(name: string, r: number, g: number, b: number): boolean;
  set_ambient_color?(r: number, g: number, b: number): void;
  set_material?(name: string, shade: string): boolean;
  set_material_roughness?(name: string, roughness: number): boolean;
  set_material_metallic?(name: string, metallic: number): boolean;
  set_material_shininess?(name: string, shininess: number): boolean;
  set_material_emissive?(name: string, r: number, g: number, b: number): boolean;
  set_material_double_sided?(name: string, enabled: boolean): boolean;
  set_alpha_cutoff?(name: string, cutoff: number): boolean;

  // Layers and explicit draw order (P1-B3; the real engine implements all).
  set_layers?(name: string, layers: number): boolean;
  set_active_layers?(layers: number): void;
  active_layers?(): number;
  set_render_order?(name: string, order: number): boolean;

  // Texture slots (P1-E5 follow-up). Optional for lightweight fakes; the real
  // `BoxEngineWasm` implements all of them.
  upload_texture?(
    name: string,
    width: number,
    height: number,
    pixels: Uint8Array,
    wrapS: string,
    wrapT: string,
    filter: string,
  ): number;
  remove_texture?(name: string): boolean;
  set_material_texture?(name: string, texture: string): boolean;
  clear_material_texture?(name: string): boolean;
  set_material_map?(name: string, map: string, texture: string): boolean;
  clear_material_map?(name: string, map: string): boolean;
  set_material_map_transform?(
    name: string,
    map: string,
    scaleX: number,
    scaleY: number,
    offsetX: number,
    offsetY: number,
    rotation: number,
  ): boolean;
  set_material_normal_scale?(name: string, x: number, y: number): boolean;
  set_material_occlusion_strength?(name: string, strength: number): boolean;
  material_maps?(name: string): ArrayLike<number>;

  // Uploaded geometry (compat BufferGeometry). Optional for lightweight fakes.
  upload_mesh?(
    name: string,
    positions: Float32Array,
    normals: Float32Array,
    uvs: Float32Array,
    indices: Uint32Array,
  ): number;
  set_object_mesh?(object: string, mesh: string): boolean;
  clear_object_mesh?(object: string): boolean;
  remove_mesh?(name: string): boolean;
  set_uv_transform?(
    name: string,
    repeatX: number,
    repeatY: number,
    offsetX: number,
    offsetY: number,
  ): boolean;
  set_uv_rotation?(
    name: string,
    rotation: number,
    centerX: number,
    centerY: number,
  ): boolean;

  // Multi-geometry batches (P3-3). Optional for lightweight fakes; the real
  // `BoxEngineWasm` implements all of them.
  create_batched_mesh?(name: string, capacity: number): number;
  batch_add_geometry?(name: string, sourceMesh: string): number;
  batch_add_instance?(name: string, geometryId: number, matrix: Float32Array): number;
  batch_set_instance_matrix?(
    name: string,
    instance: number,
    matrix: Float32Array,
  ): boolean;
  batch_set_instance_visible?(name: string, instance: number, visible: boolean): boolean;
  batch_build?(name: string): boolean;

  // Shadow casting flag (three.js `Mesh.castShadow`). Optional for fakes.
  set_cast_shadows?(name: string, enabled: boolean): boolean;

  // GPU instancing (three.js-compatible `InstancedMesh`). Optional for fakes;
  // the real `BoxEngineWasm` implements all of them.
  create_instanced?(name: string, meshType: string, capacity: number): number;
  set_instance_matrices?(name: string, matrices: Float32Array): boolean;
  set_instance_colors?(name: string, colors: Float32Array): boolean;
  set_instance_count?(name: string, count: number): boolean;
  set_instance_transform?(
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
  ): boolean;
  set_instance_color?(
    name: string,
    index: number,
    r: number,
    g: number,
    b: number,
  ): boolean;
  set_instance_visible?(name: string, index: number, visible: boolean): boolean;
  set_instance_cast_shadows?(name: string, enabled: boolean): boolean;
  instance_error?(): string;
}

/** Engine object name for a node: `name` when set, otherwise a stable id. */
export function engineName(object: Object3D): string {
  return object.name || `obj_${object.id}`;
}

/** Cache key for a Mesh geometry (primitive name or id + revision). */
function geometryKey(geometry: string | BufferGeometry): string {
  return typeof geometry === 'string' ? geometry : `buffer:${geometry.id}:${geometry.revision}`;
}

/** Values last pushed to the engine for one object. */
interface NodeState {
  /** `undefined` forces a `set_parent` even for a root node. */
  parent?: string | null;
  /** Effective (ancestor-aware) visibility last pushed. */
  visible: boolean;
  /** Packed RGB last pushed, so untouched meshes cost one string compare. */
  color: string;
  /** Last local TRS pushed; `NaN` on creation so the first compare fails. */
  position: [number, number, number];
  rotation: [number, number, number];
  scale: [number, number, number];
  /** Last `Object3D.layers.mask` pushed to `set_layers`. */
  layers?: number;
  /** Last `Object3D.renderOrder` pushed to `set_render_order`. */
  renderOrder?: number;

  // Mesh-only.
  geometry?: string;
  /** Engine uploaded-mesh name bound to this object, when geometry is a BufferGeometry. */
  meshBinding?: string;
  shade?: string;
  roughness?: number;
  metalness?: number;
  shininess?: number;
  /** Engine name of the bound base-colour texture, when any. */
  mapName?: string;
  /** Last `(repeat.x, repeat.y, offset.x, offset.y)` pushed for that map. */
  uv?: [number, number, number, number];
  /** Last `(rotation, center.x, center.y)` pushed for that map. */
  uvRotation?: [number, number, number];
  /** Last alpha cutoff pushed (0 = off). */
  alphaTest?: number;
  /** Secondary PBR map bindings, keyed by engine map kind. */
  maps?: Partial<Record<SecondaryMapKind, MapBindingState>>;
  /** Last `material.side === DoubleSide` flag pushed. */
  doubleSided?: boolean;
  /** Last normal map strength `(x, y)` pushed. */
  normalScale?: [number, number];
  /** Last occlusion strength (`aoMapIntensity`) pushed. */
  occlusionStrength?: number;
  /** Last non-negative emissive colour pushed. */
  emissive?: [number, number, number];

  // Light-only.
  intensity?: number;
  range?: number;
  cone?: [number, number];
  ground?: string;
  direction?: [number, number, number];
  /** Last `Mesh.castShadow` flag pushed (instanced groups use their own API). */
  castShadow?: boolean;
  /** Fallback proxy when the engine has no batch API: never draw. */
  hidden?: boolean;
}

/** Progress of pushing one `BatchedMesh` into the engine's batch API. */
interface BatchSyncState {
  geometryCount: number;
  instanceCount: number;
  revision: number;
}

/** Progress of pushing one `InstancedMesh` into the engine's instancing API. */
interface InstanceSyncState {
  /** Instance count currently uploaded (`-1` before the first sync). */
  count: number;
  /** Last `mesh.revision` synced. */
  revision: number;
  /** Last `mesh.castShadow` flag pushed to `set_instance_cast_shadows`. */
  castShadow?: boolean;
}

type SecondaryMapKind = 'normal' | 'roughness' | 'metalness' | 'occlusion' | 'emissive' | 'alpha';

type SecondaryMapField =
  | 'normalMap'
  | 'roughnessMap'
  | 'metalnessMap'
  | 'aoMap'
  | 'emissiveMap'
  | 'alphaMap';

const SECONDARY_MAPS: ReadonlyArray<readonly [SecondaryMapKind, SecondaryMapField]> = [
  ['normal', 'normalMap'],
  ['roughness', 'roughnessMap'],
  ['metalness', 'metalnessMap'],
  ['occlusion', 'aoMap'],
  ['emissive', 'emissiveMap'],
  ['alpha', 'alphaMap'],
];

interface MapBindingState {
  /** Engine texture name currently bound to this map slot. */
  name?: string;
  /** Last `(scaleX, scaleY, offsetX, offsetY, rotation)` pushed. */
  transform?: [number, number, number, number, number];
}

const UNPUSHED: [number, number, number] = [NaN, NaN, NaN];

/**
 * three.js-style scene synchroniser.
 *
 * Names are the engine's addressing scheme, so names must be unique among
 * the objects that are simultaneously alive in one tree. Renaming works: the
 * bridge creates the new engine object and drops the old one in the same
 * sync. Duplicate names would alias, which three.js users should avoid anyway.
 */
export class CompatBridge {
  private readonly engine: BoxEngine;
  /** Engine name → the JS object currently owning it. */
  private readonly owner = new Map<string, Object3D>();
  private readonly state = new Map<string, NodeState>();
  /** Scratch euler for quaternion → engine XYZ conversion. */
  private readonly scratchEuler = new Euler();
  /** Scratch quaternion for world-direction conversion. */
  private readonly scratchQuaternion = new Quaternion();
  private readonly scratchVector = new Vector3();
  /** Scratch for instanced matrix → TRS decomposition. */
  private readonly scratchMatrix = new Matrix4();
  private readonly scratchPosition = new Vector3();
  private readonly scratchScale = new Vector3();
  private ambientPushed: [number, number, number] | null = null;
  /** Compat texture id → the engine upload name + version already sent. */
  private readonly textures = new Map<number, { name: string; version: number }>();
  /** Last version that failed to upload, so a bad texture is not retried every frame. */
  private readonly textureFailures = new Map<number, number>();
  /** Compat geometry id → engine uploaded-mesh name + revision already sent. */
  private readonly geometries = new Map<number, { name: string; revision: number }>();
  /** Last geometry revision that failed to upload, so errors are not retried every frame. */
  private readonly geometryFailures = new Map<number, number>();
  /** Engine batch name -> how much of its `BatchedMesh` was pushed already. */
  private readonly batches = new Map<string, BatchSyncState>();
  /** Engine instance group name -> how much of its `InstancedMesh` was pushed. */
  private readonly instances = new Map<string, InstanceSyncState>();
  /** Last camera layer mask pushed via `set_active_layers`. */
  private activeLayers: number | null = null;

  constructor(engine: BoxEngine) {
    this.engine = engine;
  }

  /**
   * Make the engine match `root`'s subtree, then position the camera.
   *
   * @param camera - when given, the engine camera follows it (position +
   * forward direction, plus its FOV).
   */
  sync(root: Object3D, camera?: Camera): void {
    const live = new Set<string>();
    const ambient: [number, number, number] = [0, 0, 0];
    const activeLayers = camera ? camera.layers.mask >>> 0 : 0xffffffff;

    root.traverse((object) => {
      // A disposed batch/mesh behaves as if it left the scene: the cleanup
      // loop below drops it from the engine and frees its name.
      if (object instanceof BatchedMesh && object.disposed) return;
      if (object instanceof InstancedMesh && object.disposed) return;
      // DOM-only labels have no engine representation (CSS2DRenderer draws them).
      if (object instanceof CSS2DObject) return;

      const name = engineName(object);
      live.add(name);

      this.ensureNode(object, name);
      this.syncTransform(object, name);
      this.syncParent(object, name);
      this.syncLayers(object, name);
      this.syncRenderOrder(object, name);
      this.syncVisibility(object, name);
      this.syncCastShadow(object, name);
      this.syncColor(object, name);
      this.syncMaterial(object, name);
      this.syncMap(object, name);
      this.syncMaterialMaps(object, name);
      this.syncLight(object, name);
      if (object instanceof BatchedMesh) this.syncBatchedMesh(object, name);
      if (object instanceof InstancedMesh) this.syncInstancedMesh(object, name);

      if (
        object instanceof AmbientLight &&
        isEffectivelyVisible(object) &&
        (object.layers.mask & activeLayers) !== 0
      ) {
        ambient[0] += object.color.r * object.intensity;
        ambient[1] += object.color.g * object.intensity;
        ambient[2] += object.color.b * object.intensity;
      }
    });

    root.updateMatrixWorld(true);
    this.syncAmbient(ambient);

    // Drop engine objects whose JS node disappeared from the tree.
    for (const name of [...this.owner.keys()]) {
      if (!live.has(name)) {
        this.engine.remove_object(name);
        this.owner.delete(name);
        this.state.delete(name);
        this.batches.delete(name);
        this.instances.delete(name);
      }
    }

    // Textures and uploaded geometries no live mesh references are freed.
    this.releaseUnusedTextures();
    this.releaseUnusedGeometries();

    if (camera) this.syncCamera(camera);
  }

  private ensureNode(object: Object3D, name: string): void {
    const previous = this.owner.get(name);
    if (previous === object) {
      // Geometry edits recreate the engine mesh (primitive type is fixed at
      // creation time); everything else is a cheap diff. BatchedMesh keeps a
      // fixed engine object and syncs through the batch API instead.
      if (object instanceof InstancedMesh) {
        const state = this.state.get(name);
        if (state && state.geometry !== object.geometry) {
          this.recreateInstanced(object, name);
        }
      } else if (object instanceof Mesh && !(object instanceof BatchedMesh)) {
        this.syncGeometry(object, name);
      }
      return;
    }

    if (previous) {
      // A different JS object now uses this name. Drop the old engine node
      // and force its former children to re-send their parent.
      this.engine.remove_object(name);
      this.owner.delete(name);
      this.state.delete(name);
      this.batches.delete(name);
      this.instances.delete(name);
      for (const state of this.state.values()) {
        if (state.parent === name) state.parent = undefined;
      }
    }

    if (object instanceof Light) {
      if (this.engine.create_light) {
        this.engine.create_light(name, object.kind);
      } else {
        // Minimal engine fake: keep a hidden proxy so parenting still works.
        this.engine.create_mesh(name, 'box');
        this.engine.set_visible(name, false);
      }
      this.state.set(name, {
        parent: null,
        visible: false,
        color: '',
        position: UNPUSHED,
        rotation: UNPUSHED,
        scale: UNPUSHED,
      });
    } else if (object instanceof InstancedMesh) {
      this.createInstanced(object, name);
    } else if (object instanceof BatchedMesh) {
      const created = this.engine.create_batched_mesh?.(name, object.capacity) ?? 0;
      if (created > 0) {
        this.batches.set(name, { geometryCount: 0, instanceCount: 0, revision: -1 });
        this.state.set(name, {
          parent: null,
          visible: false,
          color: '',
          position: UNPUSHED,
          rotation: UNPUSHED,
          scale: UNPUSHED,
          geometry: 'batch',
          alphaTest: 0,
        });
      } else {
        // Older engines/fakes without the batch API: keep a hidden proxy so
        // transforms and parenting still compose, without drawing a box.
        object.lastError = 'engine does not implement the batch API';
        this.engine.create_mesh(name, 'box');
        this.engine.set_visible(name, false);
        this.state.set(name, {
          parent: null,
          visible: false,
          color: '1,1,1',
          position: UNPUSHED,
          rotation: UNPUSHED,
          scale: UNPUSHED,
          hidden: true,
        });
      }
    } else if (object instanceof Mesh) {
      const [r, g, b] = object.material.color.toArray();
      const alpha = clamp01(object.material.opacity);
      const attached = this.attachMeshGeometry(object, name);
      this.engine.set_color(name, r, g, b, alpha);
      this.state.set(name, {
        parent: null,
        visible: true,
        color: `${r},${g},${b},${alpha}`,
        position: UNPUSHED,
        rotation: UNPUSHED,
        scale: UNPUSHED,
        geometry: attached.geometry,
        meshBinding: attached.meshBinding,
        hidden: attached.hidden,
        alphaTest: 0,
      });
    } else {
      // Groups and bare Object3D nodes only carry a transform: create them as
      // a hidden box so they can parent visible children without drawing.
      this.engine.create_mesh(name, 'box');
      this.engine.set_visible(name, false);
      this.state.set(name, {
        parent: null,
        visible: false,
        color: '1,1,1',
        position: UNPUSHED,
        rotation: UNPUSHED,
        scale: UNPUSHED,
      });
    }
    this.owner.set(name, object);
  }

  /**
   * Create the engine mesh (primitive or uploaded BufferGeometry) and return
   * the geometry cache fields for its NodeState. A BufferGeometry that cannot
   * be uploaded/bound becomes a hidden box proxy so nothing bogus is drawn.
   */
  private attachMeshGeometry(
    mesh: Mesh,
    name: string,
  ): { geometry: string; meshBinding?: string; hidden?: boolean } {
    const geometry = mesh.geometry;
    if (typeof geometry === 'string') {
      this.engine.create_mesh(name, geometry);
      return { geometry };
    }
    if (!(geometry instanceof BufferGeometry)) {
      this.engine.create_mesh(name, 'box');
      mesh.lastError = 'Mesh.geometry must be a primitive name or BufferGeometry';
      return { geometry: 'invalid', hidden: true };
    }
    this.engine.create_mesh(name, 'box');
    const binding = this.ensureUploadedMesh(geometry);
    if (binding && this.engine.set_object_mesh?.(name, binding)) {
      mesh.lastError = '';
      return { geometry: geometryKey(geometry), meshBinding: binding };
    }
    mesh.lastError = geometry.lastError || 'engine does not implement upload_mesh/set_object_mesh';
    return { geometry: geometryKey(geometry), hidden: true };
  }

  /** Recreate the engine mesh when `mesh.geometry` was reassigned or edited. */
  private syncGeometry(mesh: Mesh, name: string): void {
    const state = this.state.get(name);
    if (!state) return;
    const geometry = mesh.geometry;
    const key = geometryKey(geometry);

    // Same BufferGeometry whose attributes or index changed: re-upload into
    // the same engine slot; the object binding stays valid.
    if (
      typeof geometry !== 'string' &&
      geometry instanceof BufferGeometry &&
      state.geometry?.startsWith(`buffer:${geometry.id}:`)
    ) {
      const binding = this.ensureUploadedMesh(geometry);
      if (binding && state.meshBinding === binding && state.hidden !== true) {
        state.geometry = key;
        return;
      }
      if (binding && this.engine.set_object_mesh?.(name, binding)) {
        state.meshBinding = binding;
        state.hidden = false;
        state.geometry = key;
        mesh.lastError = '';
        return;
      }
      const error = geometry.lastError || 'engine does not implement upload_mesh/set_object_mesh';
      if (state.meshBinding) this.engine.clear_object_mesh?.(name);
      state.meshBinding = undefined;
      state.hidden = true;
      state.geometry = key;
      mesh.lastError = error;
      return;
    }

    if (state.geometry === key) return;

    if (state.meshBinding) this.engine.clear_object_mesh?.(name);
    this.engine.remove_object(name);
    const attached = this.attachMeshGeometry(mesh, name);
    state.geometry = attached.geometry;
    state.meshBinding = attached.meshBinding;
    state.hidden = attached.hidden;
    // The engine node is new, so every mesh-level cache has to be re-sent.
    state.color = '';
    state.shade = undefined;
    state.roughness = undefined;
    state.metalness = undefined;
    state.shininess = undefined;
    state.mapName = undefined;
    state.uv = undefined;
    state.uvRotation = undefined;
    state.alphaTest = 0;
    state.maps = undefined;
    state.doubleSided = undefined;
    state.normalScale = undefined;
    state.occlusionStrength = undefined;
    state.emissive = undefined;
    state.parent = undefined;
    state.position = UNPUSHED;
    state.rotation = UNPUSHED;
    state.scale = UNPUSHED;
    state.layers = undefined;
    state.renderOrder = undefined;
    // `remove_object` reparents the old mesh's children to its parent.
    for (const other of this.state.values()) {
      if (other.parent === name) other.parent = undefined;
    }
  }

  /** Upload a compat BufferGeometry once per revision; returns its engine name. */
  private ensureUploadedMesh(geometry: BufferGeometry): string | null {
    const upload = this.engine.upload_mesh;
    if (!upload || !this.engine.set_object_mesh) {
      geometry.lastError = 'engine does not implement upload_mesh/set_object_mesh';
      return null;
    }
    if (geometry.disposed) {
      geometry.lastError = 'geometry is disposed';
      return null;
    }

    const revision = geometry.revision;
    const sent = this.geometries.get(geometry.id);
    if (sent && sent.revision === revision) return sent.name;
    if (this.geometryFailures.get(geometry.id) === revision) return sent?.name ?? null;

    const data = geometry.toUploadData();
    if (!data) {
      this.geometryFailures.set(geometry.id, revision);
      return sent?.name ?? null;
    }

    const name = `compat_geom_${geometry.id}`;
    try {
      upload.call(
        this.engine,
        name,
        data.positions,
        data.normals,
        data.uvs,
        data.indices,
      );
    } catch (error) {
      geometry.lastError = error instanceof Error ? error.message : String(error);
      this.geometryFailures.set(geometry.id, revision);
      return sent?.name ?? null;
    }

    this.geometries.set(geometry.id, { name, revision });
    this.geometryFailures.delete(geometry.id);
    geometry.lastError = '';
    return name;
  }

  /** Free uploaded meshes that no live mesh references any more. */
  private releaseUnusedGeometries(): void {
    if (this.geometries.size === 0) return;
    const used = new Set<string>();
    for (const state of this.state.values()) {
      if (state.meshBinding) used.add(state.meshBinding);
    }
    for (const [id, sent] of [...this.geometries]) {
      if (used.has(sent.name)) continue;
      this.engine.remove_mesh?.(sent.name);
      this.geometries.delete(id);
      this.geometryFailures.delete(id);
    }
  }

  /** Engine meshes currently uploaded on behalf of compat BufferGeometries. */
  geometryCount(): number {
    return this.geometries.size;
  }

  /** Create the engine GPU-instancing group for one `InstancedMesh`. */
  private createInstanced(mesh: InstancedMesh, name: string): void {
    const engine = this.engine;
    const created = engine.create_instanced?.(name, mesh.geometry, mesh.capacity) ?? 0;
    if (created > 0) {
      this.instances.set(name, { count: -1, revision: -1 });
      this.state.set(name, {
        parent: null,
        visible: false,
        color: '',
        position: UNPUSHED,
        rotation: UNPUSHED,
        scale: UNPUSHED,
        geometry: mesh.geometry,
        alphaTest: 0,
      });
    } else {
      // Older engines/fakes without the instancing API: keep a hidden proxy so
      // transforms and parenting still compose, without drawing a box.
      mesh.lastError =
        engine.instance_error?.() || 'engine does not implement the instancing API';
      this.instances.delete(name);
      engine.create_mesh(name, 'box');
      engine.set_visible(name, false);
      this.state.set(name, {
        parent: null,
        visible: false,
        color: '1,1,1',
        position: UNPUSHED,
        rotation: UNPUSHED,
        scale: UNPUSHED,
        geometry: mesh.geometry,
        hidden: true,
      });
    }
    this.owner.set(name, mesh);
    for (const state of this.state.values()) {
      if (state.parent === name) state.parent = undefined;
    }
  }

  /** Recreate the instance group when `mesh.geometry` was reassigned. */
  private recreateInstanced(mesh: InstancedMesh, name: string): void {
    this.engine.remove_object(name);
    this.instances.delete(name);
    this.createInstanced(mesh, name);
  }

  /**
   * Push the local transform when it changed.
   *
   * Positions and scales are compared numerically because `Vector3` has no
   * change notification in three.js either. Rotation is derived from the
   * quaternion in XYZ order, so `rotation.order` never leaks into the engine.
   */
  private syncTransform(object: Object3D, name: string): void {
    const state = this.state.get(name);
    if (!state) return;

    const position = object.position;
    if (!same3(state.position, position.x, position.y, position.z)) {
      this.engine.set_position(name, position.x, position.y, position.z);
      state.position = [position.x, position.y, position.z];
    }

    this.scratchEuler.setFromQuaternion(object.quaternion, 'XYZ', false);
    const rotation = this.scratchEuler;
    if (!same3(state.rotation, rotation.x, rotation.y, rotation.z)) {
      this.engine.set_rotation(name, rotation.x, rotation.y, rotation.z);
      state.rotation = [rotation.x, rotation.y, rotation.z];
    }

    const scale = object.scale;
    if (!same3(state.scale, scale.x, scale.y, scale.z)) {
      this.engine.set_scale(name, scale.x, scale.y, scale.z);
      state.scale = [scale.x, scale.y, scale.z];
    }
  }

  /** Push `Object3D.layers.mask` when it changed (engine filters draws/lights). */
  private syncLayers(object: Object3D, name: string): void {
    const state = this.state.get(name);
    const push = this.engine.set_layers;
    if (!state || !push) return;
    const mask = object.layers.mask >>> 0;
    if (state.layers === mask) return;
    push.call(this.engine, name, mask);
    state.layers = mask;
  }

  /** Push `Object3D.renderOrder` to the engine's stable draw-order sort key. */
  private syncRenderOrder(object: Object3D, name: string): void {
    const state = this.state.get(name);
    const push = this.engine.set_render_order;
    if (!state || !push) return;
    const order = Number.isFinite(object.renderOrder) ? Math.trunc(object.renderOrder) : 0;
    if (state.renderOrder === order) return;
    push.call(this.engine, name, order);
    state.renderOrder = order;
  }

  private syncParent(object: Object3D, name: string): void {
    const parent = object.parent ? engineName(object.parent) : null;
    const state = this.state.get(name);
    if (!state || state.parent === parent) return;

    this.engine.set_parent(name, parent ?? '');
    state.parent = parent;
  }

  /**
   * `Object3D.visible` is inherited in three.js, but the engine's flag is
   * per-node, so the bridge folds the ancestor chain into the value it sends.
   */
  private syncVisibility(object: Object3D, name: string): void {
    const state = this.state.get(name);
    if (!state) return;

    // Meshes draw; lights contribute when visible; group proxies stay hidden.
    const contributes =
      state.hidden === true
        ? false
        : object instanceof Mesh
          ? object.material.visible
          : object instanceof Light;
    const visible = contributes && isEffectivelyVisible(object);
    if (state.visible === visible) return;

    this.engine.set_visible(name, visible);
    state.visible = visible;
  }

  private syncColor(object: Object3D, name: string): void {
    const state = this.state.get(name);
    if (!state) return;

    const color =
      object instanceof Mesh
        ? object.material.color
        : object instanceof Light
          ? object.color
          : null;
    if (!color) return;

    // `material.opacity` rides on the colour alpha, which is exactly what the
    // Rust transparency path consumes (alpha < 1 → blended pass).
    const alpha = object instanceof Mesh ? clamp01(object.material.opacity) : 1;
    const packed = `${color.r},${color.g},${color.b},${alpha}`;
    if (state.color === packed) return;

    this.engine.set_color(name, color.r, color.g, color.b, alpha);
    state.color = packed;
  }

  /**
   * three.js `Mesh.castShadow` → engine per-object `set_cast_shadows`.
   * Instanced groups carry their own flag (`set_instance_cast_shadows`), and
   * lights are shadow sources rather than casters, so both are skipped here.
   */
  private syncCastShadow(object: Object3D, name: string): void {
    const push = this.engine.set_cast_shadows;
    if (!push || !(object instanceof Mesh) || object instanceof InstancedMesh) return;
    const state = this.state.get(name);
    if (!state || state.hidden === true) return;
    const castShadow = Boolean(object.castShadow);
    if (state.castShadow === castShadow) return;
    if (push.call(this.engine, name, castShadow)) state.castShadow = castShadow;
  }

  /** Shade model + PBR/Phong parameters (P1-C5/C6). */
  private syncMaterial(object: Object3D, name: string): void {
    if (!(object instanceof Mesh)) return;
    const state = this.state.get(name);
    if (!state) return;
    const material = object.material;

    if (state.shade !== material.shade) {
      this.engine.set_material?.(name, material.shade);
      state.shade = material.shade;
    }

    if (material instanceof MeshStandardMaterial) {
      if (state.roughness !== material.roughness) {
        this.engine.set_material_roughness?.(name, material.roughness);
        state.roughness = material.roughness;
      }
      if (state.metalness !== material.metalness) {
        this.engine.set_material_metallic?.(name, material.metalness);
        state.metalness = material.metalness;
      }
    } else if (material instanceof MeshPhongMaterial) {
      if (state.shininess !== material.shininess) {
        this.engine.set_material_shininess?.(name, material.shininess);
        state.shininess = material.shininess;
      }
    }

    // three.js `alphaTest` maps onto the engine cutout, which also discards in
    // the shadow/SSAO/DOF depth passes. 0 turns the cutout back off.
    const alphaTest = clamp01(material.alphaTest);
    if (state.alphaTest !== alphaTest) {
      this.engine.set_alpha_cutoff?.(name, alphaTest);
      state.alphaTest = alphaTest;
    }

    const doubleSided = material.side === DoubleSide;
    if (state.doubleSided !== doubleSided) {
      this.engine.set_material_double_sided?.(name, doubleSided);
      state.doubleSided = doubleSided;
    }

    const nx = Number.isFinite(material.normalScale.x) ? material.normalScale.x : 1;
    const ny = Number.isFinite(material.normalScale.y) ? material.normalScale.y : 1;
    if (!state.normalScale || state.normalScale[0] !== nx || state.normalScale[1] !== ny) {
      this.engine.set_material_normal_scale?.(name, nx, ny);
      state.normalScale = [nx, ny];
    }

    const occlusion = clamp01(material.aoMapIntensity);
    if (state.occlusionStrength !== occlusion) {
      this.engine.set_material_occlusion_strength?.(name, occlusion);
      state.occlusionStrength = occlusion;
    }

    const intensity = Number.isFinite(material.emissiveIntensity)
      ? Math.max(0, material.emissiveIntensity)
      : 0;
    const emissive: [number, number, number] = [
      Math.max(0, material.emissive.r * intensity) || 0,
      Math.max(0, material.emissive.g * intensity) || 0,
      Math.max(0, material.emissive.b * intensity) || 0,
    ];
    const lastEmissive = state.emissive;
    if (
      !lastEmissive ||
      lastEmissive[0] !== emissive[0] ||
      lastEmissive[1] !== emissive[1] ||
      lastEmissive[2] !== emissive[2]
    ) {
      this.engine.set_material_emissive?.(name, emissive[0], emissive[1], emissive[2]);
      state.emissive = emissive;
    }
  }

  /**
   * Upload and bind `material.map` when it changed, then push its UV
   * transform (`texture.repeat` / `texture.offset`).
   *
   * A texture is uploaded at most once per version (`needsUpdate` bumps it)
   * and shared by every mesh that references it. Removing the map clears the
   * engine slot; unreferenced uploads are freed at the end of the sync.
   */
  private syncMap(object: Object3D, name: string): void {
    if (!(object instanceof Mesh)) return;
    const state = this.state.get(name);
    if (!state || !this.engine.set_material_texture) return;

    const texture = object.material.map;
    const wanted = texture ? this.ensureTexture(texture) : null;

    if (wanted && wanted !== state.mapName) {
      if (this.engine.set_material_texture(name, wanted)) {
        state.mapName = wanted;
        // A different texture may carry a different repeat/offset/rotation.
        state.uv = undefined;
        state.uvRotation = undefined;
        if (texture) this.syncUvTransform(texture, name, state);
      }
      return;
    }

    // Map removed, texture disposed or upload rejected: drop the old binding.
    if (!wanted && state.mapName) {
      this.engine.clear_material_texture?.(name);
      state.mapName = undefined;
      state.uv = undefined;
      state.uvRotation = undefined;
      return;
    }

    if (texture && wanted && state.mapName === wanted) {
      this.syncUvTransform(texture, name, state);
    }
  }

  /**
   * Bind the secondary PBR maps (`normalMap`, `roughnessMap`, `metalnessMap`,
   * `aoMap`, `emissiveMap`, `alphaMap`) and push each texture's UV transform.
   *
   * Textures are uploaded once per version and shared with the base map path;
   * removing a map clears its engine slot so the shader falls back to neutral.
   */
  private syncMaterialMaps(object: Object3D, name: string): void {
    if (!(object instanceof Mesh)) return;
    const state = this.state.get(name);
    if (!state || !this.engine.set_material_map) return;
    const material = object.material;

    for (const [kind, field] of SECONDARY_MAPS) {
      const texture = material[field];
      const wanted = texture ? this.ensureTexture(texture) : null;
      const current = state.maps?.[kind];

      if (wanted) {
        if (!current || current.name !== wanted) {
          if (this.engine.set_material_map(name, kind, wanted)) {
            state.maps ??= {};
            state.maps[kind] = { name: wanted };
          } else {
            continue;
          }
        }
        const entry = state.maps?.[kind];
        if (entry && entry.name === wanted && texture) {
          this.syncMaterialMapTransform(texture, name, kind, entry);
        }
      } else if (current?.name) {
        if (this.engine.clear_material_map?.(name, kind) !== false) {
          delete state.maps?.[kind];
        }
      }
    }
  }

  /** Push one secondary map's UV transform (center folded into the offset). */
  private syncMaterialMapTransform(
    texture: Texture,
    name: string,
    kind: SecondaryMapKind,
    entry: MapBindingState,
  ): void {
    const push = this.engine.set_material_map_transform;
    if (!push) return;
    const { repeat, offset, rotation, center } = texture;
    const cos = Math.cos(rotation);
    const sin = Math.sin(rotation);
    // Match the renderer's rotation convention and bake three.js's pivot into
    // the affine offset: R(uv - c) * s + c + offset = R(uv) * s + o'.
    const rotatedCenterX = center.x * cos + center.y * sin;
    const rotatedCenterY = center.y * cos - center.x * sin;
    const offsetX = offset.x + center.x - rotatedCenterX * repeat.x;
    const offsetY = offset.y + center.y - rotatedCenterY * repeat.y;
    const next: [number, number, number, number, number] = [
      repeat.x,
      repeat.y,
      offsetX,
      offsetY,
      rotation,
    ];
    const last = entry.transform;
    if (
      last &&
      last[0] === next[0] &&
      last[1] === next[1] &&
      last[2] === next[2] &&
      last[3] === next[3] &&
      last[4] === next[4]
    ) {
      return;
    }
    if (
      push.call(
        this.engine,
        name,
        kind,
        next[0],
        next[1],
        next[2],
        next[3],
        next[4],
      )
    ) {
      entry.transform = next;
    }
  }

  /** Push `uv * repeat + offset` and UV rotation when the texture values changed. */
  private syncUvTransform(texture: Texture, name: string, state: NodeState): void {
    const push = this.engine.set_uv_transform;
    const { repeat, offset, rotation, center } = texture;
    if (push) {
      const last = state.uv;
      if (
        !last ||
        last[0] !== repeat.x ||
        last[1] !== repeat.y ||
        last[2] !== offset.x ||
        last[3] !== offset.y
      ) {
        if (push.call(this.engine, name, repeat.x, repeat.y, offset.x, offset.y)) {
          state.uv = [repeat.x, repeat.y, offset.x, offset.y];
        }
      }
    }
    const pushRotation = this.engine.set_uv_rotation;
    if (pushRotation) {
      const last = state.uvRotation;
      if (
        !last ||
        last[0] !== rotation ||
        last[1] !== center.x ||
        last[2] !== center.y
      ) {
        if (pushRotation.call(this.engine, name, rotation, center.x, center.y)) {
          state.uvRotation = [rotation, center.x, center.y];
        }
      }
    }
  }

  /**
   * Forward geometry/instance changes of one `BatchedMesh` to the engine.
   *
   * Geometries and instances are append-only on the Rust side, so only new
   * entries plus the instances mutated since the last sync are sent. A static
   * batch costs one `revision` compare per frame.
   */
  private syncBatchedMesh(batch: BatchedMesh, name: string): void {
    const state = this.batches.get(name);
    if (!state || state.revision === batch.revision) return;

    const engine = this.engine;
    const addGeometry = engine.batch_add_geometry;
    const addInstance = engine.batch_add_instance;
    const setMatrix = engine.batch_set_instance_matrix;
    const setVisible = engine.batch_set_instance_visible;
    if (!addGeometry || !addInstance) {
      batch.lastError = 'engine does not implement the batch API';
      return;
    }

    while (state.geometryCount < batch.geometryCount) {
      const index = state.geometryCount;
      const source = batch.geometryAt(index);
      const id = addGeometry.call(engine, name, source);
      if (id === undefined || id < 0) {
        batch.lastError = `batch_add_geometry(${source}) failed`;
        state.geometryCount = batch.geometryCount;
        state.revision = batch.revision;
        return;
      }
      state.geometryCount += 1;
    }

    while (state.instanceCount < batch.instanceCount) {
      const index = state.instanceCount;
      const id = addInstance.call(
        engine,
        name,
        batch.instanceGeometryAt(index),
        batch.instanceMatrixAt(index),
      );
      if (id === undefined || id < 0) {
        batch.lastError = `batch_add_instance(${index}) failed`;
        state.instanceCount = batch.instanceCount;
        state.revision = batch.revision;
        return;
      }
      if (!batch.instanceVisibleAt(index)) {
        setVisible?.call(engine, name, id, false);
      }
      state.instanceCount += 1;
    }

    if (setMatrix) {
      for (const id of batch.changedMatrixIds()) {
        if (id >= state.instanceCount) continue;
        const ok = setMatrix.call(engine, name, id, batch.instanceMatrixAt(id));
        if (ok === false) {
          batch.lastError = `batch_set_instance_matrix(${id}) failed`;
          return;
        }
      }
    }
    if (setVisible) {
      for (const id of batch.changedVisibilityIds()) {
        if (id >= state.instanceCount) continue;
        const ok = setVisible.call(engine, name, id, batch.instanceVisibleAt(id));
        if (ok === false) {
          batch.lastError = `batch_set_instance_visible(${id}) failed`;
          return;
        }
      }
    }

    batch.clearChangedInstances();
    batch.lastError = '';
    state.revision = batch.revision;
  }

  /**
   * Forward `InstancedMesh` changes to the engine's GPU-instancing API.
   *
   * Count changes re-send the whole matrix/colour prefix (`set_instance_matrices`
   * + `set_instance_colors`); with a stable count, single-instance edits go
   * through `set_instance_transform` / `set_instance_color` /
   * `set_instance_visible` and fall back to a full buffer push when the engine
   * lacks the per-instance entry point. `castShadow` rides
   * `set_instance_cast_shadows`.
   */
  private syncInstancedMesh(mesh: InstancedMesh, name: string): void {
    const state = this.instances.get(name);
    if (!state) return;
    const engine = this.engine;

    const pushCast = engine.set_instance_cast_shadows;
    if (pushCast && state.castShadow !== mesh.castShadow) {
      if (!pushCast.call(engine, name, mesh.castShadow)) {
        mesh.lastError =
          engine.instance_error?.() || 'set_instance_cast_shadows failed';
        return;
      }
      state.castShadow = mesh.castShadow;
      mesh.lastError = '';
    }

    if (state.revision === mesh.revision) return;

    const pushMatrices = engine.set_instance_matrices;
    const pushColors = engine.set_instance_colors;
    if (!pushMatrices || !pushColors) {
      mesh.lastError = 'engine does not implement the instancing API';
      return;
    }

    const count = mesh.count;
    if (state.count !== count) {
      if (!pushMatrices.call(engine, name, mesh.buildMatrixBuffer(count))) {
        mesh.lastError = engine.instance_error?.() || 'set_instance_matrices failed';
        return;
      }
      if (count > 0 && !pushColors.call(engine, name, mesh.buildColorBuffer(count))) {
        mesh.lastError = engine.instance_error?.() || 'set_instance_colors failed';
        return;
      }
      state.count = count;
      mesh.clearChangedInstances();
      mesh.lastError = '';
      state.revision = mesh.revision;
      return;
    }

    let fullMatrices = false;
    const changedMatrices = mesh.changedMatrixIds().filter((id) => id < count);
    if (changedMatrices.length > 0) {
      const setTransform = engine.set_instance_transform;
      if (!setTransform) {
        fullMatrices = true;
      } else {
        for (const id of changedMatrices) {
          if (!mesh.rawMatrixAt(id, this.scratchMatrix)) {
            fullMatrices = true;
            break;
          }
          this.scratchMatrix.decompose(
            this.scratchPosition,
            this.scratchQuaternion,
            this.scratchScale,
          );
          this.scratchEuler.setFromQuaternion(this.scratchQuaternion, 'XYZ', false);
          const position = this.scratchPosition;
          const rotation = this.scratchEuler;
          const scale = this.scratchScale;
          const ok = setTransform.call(
            engine,
            name,
            id,
            position.x,
            position.y,
            position.z,
            rotation.x,
            rotation.y,
            rotation.z,
            scale.x,
            scale.y,
            scale.z,
          );
          if (!ok) {
            fullMatrices = true;
            break;
          }
        }
      }
    }

    let fullColors = false;
    const changedColors = mesh.changedColorIds().filter((id) => id < count);
    if (changedColors.length > 0) {
      const setColor = engine.set_instance_color;
      if (!setColor) {
        fullColors = true;
      } else {
        for (const id of changedColors) {
          const [r, g, b] = mesh.rawColorAt(id);
          if (!setColor.call(engine, name, id, r, g, b)) {
            fullColors = true;
            break;
          }
        }
      }
    }
    const changedVisibility = mesh.changedVisibilityIds().filter((id) => id < count);
    if (changedVisibility.length > 0) {
      const setVisible = engine.set_instance_visible;
      if (!setVisible) {
        fullColors = true;
      } else {
        for (const id of changedVisibility) {
          if (!setVisible.call(engine, name, id, mesh.getVisibleAt(id))) {
            fullColors = true;
            break;
          }
        }
      }
    }

    if (fullMatrices) {
      if (!pushMatrices.call(engine, name, mesh.buildMatrixBuffer(count))) {
        mesh.lastError = engine.instance_error?.() || 'set_instance_matrices failed';
        return;
      }
    }
    if (fullColors) {
      if (!pushColors.call(engine, name, mesh.buildColorBuffer(count))) {
        mesh.lastError = engine.instance_error?.() || 'set_instance_colors failed';
        return;
      }
    }

    mesh.clearChangedInstances();
    mesh.lastError = '';
    state.revision = mesh.revision;
  }

  /** Upload `texture` once per version and return its engine name. */
  private ensureTexture(texture: Texture): string | null {
    const upload = this.engine.upload_texture;
    if (!upload || texture.disposed) return null;

    const sent = this.textures.get(texture.id);
    if (sent && sent.version === texture.version) return sent.name;
    if (this.textureFailures.get(texture.id) === texture.version) return sent?.name ?? null;

    const pixels = uploadPixels(texture);
    if (!pixels) return sent?.name ?? null;

    const name = `compat_tex_${texture.id}`;
    try {
      upload.call(
        this.engine,
        name,
        pixels.width,
        pixels.height,
        pixels.data,
        wrapModeName(texture.wrapS),
        wrapModeName(texture.wrapT),
        filterModeName(texture.minFilter),
      );
    } catch {
      // Oversized/invalid images keep the previous binding and are not retried
      // until the pixels change again.
      this.textureFailures.set(texture.id, texture.version);
      return sent?.name ?? null;
    }

    this.textures.set(texture.id, { name, version: texture.version });
    this.textureFailures.delete(texture.id);
    return name;
  }

  /** Free engine textures that no live mesh references any more. */
  private releaseUnusedTextures(): void {
    if (this.textures.size === 0) return;
    const used = new Set<string>();
    for (const state of this.state.values()) {
      if (state.mapName) used.add(state.mapName);
      if (state.maps) {
        for (const entry of Object.values(state.maps)) {
          if (entry?.name) used.add(entry.name);
        }
      }
    }
    for (const [id, sent] of [...this.textures]) {
      if (used.has(sent.name)) continue;
      this.engine.remove_texture?.(sent.name);
      this.textures.delete(id);
      this.textureFailures.delete(id);
    }
  }

  /** Engine textures currently uploaded on behalf of compat materials. */
  textureCount(): number {
    return this.textures.size;
  }

  /** Drop every texture and uploaded mesh this bridge uploaded (engine shutdown). */
  dispose(): void {
    for (const sent of this.textures.values()) this.engine.remove_texture?.(sent.name);
    this.textures.clear();
    this.textureFailures.clear();
    for (const sent of this.geometries.values()) this.engine.remove_mesh?.(sent.name);
    this.geometries.clear();
    this.geometryFailures.clear();
    this.batches.clear();
    this.instances.clear();
  }

  /** Intensity, range, cone and direction for engine lights. */
  private syncLight(object: Object3D, name: string): void {
    if (!(object instanceof Light)) return;
    const state = this.state.get(name);
    if (!state) return;

    if (state.intensity !== object.intensity) {
      this.engine.set_light_intensity?.(name, object.intensity);
      state.intensity = object.intensity;
    }

    if (object instanceof PointLight || object instanceof SpotLight) {
      if (state.range !== object.distance) {
        this.engine.set_light_range?.(name, object.distance);
        state.range = object.distance;
      }
    }

    if (object instanceof SpotLight) {
      // three.js `penumbra` widens the smooth falloff inward from `angle`.
      const outer = object.angle;
      const inner = outer * (1 - Math.min(1, Math.max(0, object.penumbra)));
      const innerDegrees = (inner * 180) / Math.PI;
      const outerDegrees = (outer * 180) / Math.PI;
      if (
        !state.cone ||
        state.cone[0] !== innerDegrees ||
        state.cone[1] !== outerDegrees
      ) {
        this.engine.set_light_cone_degrees?.(name, innerDegrees, outerDegrees);
        state.cone = [innerDegrees, outerDegrees];
      }
    }

    if (object instanceof HemisphereLight) {
      const ground = object.groundColor;
      const packed = `${ground.r},${ground.g},${ground.b}`;
      if (state.ground !== packed) {
        this.engine.set_light_ground?.(name, ground.r, ground.g, ground.b);
        state.ground = packed;
      }
    }

    if (object instanceof DirectionalLight || object instanceof SpotLight) {
      this.syncLightDirection(object, name, state);
    }
  }

  /**
   * Turn the three.js `target` position into the engine's **local**
   * direction: the engine rotates `local_direction` by the node's world
   * rotation, so we divide the desired world vector by that rotation.
   */
  private syncLightDirection(
    light: DirectionalLight | SpotLight,
    name: string,
    state: NodeState,
  ): void {
    const from = light.getWorldPosition(new Vector3());
    const to = light.target.getWorldPosition(new Vector3());
    const direction = to.sub(from);
    if (direction.lengthSq() < 1e-12) return;
    direction.normalize();

    const worldRotation = light.getWorldQuaternion(this.scratchQuaternion);
    direction.applyQuaternion(worldRotation.invert());

    if (
      state.direction &&
      same3(state.direction, direction.x, direction.y, direction.z)
    ) {
      return;
    }
    this.engine.set_light_direction?.(name, direction.x, direction.y, direction.z);
    state.direction = [direction.x, direction.y, direction.z];
  }

  private syncAmbient(ambient: [number, number, number]): void {
    if (!this.engine.set_ambient_color) return;
    if (
      this.ambientPushed &&
      same3(this.ambientPushed, ambient[0], ambient[1], ambient[2])
    ) {
      return;
    }
    this.engine.set_ambient_color(ambient[0], ambient[1], ambient[2]);
    this.ambientPushed = [ambient[0], ambient[1], ambient[2]];
  }

  private syncCamera(camera: Camera): void {
    const position = camera.getWorldPosition();
    const direction = camera.getWorldDirection();
    this.engine.set_camera(
      position.x,
      position.y,
      position.z,
      position.x + direction.x,
      position.y + direction.y,
      position.z + direction.z,
    );
    // Orthographic cameras have no FOV; the engine keeps whatever it had.
    const fov = (camera as Camera & { fov?: number }).fov;
    if (typeof fov === 'number' && Number.isFinite(fov)) {
      this.engine.set_camera_fov(fov);
    }
    // The engine filters meshes/instances/lights by active_layers.
    if (this.engine.set_active_layers) {
      const mask = camera.layers.mask >>> 0;
      if (this.activeLayers !== mask) {
        this.engine.set_active_layers(mask);
        this.activeLayers = mask;
      }
    }
  }

  /** Names the engine currently holds on behalf of this bridge. */
  syncedNames(): string[] {
    return [...this.owner.keys()];
  }
}

/** `visible` on this node and every ancestor (three.js semantics). */
function isEffectivelyVisible(object: Object3D): boolean {
  let node: Object3D | null = object;
  while (node) {
    if (!node.visible) return false;
    node = node.parent;
  }
  return true;
}

function same3(last: readonly number[], x: number, y: number, z: number): boolean {
  return last[0] === x && last[1] === y && last[2] === z;
}

function clamp01(value: number): number {
  if (!Number.isFinite(value)) return 1;
  return Math.min(1, Math.max(0, value));
}
