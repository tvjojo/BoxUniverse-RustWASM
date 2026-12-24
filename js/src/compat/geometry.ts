/**
 * three.js-compatible math & geometry primitives for the compatibility layer.
 *
 * These are pure JavaScript (no GL, no WASM): they complement `math.ts` with
 * the classes three.js applications use for bounds, picking helpers, culling
 * tests and UI maths. Matrix layouts follow three.js (column-major), vectors
 * are mutable like their three.js counterparts, and every method returns
 * `this` where three.js chains.
 */

import type { Matrix4 } from './math.js';
import { Vector3 } from './math.js';
import { Mesh } from './Object3D.js';
import type { Object3D } from './Object3D.js';

const EPSILON = 1e-6;

// ---------------------------------------------------------------------------
// Vector4
// ---------------------------------------------------------------------------

/** Mutable 4D vector (homogeneous coordinates / plane coefficients). */
export class Vector4 {
  x: number;
  y: number;
  z: number;
  w: number;

  constructor(x = 0, y = 0, z = 0, w = 1) {
    this.x = x;
    this.y = y;
    this.z = z;
    this.w = w;
  }

  set(x: number, y: number, z: number, w: number): this {
    this.x = x;
    this.y = y;
    this.z = z;
    this.w = w;
    return this;
  }

  copy(v: Vector4): this {
    return this.set(v.x, v.y, v.z, v.w);
  }

  clone(): Vector4 {
    return new Vector4(this.x, this.y, this.z, this.w);
  }

  add(v: Vector4): this {
    return this.set(this.x + v.x, this.y + v.y, this.z + v.z, this.w + v.w);
  }

  sub(v: Vector4): this {
    return this.set(this.x - v.x, this.y - v.y, this.z - v.z, this.w - v.w);
  }

  multiplyScalar(s: number): this {
    return this.set(this.x * s, this.y * s, this.z * s, this.w * s);
  }

  divideScalar(s: number): this {
    return this.multiplyScalar(1 / s);
  }

  dot(v: Vector4): number {
    return this.x * v.x + this.y * v.y + this.z * v.z + this.w * v.w;
  }

  length(): number {
    return Math.sqrt(this.lengthSq());
  }

  lengthSq(): number {
    return this.x * this.x + this.y * this.y + this.z * this.z + this.w * this.w;
  }

  normalize(): this {
    const len = this.length();
    return len > 0 ? this.divideScalar(len) : this;
  }

  applyMatrix4(m: Matrix4): this {
    const e = m.elements;
    const { x, y, z, w } = this;
    this.x = e[0] * x + e[4] * y + e[8] * z + e[12] * w;
    this.y = e[1] * x + e[5] * y + e[9] * z + e[13] * w;
    this.z = e[2] * x + e[6] * y + e[10] * z + e[14] * w;
    this.w = e[3] * x + e[7] * y + e[11] * z + e[15] * w;
    return this;
  }

  equals(v: Vector4, epsilon = 0): boolean {
    return (
      Math.abs(this.x - v.x) <= epsilon &&
      Math.abs(this.y - v.y) <= epsilon &&
      Math.abs(this.z - v.z) <= epsilon &&
      Math.abs(this.w - v.w) <= epsilon
    );
  }

  fromArray(array: ArrayLike<number>, offset = 0): this {
    this.x = array[offset];
    this.y = array[offset + 1];
    this.z = array[offset + 2];
    this.w = array[offset + 3];
    return this;
  }

  toArray(array: number[] = [], offset = 0): number[] {
    array[offset] = this.x;
    array[offset + 1] = this.y;
    array[offset + 2] = this.z;
    array[offset + 3] = this.w;
    return array;
  }
}

// ---------------------------------------------------------------------------
// Matrix3
// ---------------------------------------------------------------------------

/** Column-major 3×3 matrix (three.js layout). */
export class Matrix3 {
  readonly elements: Float32Array;

  constructor(elements?: ArrayLike<number>) {
    this.elements = new Float32Array(9);
    if (elements) this.elements.set(elements);
    else this.identity();
  }

  identity(): this {
    this.elements.set([1, 0, 0, 0, 1, 0, 0, 0, 1]);
    return this;
  }

  /** Set the nine elements using three.js' row-major argument order. */
  set(
    n11: number, n12: number, n13: number,
    n21: number, n22: number, n23: number,
    n31: number, n32: number, n33: number,
  ): this {
    const te = this.elements;
    te[0] = n11; te[3] = n12; te[6] = n13;
    te[1] = n21; te[4] = n22; te[7] = n23;
    te[2] = n31; te[5] = n32; te[8] = n33;
    return this;
  }

  copy(m: Matrix3): this {
    this.elements.set(m.elements);
    return this;
  }

  clone(): Matrix3 {
    return new Matrix3(this.elements);
  }

  fromArray(array: ArrayLike<number>, offset = 0): this {
    for (let i = 0; i < 9; i += 1) this.elements[i] = array[offset + i];
    return this;
  }

  toArray(): number[] {
    return Array.from(this.elements);
  }

  setFromMatrix4(m: Matrix4): this {
    const me = m.elements;
    const te = this.elements;
    te[0] = me[0]; te[1] = me[1]; te[2] = me[2];
    te[3] = me[4]; te[4] = me[5]; te[5] = me[6];
    te[6] = me[8]; te[7] = me[9]; te[8] = me[10];
    return this;
  }

  multiplyMatrices(a: Matrix3, b: Matrix3): this {
    const ae = a.elements;
    const be = b.elements;
    const te = this.elements;

    const a11 = ae[0], a12 = ae[3], a13 = ae[6];
    const a21 = ae[1], a22 = ae[4], a23 = ae[7];
    const a31 = ae[2], a32 = ae[5], a33 = ae[8];

    const b11 = be[0], b12 = be[3], b13 = be[6];
    const b21 = be[1], b22 = be[4], b23 = be[7];
    const b31 = be[2], b32 = be[5], b33 = be[8];

    te[0] = a11 * b11 + a12 * b21 + a13 * b31;
    te[3] = a11 * b12 + a12 * b22 + a13 * b32;
    te[6] = a11 * b13 + a12 * b23 + a13 * b33;

    te[1] = a21 * b11 + a22 * b21 + a23 * b31;
    te[4] = a21 * b12 + a22 * b22 + a23 * b32;
    te[7] = a21 * b13 + a22 * b23 + a23 * b33;

    te[2] = a31 * b11 + a32 * b21 + a33 * b31;
    te[5] = a31 * b12 + a32 * b22 + a33 * b32;
    te[8] = a31 * b13 + a32 * b23 + a33 * b33;
    return this;
  }

  multiply(m: Matrix3): this {
    return this.multiplyMatrices(this, m);
  }

  premultiply(m: Matrix3): this {
    return this.multiplyMatrices(m, this);
  }

  determinant(): number {
    const e = this.elements;
    const a = e[0], b = e[1], c = e[2];
    const d = e[3], e1 = e[4], f = e[5];
    const g = e[6], h = e[7], i = e[8];
    return a * (e1 * i - f * h) - b * (d * i - f * g) + c * (d * h - e1 * g);
  }

  invert(): this {
    const e = this.elements;
    const n11 = e[0], n21 = e[1], n31 = e[2];
    const n12 = e[3], n22 = e[4], n32 = e[5];
    const n13 = e[6], n23 = e[7], n33 = e[8];

    const t11 = n33 * n22 - n32 * n23;
    const t12 = n32 * n13 - n33 * n12;
    const t13 = n23 * n12 - n22 * n13;
    const det = n11 * t11 + n21 * t12 + n31 * t13;
    if (det === 0) return this.set(0, 0, 0, 0, 0, 0, 0, 0, 0);

    const detInv = 1 / det;
    e[0] = t11 * detInv;
    e[1] = (n31 * n23 - n33 * n21) * detInv;
    e[2] = (n32 * n21 - n31 * n22) * detInv;

    e[3] = t12 * detInv;
    e[4] = (n33 * n11 - n31 * n13) * detInv;
    e[5] = (n31 * n12 - n32 * n11) * detInv;

    e[6] = t13 * detInv;
    e[7] = (n21 * n13 - n23 * n11) * detInv;
    e[8] = (n22 * n11 - n21 * n12) * detInv;
    return this;
  }

  transpose(): this {
    const m = this.elements;
    let tmp = m[1]; m[1] = m[3]; m[3] = tmp;
    tmp = m[2]; m[2] = m[6]; m[6] = tmp;
    tmp = m[5]; m[5] = m[7]; m[7] = tmp;
    return this;
  }

  /** Inverse-transpose of the upper-left 3×3 block (normal transform). */
  getNormalMatrix(m4: Matrix4): this {
    return this.setFromMatrix4(m4).invert().transpose();
  }

  equals(m: Matrix3): boolean {
    for (let i = 0; i < 9; i += 1) {
      if (this.elements[i] !== m.elements[i]) return false;
    }
    return true;
  }
}

// ---------------------------------------------------------------------------
// Spherical
// ---------------------------------------------------------------------------

/** Spherical coordinates (`phi` polar from +Y, `theta` azimuth in XZ). */
export class Spherical {
  radius: number;
  phi: number;
  theta: number;

  constructor(radius = 1, phi = 0, theta = 0) {
    this.radius = radius;
    this.phi = phi;
    this.theta = theta;
  }

  set(radius: number, phi: number, theta: number): this {
    this.radius = radius;
    this.phi = phi;
    this.theta = theta;
    return this;
  }

  copy(s: Spherical): this {
    return this.set(s.radius, s.phi, s.theta);
  }

  clone(): Spherical {
    return new Spherical(this.radius, this.phi, this.theta);
  }

  equals(s: Spherical, epsilon = 0): boolean {
    return (
      Math.abs(this.radius - s.radius) <= epsilon &&
      Math.abs(this.phi - s.phi) <= epsilon &&
      Math.abs(this.theta - s.theta) <= epsilon
    );
  }

  /** Keep `phi` away from the poles so cartesian conversion stays stable. */
  makeSafe(): this {
    this.phi = Math.max(EPSILON, Math.min(Math.PI - EPSILON, this.phi));
    return this;
  }

  setFromVector3(v: Vector3): this {
    return this.setFromCartesianCoords(v.x, v.y, v.z);
  }

  setFromCartesianCoords(x: number, y: number, z: number): this {
    this.radius = Math.sqrt(x * x + y * y + z * z);
    if (this.radius === 0) {
      this.theta = 0;
      this.phi = 0;
    } else {
      this.theta = Math.atan2(x, z);
      this.phi = Math.acos(Math.max(-1, Math.min(1, y / this.radius)));
    }
    return this;
  }
}

// ---------------------------------------------------------------------------
// Box3
// ---------------------------------------------------------------------------

/** Axis-aligned bounding box. */
export class Box3 {
  readonly min: Vector3;
  readonly max: Vector3;

  constructor(
    min: Vector3 = new Vector3(Infinity, Infinity, Infinity),
    max: Vector3 = new Vector3(-Infinity, -Infinity, -Infinity),
  ) {
    this.min = min.clone();
    this.max = max.clone();
  }

  set(min: Vector3, max: Vector3): this {
    this.min.copy(min);
    this.max.copy(max);
    return this;
  }

  makeEmpty(): this {
    this.min.set(Infinity, Infinity, Infinity);
    this.max.set(-Infinity, -Infinity, -Infinity);
    return this;
  }

  isEmpty(): boolean {
    return this.max.x < this.min.x || this.max.y < this.min.y || this.max.z < this.min.z;
  }

  copy(box: Box3): this {
    return this.set(box.min, box.max);
  }

  clone(): Box3 {
    return new Box3(this.min, this.max);
  }

  makeBoundingBoxFromPoints(points: ArrayLike<{ x: number; y: number; z: number }>): this {
    this.makeEmpty();
    return this.setFromPoints(points);
  }

  setFromPoints(points: ArrayLike<{ x: number; y: number; z: number }>): this {
    this.makeEmpty();
    for (let i = 0; i < points.length; i += 1) {
      this.expandByPoint(points[i] as Vector3);
    }
    return this;
  }

  /**
   * Bounds of a subtree. Compat primitives have normalised 1×1×1 bounds, so
   * each mesh contributes its transformed unit cube.
   */
  setFromObject(object: Object3D): this {
    this.makeEmpty();
    return this.expandByObject(object);
  }

  expandByObject(object: Object3D): this {
    object.updateWorldMatrix(true, true);
    object.traverse((node) => {
      if (!(node instanceof Mesh)) return;
      const corner = new Vector3();
      if (typeof node.geometry === 'string') {
        // Engine primitives have normalised 1×1×1 bounds.
        for (let ix = 0; ix < 2; ix += 1) {
          for (let iy = 0; iy < 2; iy += 1) {
            for (let iz = 0; iz < 2; iz += 1) {
              corner.set(ix ? 0.5 : -0.5, iy ? 0.5 : -0.5, iz ? 0.5 : -0.5);
              corner.applyMatrix4(node.matrixWorld);
              this.expandByPoint(corner);
            }
          }
        }
        return;
      }
      const box = node.geometry.boundingBox ?? node.geometry.computeBoundingBox();
      if (box.isEmpty()) return;
      for (let ix = 0; ix < 2; ix += 1) {
        for (let iy = 0; iy < 2; iy += 1) {
          for (let iz = 0; iz < 2; iz += 1) {
            corner.set(
              ix ? box.max.x : box.min.x,
              iy ? box.max.y : box.min.y,
              iz ? box.max.z : box.min.z,
            );
            corner.applyMatrix4(node.matrixWorld);
            this.expandByPoint(corner);
          }
        }
      }
    });
    return this;
  }

  expandByPoint(point: Vector3): this {
    this.min.min(point);
    this.max.max(point);
    return this;
  }

  union(box: Box3): this {
    this.min.min(box.min);
    this.max.max(box.max);
    return this;
  }

  intersect(box: Box3): this {
    this.min.max(box.min);
    this.max.min(box.max);
    if (this.isEmpty()) this.makeEmpty();
    return this;
  }

  containsPoint(point: Vector3): boolean {
    return (
      point.x >= this.min.x && point.x <= this.max.x &&
      point.y >= this.min.y && point.y <= this.max.y &&
      point.z >= this.min.z && point.z <= this.max.z
    );
  }

  containsBox(box: Box3): boolean {
    return (
      this.min.x <= box.min.x && box.max.x <= this.max.x &&
      this.min.y <= box.min.y && box.max.y <= this.max.y &&
      this.min.z <= box.min.z && box.max.z <= this.max.z
    );
  }

  getCenter(target = new Vector3()): Vector3 {
    if (this.isEmpty()) return target.set(0, 0, 0);
    return target.addVectors(this.min, this.max).multiplyScalar(0.5);
  }

  getSize(target = new Vector3()): Vector3 {
    if (this.isEmpty()) return target.set(0, 0, 0);
    return target.subVectors(this.max, this.min);
  }

  getBoundingSphere(target = new Sphere()): Sphere {
    if (this.isEmpty()) return target.makeEmpty();
    this.getCenter(target.center);
    target.radius = this.getSize(new Vector3()).length() * 0.5;
    return target;
  }

  clampPoint(point: Vector3, target = new Vector3()): Vector3 {
    return target.copy(point).clamp(this.min, this.max);
  }

  distanceToPoint(point: Vector3): number {
    return this.clampPoint(point, new Vector3()).distanceTo(point);
  }

  intersectsBox(box: Box3): boolean {
    return !(
      box.max.x < this.min.x || box.min.x > this.max.x ||
      box.max.y < this.min.y || box.min.y > this.max.y ||
      box.max.z < this.min.z || box.min.z > this.max.z
    );
  }

  intersectsSphere(sphere: Sphere): boolean {
    return this.distanceToPoint(sphere.center) <= sphere.radius;
  }

  intersectsPlane(plane: Plane): boolean {
    if (this.isEmpty()) return false;
    const center = this.getCenter(new Vector3());
    const half = this.getSize(new Vector3()).multiplyScalar(0.5);
    const radius =
      Math.abs(plane.normal.x) * half.x +
      Math.abs(plane.normal.y) * half.y +
      Math.abs(plane.normal.z) * half.z;
    const distance = plane.distanceToPoint(center);
    return Math.abs(distance) <= radius;
  }

  translate(offset: Vector3): this {
    this.min.add(offset);
    this.max.add(offset);
    return this;
  }

  applyMatrix4(matrix: Matrix4): this {
    if (this.isEmpty()) return this;
    const corner = new Vector3();
    const min = new Vector3(Infinity, Infinity, Infinity);
    const max = new Vector3(-Infinity, -Infinity, -Infinity);
    for (let ix = 0; ix < 2; ix += 1) {
      for (let iy = 0; iy < 2; iy += 1) {
        for (let iz = 0; iz < 2; iz += 1) {
          corner.set(
            ix ? this.max.x : this.min.x,
            iy ? this.max.y : this.min.y,
            iz ? this.max.z : this.min.z,
          ).applyMatrix4(matrix);
          min.min(corner);
          max.max(corner);
        }
      }
    }
    return this.set(min, max);
  }

  equals(box: Box3): boolean {
    return this.min.equals(box.min) && this.max.equals(box.max);
  }
}

// ---------------------------------------------------------------------------
// Sphere
// ---------------------------------------------------------------------------

/** Bounding sphere. */
export class Sphere {
  readonly center: Vector3;
  radius: number;

  constructor(center: Vector3 = new Vector3(), radius = -1) {
    this.center = center.clone();
    this.radius = radius;
  }

  set(center: Vector3, radius: number): this {
    this.center.copy(center);
    this.radius = radius;
    return this;
  }

  makeEmpty(): this {
    this.center.set(0, 0, 0);
    this.radius = -1;
    return this;
  }

  isEmpty(): boolean {
    return this.radius < 0;
  }

  copy(sphere: Sphere): this {
    return this.set(sphere.center, sphere.radius);
  }

  clone(): Sphere {
    return new Sphere(this.center, this.radius);
  }

  setFromPoints(points: ArrayLike<{ x: number; y: number; z: number }>): this {
    const box = new Box3().setFromPoints(points);
    if (box.isEmpty()) return this.makeEmpty();
    return this.setFromBox(box);
  }

  setFromBox(box: Box3): this {
    if (box.isEmpty()) return this.makeEmpty();
    box.getCenter(this.center);
    this.radius = box.getSize(new Vector3()).length() * 0.5;
    return this;
  }

  containsPoint(point: Vector3): boolean {
    return point.distanceToSq(this.center) <= this.radius * this.radius;
  }

  distanceToPoint(point: Vector3): number {
    return point.distanceTo(this.center) - this.radius;
  }

  intersectsSphere(sphere: Sphere): boolean {
    const radiusSum = this.radius + sphere.radius;
    return sphere.center.distanceToSq(this.center) <= radiusSum * radiusSum;
  }

  intersectsBox(box: Box3): boolean {
    return box.intersectsSphere(this);
  }

  intersectsPlane(plane: Plane): boolean {
    return Math.abs(plane.distanceToPoint(this.center)) <= this.radius;
  }

  clampPoint(point: Vector3, target = new Vector3()): Vector3 {
    const delta = new Vector3().subVectors(point, this.center);
    const lengthSq = delta.lengthSq();
    if (lengthSq > this.radius * this.radius) {
      delta.multiplyScalar(this.radius / Math.sqrt(lengthSq));
    }
    return target.copy(this.center).add(delta);
  }

  getBoundingBox(target = new Box3()): Box3 {
    if (this.isEmpty()) return target.makeEmpty();
    target.set(
      new Vector3(this.center.x - this.radius, this.center.y - this.radius, this.center.z - this.radius),
      new Vector3(this.center.x + this.radius, this.center.y + this.radius, this.center.z + this.radius),
    );
    return target;
  }

  applyMatrix4(matrix: Matrix4): this {
    this.center.applyMatrix4(matrix);
    this.radius *= matrix.getMaxScaleOnAxis();
    return this;
  }

  translate(offset: Vector3): this {
    this.center.add(offset);
    return this;
  }

  equals(sphere: Sphere): boolean {
    return this.center.equals(sphere.center) && this.radius === sphere.radius;
  }
}

// ---------------------------------------------------------------------------
// Plane
// ---------------------------------------------------------------------------

const _planeVector1 = new Vector3();
const _planeVector2 = new Vector3();

/** Infinite plane in Hessian normal form: `normal · p + constant = 0`. */
export class Plane {
  readonly normal: Vector3;
  constant: number;

  constructor(normal: Vector3 = new Vector3(0, 0, 1), constant = 0) {
    this.normal = normal.clone();
    this.constant = constant;
  }

  set(normal: Vector3, constant: number): this {
    this.normal.copy(normal);
    this.constant = constant;
    return this;
  }

  setComponents(x: number, y: number, z: number, w: number): this {
    this.normal.set(x, y, z);
    this.constant = w;
    return this;
  }

  setFromNormalAndCoplanarPoint(normal: Vector3, point: Vector3): this {
    this.normal.copy(normal);
    this.constant = -point.dot(this.normal);
    return this;
  }

  setFromCoplanarPoints(a: Vector3, b: Vector3, c: Vector3): this {
    const normal = _planeVector1.subVectors(c, b).cross(_planeVector2.subVectors(a, b)).normalize();
    return this.setFromNormalAndCoplanarPoint(normal, a);
  }

  copy(plane: Plane): this {
    return this.set(plane.normal, plane.constant);
  }

  clone(): Plane {
    return new Plane(this.normal, this.constant);
  }

  normalize(): this {
    const inverseNormalLength = 1 / this.normal.length();
    this.normal.multiplyScalar(inverseNormalLength);
    this.constant *= inverseNormalLength;
    return this;
  }

  distanceToPoint(point: Vector3): number {
    return this.normal.dot(point) + this.constant;
  }

  projectPoint(point: Vector3, target = new Vector3()): Vector3 {
    return target.copy(point).addScaledVector(this.normal, -this.distanceToPoint(point));
  }

  coplanarPoint(target = new Vector3()): Vector3 {
    return target.copy(this.normal).multiplyScalar(-this.constant);
  }

  intersectLine(line: { start: Vector3; end: Vector3 }, target = new Vector3()): Vector3 | null {
    const direction = new Vector3().subVectors(line.end, line.start).normalize();
    const denominator = this.normal.dot(direction);
    if (denominator === 0) {
      return this.distanceToPoint(line.start) === 0 ? target.copy(line.start) : null;
    }
    const t = -(line.start.dot(this.normal) + this.constant) / denominator;
    if (t < 0 || t > line.start.distanceTo(line.end)) return null;
    return target.copy(direction).multiplyScalar(t).add(line.start);
  }

  intersectsLine(line: { start: Vector3; end: Vector3 }): boolean {
    return this.intersectLine(line, new Vector3()) !== null;
  }

  intersectsBox(box: Box3): boolean {
    return box.intersectsPlane(this);
  }

  intersectsSphere(sphere: Sphere): boolean {
    return sphere.intersectsPlane(this);
  }

  translate(offset: Vector3): this {
    this.constant -= offset.dot(this.normal);
    return this;
  }

  applyMatrix4(matrix: Matrix4): this {
    const normalMatrix = new Matrix3().getNormalMatrix(matrix);
    const referencePoint = this.coplanarPoint(new Vector3()).applyMatrix4(matrix);
    const normal = this.normal.clone().applyMatrix3(normalMatrix).normalize();
    return this.setFromNormalAndCoplanarPoint(normal, referencePoint);
  }

  equals(plane: Plane): boolean {
    return this.normal.equals(plane.normal) && this.constant === plane.constant;
  }
}

// ---------------------------------------------------------------------------
// Ray
// ---------------------------------------------------------------------------

const _rayVector = new Vector3();
const _rayBoxPoint = new Vector3();

/** Half-line with origin and normalised direction. */
export class Ray {
  readonly origin = new Vector3();
  readonly direction = new Vector3(0, 0, -1);

  constructor(origin?: Vector3, direction?: Vector3) {
    if (origin) this.origin.copy(origin);
    if (direction) this.direction.copy(direction);
  }

  set(origin: Vector3, direction: Vector3): this {
    this.origin.copy(origin);
    this.direction.copy(direction);
    return this;
  }

  copy(ray: Ray): this {
    return this.set(ray.origin, ray.direction);
  }

  clone(): Ray {
    return new Ray(this.origin, this.direction);
  }

  at(t: number, target = new Vector3()): Vector3 {
    return target.copy(this.origin).addScaledVector(this.direction, t);
  }

  lookAt(v: Vector3): this {
    this.direction.copy(v).sub(this.origin).normalize();
    return this;
  }

  recast(t: number): this {
    if (t === 0) return this;
    this.origin.addScaledVector(this.direction, t);
    return this;
  }

  closestPointToPoint(point: Vector3, target = new Vector3()): Vector3 {
    target.subVectors(point, this.origin);
    const directionDistance = target.dot(this.direction);
    if (directionDistance < 0) return target.copy(this.origin);
    return target.copy(this.origin).addScaledVector(this.direction, directionDistance);
  }

  distanceSqToPoint(point: Vector3): number {
    const directionDistance = _rayVector.subVectors(point, this.origin).dot(this.direction);
    if (directionDistance < 0) return this.origin.distanceToSq(point);
    return _rayVector.copy(this.origin).addScaledVector(this.direction, directionDistance).distanceToSq(point);
  }

  distanceToPoint(point: Vector3): number {
    return Math.sqrt(this.distanceSqToPoint(point));
  }

  intersectSphere(sphere: Sphere, target = new Vector3()): Vector3 | null {
    _rayVector.subVectors(sphere.center, this.origin);
    const tca = _rayVector.dot(this.direction);
    const d2 = _rayVector.dot(_rayVector) - tca * tca;
    const radius2 = sphere.radius * sphere.radius;
    if (d2 > radius2) return null;
    const thc = Math.sqrt(radius2 - d2);
    let t0 = tca - thc;
    let t1 = tca + thc;
    if (t1 < 0) return null;
    if (t0 < 0) t0 = t1;
    return this.at(t0, target);
  }

  intersectsSphere(sphere: Sphere): boolean {
    return this.distanceSqToPoint(sphere.center) <= sphere.radius * sphere.radius;
  }

  intersectBox(box: Box3, target = new Vector3()): Vector3 | null {
    let tmin: number;
    let tmax: number;
    let tymin: number;
    let tymax: number;
    let tzmin: number;
    let tzmax: number;
    const invdirx = 1 / this.direction.x;
    const invdiry = 1 / this.direction.y;
    const invdirz = 1 / this.direction.z;
    const origin = this.origin;

    if (invdirx >= 0) {
      tmin = (box.min.x - origin.x) * invdirx;
      tmax = (box.max.x - origin.x) * invdirx;
    } else {
      tmin = (box.max.x - origin.x) * invdirx;
      tmax = (box.min.x - origin.x) * invdirx;
    }
    if (invdiry >= 0) {
      tymin = (box.min.y - origin.y) * invdiry;
      tymax = (box.max.y - origin.y) * invdiry;
    } else {
      tymin = (box.max.y - origin.y) * invdiry;
      tymax = (box.min.y - origin.y) * invdiry;
    }
    if (tmin > tymax || tymin > tmax) return null;
    if (tymin > tmin || Number.isNaN(tmin)) tmin = tymin;
    if (tymax < tmax || Number.isNaN(tmax)) tmax = tymax;

    if (invdirz >= 0) {
      tzmin = (box.min.z - origin.z) * invdirz;
      tzmax = (box.max.z - origin.z) * invdirz;
    } else {
      tzmin = (box.max.z - origin.z) * invdirz;
      tzmax = (box.min.z - origin.z) * invdirz;
    }
    if (tmin > tzmax || tzmin > tmax) return null;
    if (tzmin > tmin || Number.isNaN(tmin)) tmin = tzmin;
    if (tzmax < tmax || Number.isNaN(tmax)) tmax = tzmax;
    if (tmax < 0) return null;
    return this.at(tmin >= 0 ? tmin : tmax, target);
  }

  intersectsBox(box: Box3): boolean {
    return this.intersectBox(box, _rayBoxPoint) !== null;
  }

  intersectPlane(plane: Plane, target = new Vector3()): Vector3 | null {
    const denominator = plane.normal.dot(this.direction);
    if (denominator === 0) {
      return plane.distanceToPoint(this.origin) === 0 ? target.copy(this.origin) : null;
    }
    const t = -(this.origin.dot(plane.normal) + plane.constant) / denominator;
    return t >= 0 ? this.at(t, target) : null;
  }

  intersectsPlane(plane: Plane): boolean {
    return this.intersectPlane(plane, _rayBoxPoint) !== null;
  }

  applyMatrix4(matrix: Matrix4): this {
    this.origin.applyMatrix4(matrix);
    const e = matrix.elements;
    const { x, y, z } = this.direction;
    this.direction.set(
      e[0] * x + e[4] * y + e[8] * z,
      e[1] * x + e[5] * y + e[9] * z,
      e[2] * x + e[6] * y + e[10] * z,
    ).normalize();
    return this;
  }

  equals(ray: Ray): boolean {
    return this.origin.equals(ray.origin) && this.direction.equals(ray.direction);
  }
}

// ---------------------------------------------------------------------------
// Frustum
// ---------------------------------------------------------------------------

/** Six frustum planes (left/right/bottom/top/near/far) for culling. */
export class Frustum {
  readonly planes: [Plane, Plane, Plane, Plane, Plane, Plane] = [
    new Plane(),
    new Plane(),
    new Plane(),
    new Plane(),
    new Plane(),
    new Plane(),
  ];

  set(
    p0: Plane, p1: Plane, p2: Plane, p3: Plane, p4: Plane, p5: Plane,
  ): this {
    this.planes[0].copy(p0);
    this.planes[1].copy(p1);
    this.planes[2].copy(p2);
    this.planes[3].copy(p3);
    this.planes[4].copy(p4);
    this.planes[5].copy(p5);
    return this;
  }

  copy(frustum: Frustum): this {
    for (let i = 0; i < 6; i += 1) this.planes[i].copy(frustum.planes[i]);
    return this;
  }

  clone(): Frustum {
    const frustum = new Frustum();
    return frustum.copy(this);
  }

  /** Extract world-space planes from a projection×view matrix (three.js rule). */
  setFromProjectionMatrix(m: Matrix4): this {
    const me = m.elements;
    const me0 = me[0], me1 = me[1], me2 = me[2], me3 = me[3];
    const me4 = me[4], me5 = me[5], me6 = me[6], me7 = me[7];
    const me8 = me[8], me9 = me[9], me10 = me[10], me11 = me[11];
    const me12 = me[12], me13 = me[13], me14 = me[14], me15 = me[15];

    this.planes[0].setComponents(me3 - me0, me7 - me4, me11 - me8, me15 - me12).normalize();
    this.planes[1].setComponents(me3 + me0, me7 + me4, me11 + me8, me15 + me12).normalize();
    this.planes[2].setComponents(me3 + me1, me7 + me5, me11 + me9, me15 + me13).normalize();
    this.planes[3].setComponents(me3 - me1, me7 - me5, me11 - me9, me15 - me13).normalize();
    this.planes[4].setComponents(me3 - me2, me7 - me6, me11 - me10, me15 - me14).normalize();
    this.planes[5].setComponents(me3 + me2, me7 + me6, me11 + me10, me15 + me14).normalize();
    return this;
  }

  intersectsObject(object: Object3D): boolean {
    const box = new Box3().setFromObject(object);
    if (box.isEmpty()) return false;
    return this.intersectsSphere(box.getBoundingSphere(new Sphere()));
  }

  intersectsSphere(sphere: Sphere): boolean {
    for (const plane of this.planes) {
      if (plane.distanceToPoint(sphere.center) < -sphere.radius) return false;
    }
    return true;
  }

  intersectsBox(box: Box3): boolean {
    if (box.isEmpty()) return false;
    const center = box.getCenter(new Vector3());
    const half = box.getSize(new Vector3()).multiplyScalar(0.5);
    for (const plane of this.planes) {
      const radius =
        Math.abs(plane.normal.x) * half.x +
        Math.abs(plane.normal.y) * half.y +
        Math.abs(plane.normal.z) * half.z;
      if (plane.distanceToPoint(center) < -radius) return false;
    }
    return true;
  }

  containsPoint(point: Vector3): boolean {
    for (const plane of this.planes) {
      if (plane.distanceToPoint(point) < 0) return false;
    }
    return true;
  }
}


