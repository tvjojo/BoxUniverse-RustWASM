/**
 * three.js-shaped scene graph for the compatibility layer (P1-E1).
 *
 * `Object3D` mirrors three.js semantics: mutable `position` / `rotation` /
 * `quaternion` / `scale`, `add`/`remove` parenting, and the
 * `updateMatrix()` → `updateMatrixWorld()` two-stage update. The euler and
 * quaternion are kept in sync through `onChange` callbacks, exactly as
 * three.js does, so `object.rotation.x = 1` and `object.quaternion` can never
 * disagree.
 *
 * Nothing here talks to WebGL — the bridge (`bridge.ts`) commits the resulting
 * world transforms to `BoxEngineWasm`, which owns the GL context.
 */

import type { Camera } from './cameras.js';
import type { ColorRepresentation } from './color.js';
import { EventDispatcher } from './events.js';
import type { BufferGeometry } from './geometries.js';
import { Layers } from './layers.js';
import { Material, MeshBasicMaterial } from './materials.js';
import { Euler, Matrix4, Quaternion, Vector3 } from './math.js';
import type { WebGLRenderer } from './renderer.js';

let nextId = 1;

const X_AXIS = new Vector3(1, 0, 0);
const Y_AXIS = new Vector3(0, 1, 0);
const Z_AXIS = new Vector3(0, 0, 1);

/** Hook signature for `Object3D.onBeforeRender` / `onAfterRender`. */
export type Object3DRenderHook = (
  renderer: WebGLRenderer,
  scene: Scene,
  camera: Camera,
  geometry: string | BufferGeometry | null,
  material: Material | null,
  group: unknown,
) => void;

/** Base class for everything that can be placed in a scene. */
export class Object3D extends EventDispatcher {
  /** Stable per-page id; also used as the engine object name when `name` is empty. */
  readonly id: number;
  name: string;
  /** Class name, mutable like three.js (`type` is a plain field there). */
  type: string;
  readonly position: Vector3;
  readonly rotation: Euler;
  readonly quaternion: Quaternion;
  readonly scale: Vector3;
  visible: boolean;
  /** Channels this node belongs to; synced to the Rust engine. */
  layers: Layers;
  /** Explicit draw-order key; synced to the engine's stable sort. */
  renderOrder: number;
  /** Free-form user data, matching three.js. */
  userData: Record<string, unknown>;

  parent: Object3D | null = null;
  readonly children: Object3D[] = [];

  readonly matrix = new Matrix4();
  readonly matrixWorld = new Matrix4();

  /** Set `false` to drive `matrix` manually (three.js escape hatch). */
  matrixAutoUpdate = true;
  matrixWorldNeedsUpdate = true;

  constructor(type = 'Object3D') {
    super();
    this.id = nextId++;
    this.type = type;
    this.name = '';
    this.position = new Vector3();
    this.rotation = new Euler();
    this.quaternion = new Quaternion();
    this.scale = new Vector3(1, 1, 1);
    this.visible = true;
    this.layers = new Layers();
    this.renderOrder = 0;
    this.userData = {};

    // two-way euler <-> quaternion sync (see the module docs)
    this.rotation.onChange = () => {
      this.quaternion.setFromEuler(this.rotation, false);
      this.matrixWorldNeedsUpdate = true;
    };
    this.quaternion.onChange = () => {
      this.rotation.setFromQuaternion(this.quaternion, 'XYZ', false);
      this.matrixWorldNeedsUpdate = true;
    };
  }

  // --- hierarchy ---------------------------------------------------------

  add(...objects: Object3D[]): this {
    for (const object of objects) {
      if (object === this) throw new Error('Object3D cannot be added to itself');
      if (object.parent) object.parent.remove(object);
      object.parent = this;
      this.children.push(object);
    }
    return this;
  }

  remove(...objects: Object3D[]): this {
    for (const object of objects) {
      const index = this.children.indexOf(object);
      if (index !== -1) {
        this.children.splice(index, 1);
        object.parent = null;
      }
    }
    return this;
  }

  /** Remove this node from its parent (three.js `removeFromParent`). */
  removeFromParent(): this {
    this.parent?.remove(this);
    return this;
  }

  /** Remove all children (three.js `clear`). */
  clear(): this {
    return this.remove(...this.children);
  }

  /**
   * Reparent `object` under this node while preserving its world transform.
   * Mirrors three.js `Object3D.attach`.
   */
  attach(object: Object3D): this {
    if (object === this) return this;
    this.updateWorldMatrix(true, false);
    object.updateWorldMatrix(true, false);
    const objectWorld = object.matrixWorld.clone();
    if (object.parent) object.parent.remove(object);
    this.add(object);
    const local = this.matrixWorld.clone().invert().multiply(objectWorld);
    local.decompose(object.position, object.quaternion, object.scale);
    object.updateMatrix();
    object.matrixWorldNeedsUpdate = true;
    return this;
  }

  /** Depth-first search by `name` (three.js `getObjectByName`). */
  getObjectByName(name: string): Object3D | undefined {
    if (this.name === name) return this;
    for (const child of this.children) {
      const found = child.getObjectByName(name);
      if (found) return found;
    }
    return undefined;
  }

  /** Depth-first search by arbitrary property (three.js `getObjectByProperty`). */
  getObjectByProperty(name: string, value: unknown): Object3D | undefined {
    if ((this as unknown as Record<string, unknown>)[name] === value) return this;
    for (const child of this.children) {
      const found = child.getObjectByProperty(name, value);
      if (found) return found;
    }
    return undefined;
  }

  traverse(callback: (object: Object3D) => void): void {
    callback(this);
    for (const child of this.children) child.traverse(callback);
  }

  /** Traverse only visible nodes and their descendants. */
  traverseVisible(callback: (object: Object3D) => void): void {
    if (!this.visible) return;
    callback(this);
    for (const child of this.children) child.traverseVisible(callback);
  }

  /** Walk the ancestor chain starting at the parent. */
  traverseAncestors(callback: (object: Object3D) => void): void {
    const parent = this.parent;
    if (parent) {
      callback(parent);
      parent.traverseAncestors(callback);
    }
  }

  // --- transforms --------------------------------------------------------

  /** Compose `matrix` from the local TRS (three.js recomposes every frame). */
  updateMatrix(): void {
    this.matrix.compose(this.position, this.quaternion, this.scale);
    this.matrixWorldNeedsUpdate = true;
  }

  /**
   * Recompute `matrixWorld` for this node and its descendants.
   *
   * @param force - recompute even when the node reports itself clean. The
   * first call after a parent moves must pass `true` down the subtree.
   */
  updateMatrixWorld(force = false): void {
    if (this.matrixAutoUpdate) this.updateMatrix();

    if (this.matrixWorldNeedsUpdate || force) {
      if (this.parent) {
        this.matrixWorld.multiplyMatrices(this.parent.matrixWorld, this.matrix);
      } else {
        this.matrixWorld.copy(this.matrix);
      }
      this.matrixWorldNeedsUpdate = false;
      force = true;
    }

    for (const child of this.children) {
      child.updateMatrixWorld(force);
    }
  }

  /**
   * Update this node's world matrix (and optionally its ancestors/children)
   * without walking the whole tree — three.js `updateWorldMatrix`.
   */
  updateWorldMatrix(updateParents: boolean, updateChildren: boolean): void {
    const parent = this.parent;
    if (updateParents && parent) parent.updateWorldMatrix(true, false);

    if (this.matrixAutoUpdate) this.updateMatrix();
    if (parent === null) {
      this.matrixWorld.copy(this.matrix);
    } else {
      this.matrixWorld.multiplyMatrices(parent.matrixWorld, this.matrix);
    }
    this.matrixWorldNeedsUpdate = false;

    if (updateChildren) {
      for (const child of this.children) child.updateWorldMatrix(false, true);
    }
  }

  getWorldPosition(target = new Vector3()): Vector3 {
    this.updateWorldMatrix(true, false);
    return target.setFromMatrixPosition(this.matrixWorld);
  }

  /** World-space quaternion of this node. */
  getWorldQuaternion(target = new Quaternion()): Quaternion {
    this.updateWorldMatrix(true, false);
    const position = new Vector3();
    const scale = new Vector3();
    const matrix = this.matrixWorld.clone();
    matrix.decompose(position, target, scale);
    return target;
  }

  /** World-space scale of this node (three.js `getWorldScale`). */
  getWorldScale(target = new Vector3()): Vector3 {
    this.updateWorldMatrix(true, false);
    const position = new Vector3();
    const quaternion = new Quaternion();
    this.matrixWorld.decompose(position, quaternion, target);
    return target;
  }

  /** World-space +Z direction of this node (three.js `getWorldDirection`). */
  getWorldDirection(target = new Vector3()): Vector3 {
    this.updateWorldMatrix(true, false);
    const quaternion = this.getWorldQuaternion(new Quaternion());
    return target.set(0, 0, 1).applyQuaternion(quaternion).normalize();
  }

  /** Convert a point from local space to world space. */
  localToWorld(vector: Vector3): Vector3 {
    this.updateWorldMatrix(true, false);
    return vector.applyMatrix4(this.matrixWorld);
  }

  /** Convert a point from world space to local space. */
  worldToLocal(vector: Vector3): Vector3 {
    this.updateWorldMatrix(true, false);
    return vector.applyMatrix4(this.matrixWorld.clone().invert());
  }

  /** Premultiply the local transform by `matrix` (three.js `applyMatrix4`). */
  applyMatrix4(matrix: Matrix4): this {
    this.updateMatrix();
    this.matrix.premultiply(matrix);
    this.matrix.decompose(this.position, this.quaternion, this.scale);
    this.matrixWorldNeedsUpdate = true;
    return this;
  }

  /** Premultiply the local rotation by `quaternion`. */
  applyQuaternion(quaternion: Quaternion): this {
    this.quaternion.premultiply(quaternion);
    return this;
  }

  /** Replace the local rotation from an axis + angle. */
  setRotationFromAxisAngle(axis: Vector3, angle: number): this {
    this.quaternion.setFromAxisAngle(axis, angle);
    return this;
  }

  /** Replace the local rotation from an Euler. */
  setRotationFromEuler(euler: Euler): this {
    this.quaternion.setFromEuler(euler);
    return this;
  }

  /** Replace the local rotation from a quaternion. */
  setRotationFromQuaternion(quaternion: Quaternion): this {
    this.quaternion.copy(quaternion);
    return this;
  }

  /** Replace the local rotation from a Matrix4 (or row-major 3×3 array). */
  setRotationFromMatrix(matrix: Matrix4 | ArrayLike<number>): this {
    if (ArrayBuffer.isView(matrix) || Array.isArray(matrix)) {
      this.quaternion.setFromRotationMatrix(matrix as ArrayLike<number>);
      return this;
    }
    const e = (matrix as Matrix4).elements;
    this.quaternion.setFromRotationMatrix([
      e[0], e[4], e[8],
      e[1], e[5], e[9],
      e[2], e[6], e[10],
    ]);
    return this;
  }

  /** Rotate on an axis in local space. */
  rotateOnAxis(axis: Vector3, angle: number): this {
    const q = new Quaternion().setFromAxisAngle(axis.clone().normalize(), angle);
    this.quaternion.multiply(q);
    return this;
  }

  /** Rotate on an axis in world space. */
  rotateOnWorldAxis(axis: Vector3, angle: number): this {
    const q = new Quaternion().setFromAxisAngle(axis.clone().normalize(), angle);
    this.quaternion.premultiply(q);
    return this;
  }

  rotateX(angle: number): this {
    return this.rotateOnAxis(X_AXIS, angle);
  }

  rotateY(angle: number): this {
    return this.rotateOnAxis(Y_AXIS, angle);
  }

  rotateZ(angle: number): this {
    return this.rotateOnAxis(Z_AXIS, angle);
  }

  /** Translate along an axis in local space. */
  translateOnAxis(axis: Vector3, distance: number): this {
    this.position.add(
      axis.clone().applyQuaternion(this.quaternion).multiplyScalar(distance),
    );
    return this;
  }

  translateX(distance: number): this {
    return this.translateOnAxis(X_AXIS, distance);
  }

  translateY(distance: number): this {
    return this.translateOnAxis(Y_AXIS, distance);
  }

  translateZ(distance: number): this {
    return this.translateOnAxis(Z_AXIS, distance);
  }

  /**
   * Called by `WebGLRenderer.render()` before the scene is synced to the
   * engine; override or assign it to update this node per frame.
   */
  onBeforeRender(
    _renderer: WebGLRenderer,
    _scene: Scene,
    _camera: Camera,
    _geometry: string | BufferGeometry | null,
    _material: Material | null,
    _group: unknown,
  ): void {}

  /** Called by `WebGLRenderer.render()` after the engine draw call. */
  onAfterRender(
    _renderer: WebGLRenderer,
    _scene: Scene,
    _camera: Camera,
    _geometry: string | BufferGeometry | null,
    _material: Material | null,
    _group: unknown,
  ): void {}

  /** Force the whole subtree to recompute on the next update. */
  markWorldDirty(): void {
    this.matrixWorldNeedsUpdate = true;
    for (const child of this.children) child.markWorldDirty();
  }

  /**
   * Rotate so local -Z points at `target` (three.js `Object3D.lookAt`).
   *
   * Accepts a world-space point or another object. Parent rotations are
   * divided out so the result is correct inside a hierarchy.
   */
  lookAt(target: Vector3 | Object3D): void {
    const targetPosition =
      target instanceof Object3D ? target.getWorldPosition(new Vector3()) : target;
    const eye = this.getWorldPosition(new Vector3());
    const direction = targetPosition.clone().sub(eye);
    if (direction.lengthSq() < 1e-12) return;
    direction.normalize();

    const z = direction.clone().multiplyScalar(-1);
    let x = new Vector3(0, 1, 0).cross(z);
    if (x.lengthSq() < 1e-8) x = new Vector3(1, 0, 0).cross(z);
    x.normalize();
    const y = z.clone().cross(x);

    // Row-major 3×3 basis, the layout `setFromRotationMatrix` consumes.
    const rotation = [
      x.x, y.x, z.x,
      x.y, y.y, z.y,
      x.z, y.z, z.z,
    ];
    const worldQuaternion = new Quaternion().setFromRotationMatrix(rotation);
    if (this.parent) {
      const parentQuaternion = this.parent.getWorldQuaternion(new Quaternion());
      worldQuaternion.premultiply(parentQuaternion.invert());
    }
    this.quaternion.copy(worldQuaternion);
  }
}

/** Plain container (three.js `Group`). */
export class Group extends Object3D {
  constructor() {
    super('Group');
  }
}

/** Root of a scene (three.js `Scene`). */
export class Scene extends Object3D {
  /**
   * Clear colour (linear RGB 0..1) or `null` to use the renderer's clear
   * colour — same precedence as three.js.
   */
  background: [number, number, number] | null = null;

  constructor() {
    super('Scene');
    this.name = 'Scene';
  }
}

/** Drawable node (three.js `Mesh`). */
export class Mesh extends Object3D {
  /**
   * Engine primitive (`box` | `sphere` | `plane` | `cylinder` | `cone` |
   * `torus` | `capsule`) or a `BufferGeometry` generated by the compat layer.
   * Assigning a new value takes effect on the next sync.
   */
  geometry: string | BufferGeometry;
  material: Material;
  castShadow = false;
  receiveShadow = false;
  /** Last bridge-side geometry error (empty when healthy). */
  lastError = '';

  constructor(
    geometry: string | BufferGeometry = 'box',
    colorOrMaterial: ColorRepresentation | Material = 0xffffff,
  ) {
    super('Mesh');
    this.geometry = geometry;
    this.material =
      colorOrMaterial instanceof Material
        ? colorOrMaterial
        : new MeshBasicMaterial({ color: colorOrMaterial });
  }

  /** Linear RGB of `material.color` (legacy shorthand used by the bridge). */
  get color(): [number, number, number] {
    return this.material.color.toArray();
  }

  set color(value: ColorRepresentation) {
    this.material.color.set(value);
  }
}
