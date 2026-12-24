/**
 * three.js-compatible buffer geometry + generated shapes for the compat layer.
 *
 * A `BufferGeometry` is plain CPU data (typed arrays + index); `CompatBridge`
 * uploads it once per revision through `BoxEngineWasm.upload_mesh()` and binds
 * it to the mesh with `set_object_mesh()`. Shape triangulation, extrusion,
 * lathe and tube generators are pure JavaScript: no GL calls, no WASM growth.
 */

import type { Curve } from './curves.js';
import { Shape } from './curves.js';
import { EventDispatcher } from './events.js';
import { Box3, Sphere } from './geometry.js';
import { Vector2, Vector3 } from './math.js';

const EPSILON = 1e-9;
let nextGeometryId = 1;

export type BufferAttributeArray =
  | Float32Array
  | Uint16Array
  | Uint32Array
  | Uint8Array
  | Int8Array
  | Int16Array
  | Int32Array;

/** Typed array wrapper matching the three.js `BufferAttribute` API subset. */
export class BufferAttribute {
  readonly isBufferAttribute = true;
  readonly array: BufferAttributeArray;
  readonly itemSize: number;
  readonly count: number;
  normalized: boolean;
  name = '';
  private versionValue = 0;

  constructor(array: ArrayLike<number> | BufferAttributeArray, itemSize: number, normalized = false) {
    if (
      ArrayBuffer.isView(array) &&
      !(array instanceof DataView) &&
      !(array instanceof Float64Array)
    ) {
      this.array = array as BufferAttributeArray;
    } else {
      this.array = new Float32Array(array as ArrayLike<number>);
    }
    this.itemSize = Math.max(1, Math.floor(itemSize));
    this.count = Math.floor(this.array.length / this.itemSize);
    this.normalized = normalized;
  }

  get version(): number {
    return this.versionValue;
  }

  /** Set `true` after editing `array`; bumps `version` for bridge diffing. */
  set needsUpdate(value: boolean) {
    if (value === true) this.versionValue += 1;
  }

  getX(index: number): number {
    return this.array[index * this.itemSize] ?? 0;
  }

  getY(index: number): number {
    return this.array[index * this.itemSize + 1] ?? 0;
  }

  getZ(index: number): number {
    return this.array[index * this.itemSize + 2] ?? 0;
  }

  getW(index: number): number {
    return this.array[index * this.itemSize + 3] ?? 0;
  }

  setX(index: number, x: number): this {
    this.array[index * this.itemSize] = x;
    return this;
  }

  setY(index: number, y: number): this {
    this.array[index * this.itemSize + 1] = y;
    return this;
  }

  setZ(index: number, z: number): this {
    this.array[index * this.itemSize + 2] = z;
    return this;
  }

  setW(index: number, w: number): this {
    this.array[index * this.itemSize + 3] = w;
    return this;
  }

  setXY(index: number, x: number, y: number): this {
    const offset = index * this.itemSize;
    this.array[offset] = x;
    this.array[offset + 1] = y;
    return this;
  }

  setXYZ(index: number, x: number, y: number, z: number): this {
    const offset = index * this.itemSize;
    this.array[offset] = x;
    this.array[offset + 1] = y;
    this.array[offset + 2] = z;
    return this;
  }

  setXYZW(index: number, x: number, y: number, z: number, w: number): this {
    const offset = index * this.itemSize;
    this.array[offset] = x;
    this.array[offset + 1] = y;
    this.array[offset + 2] = z;
    this.array[offset + 3] = w;
    return this;
  }
}

export interface UploadableGeometryData {
  positions: Float32Array;
  normals: Float32Array;
  uvs: Float32Array;
  indices: Uint32Array;
}

/**
 * CPU triangle geometry (three.js `BufferGeometry` subset).
 *
 * Supports `position` / `normal` / `uv` attributes plus one index attribute.
 * `revision` increases whenever an attribute, the index or a version changes,
 * so the bridge knows when to re-upload. `dispose()` marks the buffers
 * released; the bridge drops the engine upload and stops drawing the mesh.
 */
export class BufferGeometry extends EventDispatcher {
  readonly isBufferGeometry = true;
  readonly id: number;
  type = 'BufferGeometry';
  name = '';
  userData: Record<string, unknown> = {};
  attributes: Record<string, BufferAttribute> = {};
  index: BufferAttribute | null = null;
  groups: Array<{ start: number; count: number; materialIndex?: number }> = [];
  drawRange = { start: 0, count: Infinity };
  boundingBox: Box3 | null = null;
  boundingSphere: Sphere | null = null;
  disposed = false;
  lastError = '';
  private versionValue = 0;

  constructor() {
    super();
    this.id = nextGeometryId++;
  }

  /** Monotonic change counter (geometry + every attribute/index version). */
  get revision(): number {
    let version = this.versionValue;
    for (const key of Object.keys(this.attributes)) {
      version += this.attributes[key].version;
    }
    if (this.index) version += this.index.version;
    return version;
  }

  setAttribute(name: string, attribute: BufferAttribute): this {
    this.attributes[name] = attribute;
    this.versionValue += 1;
    return this;
  }

  getAttribute(name: string): BufferAttribute | undefined {
    return this.attributes[name];
  }

  hasAttribute(name: string): boolean {
    return Object.prototype.hasOwnProperty.call(this.attributes, name);
  }

  deleteAttribute(name: string): this {
    if (this.hasAttribute(name)) {
      delete this.attributes[name];
      this.versionValue += 1;
    }
    return this;
  }

  setIndex(index: BufferAttribute | number[] | null | undefined): this {
    if (index === null || index === undefined) {
      this.index = null;
    } else if (index instanceof BufferAttribute) {
      this.index = index;
    } else {
      let max = 0;
      for (const value of index) max = Math.max(max, value);
      const array = max > 65535 ? new Uint32Array(index) : new Uint16Array(index);
      this.index = new BufferAttribute(array, 1);
    }
    this.versionValue += 1;
    return this;
  }

  getIndex(): BufferAttribute | null {
    return this.index;
  }

  setFromPoints(points: ReadonlyArray<{ x: number; y: number; z?: number }>): this {
    const array = new Float32Array(points.length * 3);
    for (let i = 0; i < points.length; i += 1) {
      array[i * 3] = points[i].x;
      array[i * 3 + 1] = points[i].y;
      array[i * 3 + 2] = points[i].z ?? 0;
    }
    this.setAttribute('position', new BufferAttribute(array, 3));
    return this;
  }

  /** Area-weighted per-vertex normals (indexed or non-indexed positions). */
  computeVertexNormals(): this {
    const position = this.attributes.position;
    if (!position || position.itemSize !== 3) return this;
    const normals = new Float32Array(position.count * 3);
    const p = position.array;
    const addTriangle = (a: number, b: number, c: number): void => {
      if (a < 0 || b < 0 || c < 0 || a >= position.count || b >= position.count || c >= position.count) {
        return;
      }
      const ax = p[a * 3];
      const ay = p[a * 3 + 1];
      const az = p[a * 3 + 2];
      const abx = p[b * 3] - ax;
      const aby = p[b * 3 + 1] - ay;
      const abz = p[b * 3 + 2] - az;
      const acx = p[c * 3] - ax;
      const acy = p[c * 3 + 1] - ay;
      const acz = p[c * 3 + 2] - az;
      const nx = aby * acz - abz * acy;
      const ny = abz * acx - abx * acz;
      const nz = abx * acy - aby * acx;
      for (const index of [a, b, c]) {
        normals[index * 3] += nx;
        normals[index * 3 + 1] += ny;
        normals[index * 3 + 2] += nz;
      }
    };

    if (this.index) {
      const index = this.index.array;
      for (let i = 0; i + 2 < index.length; i += 3) {
        addTriangle(index[i], index[i + 1], index[i + 2]);
      }
    } else {
      for (let i = 0; i + 2 < position.count; i += 3) {
        addTriangle(i, i + 1, i + 2);
      }
    }

    for (let i = 0; i < position.count; i += 1) {
      const x = normals[i * 3];
      const y = normals[i * 3 + 1];
      const z = normals[i * 3 + 2];
      const length = Math.hypot(x, y, z);
      if (length > 1e-12) {
        normals[i * 3] = x / length;
        normals[i * 3 + 1] = y / length;
        normals[i * 3 + 2] = z / length;
      }
    }
    this.setAttribute('normal', new BufferAttribute(normals, 3));
    return this;
  }

  computeBoundingBox(): Box3 {
    const position = this.attributes.position;
    if (!position || position.itemSize !== 3 || position.count === 0) {
      this.boundingBox = new Box3().makeEmpty();
      return this.boundingBox;
    }
    let minX = Infinity;
    let minY = Infinity;
    let minZ = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    let maxZ = -Infinity;
    const p = position.array;
    for (let i = 0; i < position.count; i += 1) {
      const x = p[i * 3];
      const y = p[i * 3 + 1];
      const z = p[i * 3 + 2];
      minX = Math.min(minX, x);
      minY = Math.min(minY, y);
      minZ = Math.min(minZ, z);
      maxX = Math.max(maxX, x);
      maxY = Math.max(maxY, y);
      maxZ = Math.max(maxZ, z);
    }
    this.boundingBox = new Box3(
      new Vector3(minX, minY, minZ),
      new Vector3(maxX, maxY, maxZ),
    );
    return this.boundingBox;
  }

  computeBoundingSphere(): Sphere {
    const box = this.computeBoundingBox();
    if (box.isEmpty()) {
      this.boundingSphere = new Sphere(new Vector3(), -1);
      return this.boundingSphere;
    }
    const center = new Vector3(
      (box.min.x + box.max.x) / 2,
      (box.min.y + box.max.y) / 2,
      (box.min.z + box.max.z) / 2,
    );
    let radiusSq = 0;
    const position = this.attributes.position;
    if (position && position.itemSize === 3) {
      const p = position.array;
      for (let i = 0; i < position.count; i += 1) {
        const dx = p[i * 3] - center.x;
        const dy = p[i * 3 + 1] - center.y;
        const dz = p[i * 3 + 2] - center.z;
        radiusSq = Math.max(radiusSq, dx * dx + dy * dy + dz * dz);
      }
    }
    this.boundingSphere = new Sphere(center, Math.sqrt(radiusSq));
    return this.boundingSphere;
  }

  /** Mark the geometry released; the bridge drops its engine upload. */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.versionValue += 1;
  }

  /**
   * Convert to the flat arrays `upload_mesh` expects. Returns `null` when the
   * geometry is disposed or has no valid non-empty triangle list.
   */
  toUploadData(): UploadableGeometryData | null {
    this.lastError = '';
    if (this.disposed) {
      this.lastError = 'geometry is disposed';
      return null;
    }
    const position = this.attributes.position;
    if (!position || position.itemSize !== 3 || position.count === 0) {
      this.lastError = 'geometry has no position attribute';
      return null;
    }
    const vertexCount = position.count;
    const positions =
      position.array instanceof Float32Array && position.array.length === vertexCount * 3
        ? position.array
        : new Float32Array(position.array.subarray(0, vertexCount * 3));

    const normal = this.attributes.normal;
    const normals =
      normal && normal.itemSize === 3 && normal.count === vertexCount
        ? normal.array instanceof Float32Array && normal.array.length === vertexCount * 3
          ? normal.array
          : new Float32Array(normal.array.subarray(0, vertexCount * 3))
        : new Float32Array(0);

    const uv = this.attributes.uv;
    const uvs =
      uv && uv.itemSize === 2 && uv.count === vertexCount
        ? uv.array instanceof Float32Array && uv.array.length === vertexCount * 2
          ? uv.array
          : new Float32Array(uv.array.subarray(0, vertexCount * 2))
        : new Float32Array(0);

    let indices: Uint32Array;
    if (this.index) {
      if (this.index.itemSize !== 1 || this.index.count === 0 || this.index.count % 3 !== 0) {
        this.lastError = 'geometry index must be a non-empty multiple of 3';
        return null;
      }
      const source = this.index.array;
      indices = new Uint32Array(this.index.count);
      for (let i = 0; i < indices.length; i += 1) {
        const value = source[i];
        if (!Number.isInteger(value) || value < 0 || value >= vertexCount) {
          this.lastError = `geometry index ${value} is out of range (${vertexCount} vertices)`;
          return null;
        }
        indices[i] = value;
      }
    } else {
      if (vertexCount % 3 !== 0) {
        this.lastError = 'non-indexed geometry positions must be a multiple of 3';
        return null;
      }
      indices = new Uint32Array(vertexCount);
      for (let i = 0; i < vertexCount; i += 1) indices[i] = i;
    }

    return { positions, normals, uvs, indices };
  }
}

// ---------------------------------------------------------------------------
// Shape triangulation helpers (pure 2D)
// ---------------------------------------------------------------------------

function cross2(a: Vector2, b: Vector2, c: Vector2): number {
  return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

function samePoint(a: Vector2, b: Vector2, epsilon = EPSILON): boolean {
  return Math.abs(a.x - b.x) <= epsilon && Math.abs(a.y - b.y) <= epsilon;
}

function signedArea(points: Vector2[]): number {
  let area = 0;
  for (let i = 0; i < points.length; i += 1) {
    const a = points[i];
    const b = points[(i + 1) % points.length];
    area += a.x * b.y - b.x * a.y;
  }
  return area / 2;
}

function orientRing(points: Vector2[], counterClockwise: boolean): Vector2[] {
  const cleaned: Vector2[] = [];
  for (const point of points) {
    const last = cleaned[cleaned.length - 1];
    if (!last || !samePoint(last, point)) cleaned.push(point.clone());
  }
  while (cleaned.length > 1 && samePoint(cleaned[0], cleaned[cleaned.length - 1])) {
    cleaned.pop();
  }
  if (cleaned.length < 3) return [];
  const area = signedArea(cleaned);
  if ((counterClockwise && area < 0) || (!counterClockwise && area > 0)) {
    cleaned.reverse();
  }
  return cleaned;
}

function pointInPolygon(point: Vector2, polygon: Vector2[]): boolean {
  let inside = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i, i += 1) {
    const a = polygon[i];
    const b = polygon[j];
    const intersects =
      a.y > point.y !== b.y > point.y &&
      point.x < ((b.x - a.x) * (point.y - a.y)) / (b.y - a.y || 1e-30) + a.x;
    if (intersects) inside = !inside;
  }
  return inside;
}

function onSegment(a: Vector2, b: Vector2, p: Vector2): boolean {
  return (
    Math.min(a.x, b.x) - EPSILON <= p.x &&
    p.x <= Math.max(a.x, b.x) + EPSILON &&
    Math.min(a.y, b.y) - EPSILON <= p.y &&
    p.y <= Math.max(a.y, b.y) + EPSILON
  );
}

function segmentsIntersect(a: Vector2, b: Vector2, c: Vector2, d: Vector2): boolean {
  const o1 = cross2(a, b, c);
  const o2 = cross2(a, b, d);
  const o3 = cross2(c, d, a);
  const o4 = cross2(c, d, b);
  if (o1 * o2 < -EPSILON * EPSILON && o3 * o4 < -EPSILON * EPSILON) return true;
  if (Math.abs(o1) <= EPSILON && onSegment(a, b, c)) return true;
  if (Math.abs(o2) <= EPSILON && onSegment(a, b, d)) return true;
  if (Math.abs(o3) <= EPSILON && onSegment(c, d, a)) return true;
  if (Math.abs(o4) <= EPSILON && onSegment(c, d, b)) return true;
  return false;
}

function pointInTriangleStrict(p: Vector2, a: Vector2, b: Vector2, c: Vector2): boolean {
  return (
    cross2(a, b, p) > -EPSILON &&
    cross2(b, c, p) > -EPSILON &&
    cross2(c, a, p) > -EPSILON
  );
}

interface TriangulatedShape {
  contour: Vector2[];
  holes: Vector2[][];
  points: Vector2[];
  indices: number[];
}

function earClip(ringInput: number[], points: Vector2[]): number[] {
  const ring = ringInput.slice();
  const output: number[] = [];
  let guard = 0;
  const limit = Math.max(16, ring.length * ring.length + 100);

  while (ring.length > 3 && guard < limit) {
    guard += 1;
    let changed = false;
    for (let i = 0; i < ring.length; i += 1) {
      const prev = ring[(i - 1 + ring.length) % ring.length];
      const curr = ring[i];
      const next = ring[(i + 1) % ring.length];
      const a = points[prev];
      const b = points[curr];
      const c = points[next];
      if (samePoint(a, b) || samePoint(b, c)) {
        ring.splice(i, 1);
        changed = true;
        break;
      }
      const area = cross2(a, b, c);
      if (area <= EPSILON) continue;

      let contains = false;
      for (let k = 0; k < ring.length; k += 1) {
        const index = ring[k];
        if (index === prev || index === curr || index === next) continue;
        const p = points[index];
        if (samePoint(p, a) || samePoint(p, b) || samePoint(p, c)) continue;
        if (pointInTriangleStrict(p, a, b, c)) {
          contains = true;
          break;
        }
      }
      if (contains) continue;

      output.push(prev, curr, next);
      ring.splice(i, 1);
      changed = true;
      break;
    }

    if (!changed) {
      // Drop a zero-area / duplicate vertex so the loop can continue.
      let removed = false;
      for (let i = 0; i < ring.length; i += 1) {
        const prev = ring[(i - 1 + ring.length) % ring.length];
        const curr = ring[i];
        const next = ring[(i + 1) % ring.length];
        const a = points[prev];
        const b = points[curr];
        const c = points[next];
        if (
          samePoint(a, b) ||
          samePoint(b, c) ||
          Math.abs(cross2(a, b, c)) <= EPSILON
        ) {
          ring.splice(i, 1);
          removed = true;
          break;
        }
      }
      if (!removed) break;
    }
  }

  if (ring.length === 3) {
    const [a, b, c] = ring;
    if (cross2(points[a], points[b], points[c]) > EPSILON) output.push(a, b, c);
  }
  return output;
}

function bridgeVisible(
  ring: number[],
  outerIndex: number,
  holeRing: number[],
  holeIndex: number,
  points: Vector2[],
  contour: Vector2[],
  holes: Vector2[][],
  allRings: number[][],
): boolean {
  const p = points[ring[outerIndex]];
  const q = points[holeRing[holeIndex]];
  const midpoint = new Vector2((p.x + q.x) / 2, (p.y + q.y) / 2);
  if (!pointInPolygon(midpoint, contour)) return false;
  for (const hole of holes) {
    if (pointInPolygon(midpoint, hole)) return false;
  }
  for (const candidate of allRings) {
    const length = candidate.length;
    for (let i = 0; i < length; i += 1) {
      const aIndex = candidate[i];
      const bIndex = candidate[(i + 1) % length];
      const a = points[aIndex];
      const b = points[bIndex];
      if (
        samePoint(a, p) ||
        samePoint(b, p) ||
        samePoint(a, q) ||
        samePoint(b, q)
      ) {
        continue;
      }
      if (segmentsIntersect(p, q, a, b)) return false;
    }
  }
  return true;
}

function triangulateShape(contourInput: Vector2[], holesInput: Vector2[][]): TriangulatedShape {
  const contour = orientRing(contourInput, true);
  const holes = holesInput
    .map((hole) => orientRing(hole, false))
    .filter((hole) => hole.length >= 3);
  if (contour.length < 3) {
    return { contour: [], holes: [], points: [], indices: [] };
  }

  const points: Vector2[] = [...contour];
  const holeRings: number[][] = [];
  for (const hole of holes) {
    const start = points.length;
    points.push(...hole);
    holeRings.push(hole.map((_, i) => start + i));
  }

  let ring = contour.map((_, i) => i);
  for (const holeRing of holeRings) {
    let bestOuter = -1;
    let bestHole = -1;
    let bestDistance = Infinity;
    const allRings = [ring, ...holeRings];
    for (let oi = 0; oi < ring.length; oi += 1) {
      const p = points[ring[oi]];
      for (let hj = 0; hj < holeRing.length; hj += 1) {
        const q = points[holeRing[hj]];
        if (samePoint(p, q)) continue;
        const distance = p.distanceToSquared(q);
        if (distance >= bestDistance) continue;
        if (!bridgeVisible(ring, oi, holeRing, hj, points, contour, holes, allRings)) {
          continue;
        }
        bestOuter = oi;
        bestHole = hj;
        bestDistance = distance;
      }
    }
    // Fallback for pathological holes: nearest pair regardless of visibility.
    if (bestOuter === -1) {
      for (let oi = 0; oi < ring.length; oi += 1) {
        for (let hj = 0; hj < holeRing.length; hj += 1) {
          const distance = points[ring[oi]].distanceToSquared(points[holeRing[hj]]);
          if (distance < bestDistance) {
            bestDistance = distance;
            bestOuter = oi;
            bestHole = hj;
          }
        }
      }
    }
    if (bestOuter === -1) continue;
    const rotatedHole = [
      ...holeRing.slice(bestHole),
      ...holeRing.slice(0, bestHole),
      holeRing[bestHole],
    ];
    ring = [
      ...ring.slice(0, bestOuter + 1),
      ...rotatedHole,
      ring[bestOuter],
      ...ring.slice(bestOuter + 1),
    ];
  }

  const indices = earClip(ring, points);
  return { contour, holes, points, indices };
}

interface GeometryBuilder {
  positions: number[];
  normals: number[];
  uvs: number[];
  indices: number[];
}

function createBuilder(): GeometryBuilder {
  return { positions: [], normals: [], uvs: [], indices: [] };
}

function pushVertex(
  builder: GeometryBuilder,
  x: number,
  y: number,
  z: number,
  nx: number,
  ny: number,
  nz: number,
  u: number,
  v: number,
): number {
  const index = builder.positions.length / 3;
  builder.positions.push(x, y, z);
  builder.normals.push(nx, ny, nz);
  builder.uvs.push(u, v);
  return index;
}

function finishGeometry(
  geometry: BufferGeometry,
  builder: GeometryBuilder,
): void {
  geometry.setAttribute(
    'position',
    new BufferAttribute(new Float32Array(builder.positions), 3),
  );
  geometry.setAttribute(
    'normal',
    new BufferAttribute(new Float32Array(builder.normals), 3),
  );
  geometry.setAttribute('uv', new BufferAttribute(new Float32Array(builder.uvs), 2));
  geometry.setIndex(builder.indices);
}

function asShapeArray(shapes: Shape | Shape[]): Shape[] {
  return Array.isArray(shapes) ? shapes : [shapes];
}

/**
 * Flat triangulated shape(s) in the XY plane, facing +Z (three.js
 * `ShapeGeometry`). Holes are supported.
 */
export class ShapeGeometry extends BufferGeometry {
  parameters: { shapes: Shape[]; curveSegments: number };

  constructor(shapes: Shape | Shape[] = new Shape(), curveSegments = 12) {
    super();
    this.type = 'ShapeGeometry';
    const list = asShapeArray(shapes);
    const options = { shapes: list, curveSegments };
    this.parameters = options;
    const builder = createBuilder();
    for (const shape of list) {
      if (!(shape instanceof Shape)) continue;
      const extracted = shape.extractPoints(curveSegments);
      const triangulated = triangulateShape(extracted.shape, extracted.holes);
      if (triangulated.points.length === 0 || triangulated.indices.length === 0) continue;
      const base = builder.positions.length / 3;
      for (const point of triangulated.points) {
        pushVertex(builder, point.x, point.y, 0, 0, 0, 1, point.x, point.y);
      }
      for (let i = 0; i < triangulated.indices.length; i += 3) {
        builder.indices.push(
          base + triangulated.indices[i],
          base + triangulated.indices[i + 1],
          base + triangulated.indices[i + 2],
        );
      }
    }
    finishGeometry(this, builder);
  }
}

export interface ExtrudeGeometryOptions {
  depth?: number;
  steps?: number;
  curveSegments?: number;
  /** Accepted for API parity; flat extrusion only (bevel is not generated). */
  bevelEnabled?: boolean;
  bevelThickness?: number;
  bevelSize?: number;
  bevelSegments?: number;
}

/**
 * Extrude one or more `Shape`s along +Z (`ExtrudeGeometry` subset).
 *
 * Produces front/back caps and side walls with correct outward winding. Holes
 * cut through the extrusion; `steps` subdivides the depth. Bevel fields are
 * accepted in options but not generated (flat end caps).
 */
export class ExtrudeGeometry extends BufferGeometry {
  parameters: {
    shapes: Shape[];
    options: Required<ExtrudeGeometryOptions>;
  };

  constructor(shapes: Shape | Shape[] = new Shape(), options: ExtrudeGeometryOptions = {}) {
    super();
    this.type = 'ExtrudeGeometry';
    const list = asShapeArray(shapes);
    const resolved: Required<ExtrudeGeometryOptions> = {
      depth: Number.isFinite(options.depth) ? (options.depth as number) : 1,
      steps: Math.max(1, Math.floor(options.steps ?? 1)),
      curveSegments: Math.max(1, Math.floor(options.curveSegments ?? 12)),
      bevelEnabled: options.bevelEnabled ?? false,
      bevelThickness: options.bevelThickness ?? 0.2,
      bevelSize: options.bevelSize ?? 0.1,
      bevelSegments: Math.max(1, Math.floor(options.bevelSegments ?? 3)),
    };
    this.parameters = { shapes: list, options: resolved };

    const builder = createBuilder();
    const { depth, steps, curveSegments } = resolved;
    for (const shape of list) {
      if (!(shape instanceof Shape)) continue;
      const extracted = shape.extractPoints(curveSegments);
      const triangulated = triangulateShape(extracted.shape, extracted.holes);
      if (triangulated.points.length === 0 || triangulated.indices.length === 0) continue;

      const frontBase = builder.positions.length / 3;
      for (const point of triangulated.points) {
        pushVertex(builder, point.x, point.y, depth, 0, 0, 1, point.x, point.y);
      }
      const backBase = builder.positions.length / 3;
      for (const point of triangulated.points) {
        pushVertex(builder, point.x, point.y, 0, 0, 0, -1, point.x, point.y);
      }
      for (let i = 0; i < triangulated.indices.length; i += 3) {
        const a = triangulated.indices[i];
        const b = triangulated.indices[i + 1];
        const c = triangulated.indices[i + 2];
        builder.indices.push(frontBase + a, frontBase + b, frontBase + c);
        builder.indices.push(backBase + a, backBase + c, backBase + b);
      }

      const rings = [triangulated.contour, ...triangulated.holes];
      for (const ring of rings) {
        let distance = 0;
        for (let i = 0; i < ring.length; i += 1) {
          const p = ring[i];
          const q = ring[(i + 1) % ring.length];
          const dx = q.x - p.x;
          const dy = q.y - p.y;
          const length = Math.hypot(dx, dy);
          if (length < EPSILON) continue;
          const nx = dy / length;
          const ny = -dx / length;
          for (let step = 0; step < steps; step += 1) {
            const z0 = (depth * step) / steps;
            const z1 = (depth * (step + 1)) / steps;
            const u0 = distance;
            const u1 = distance + length;
            const b0 = pushVertex(builder, p.x, p.y, z0, nx, ny, 0, u0, z0);
            const b1 = pushVertex(builder, q.x, q.y, z0, nx, ny, 0, u1, z0);
            const t1 = pushVertex(builder, q.x, q.y, z1, nx, ny, 0, u1, z1);
            const t0 = pushVertex(builder, p.x, p.y, z1, nx, ny, 0, u0, z1);
            builder.indices.push(b0, b1, t1, b0, t1, t0);
          }
          distance += length;
        }
      }
    }
    finishGeometry(this, builder);
  }
}

/**
 * Surface of revolution around the Y axis (three.js `LatheGeometry`).
 *
 * `points` are `(radius, height)` pairs ordered by increasing Y (as in
 * three.js) so faces point outward from the axis.
 */
export class LatheGeometry extends BufferGeometry {
  parameters: {
    points: Vector2[];
    segments: number;
    phiStart: number;
    phiLength: number;
  };

  constructor(
    points: Vector2[] = [],
    segments = 12,
    phiStart = 0,
    phiLength = Math.PI * 2,
  ) {
    super();
    this.type = 'LatheGeometry';
    const segs = Math.max(1, Math.floor(segments));
    const profile = points.map((point) => new Vector2(point.x, point.y));
    this.parameters = {
      points: profile.map((point) => point.clone()),
      segments: segs,
      phiStart,
      phiLength,
    };
    if (profile.length < 2) {
      finishGeometry(this, createBuilder());
      return;
    }

    const positions: number[] = [];
    const uvs: number[] = [];
    const indices: number[] = [];
    for (let i = 0; i <= segs; i += 1) {
      const phi = phiStart + (i / segs) * phiLength;
      const sin = Math.sin(phi);
      const cos = Math.cos(phi);
      for (let j = 0; j < profile.length; j += 1) {
        const point = profile[j];
        positions.push(point.x * sin, point.y, point.x * cos);
        uvs.push(i / segs, j / (profile.length - 1));
      }
    }
    for (let i = 0; i < segs; i += 1) {
      for (let j = 0; j < profile.length - 1; j += 1) {
        const a = j + i * profile.length;
        const b = a + profile.length;
        const c = b + 1;
        const d = a + 1;
        indices.push(a, b, d, c, d, b);
      }
    }
    this.setAttribute('position', new BufferAttribute(new Float32Array(positions), 3));
    this.setAttribute('uv', new BufferAttribute(new Float32Array(uvs), 2));
    this.setIndex(indices);
    this.computeVertexNormals();
  }
}

/** Tube swept around a 3D curve (three.js `TubeGeometry`). */
export class TubeGeometry extends BufferGeometry {
  parameters: {
    path: Curve<Vector3>;
    tubularSegments: number;
    radius: number;
    radialSegments: number;
    closed: boolean;
  };

  constructor(
    path: Curve<Vector3>,
    tubularSegments = 64,
    radius = 1,
    radialSegments = 8,
    closed = false,
  ) {
    super();
    this.type = 'TubeGeometry';
    const tubular = Math.max(1, Math.floor(tubularSegments));
    const radial = Math.max(1, Math.floor(radialSegments));
    this.parameters = { path, tubularSegments: tubular, radius, radialSegments: radial, closed };
    if (!path || typeof path.getPointAt !== 'function' || typeof path.computeFrenetFrames !== 'function') {
      this.lastError = 'TubeGeometry requires a 3D Curve path';
      finishGeometry(this, createBuilder());
      return;
    }

    const frames = path.computeFrenetFrames(tubular, closed);
    const positions: number[] = [];
    const normals: number[] = [];
    const uvs: number[] = [];
    const indices: number[] = [];
    for (let i = 0; i <= tubular; i += 1) {
      const u = i / tubular;
      const point = path.getPointAt(u);
      const normal = frames.normals[i];
      const binormal = frames.binormals[i];
      for (let j = 0; j <= radial; j += 1) {
        const angle = (j / radial) * Math.PI * 2;
        const sin = Math.sin(angle);
        const cos = -Math.cos(angle);
        const nx = cos * normal.x + sin * binormal.x;
        const ny = cos * normal.y + sin * binormal.y;
        const nz = cos * normal.z + sin * binormal.z;
        const length = Math.hypot(nx, ny, nz) || 1;
        const unx = nx / length;
        const uny = ny / length;
        const unz = nz / length;
        positions.push(point.x + radius * unx, point.y + radius * uny, point.z + radius * unz);
        normals.push(unx, uny, unz);
        uvs.push(u, j / radial);
      }
    }
    for (let j = 1; j <= tubular; j += 1) {
      for (let i = 1; i <= radial; i += 1) {
        const a = (radial + 1) * (j - 1) + (i - 1);
        const b = (radial + 1) * (j - 1) + i;
        const c = (radial + 1) * j + i;
        const d = (radial + 1) * j + (i - 1);
        indices.push(a, b, d, b, c, d);
      }
    }
    this.setAttribute('position', new BufferAttribute(new Float32Array(positions), 3));
    this.setAttribute('normal', new BufferAttribute(new Float32Array(normals), 3));
    this.setAttribute('uv', new BufferAttribute(new Float32Array(uvs), 2));
    this.setIndex(indices);
  }
}
