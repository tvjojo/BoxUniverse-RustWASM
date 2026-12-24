/**
 * three.js-style `InstancedMesh` for the compatibility layer.
 *
 * Every instance shares the mesh's geometry, material and group colour, while
 * owning its own transform, tint and visibility. `CompatBridge` forwards the
 * group to the Rust GPU-instancing API (`create_instanced`), so the entire
 * group is drawn in one instanced draw call. Per-instance matrix / tint /
 * visibility mutations sync incrementally; a `count` change re-sends the
 * buffers.
 *
 * Capacity is fixed at construction (clamped to `MAX_INSTANCES = 100_000`,
 * the compat ceiling; the engine itself allows 500 000). Replacing
 * `geometry` recreates the engine group on the next sync.
 */

import { Color, type ColorRepresentation } from './color.js';
import { Material, MeshBasicMaterial } from './materials.js';
import { Matrix4 } from './math.js';
import { Mesh } from './Object3D.js';

const MAX_INSTANCES = 100_000;
const DEFAULT_COUNT = 16;

function isFiniteMatrix(elements: ArrayLike<number>): boolean {
  if (elements.length !== 16) return false;
  for (let i = 0; i < 16; i += 1) {
    if (!Number.isFinite(elements[i])) return false;
  }
  return true;
}

function identityMatrix(): Float32Array {
  const out = new Float32Array(16);
  out[0] = 1;
  out[5] = 1;
  out[10] = 1;
  out[15] = 1;
  return out;
}

export class InstancedMesh extends Mesh {
  readonly isInstancedMesh = true;
  /** Instancing only supports the engine primitive names. */
  declare geometry: string;
  /** Maximum number of instances this mesh can hold. */
  readonly capacity: number;

  private readonly matrices: Float32Array;
  private readonly colors: Float32Array;
  private readonly visibility: Uint8Array;
  private countValue: number;
  private revisionValue = 0;
  private disposedValue = false;
  private readonly changedMatrices = new Set<number>();
  private readonly changedColors = new Set<number>();
  private readonly changedVisibility = new Set<number>();
  /** Last error reported by the bridge sync; empty when healthy. */
  lastError = '';

  constructor(
    geometry = 'box',
    materialOrColor: Material | ColorRepresentation = 0xffffff,
    count = DEFAULT_COUNT,
  ) {
    const material =
      materialOrColor instanceof Material ? materialOrColor : new MeshBasicMaterial({ color: materialOrColor });
    super(geometry, material);

    const requested = Number.isFinite(count) ? Math.floor(count) : DEFAULT_COUNT;
    this.capacity = Math.min(MAX_INSTANCES, Math.max(1, requested));
    this.countValue = Math.min(this.capacity, Math.max(0, requested));

    this.matrices = new Float32Array(this.capacity * 16);
    const identity = identityMatrix();
    for (let index = 0; index < this.capacity; index += 1) {
      this.matrices.set(identity, index * 16);
    }
    this.colors = new Float32Array(this.capacity * 3).fill(1);
    this.visibility = new Uint8Array(this.capacity).fill(1);
    this.type = 'InstancedMesh';
  }

  /** Number of instances drawn (`0..capacity`). */
  get count(): number {
    return this.countValue;
  }

  set count(value: number) {
    if (this.disposedValue || !Number.isFinite(value)) return;
    const next = Math.min(this.capacity, Math.max(0, Math.floor(value)));
    if (next === this.countValue) return;
    this.countValue = next;
    this.revisionValue += 1;
  }

  /** Replace one instance transform (column-major `Matrix4`). */
  setMatrixAt(index: number, matrix: Matrix4): this {
    if (this.disposedValue) return this;
    if (
      !Number.isInteger(index) ||
      index < 0 ||
      index >= this.capacity ||
      !matrix ||
      !isFiniteMatrix(matrix.elements)
    ) {
      return this;
    }
    this.matrices.set(matrix.elements, index * 16);
    this.changedMatrices.add(index);
    this.revisionValue += 1;
    return this;
  }

  /** Copy one instance transform into `target` (identity when out of range). */
  getMatrixAt(index: number, target = new Matrix4()): Matrix4 {
    if (!Number.isInteger(index) || index < 0 || index >= this.capacity) {
      return target.identity();
    }
    target.elements.set(this.matrices.subarray(index * 16, index * 16 + 16));
    return target;
  }

  /** Set one instance tint (linear RGB `Color`, hex/string or RGB tuple). */
  setColorAt(index: number, color: Color | ColorRepresentation): this {
    if (this.disposedValue) return this;
    if (!Number.isInteger(index) || index < 0 || index >= this.capacity) return this;
    const resolved = color instanceof Color ? color : new Color(color);
    const offset = index * 3;
    const r = resolved.r;
    const g = resolved.g;
    const b = resolved.b;
    if (!Number.isFinite(r) || !Number.isFinite(g) || !Number.isFinite(b)) return this;
    if (
      this.colors[offset] === r &&
      this.colors[offset + 1] === g &&
      this.colors[offset + 2] === b
    ) {
      return this;
    }
    this.colors[offset] = r;
    this.colors[offset + 1] = g;
    this.colors[offset + 2] = b;
    this.changedColors.add(index);
    this.revisionValue += 1;
    return this;
  }

  /** Copy one instance tint into `target` (white when out of range). */
  getColorAt(index: number, target = new Color()): Color {
    if (!Number.isInteger(index) || index < 0 || index >= this.capacity) {
      return target.setRGB(1, 1, 1);
    }
    const offset = index * 3;
    return target.setRGB(this.colors[offset], this.colors[offset + 1], this.colors[offset + 2]);
  }

  /** Show/hide one instance without touching its transform. */
  setVisibleAt(index: number, visible: boolean): this {
    if (this.disposedValue) return this;
    if (!Number.isInteger(index) || index < 0 || index >= this.capacity) return this;
    const next = visible ? 1 : 0;
    if (this.visibility[index] === next) return this;
    this.visibility[index] = next;
    this.changedVisibility.add(index);
    this.revisionValue += 1;
    return this;
  }

  getVisibleAt(index: number): boolean {
    if (!Number.isInteger(index) || index < 0 || index >= this.capacity) return false;
    return this.visibility[index] === 1;
  }

  /** Release the group; the bridge drops the engine object on its next sync. */
  dispose(): void {
    if (this.disposedValue) return;
    this.disposedValue = true;
    this.changedMatrices.clear();
    this.changedColors.clear();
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
  buildMatrixBuffer(count = this.countValue): Float32Array {
    return this.matrices.slice(0, Math.max(0, count) * 16);
  }

  /** @internal — `rgb` + visibility alpha per instance (engine tint layout). */
  buildColorBuffer(count = this.countValue): Float32Array {
    const size = Math.max(0, count);
    const out = new Float32Array(size * 4);
    for (let index = 0; index < size; index += 1) {
      const c = index * 3;
      const o = index * 4;
      out[o] = this.colors[c];
      out[o + 1] = this.colors[c + 1];
      out[o + 2] = this.colors[c + 2];
      out[o + 3] = this.visibility[index] === 1 ? 1 : 0;
    }
    return out;
  }

  /** @internal */
  rawColorAt(index: number): [number, number, number] {
    const offset = index * 3;
    return [this.colors[offset], this.colors[offset + 1], this.colors[offset + 2]];
  }

  /** @internal */
  rawMatrixAt(index: number, target: Matrix4): boolean {
    if (index < 0 || index >= this.capacity) return false;
    target.elements.set(this.matrices.subarray(index * 16, index * 16 + 16));
    return true;
  }

  /** @internal */
  changedMatrixIds(): number[] {
    return [...this.changedMatrices];
  }

  /** @internal */
  changedColorIds(): number[] {
    return [...this.changedColors];
  }

  /** @internal */
  changedVisibilityIds(): number[] {
    return [...this.changedVisibility];
  }

  /** @internal */
  clearChangedInstances(): void {
    this.changedMatrices.clear();
    this.changedColors.clear();
    this.changedVisibility.clear();
  }
}
