/**
 * three.js-style `BatchedMesh` for the compatibility layer (P3-3).
 *
 * A batch collects several source geometries (the same string primitive names
 * as `Mesh.geometry`) plus one transform per instance. `CompatBridge` forwards
 * them to the Rust batch API, where every visible instance is baked into one
 * merged mesh and drawn with a single draw call. Like three.js `BatchedMesh`
 * this trades static transforms for draw-call count: changing an instance
 * marks the batch dirty and Rust re-bakes it before the next draw.
 *
 * All instances in a batch share the batch object's material and colour.
 */

import { Mesh } from './Object3D.js';
import { Material, MeshBasicMaterial } from './materials.js';
import { Matrix4 } from './math.js';

interface BatchInstance {
  geometry: number;
  matrix: Float32Array;
  visible: boolean;
}

const MAX_INSTANCES = 100_000;

function identityMatrix(): Float32Array {
  const out = new Float32Array(16);
  out[0] = 1;
  out[5] = 1;
  out[10] = 1;
  out[15] = 1;
  return out;
}

function isFiniteMatrix(elements: ArrayLike<number>): boolean {
  if (elements.length !== 16) return false;
  for (let i = 0; i < 16; i += 1) {
    if (!Number.isFinite(elements[i])) return false;
  }
  return true;
}

export class BatchedMesh extends Mesh {
  readonly isBatchedMesh = true;
  /** The batch itself is a hidden host; geometries live in `geometries`. */
  declare geometry: string;
  /** Maximum number of instances this batch accepts. */
  readonly capacity: number;

  private readonly geometries: string[] = [];
  private readonly instances: BatchInstance[] = [];
  private readonly changedMatrices = new Set<number>();
  private readonly changedVisibility = new Set<number>();
  private revisionValue = 0;
  private disposedValue = false;
  /** Last error reported by the bridge sync; empty when healthy. */
  lastError = '';

  /**
   * Accepts both the façade shorthand `(material?, capacity?)` and the
   * three.js signature `(maxInstanceCount, maxVertexCount, maxIndexCount,
   * material?)`. Vertex/index budgets are advisory here: the Rust batcher
   * derives them from the registered geometries.
   */
  constructor(material?: Material, capacity?: number);
  constructor(
    maxInstanceCount: number,
    maxVertexCount: number,
    maxIndexCount: number,
    material?: Material,
  );
  constructor(
    materialOrMaxInstanceCount: Material | number = new MeshBasicMaterial(),
    capacityOrMaxVertexCount?: number,
    _maxIndexCount?: number,
    material?: Material,
  ) {
    const numeric = typeof materialOrMaxInstanceCount === 'number';
    const resolvedMaterial = numeric
      ? material instanceof Material
        ? material
        : new MeshBasicMaterial()
      : materialOrMaxInstanceCount instanceof Material
        ? materialOrMaxInstanceCount
        : new MeshBasicMaterial();
    const requested = numeric
      ? materialOrMaxInstanceCount
      : (capacityOrMaxVertexCount ?? 16);
    const capacity = Number.isFinite(requested)
      ? Math.min(MAX_INSTANCES, Math.max(1, Math.floor(requested)))
      : 16;
    super('box', resolvedMaterial);
    this.type = 'BatchedMesh';
    this.capacity = capacity;
  }

  /**
   * Register a source geometry (`box`, `sphere`, `plane`, `cylinder`, `cone`,
   * `torus`, `capsule`, or an uploaded mesh name). Returns the geometry id, or
   * `-1` after `dispose()`.
   */
  addGeometry(geometry: string): number {
    if (this.disposedValue || typeof geometry !== 'string' || geometry.length === 0) {
      return -1;
    }
    const id = this.geometries.length;
    this.geometries.push(geometry);
    this.revisionValue += 1;
    return id;
  }

  /**
   * Add an instance of `geometryId` with an optional local matrix (identity
   * when omitted). Returns the instance id, or `-1` when invalid/full.
   */
  addInstance(geometryId: number, matrix?: Matrix4): number {
    if (this.disposedValue) return -1;
    if (
      !Number.isInteger(geometryId) ||
      geometryId < 0 ||
      geometryId >= this.geometries.length
    ) {
      return -1;
    }
    if (this.instances.length >= this.capacity) return -1;

    const elements = new Float32Array(16);
    if (matrix) {
      if (!isFiniteMatrix(matrix.elements)) return -1;
      elements.set(matrix.elements);
    } else {
      elements.set(identityMatrix());
    }
    const id = this.instances.length;
    this.instances.push({ geometry: geometryId, matrix: elements, visible: true });
    this.revisionValue += 1;
    return id;
  }

  /** Replace one instance transform (column-major `Matrix4`). */
  setMatrixAt(instanceId: number, matrix: Matrix4): this {
    if (this.disposedValue) return this;
    const instance = this.instances[instanceId];
    if (!instance || !isFiniteMatrix(matrix.elements)) return this;
    instance.matrix.set(matrix.elements);
    this.changedMatrices.add(instanceId);
    this.revisionValue += 1;
    return this;
  }

  /** Copy one instance transform into `target` (identity when out of range). */
  getMatrixAt(instanceId: number, target = new Matrix4()): Matrix4 {
    const instance = this.instances[instanceId];
    if (!instance) return target.identity();
    target.elements.set(instance.matrix);
    return target;
  }

  /** Show/hide one instance; hidden instances are omitted from the bake. */
  setVisibleAt(instanceId: number, visible: boolean): this {
    if (this.disposedValue) return this;
    const instance = this.instances[instanceId];
    if (!instance || instance.visible === visible) return this;
    instance.visible = visible;
    this.changedVisibility.add(instanceId);
    this.revisionValue += 1;
    return this;
  }

  getVisibleAt(instanceId: number): boolean {
    return this.instances[instanceId]?.visible ?? false;
  }

  get geometryCount(): number {
    return this.geometries.length;
  }

  get instanceCount(): number {
    return this.instances.length;
  }

  /** Release the batch; the bridge drops the engine object on its next sync. */
  dispose(): void {
    if (this.disposedValue) return;
    this.disposedValue = true;
    this.changedMatrices.clear();
    this.changedVisibility.clear();
    this.revisionValue += 1;
  }

  // --- bridge internals --------------------------------------------------

  /** @internal */
  get revision(): number {
    return this.revisionValue;
  }

  /** @internal */
  get disposed(): boolean {
    return this.disposedValue;
  }

  /** @internal */
  geometryAt(index: number): string {
    return this.geometries[index] ?? '';
  }

  /** @internal */
  instanceGeometryAt(index: number): number {
    return this.instances[index]?.geometry ?? -1;
  }

  /** @internal */
  instanceMatrixAt(index: number): Float32Array {
    return this.instances[index]?.matrix ?? identityMatrix();
  }

  /** @internal */
  instanceVisibleAt(index: number): boolean {
    return this.instances[index]?.visible ?? false;
  }

  /** @internal */
  changedMatrixIds(): number[] {
    return [...this.changedMatrices];
  }

  /** @internal */
  changedVisibilityIds(): number[] {
    return [...this.changedVisibility];
  }

  /** @internal */
  clearChangedInstances(): void {
    this.changedMatrices.clear();
    this.changedVisibility.clear();
  }
}
