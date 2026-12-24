import { afterEach, describe, expect, it } from 'vitest';
import {
  Box3,
  BufferAttribute,
  BufferGeometry,
  CatmullRomCurve3,
  CompatBridge,
  ExtrudeGeometry,
  LatheGeometry,
  LineCurve3,
  Mesh,
  Path,
  PerspectiveCamera,
  Scene,
  Shape,
  ShapeGeometry,
  TubeGeometry,
  Vector2,
  Vector3,
  WebGLRenderer,
} from '../src/compat';
import type { BoxEngine, RendererEngine } from '../src/compat';

class RecordingEngine implements RendererEngine, BoxEngine {
  readonly objects = new Map<string, { meshType: string; visible: boolean }>();
  readonly meshTypes = new Map<string, string>();
  readonly bindings = new Map<string, string>();
  readonly removedMeshes: string[] = [];
  readonly calls: string[] = [];
  readonly uploaded = new Map<
    string,
    {
      uploads: number;
      positions: Float32Array;
      normals: Float32Array;
      uvs: Float32Array;
      indices: Uint32Array;
    }
  >();
  frames = 0;
  private nextSlot = 1;

  create_mesh(name: string, meshType: string): number {
    this.objects.set(name, { meshType, visible: true });
    this.meshTypes.set(name, meshType);
    this.calls.push(`create_mesh:${name}:${meshType}`);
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
    this.calls.push(`set_visible:${name}:${visible}`);
    return Boolean(object);
  }
  set_parent(): boolean {
    return true;
  }
  remove_object(name: string): boolean {
    this.bindings.delete(name);
    this.objects.delete(name);
    this.meshTypes.delete(name);
    this.calls.push(`remove_object:${name}`);
    return true;
  }
  has_object(name: string): boolean {
    return this.objects.has(name);
  }
  set_camera(): void {}
  set_camera_fov(): void {}
  initialize(): void {}
  render(): void {
    this.frames += 1;
  }
  resize(): void {}
  set_demo(): void {}
  dispose(): void {}
  set_clear_color(): void {}
  upload_mesh(
    name: string,
    positions: Float32Array,
    normals: Float32Array,
    uvs: Float32Array,
    indices: Uint32Array,
  ): number {
    const previous = this.uploaded.get(name);
    this.uploaded.set(name, {
      uploads: (previous?.uploads ?? 0) + 1,
      positions: new Float32Array(positions),
      normals: new Float32Array(normals),
      uvs: new Float32Array(uvs),
      indices: new Uint32Array(indices),
    });
    this.calls.push(`upload_mesh:${name}`);
    return this.nextSlot++;
  }
  set_object_mesh(object: string, mesh: string): boolean {
    if (!this.objects.has(object) || !this.uploaded.has(mesh)) return false;
    this.bindings.set(object, mesh);
    this.calls.push(`set_object_mesh:${object}:${mesh}`);
    return true;
  }
  clear_object_mesh(object: string): boolean {
    this.bindings.delete(object);
    this.calls.push(`clear_object_mesh:${object}`);
    return true;
  }
  remove_mesh(name: string): boolean {
    if (!this.uploaded.has(name)) return false;
    this.uploaded.delete(name);
    this.removedMeshes.push(name);
    this.calls.push(`remove_mesh:${name}`);
    return true;
  }
}

function fakeCanvas(): HTMLCanvasElement {
  return { id: 'stage', width: 300, height: 150, style: {} } as unknown as HTMLCanvasElement;
}

function squareShape(size = 2): Shape {
  const half = size / 2;
  return new Shape()
    .moveTo(-half, -half)
    .lineTo(half, -half)
    .lineTo(half, half)
    .lineTo(-half, half)
    .closePath();
}

function triangleGeometry(): BufferGeometry {
  const geometry = new BufferGeometry();
  geometry.setAttribute(
    'position',
    new BufferAttribute(new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]), 3),
  );
  geometry.setIndex([0, 1, 2]);
  geometry.computeVertexNormals();
  return geometry;
}

function triangleArea(
  positions: ArrayLike<number>,
  indices: ArrayLike<number>,
): number {
  let sum = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const a = indices[i] * 3;
    const b = indices[i + 1] * 3;
    const c = indices[i + 2] * 3;
    const abx = positions[b] - positions[a];
    const aby = positions[b + 1] - positions[a + 1];
    const acx = positions[c] - positions[a];
    const acy = positions[c + 1] - positions[a + 1];
    sum += Math.abs(abx * acy - aby * acx) / 2;
  }
  return sum;
}

function signedVolume(positions: ArrayLike<number>, indices: ArrayLike<number>): number {
  let volume = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const a = indices[i] * 3;
    const b = indices[i + 1] * 3;
    const c = indices[i + 2] * 3;
    const ax = positions[a];
    const ay = positions[a + 1];
    const az = positions[a + 2];
    const bx = positions[b];
    const by = positions[b + 1];
    const bz = positions[b + 2];
    const cx = positions[c];
    const cy = positions[c + 1];
    const cz = positions[c + 2];
    // dot(a, cross(b, c)) / 6
    const crossX = by * cz - bz * cy;
    const crossY = bz * cx - bx * cz;
    const crossZ = bx * cy - by * cx;
    volume += (ax * crossX + ay * crossY + az * crossZ) / 6;
  }
  return volume;
}

afterEach(() => {
  // nothing global is set by these tests
});

describe('compat BufferAttribute and BufferGeometry', () => {
  it('reads/writes BufferAttribute values and tracks needsUpdate versions', () => {
    const attribute = new BufferAttribute(new Float32Array([1, 2, 3, 4, 5, 6]), 3);
    expect(attribute.isBufferAttribute).toBe(true);
    expect(attribute.count).toBe(2);
    expect(attribute.itemSize).toBe(3);
    expect([attribute.getX(0), attribute.getY(0), attribute.getZ(0)]).toEqual([1, 2, 3]);
    expect([attribute.getX(1), attribute.getY(1), attribute.getZ(1)]).toEqual([4, 5, 6]);
    expect(attribute.version).toBe(0);

    attribute.setX(0, 10).setY(0, 20).setZ(0, 30);
    expect(attribute.array[0]).toBe(10);
    expect(attribute.array[1]).toBe(20);
    expect(attribute.array[2]).toBe(30);
    attribute.setXYZ(1, 7, 8, 9);
    expect([attribute.getX(1), attribute.getY(1), attribute.getZ(1)]).toEqual([7, 8, 9]);
    attribute.setXY(0, 11, 12);
    expect([attribute.getX(0), attribute.getY(0)]).toEqual([11, 12]);
    expect(attribute.version).toBe(0);
    attribute.needsUpdate = true;
    expect(attribute.version).toBe(1);
    attribute.needsUpdate = false;
    expect(attribute.version).toBe(1);
    attribute.needsUpdate = true;
    expect(attribute.version).toBe(2);

    const rgba = new BufferAttribute(new Float32Array([1, 2, 3, 4]), 4);
    expect(rgba.getW(0)).toBe(4);
    rgba.setXYZW(0, 5, 6, 7, 8);
    expect([rgba.getX(0), rgba.getY(0), rgba.getZ(0), rgba.getW(0)]).toEqual([5, 6, 7, 8]);

    const copied = new BufferAttribute([1, 2, 3, 4, 5, 6], 2);
    expect(copied.array).toBeInstanceOf(Float32Array);
    expect(copied.count).toBe(3);
    expect([copied.getX(2), copied.getY(2)]).toEqual([5, 6]);
  });

  it('manages attributes, index buffers and revision counters', () => {
    const geometry = new BufferGeometry();
    expect(geometry.isBufferGeometry).toBe(true);
    expect(geometry.type).toBe('BufferGeometry');
    expect(geometry.id).toBeGreaterThan(0);
    expect(geometry.revision).toBe(0);

    const position = new BufferAttribute(new Float32Array(9), 3);
    geometry.setAttribute('position', position);
    expect(geometry.hasAttribute('position')).toBe(true);
    expect(geometry.getAttribute('position')).toBe(position);
    expect(geometry.revision).toBe(1);

    const uv = new BufferAttribute(new Float32Array(6), 2);
    geometry.setAttribute('uv', uv);
    expect(geometry.revision).toBe(2);
    geometry.deleteAttribute('uv');
    expect(geometry.hasAttribute('uv')).toBe(false);
    expect(geometry.revision).toBe(3);
    geometry.deleteAttribute('missing');
    expect(geometry.revision).toBe(3);

    geometry.setIndex([0, 1, 2]);
    expect(geometry.getIndex()).toBeInstanceOf(BufferAttribute);
    expect(geometry.getIndex()!.array).toBeInstanceOf(Uint16Array);
    expect(geometry.getIndex()!.count).toBe(3);
    expect(geometry.revision).toBe(4);

    geometry.setIndex([0, 1, 70000]);
    expect(geometry.getIndex()!.array).toBeInstanceOf(Uint32Array);
    const manualIndex = new BufferAttribute(new Uint32Array([0, 2, 1]), 1);
    geometry.setIndex(manualIndex);
    expect(geometry.getIndex()).toBe(manualIndex);
    geometry.setIndex(null);
    expect(geometry.getIndex()).toBeNull();

    const before = geometry.revision;
    position.needsUpdate = true;
    expect(geometry.revision).toBe(before + 1);
    geometry.setFromPoints([{ x: 0, y: 0, z: 0 }, { x: 1, y: 0, z: 0 }, { x: 0, y: 1, z: 0 }]);
    expect(geometry.getAttribute('position')!.count).toBe(3);

    const disposeRevision = geometry.revision;
    geometry.dispose();
    expect(geometry.disposed).toBe(true);
    expect(geometry.revision).toBeGreaterThan(disposeRevision);
    const afterDispose = geometry.revision;
    geometry.dispose();
    expect(geometry.revision).toBe(afterDispose);
    expect(geometry.toUploadData()).toBeNull();
    expect(geometry.lastError).toContain('disposed');
  });

  it('computes normals, bounds, upload data and validates invalid geometry', () => {
    const geometry = new BufferGeometry().setFromPoints([
      { x: 0, y: 0, z: 0 },
      { x: 1, y: 0, z: 0 },
      { x: 0, y: 1, z: 0 },
    ]);
    geometry.setIndex([0, 1, 2]);
    geometry.computeVertexNormals();
    const normal = geometry.getAttribute('normal')!;
    for (let i = 0; i < 3; i += 1) {
      expect(normal.getX(i)).toBeCloseTo(0, 6);
      expect(normal.getY(i)).toBeCloseTo(0, 6);
      expect(normal.getZ(i)).toBeCloseTo(1, 6);
    }

    const box = geometry.computeBoundingBox();
    expect(box.min.toArray()).toEqual([0, 0, 0]);
    expect(box.max.toArray()).toEqual([1, 1, 0]);
    const sphere = geometry.computeBoundingSphere();
    expect(sphere.center.x).toBeCloseTo(0.5, 6);
    expect(sphere.center.y).toBeCloseTo(0.5, 6);
    expect(sphere.radius).toBeCloseTo(Math.SQRT1_2, 6);

    const data = geometry.toUploadData()!;
    expect(data.positions).toBeInstanceOf(Float32Array);
    expect(data.positions.length).toBe(9);
    expect(data.normals.length).toBe(9);
    expect(data.uvs.length).toBe(0);
    expect(data.indices).toBeInstanceOf(Uint32Array);
    expect(Array.from(data.indices)).toEqual([0, 1, 2]);

    // Non-indexed geometry generates sequential indices.
    const nonIndexed = new BufferGeometry().setFromPoints([
      { x: 0, y: 0, z: 0 },
      { x: 1, y: 0, z: 0 },
      { x: 0, y: 1, z: 0 },
    ]);
    nonIndexed.computeVertexNormals();
    expect(Array.from(nonIndexed.toUploadData()!.indices)).toEqual([0, 1, 2]);
    const notTriangles = new BufferGeometry().setFromPoints([
      { x: 0, y: 0, z: 0 },
      { x: 1, y: 0, z: 0 },
      { x: 0, y: 1, z: 0 },
      { x: 1, y: 1, z: 0 },
    ]);
    expect(notTriangles.toUploadData()).toBeNull();

    const badIndex = new BufferGeometry().setFromPoints([
      { x: 0, y: 0, z: 0 },
      { x: 1, y: 0, z: 0 },
      { x: 0, y: 1, z: 0 },
    ]);
    badIndex.setIndex([0, 1, 5]);
    expect(badIndex.toUploadData()).toBeNull();
    expect(badIndex.lastError).toContain('out of range');
    badIndex.setIndex([0, 1]);
    expect(badIndex.toUploadData()).toBeNull();
    expect(badIndex.lastError).toContain('multiple of 3');

    const empty = new BufferGeometry();
    expect(empty.toUploadData()).toBeNull();
    expect(empty.computeBoundingBox().isEmpty()).toBe(true);
    expect(empty.computeBoundingSphere().radius).toBe(-1);
  });
});

describe('compat Shape, ShapeGeometry and ExtrudeGeometry', () => {
  it('samples Shape outlines, holes, absarc and absellipse', () => {
    const shape = squareShape(2);
    expect(shape.type).toBe('Shape');
    const extracted = shape.extractPoints(4);
    expect(extracted.shape).toHaveLength(4);
    expect(extracted.shape.map((p) => [p.x, p.y])).toEqual([
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ]);
    expect(extracted.holes).toEqual([]);

    const hole = new Path();
    hole.absarc(0, 0, 0.5, 0, Math.PI * 2, true);
    expect(hole.curves).toHaveLength(1);
    expect(hole.curves[0].getPoint(0).x).toBeCloseTo(0.5, 6);
    shape.holes.push(hole);
    const withHole = shape.extractPoints(8);
    expect(withHole.holes).toHaveLength(1);
    expect(withHole.holes[0].length).toBeGreaterThanOrEqual(8);
    for (const point of withHole.holes[0]) {
      expect(Math.hypot(point.x, point.y)).toBeCloseTo(0.5, 5);
    }
    expect(shape.getPointsHoles(6)[0].length).toBeGreaterThanOrEqual(6);

    const arcPath = new Path();
    arcPath.lineTo(3, 0).absarc(2, 0, 1, 0, Math.PI, false);
    expect(arcPath.curves).toHaveLength(2);
    expect(arcPath.curves[0].getPoint(0).toArray()).toEqual([0, 0]);
    expect(arcPath.curves[0].getPoint(1).x).toBeCloseTo(3, 6);
    expect(arcPath.currentPoint.x).toBeCloseTo(1, 6);
    expect(arcPath.currentPoint.y).toBeCloseTo(0, 6);

    // An arc starting away from currentPoint inserts a connecting line.
    const joined = new Path();
    joined.moveTo(0, 0).absarc(5, 0, 1, 0, Math.PI, false);
    expect(joined.curves).toHaveLength(1);
    const detached = new Path();
    detached.lineTo(0, 0).absarc(5, 0, 1, 0, Math.PI, false);
    expect(detached.curves).toHaveLength(3);

    const ellipsePath = new Path();
    ellipsePath.absellipse(0, 0, 2, 1, 0, Math.PI / 2, false);
    expect(ellipsePath.curves).toHaveLength(1);
    expect(ellipsePath.currentPoint.x).toBeCloseTo(0, 6);
    expect(ellipsePath.currentPoint.y).toBeCloseTo(1, 6);

    const closedShape = new Shape();
    closedShape.setFromPoints([{ x: 0, y: 0 }, { x: 2, y: 0 }, { x: 2, y: 2 }]);
    closedShape.closePath();
    const ring = closedShape.extractPoints(2).shape;
    expect(ring).toHaveLength(3);
  });

  it('triangulates ShapeGeometry with and without holes', () => {
    const square = squareShape(2);
    const flat = new ShapeGeometry(square);
    expect(flat.type).toBe('ShapeGeometry');
    expect(flat.parameters.shapes).toEqual([square]);
    const flatData = flat.toUploadData()!;
    expect(flatData.indices.length).toBe(6);
    expect(triangleArea(flatData.positions, flatData.indices)).toBeCloseTo(4, 5);
    const normal = flat.getAttribute('normal')!;
    const uv = flat.getAttribute('uv')!;
    expect(normal.getZ(0)).toBe(1);
    expect(uv.count).toBe(flat.getAttribute('position')!.count);
    expect(uv.getX(0)).toBe(flat.getAttribute('position')!.getX(0));

    const holed = squareShape(2);
    const hole = new Path();
    hole.moveTo(-0.5, -0.5).lineTo(-0.5, 0.5).lineTo(0.5, 0.5).lineTo(0.5, -0.5).closePath();
    holed.holes.push(hole);
    const holedGeometry = new ShapeGeometry(holed);
    const data = holedGeometry.toUploadData()!;
    expect(data.indices.length % 3).toBe(0);
    expect(data.indices.length).toBeGreaterThan(6);
    expect(triangleArea(data.positions, data.indices)).toBeCloseTo(3, 4);
    expect(holedGeometry.getAttribute('normal')!.getZ(0)).toBe(1);

    // Concave star stays watertight (area matches the shoelace area).
    const star = new Shape();
    const outer = 1.5;
    const inner = 0.65;
    for (let i = 0; i < 10; i += 1) {
      const angle = (i / 10) * Math.PI * 2 + Math.PI / 2;
      const radius = i % 2 === 0 ? outer : inner;
      const x = Math.cos(angle) * radius;
      const y = Math.sin(angle) * radius;
      if (i === 0) star.moveTo(x, y);
      else star.lineTo(x, y);
    }
    star.closePath();
    const starGeometry = new ShapeGeometry(star);
    const starData = starGeometry.toUploadData()!;
    let expectedArea = 0;
    const ring = star.extractPoints(2).shape;
    for (let i = 0; i < ring.length; i += 1) {
      const a = ring[i];
      const b = ring[(i + 1) % ring.length];
      expectedArea += a.x * b.y - b.x * a.y;
    }
    expectedArea = Math.abs(expectedArea) / 2;
    expect(triangleArea(starData.positions, starData.indices)).toBeCloseTo(expectedArea, 4);

    // Array of shapes offsets indices into one geometry.
    const two = new ShapeGeometry([squareShape(2), squareShape(1)]);
    const twoData = two.toUploadData()!;
    expect(twoData.positions.length).toBeGreaterThan(flatData.positions.length);
    expect(triangleArea(twoData.positions, twoData.indices)).toBeCloseTo(4 + 1, 4);
    expect(new ShapeGeometry(new Shape()).toUploadData()).toBeNull();
  });

  it('extrudes shapes with holes, steps and outward-facing volume', () => {
    const shape = squareShape(2);
    const hole = new Path();
    hole.moveTo(-0.5, -0.5).lineTo(-0.5, 0.5).lineTo(0.5, 0.5).lineTo(0.5, -0.5).closePath();
    shape.holes.push(hole);

    const geometry = new ExtrudeGeometry(shape, { depth: 0.6, steps: 2, bevelEnabled: false });
    expect(geometry.type).toBe('ExtrudeGeometry');
    expect(geometry.parameters.options.depth).toBe(0.6);
    expect(geometry.parameters.options.steps).toBe(2);
    const data = geometry.toUploadData()!;
    expect(data.indices.length % 3).toBe(0);

    const position = geometry.getAttribute('position')!;
    let minZ = Infinity;
    let maxZ = -Infinity;
    for (let i = 0; i < position.count; i += 1) {
      minZ = Math.min(minZ, position.getZ(i));
      maxZ = Math.max(maxZ, position.getZ(i));
    }
    expect(minZ).toBeCloseTo(0, 6);
    expect(maxZ).toBeCloseTo(0.6, 6);

    const normal = geometry.getAttribute('normal')!;
    let front = 0;
    let back = 0;
    let side = 0;
    for (let i = 0; i < normal.count; i += 1) {
      const length = Math.hypot(normal.getX(i), normal.getY(i), normal.getZ(i));
      expect(length).toBeCloseTo(1, 5);
      if (normal.getZ(i) > 0.9) front += 1;
      else if (normal.getZ(i) < -0.9) back += 1;
      else side += 1;
    }
    expect(front).toBeGreaterThan(0);
    expect(back).toBeGreaterThan(0);
    expect(side).toBeGreaterThan(0);
    // (4 outer + 4 hole) perimeter edges × 2 steps × 4 wall vertices each.
    expect(side).toBe((4 + 4) * 2 * 4);
    expect(geometry.toUploadData()!.positions.length).toBe((side + front + back) * 3);

    // Volume = (outer 4 - hole 1) × depth 0.6; positive means CCW outward.
    const volume = signedVolume(data.positions, data.indices);
    expect(volume).toBeCloseTo(1.8, 2);

    const defaultDepth = new ExtrudeGeometry(squareShape(1));
    expect(defaultDepth.parameters.options.depth).toBe(1);
    expect(defaultDepth.parameters.options.bevelEnabled).toBe(false);
    const defaultData = defaultDepth.toUploadData()!;
    expect(signedVolume(defaultData.positions, defaultData.indices)).toBeCloseTo(1, 3);
    expect(new ExtrudeGeometry(new Shape(), { depth: 2 }).toUploadData()).toBeNull();
  });
});

describe('compat LatheGeometry and TubeGeometry', () => {
  it('revolves a profile around Y with partial arcs and finite normals', () => {
    const profile = [new Vector2(1, 0), new Vector2(1, 2)];
    const lathe = new LatheGeometry(profile, 8);
    expect(lathe.type).toBe('LatheGeometry');
    expect(lathe.parameters.segments).toBe(8);
    expect(lathe.parameters.points[0].x).toBe(1);
    const position = lathe.getAttribute('position')!;
    const normal = lathe.getAttribute('normal')!;
    expect(position.count).toBe((8 + 1) * 2);
    expect(lathe.getIndex()!.count).toBe(8 * 6);
    const box = lathe.computeBoundingBox();
    expect(box.min.x).toBeCloseTo(-1, 5);
    expect(box.max.x).toBeCloseTo(1, 5);
    expect(box.min.z).toBeCloseTo(-1, 5);
    expect(box.max.z).toBeCloseTo(1, 5);
    expect(box.min.y).toBe(0);
    expect(box.max.y).toBe(2);
    for (let i = 0; i < normal.count; i += 1) {
      expect(Math.hypot(normal.getX(i), normal.getY(i), normal.getZ(i))).toBeCloseTo(1, 5);
    }
    // Outside-facing normals point away from the Y axis.
    let outward = 0;
    for (let i = 0; i < position.count; i += 1) {
      const dot =
        normal.getX(i) * position.getX(i) + normal.getZ(i) * position.getZ(i);
      if (dot > 0) outward += 1;
    }
    expect(outward).toBe(position.count);

    const partial = new LatheGeometry(profile, 4, Math.PI / 2, Math.PI);
    const partialBox = partial.computeBoundingBox();
    expect(partialBox.min.x).toBeCloseTo(-1, 5);
    expect(partialBox.max.x).toBeCloseTo(1, 5);
    expect(partialBox.max.z).toBeCloseTo(0, 5);
    expect(partialBox.min.z).toBeLessThan(-0.5);
    expect(new LatheGeometry([new Vector2(1, 0)], 8).toUploadData()).toBeNull();
  });

  it('builds Frenet frames and sweeps TubeGeometry around open and closed curves', () => {
    const line = new LineCurve3(new Vector3(0, 0, 0), new Vector3(0, 0, 4));
    const frames = line.computeFrenetFrames(4, false);
    expect(frames.tangents).toHaveLength(5);
    expect(frames.normals).toHaveLength(5);
    expect(frames.binormals).toHaveLength(5);
    for (let i = 0; i <= 4; i += 1) {
      const tangent = frames.tangents[i];
      const normal = frames.normals[i];
      const binormal = frames.binormals[i];
      expect(tangent.x).toBeCloseTo(0, 5);
      expect(tangent.y).toBeCloseTo(0, 5);
      expect(tangent.z).toBeCloseTo(1, 5);
      expect(normal.length()).toBeCloseTo(1, 5);
      expect(binormal.length()).toBeCloseTo(1, 5);
      expect(normal.dot(tangent)).toBeCloseTo(0, 5);
      expect(binormal.dot(tangent)).toBeCloseTo(0, 5);
      expect(normal.dot(binormal)).toBeCloseTo(0, 5);
    }

    const tube = new TubeGeometry(line, 8, 0.5, 6, false);
    expect(tube.type).toBe('TubeGeometry');
    expect(tube.parameters.path).toBe(line);
    expect(tube.parameters.radius).toBe(0.5);
    const position = tube.getAttribute('position')!;
    const normal = tube.getAttribute('normal')!;
    const index = tube.getIndex()!;
    expect(position.count).toBe((8 + 1) * (6 + 1));
    expect(index.count).toBe(8 * 6 * 6);
    for (let j = 0; j <= 6; j += 1) {
      const dx = position.getX(j);
      const dy = position.getY(j);
      const dz = position.getZ(j);
      expect(Math.hypot(dx, dy, dz)).toBeCloseTo(0.5, 5);
      const nx = normal.getX(j);
      const ny = normal.getY(j);
      const nz = normal.getZ(j);
      expect(Math.hypot(nx, ny, nz)).toBeCloseTo(1, 5);
      expect((dx * nx + dy * ny + dz * nz) / 0.5).toBeCloseTo(1, 5);
    }
    for (let i = 0; i < normal.count; i += 1) {
      expect(Number.isFinite(normal.getX(i)) && Number.isFinite(normal.getY(i)) && Number.isFinite(normal.getZ(i))).toBe(true);
      expect(Math.hypot(normal.getX(i), normal.getY(i), normal.getZ(i))).toBeCloseTo(1, 5);
    }
    const box = tube.computeBoundingBox();
    expect(box.min.z).toBeCloseTo(0, 4);
    expect(box.max.z).toBeCloseTo(4, 4);
    // A 6-sided ring samples the tube at 60° steps: max X = radius·cos(30°).
    expect(box.max.x).toBeCloseTo(0.5 * Math.cos(Math.PI / 6), 4);

    const loop = new CatmullRomCurve3(
      [
        new Vector3(2, 0, 0),
        new Vector3(0, 1, 2),
        new Vector3(-2, 0, 0),
        new Vector3(0, -1, -2),
      ],
      true,
      'centripetal',
    );
    const closedTube = new TubeGeometry(loop, 12, 0.2, 5, true);
    const closedData = closedTube.toUploadData()!;
    expect(closedData.positions.length).toBe((12 + 1) * (5 + 1) * 3);
    expect(closedData.indices.length).toBe(12 * 5 * 6);
    expect(closedData.positions.every((value) => Number.isFinite(value))).toBe(true);
    const closedFrames = loop.computeFrenetFrames(12, true);
    expect(closedFrames.normals[0].dot(closedFrames.normals[12])).toBeGreaterThan(0.9);

    const emptyTube = new TubeGeometry(undefined as unknown as LineCurve3, 4, 1, 4, false);
    expect(emptyTube.lastError).toContain('Curve');
    expect(emptyTube.toUploadData()).toBeNull();
  });
});

describe('compat bridge BufferGeometry upload lifecycle', () => {
  it('uploads once per revision, binds, shares and releases uploaded meshes', () => {
    const engine = new RecordingEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const camera = new PerspectiveCamera();
    camera.position.set(0, 0, 5);
    const geometry = triangleGeometry();
    const mesh = new Mesh(geometry, 0xff0000);
    mesh.name = 'tri';
    scene.add(mesh);

    renderer.render(scene, camera);
    const meshName = `compat_geom_${geometry.id}`;
    expect(engine.uploaded.size).toBe(1);
    expect(engine.uploaded.get(meshName)!.uploads).toBe(1);
    expect(engine.uploaded.get(meshName)!.positions).toBeInstanceOf(Float32Array);
    expect(engine.uploaded.get(meshName)!.indices).toBeInstanceOf(Uint32Array);
    expect(Array.from(engine.uploaded.get(meshName)!.indices)).toEqual([0, 1, 2]);
    expect(engine.bindings.get('tri')).toBe(meshName);
    expect(engine.meshTypes.get('tri')).toBe('box');
    expect(engine.objects.get('tri')!.visible).toBe(true);
    expect(mesh.lastError).toBe('');

    // Static frames do not re-upload.
    renderer.render(scene, camera);
    expect(engine.uploaded.get(meshName)!.uploads).toBe(1);

    // Editing a position attribute + needsUpdate re-uploads into the same slot.
    geometry.getAttribute('position')!.setXYZ(0, 0.25, 0.25, 0);
    geometry.getAttribute('position')!.needsUpdate = true;
    renderer.render(scene, camera);
    expect(engine.uploaded.get(meshName)!.uploads).toBe(2);
    expect(engine.uploaded.size).toBe(1);
    expect(engine.uploaded.get(meshName)!.positions[0]).toBeCloseTo(0.25, 6);
    expect(engine.bindings.get('tri')).toBe(meshName);

    // A second mesh sharing the geometry reuses the upload.
    const second = new Mesh(geometry, 0x00ff00);
    second.name = 'tri2';
    scene.add(second);
    renderer.render(scene, camera);
    expect(engine.uploaded.size).toBe(1);
    expect(engine.uploaded.get(meshName)!.uploads).toBe(2);
    expect(engine.bindings.get('tri2')).toBe(meshName);

    scene.remove(second);
    renderer.render(scene, camera);
    expect(engine.bindings.has('tri2')).toBe(false);
    expect(engine.uploaded.size).toBe(1);

    scene.remove(mesh);
    renderer.render(scene, camera);
    expect(engine.uploaded.size).toBe(0);
    expect(engine.bindings.has('tri')).toBe(false);
    expect(engine.removedMeshes).toContain(meshName);
  });

  it('switches between primitives and geometries, disposes geometry and releases uploads', () => {
    const engine = new RecordingEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const camera = new PerspectiveCamera();
    camera.position.set(0, 0, 5);
    const first = triangleGeometry();
    const mesh = new Mesh(first, 0xffffff);
    mesh.name = 'shape';
    scene.add(mesh);
    renderer.render(scene, camera);
    const firstName = `compat_geom_${first.id}`;
    expect(engine.bindings.get('shape')).toBe(firstName);

    const second = new ShapeGeometry(squareShape(1));
    mesh.geometry = second;
    renderer.render(scene, camera);
    const secondName = `compat_geom_${second.id}`;
    expect(engine.removedMeshes).toContain(firstName);
    expect(engine.uploaded.has(firstName)).toBe(false);
    expect(engine.uploaded.has(secondName)).toBe(true);
    expect(engine.bindings.get('shape')).toBe(secondName);

    mesh.geometry = 'sphere';
    renderer.render(scene, camera);
    expect(engine.uploaded.size).toBe(0);
    expect(engine.bindings.has('shape')).toBe(false);
    expect(engine.meshTypes.get('shape')).toBe('sphere');
    expect(engine.objects.get('shape')!.visible).toBe(true);

    mesh.geometry = second;
    renderer.render(scene, camera);
    expect(engine.uploaded.size).toBe(1);
    expect(engine.bindings.get('shape')).toBe(secondName);

    second.dispose();
    renderer.render(scene, camera);
    expect(engine.uploaded.size).toBe(0);
    expect(engine.bindings.has('shape')).toBe(false);
    expect(engine.objects.get('shape')!.visible).toBe(false);
    expect(engine.calls).toContain('clear_object_mesh:shape');

    // Replacing the disposed geometry with a primitive draws again.
    mesh.geometry = 'box';
    renderer.render(scene, camera);
    expect(engine.meshTypes.get('shape')).toBe('box');
    expect(engine.objects.get('shape')!.visible).toBe(true);
  });

  it('hides meshes without upload support and retries only after geometry changes', () => {
    const engine = new RecordingEngine();
    const renderer = new WebGLRenderer({ canvas: fakeCanvas(), engine });
    const scene = new Scene();
    const camera = new PerspectiveCamera();
    camera.position.set(0, 0, 5);
    const geometry = triangleGeometry();
    const mesh = new Mesh(geometry, 0xffffff);
    mesh.name = 'invalid';
    scene.add(mesh);

    // Force an invalid index and render twice: no upload attempt per frame.
    geometry.setIndex([0, 1, 9]);
    renderer.render(scene, camera);
    renderer.render(scene, camera);
    expect(engine.uploaded.size).toBe(0);
    expect(engine.calls.some((call) => call.startsWith('upload_mesh:'))).toBe(false);
    expect(engine.objects.get('invalid')!.visible).toBe(false);
    expect(mesh.lastError).toContain('out of range');

    // Fix the geometry -> next render uploads and becomes visible.
    geometry.setIndex([0, 1, 2]);
    renderer.render(scene, camera);
    expect(engine.uploaded.size).toBe(1);
    expect(engine.bindings.get('invalid')).toBe(`compat_geom_${geometry.id}`);
    expect(engine.objects.get('invalid')!.visible).toBe(true);
    expect(mesh.lastError).toBe('');

    // An engine without upload_mesh/set_object_mesh falls back to a hidden proxy.
    const plain = new RecordingEngine();
    (plain as { upload_mesh?: unknown }).upload_mesh = undefined;
    const plainRenderer = new WebGLRenderer({ canvas: fakeCanvas(), engine: plain });
    const plainMesh = new Mesh(geometry, 0xffffff);
    plainMesh.name = 'plain';
    scene.add(plainMesh);
    plainRenderer.render(scene, camera);
    expect(plain.calls).toContain('set_visible:plain:false');
    expect(plainMesh.lastError).toContain('upload_mesh');
    expect(plain.bindings.size).toBe(0);

    // CompatBridge.dispose() removes uploaded meshes and clears the counter.
    const bridgeEngine = new RecordingEngine();
    const bridge = new CompatBridge(bridgeEngine);
    const bridgeScene = new Scene();
    const bridgeMesh = new Mesh(triangleGeometry(), 0xffffff);
    bridgeMesh.name = 'bridged';
    bridgeScene.add(bridgeMesh);
    bridge.sync(bridgeScene, camera);
    expect(bridge.geometryCount()).toBe(1);
    expect(bridgeEngine.uploaded.size).toBe(1);
    bridge.dispose();
    expect(bridge.geometryCount()).toBe(0);
    expect(bridgeEngine.uploaded.size).toBe(0);
  });

  it('reflects BufferGeometry bounds in Box3.setFromObject and accepts arrays', () => {
    const geometry = new BufferGeometry().setFromPoints([
      { x: 0, y: 0, z: 0 },
      { x: 2, y: 0, z: 0 },
      { x: 0, y: 3, z: 0 },
    ]);
    geometry.setIndex([0, 1, 2]);
    const mesh = new Mesh(geometry, 0xffffff);
    mesh.position.set(10, 0, 0);
    const box = new Box3().setFromObject(mesh);
    expect(box.min.x).toBeCloseTo(10, 6);
    expect(box.max.x).toBeCloseTo(12, 6);
    expect(box.min.y).toBeCloseTo(0, 6);
    expect(box.max.y).toBeCloseTo(3, 6);
  });
});
