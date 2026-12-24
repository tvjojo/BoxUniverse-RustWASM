/**
 * three.js-compatible 2D/3D curves and paths.
 *
 * Pure JavaScript geometry helpers (no GL, no WASM): curves sample points,
 * arc-length parameterise motion paths and feed camera/culling code. They hold
 * only numbers and arrays, so they do not need a `dispose()`.
 *
 * The API mirrors three.js: `getPoint(t)` uses the curve's natural parameter,
 * `getPointAt(u)` uses arc length, and `CurvePath` chains curves into a single
 * piecewise path.
 */

import { MathUtils, Vector2, Vector3 } from './math.js';

export type CurvePoint = Vector2 | Vector3;

const EPSILON = 1e-6;

function pointDistance(a: CurvePoint, b: CurvePoint): number {
  const dx = a.x - b.x;
  const dy = a.y - b.y;
  const az = (a as Vector3).z;
  const bz = (b as Vector3).z;
  const dz = az !== undefined && bz !== undefined ? az - bz : 0;
  return Math.sqrt(dx * dx + dy * dy + dz * dz);
}

function subInto<T extends CurvePoint>(target: T, a: T, b: T): T {
  target.x = a.x - b.x;
  target.y = a.y - b.y;
  const target3 = target as Vector3;
  if (target3.z !== undefined) {
    target3.z = (a as Vector3).z - (b as Vector3).z;
  }
  return target;
}

function setAxisFallback<T extends CurvePoint>(target: T): void {
  if ((target as Vector3).z !== undefined) {
    (target as Vector3).set(1, 0, 0);
  } else {
    (target as Vector2).set(1, 0);
  }
}

/**
 * Base curve. Subclasses implement `getPoint(t, optionalTarget)`.
 *
 * Arc-length sampling caches `getLengths()`; call `updateArcLengths()` after
 * mutating control points so `getPointAt`, `getTangentAt` and `getLength`
 * pick up the new shape.
 */
export abstract class Curve<T extends CurvePoint = Vector3> {
  type = 'Curve';
  arcLengthDivisions = 200;
  cacheArcLengths: number[] | null = null;
  needsUpdate = false;

  /** Point at the natural parameter `t` in `[0, 1]`. */
  abstract getPoint(t: number, optionalTarget?: T): T;

  /** Point at arc-length fraction `u` in `[0, 1]`. */
  getPointAt(u: number, optionalTarget?: T): T {
    const t = this.getUtoTmapping(u);
    return this.getPoint(t, optionalTarget);
  }

  /** `divisions + 1` points evenly spaced in `t`. */
  getPoints(divisions = 5): T[] {
    const points: T[] = [];
    for (let d = 0; d <= divisions; d += 1) {
      points.push(this.getPoint(d / divisions));
    }
    return points;
  }

  /** `divisions + 1` points evenly spaced in arc length. */
  getSpacedPoints(divisions = 5): T[] {
    const points: T[] = [];
    for (let d = 0; d <= divisions; d += 1) {
      points.push(this.getPointAt(d / divisions));
    }
    return points;
  }

  /** Total arc length. */
  getLength(): number {
    const lengths = this.getLengths();
    return lengths[lengths.length - 1] ?? 0;
  }

  /** Cumulative arc lengths at `divisions` evenly spaced `t` samples. */
  getLengths(divisions = this.arcLengthDivisions): number[] {
    const n = Math.max(1, Math.floor(divisions));
    if (this.cacheArcLengths && this.cacheArcLengths.length === n + 1 && !this.needsUpdate) {
      return this.cacheArcLengths;
    }

    const lengths: number[] = [0];
    let current = this.getPoint(0);
    let sum = 0;
    for (let p = 1; p <= n; p += 1) {
      const next = this.getPoint(p / n);
      sum += pointDistance(next, current);
      lengths.push(sum);
      current = next;
    }

    this.cacheArcLengths = lengths;
    this.needsUpdate = false;
    return lengths;
  }

  /** Drop the cached arc-length table (call after editing control points). */
  updateArcLengths(): void {
    this.needsUpdate = true;
    this.cacheArcLengths = null;
    this.getLengths();
  }

  /** Map arc-length fraction `u` (or an explicit `distance`) to parameter `t`. */
  getUtoTmapping(u: number, distance?: number): number {
    const arcLengths = this.getLengths();
    const il = arcLengths.length;
    const totalLength = arcLengths[il - 1] ?? 0;
    if (totalLength <= 0) return 0;

    const targetArcLength = distance !== undefined ? distance : u * totalLength;
    let low = 0;
    let high = il - 1;
    let i = 0;
    let comparison = 0;
    while (low <= high) {
      i = Math.floor(low + (high - low) / 2);
      comparison = arcLengths[i] - targetArcLength;
      if (comparison < 0) low = i + 1;
      else if (comparison > 0) high = i - 1;
      else {
        high = i;
        break;
      }
    }
    i = high;
    if (i < 0) i = 0;
    if (arcLengths[i] === targetArcLength) return i / (il - 1);

    const lengthBefore = arcLengths[i];
    const lengthAfter = arcLengths[i + 1] ?? lengthBefore;
    const segmentLength = lengthAfter - lengthBefore;
    const segmentFraction = segmentLength > 0 ? (targetArcLength - lengthBefore) / segmentLength : 0;
    return Math.min(1, Math.max(0, (i + segmentFraction) / (il - 1)));
  }

  /** Normalised tangent at natural parameter `t`. */
  getTangent(t: number, optionalTarget?: T): T {
    const delta = 1e-4;
    const t1 = Math.max(t - delta, 0);
    const t2 = Math.min(t + delta, 1);
    const p1 = this.getPoint(t1);
    const p2 = this.getPoint(t2);
    const target = optionalTarget ?? (p1.clone() as T);
    subInto(target, p2, p1);
    const len = Math.sqrt(target.x * target.x + target.y * target.y + ((target as Vector3).z ?? 0) ** 2);
    if (len > 1e-12) {
      target.x /= len;
      target.y /= len;
      if ((target as Vector3).z !== undefined) (target as Vector3).z /= len;
    } else {
      setAxisFallback(target);
    }
    return target;
  }

  /** Normalised tangent at arc-length fraction `u`. */
  getTangentAt(u: number, optionalTarget?: T): T {
    const t = this.getUtoTmapping(u);
    return this.getTangent(t, optionalTarget);
  }

  /** Copy is exposed for API parity; curve caches are not shared. */
  copy(source: this): this {
    this.arcLengthDivisions = source.arcLengthDivisions;
    this.needsUpdate = true;
    this.cacheArcLengths = null;
    return this;
  }

  /**
   * Frenet frames along the curve (three.js `computeFrenetFrames`).
   *
   * Used by `TubeGeometry`; meaningful for 3D curves only. The frame is
   * parallel-transported between samples so the tube does not flip, and
   * closed curves receive a distributed seam correction.
   */
  computeFrenetFrames(
    segments: number,
    closed = false,
  ): { tangents: Vector3[]; normals: Vector3[]; binormals: Vector3[] } {
    const count = Math.max(1, Math.floor(segments));
    const tangents: Vector3[] = [];
    const normals: Vector3[] = [];
    const binormals: Vector3[] = [];
    const vec = new Vector3();
    const axis = new Vector3();

    for (let i = 0; i <= count; i += 1) {
      const tangent = this.getTangentAt(i / count) as unknown as Vector3;
      tangents.push(new Vector3(tangent.x, tangent.y, tangent.z ?? 0).normalize());
    }

    // Pick the axis least aligned with the first tangent for a stable normal.
    let smallest = Number.MAX_VALUE;
    const tx = Math.abs(tangents[0].x);
    const ty = Math.abs(tangents[0].y);
    const tz = Math.abs(tangents[0].z);
    if (tx <= smallest) {
      smallest = tx;
      axis.set(1, 0, 0);
    }
    if (ty <= smallest) {
      smallest = ty;
      axis.set(0, 1, 0);
    }
    if (tz <= smallest) {
      axis.set(0, 0, 1);
    }
    vec.crossVectors(tangents[0], axis).normalize();
    normals[0] = new Vector3().crossVectors(tangents[0], vec).normalize();
    binormals[0] = new Vector3().crossVectors(tangents[0], normals[0]);

    for (let i = 1; i <= count; i += 1) {
      const current = tangents[i];
      const previous = tangents[i - 1];
      const normal = normals[i - 1].clone();
      vec.crossVectors(previous, current);
      const theta = Math.acos(MathUtils.clamp(previous.dot(current), -1, 1));
      if (theta > 1e-6) {
        if (vec.length() < 1e-6) {
          vec.crossVectors(
            current,
            Math.abs(current.x) < Math.abs(current.z)
              ? new Vector3(1, 0, 0)
              : new Vector3(0, 0, 1),
          );
        }
        vec.normalize();
        normal.applyAxisAngle(vec, theta).normalize();
      }
      normals[i] = normal;
      binormals[i] = new Vector3().crossVectors(current, normal);
    }

    if (closed) {
      let theta = Math.acos(MathUtils.clamp(normals[0].dot(normals[count]), -1, 1));
      theta /= count;
      if (tangents[0].dot(vec.crossVectors(normals[0], normals[count])) > 0) {
        theta = -theta;
      }
      for (let i = 1; i <= count; i += 1) {
        normals[i].applyAxisAngle(tangents[i], theta * i).normalize();
        binormals[i].crossVectors(tangents[i], normals[i]);
      }
    }

    return { tangents, normals, binormals };
  }
}

// ---------------------------------------------------------------------------
// 2D curves
// ---------------------------------------------------------------------------

/** Straight line between two 2D points. */
export class LineCurve extends Curve<Vector2> {
  v1: Vector2;
  v2: Vector2;

  constructor(v1 = new Vector2(), v2 = new Vector2()) {
    super();
    this.type = 'LineCurve';
    this.v1 = v1;
    this.v2 = v2;
  }

  getPoint(t: number, optionalTarget = new Vector2()): Vector2 {
    return optionalTarget.set(
      this.v1.x + (this.v2.x - this.v1.x) * t,
      this.v1.y + (this.v2.y - this.v1.y) * t,
    );
  }
}

/** Quadratic Bezier curve in 2D. */
export class QuadraticBezierCurve extends Curve<Vector2> {
  v0: Vector2;
  v1: Vector2;
  v2: Vector2;

  constructor(v0 = new Vector2(), v1 = new Vector2(), v2 = new Vector2()) {
    super();
    this.type = 'QuadraticBezierCurve';
    this.v0 = v0;
    this.v1 = v1;
    this.v2 = v2;
  }

  getPoint(t: number, optionalTarget = new Vector2()): Vector2 {
    const a = (1 - t) * (1 - t);
    const b = 2 * (1 - t) * t;
    const c = t * t;
    return optionalTarget.set(
      a * this.v0.x + b * this.v1.x + c * this.v2.x,
      a * this.v0.y + b * this.v1.y + c * this.v2.y,
    );
  }
}

/** Cubic Bezier curve in 2D. */
export class CubicBezierCurve extends Curve<Vector2> {
  v0: Vector2;
  v1: Vector2;
  v2: Vector2;
  v3: Vector2;

  constructor(
    v0 = new Vector2(),
    v1 = new Vector2(),
    v2 = new Vector2(),
    v3 = new Vector2(),
  ) {
    super();
    this.type = 'CubicBezierCurve';
    this.v0 = v0;
    this.v1 = v1;
    this.v2 = v2;
    this.v3 = v3;
  }

  getPoint(t: number, optionalTarget = new Vector2()): Vector2 {
    const a = (1 - t) ** 3;
    const b = 3 * (1 - t) ** 2 * t;
    const c = 3 * (1 - t) * t * t;
    const d = t ** 3;
    return optionalTarget.set(
      a * this.v0.x + b * this.v1.x + c * this.v2.x + d * this.v3.x,
      a * this.v0.y + b * this.v1.y + c * this.v2.y + d * this.v3.y,
    );
  }
}

/** Uniform Catmull-Rom spline through 2D points. */
export class SplineCurve extends Curve<Vector2> {
  points: Vector2[];

  constructor(points: Vector2[] = []) {
    super();
    this.type = 'SplineCurve';
    this.points = points;
  }

  getPoint(t: number, optionalTarget = new Vector2()): Vector2 {
    const points = this.points;
    if (points.length === 0) return optionalTarget.set(0, 0);
    if (points.length === 1) return optionalTarget.copy(points[0]);

    const p = (points.length - 1) * t;
    let intPoint = Math.floor(p);
    let weight = p - intPoint;
    if (weight === 0 && intPoint === points.length - 1) {
      intPoint = points.length - 2;
      weight = 1;
    }
    const p0 = points[intPoint === 0 ? intPoint : intPoint - 1];
    const p1 = points[intPoint];
    const p2 = points[intPoint > points.length - 2 ? points.length - 1 : intPoint + 1];
    const p3 = points[intPoint > points.length - 3 ? points.length - 1 : intPoint + 2];

    const px = new CubicPoly();
    const py = new CubicPoly();
    px.initCatmullRom(p0.x, p1.x, p2.x, p3.x, 0.5);
    py.initCatmullRom(p0.y, p1.y, p2.y, p3.y, 0.5);
    return optionalTarget.set(px.calc(weight), py.calc(weight));
  }
}

/** Elliptical arc in the XY plane. */
export class EllipseCurve extends Curve<Vector2> {
  aX: number;
  aY: number;
  xRadius: number;
  yRadius: number;
  aStartAngle: number;
  aEndAngle: number;
  aClockwise: boolean;
  aRotation: number;

  constructor(
    aX = 0,
    aY = 0,
    xRadius = 1,
    yRadius = 1,
    aStartAngle = 0,
    aEndAngle = Math.PI * 2,
    aClockwise = false,
    aRotation = 0,
  ) {
    super();
    this.type = 'EllipseCurve';
    this.aX = aX;
    this.aY = aY;
    this.xRadius = xRadius;
    this.yRadius = yRadius;
    this.aStartAngle = aStartAngle;
    this.aEndAngle = aEndAngle;
    this.aClockwise = aClockwise;
    this.aRotation = aRotation;
  }

  getPoint(t: number, optionalTarget = new Vector2()): Vector2 {
    const twoPi = Math.PI * 2;
    let deltaAngle = this.aEndAngle - this.aStartAngle;
    const samePoints = Math.abs(deltaAngle) < Number.EPSILON;

    while (deltaAngle < 0) deltaAngle += twoPi;
    while (deltaAngle > twoPi) deltaAngle -= twoPi;

    if (deltaAngle < Number.EPSILON) {
      deltaAngle = samePoints ? 0 : twoPi;
    }

    if (this.aClockwise && !samePoints) {
      deltaAngle = deltaAngle === twoPi ? -twoPi : deltaAngle - twoPi;
    }

    const angle = this.aStartAngle + t * deltaAngle;
    let x = this.aX + this.xRadius * Math.cos(angle);
    let y = this.aY + this.yRadius * Math.sin(angle);

    if (this.aRotation !== 0) {
      const cos = Math.cos(this.aRotation);
      const sin = Math.sin(this.aRotation);
      const tx = x - this.aX;
      const ty = y - this.aY;
      x = tx * cos - ty * sin + this.aX;
      y = tx * sin + ty * cos + this.aY;
    }
    return optionalTarget.set(x, y);
  }
}

// ---------------------------------------------------------------------------
// 3D curves
// ---------------------------------------------------------------------------

/** Straight line between two 3D points. */
export class LineCurve3 extends Curve<Vector3> {
  v1: Vector3;
  v2: Vector3;

  constructor(v1 = new Vector3(), v2 = new Vector3()) {
    super();
    this.type = 'LineCurve3';
    this.v1 = v1;
    this.v2 = v2;
  }

  getPoint(t: number, optionalTarget = new Vector3()): Vector3 {
    return optionalTarget.set(
      this.v1.x + (this.v2.x - this.v1.x) * t,
      this.v1.y + (this.v2.y - this.v1.y) * t,
      this.v1.z + (this.v2.z - this.v1.z) * t,
    );
  }
}

/** Quadratic Bezier curve in 3D. */
export class QuadraticBezierCurve3 extends Curve<Vector3> {
  v0: Vector3;
  v1: Vector3;
  v2: Vector3;

  constructor(v0 = new Vector3(), v1 = new Vector3(), v2 = new Vector3()) {
    super();
    this.type = 'QuadraticBezierCurve3';
    this.v0 = v0;
    this.v1 = v1;
    this.v2 = v2;
  }

  getPoint(t: number, optionalTarget = new Vector3()): Vector3 {
    const a = (1 - t) * (1 - t);
    const b = 2 * (1 - t) * t;
    const c = t * t;
    return optionalTarget.set(
      a * this.v0.x + b * this.v1.x + c * this.v2.x,
      a * this.v0.y + b * this.v1.y + c * this.v2.y,
      a * this.v0.z + b * this.v1.z + c * this.v2.z,
    );
  }
}

/** Cubic Bezier curve in 3D. */
export class CubicBezierCurve3 extends Curve<Vector3> {
  v0: Vector3;
  v1: Vector3;
  v2: Vector3;
  v3: Vector3;

  constructor(
    v0 = new Vector3(),
    v1 = new Vector3(),
    v2 = new Vector3(),
    v3 = new Vector3(),
  ) {
    super();
    this.type = 'CubicBezierCurve3';
    this.v0 = v0;
    this.v1 = v1;
    this.v2 = v2;
    this.v3 = v3;
  }

  getPoint(t: number, optionalTarget = new Vector3()): Vector3 {
    const a = (1 - t) ** 3;
    const b = 3 * (1 - t) ** 2 * t;
    const c = 3 * (1 - t) * t * t;
    const d = t ** 3;
    return optionalTarget.set(
      a * this.v0.x + b * this.v1.x + c * this.v2.x + d * this.v3.x,
      a * this.v0.y + b * this.v1.y + c * this.v2.y + d * this.v3.y,
      a * this.v0.z + b * this.v1.z + c * this.v2.z + d * this.v3.z,
    );
  }
}

export type CatmullRomCurveType = 'centripetal' | 'chordal' | 'catmullrom';

/** Cubic Hermite polynomial used by Catmull-Rom interpolation. */
class CubicPoly {
  private c0 = 0;
  private c1 = 0;
  private c2 = 0;
  private c3 = 0;

  init(x0: number, x1: number, t0: number, t1: number): void {
    this.c0 = x0;
    this.c1 = t0;
    this.c2 = -3 * x0 + 3 * x1 - 2 * t0 - t1;
    this.c3 = 2 * x0 - 2 * x1 + t0 + t1;
  }

  initCatmullRom(x0: number, x1: number, x2: number, x3: number, tension: number): void {
    this.init(x1, x2, tension * (x2 - x0), tension * (x3 - x1));
  }

  initNonuniformCatmullRom(
    x0: number,
    x1: number,
    x2: number,
    x3: number,
    dt0: number,
    dt1: number,
    dt2: number,
  ): void {
    let t1 = (x1 - x0) / dt0 - (x2 - x0) / (dt0 + dt1) + (x2 - x1) / dt1;
    let t2 = (x2 - x1) / dt1 - (x3 - x1) / (dt1 + dt2) + (x3 - x2) / dt2;
    t1 *= dt1;
    t2 *= dt1;
    this.init(x1, x2, t1, t2);
  }

  calc(t: number): number {
    const t2 = t * t;
    return this.c0 + this.c1 * t + this.c2 * t2 + this.c3 * t2 * t;
  }
}

/** Catmull-Rom spline through 3D control points. */
export class CatmullRomCurve3 extends Curve<Vector3> {
  points: Vector3[];
  closed: boolean;
  curveType: CatmullRomCurveType;
  tension: number;

  constructor(
    points: Vector3[] = [],
    closed = false,
    curveType: CatmullRomCurveType = 'centripetal',
    tension = 0.5,
  ) {
    super();
    this.type = 'CatmullRomCurve3';
    this.points = points;
    this.closed = closed;
    this.curveType = curveType;
    this.tension = tension;
  }

  getPoint(t: number, optionalTarget = new Vector3()): Vector3 {
    const points = this.points;
    const l = points.length;
    if (l === 0) return optionalTarget.set(0, 0, 0);
    if (l === 1) return optionalTarget.copy(points[0]);

    const p = (l - (this.closed ? 0 : 1)) * t;
    let intPoint = Math.floor(p);
    let weight = p - intPoint;

    if (this.closed) {
      intPoint += intPoint > 0 ? 0 : (Math.floor(Math.abs(intPoint) / l) + 1) * l;
    } else if (weight === 0 && intPoint === l - 1) {
      intPoint = l - 2;
      weight = 1;
    }

    let p0: Vector3;
    let p3: Vector3;
    if (this.closed || intPoint > 0) {
      p0 = points[(intPoint - 1) % l];
    } else {
      p0 = new Vector3().subVectors(points[0], points[1]).add(points[0]);
    }

    const p1 = points[intPoint % l];
    const p2 = points[(intPoint + 1) % l];

    if (this.closed || intPoint + 2 < l) {
      p3 = points[(intPoint + 2) % l];
    } else {
      p3 = new Vector3().subVectors(points[l - 1], points[l - 2]).add(points[l - 1]);
    }

    const px = new CubicPoly();
    const py = new CubicPoly();
    const pz = new CubicPoly();

    if (this.curveType === 'centripetal' || this.curveType === 'chordal') {
      const power = this.curveType === 'centripetal' ? 0.25 : 0.5;
      const dt0 = Math.max(p0.distanceToSquared(p1) ** power, 1e-4);
      const dt1 = Math.max(p1.distanceToSquared(p2) ** power, 1e-4);
      const dt2 = Math.max(p2.distanceToSquared(p3) ** power, 1e-4);
      px.initNonuniformCatmullRom(p0.x, p1.x, p2.x, p3.x, dt0, dt1, dt2);
      py.initNonuniformCatmullRom(p0.y, p1.y, p2.y, p3.y, dt0, dt1, dt2);
      pz.initNonuniformCatmullRom(p0.z, p1.z, p2.z, p3.z, dt0, dt1, dt2);
    } else {
      px.initCatmullRom(p0.x, p1.x, p2.x, p3.x, this.tension);
      py.initCatmullRom(p0.y, p1.y, p2.y, p3.y, this.tension);
      pz.initCatmullRom(p0.z, p1.z, p2.z, p3.z, this.tension);
    }

    return optionalTarget.set(px.calc(weight), py.calc(weight), pz.calc(weight));
  }
}

// ---------------------------------------------------------------------------
// CurvePath / Path
// ---------------------------------------------------------------------------

/**
 * Piecewise curve made from multiple `Curve` segments.
 *
 * Segment lookup, total length and arc-length mapping follow three.js: `t`
 * maps across the whole path, while each segment is sampled with `getPointAt`.
 */
export class CurvePath<T extends CurvePoint = Vector3> extends Curve<T> {
  curves: Curve<T>[] = [];
  autoClose = false;
  cacheLengths: number[] | null = null;

  constructor() {
    super();
    this.type = 'CurvePath';
  }

  add(curve: Curve<T>): this {
    this.curves.push(curve);
    this.cacheLengths = null;
    this.cacheArcLengths = null;
    this.needsUpdate = true;
    return this;
  }

  closePath(): this {
    if (this.curves.length === 0) return this;
    const first = this.curves[0].getPoint(0);
    const last = this.curves[this.curves.length - 1].getPoint(1);
    if (first instanceof Vector2 && last instanceof Vector2) {
      const line = new LineCurve(last.clone(), first.clone()) as unknown as Curve<T>;
      this.add(line);
    } else {
      const line = new LineCurve3(last.clone() as Vector3, first.clone() as Vector3) as unknown as Curve<T>;
      this.add(line);
    }
    return this;
  }

  override getPoint(t: number, optionalTarget?: T): T {
    const first = this.curves[0];
    const target = optionalTarget ?? ((first ? (first.getPoint(0).clone() as T) : (new Vector3() as unknown as T)));
    if (this.curves.length === 0) return target;

    const total = this.getLength();
    if (total <= 0) return this.curves[0].getPointAt(0, target);

    const d = Math.min(1, Math.max(0, t)) * total;
    const lengths = this.getCurveLengths();
    for (let i = 0; i < this.curves.length; i += 1) {
      const end = lengths[i];
      if (end >= d || i === this.curves.length - 1) {
        const start = i === 0 ? 0 : lengths[i - 1];
        const segmentLength = end - start;
        const u = segmentLength > 0 ? (d - start) / segmentLength : 0;
        return this.curves[i].getPointAt(Math.min(1, Math.max(0, u)), target);
      }
    }
    return target;
  }

  override getPointAt(u: number, optionalTarget?: T): T {
    const first = this.curves[0];
    const target = optionalTarget ?? ((first ? (first.getPoint(0).clone() as T) : (new Vector3() as unknown as T)));
    if (this.curves.length === 0) return target;

    const total = this.getLength();
    if (total <= 0) return this.curves[0].getPointAt(0, target);

    const d = Math.min(1, Math.max(0, u)) * total;
    const lengths = this.getCurveLengths();
    let start = 0;
    for (let i = 0; i < this.curves.length; i += 1) {
      const end = lengths[i];
      const segmentLength = end - start;
      if (d <= end || i === this.curves.length - 1) {
        const local = segmentLength > 0 ? (d - start) / segmentLength : 0;
        return this.curves[i].getPointAt(Math.min(1, Math.max(0, local)), target);
      }
      start = end;
    }
    return target;
  }

  override getLength(): number {
    const lengths = this.getCurveLengths();
    return lengths[lengths.length - 1] ?? 0;
  }

  override getLengths(divisions = this.arcLengthDivisions): number[] {
    return super.getLengths(divisions);
  }

  getCurveLengths(): number[] {
    if (this.cacheLengths && this.cacheLengths.length === this.curves.length) {
      return this.cacheLengths;
    }
    const lengths: number[] = [];
    let sum = 0;
    for (const curve of this.curves) {
      sum += curve.getLength();
      lengths.push(sum);
    }
    this.cacheLengths = lengths;
    return lengths;
  }

  override updateArcLengths(): void {
    this.needsUpdate = true;
    this.cacheArcLengths = null;
    this.cacheLengths = null;
    for (const curve of this.curves) curve.updateArcLengths();
    this.getCurveLengths();
  }
}

/**
 * 2D path builder mirroring the Canvas-style three.js `Path` API.
 *
 * `lineTo`/`quadraticCurveTo`/`bezierCurveTo` append curve segments starting
 * at the current point; `setFromPoints` resets the path to a polyline.
 */
export class Path extends CurvePath<Vector2> {
  currentPoint = new Vector2();

  constructor() {
    super();
    this.type = 'Path';
  }

  moveTo(x: number, y: number): this {
    this.currentPoint.set(x, y);
    return this;
  }

  lineTo(x: number, y: number): this {
    const from = this.currentPoint.clone();
    const to = new Vector2(x, y);
    this.add(new LineCurve(from, to));
    this.currentPoint.copy(to);
    return this;
  }

  quadraticCurveTo(aCx: number, aCy: number, x: number, y: number): this {
    const control = new Vector2(aCx, aCy);
    const to = new Vector2(x, y);
    this.add(new QuadraticBezierCurve(this.currentPoint.clone(), control, to));
    this.currentPoint.copy(to);
    return this;
  }

  bezierCurveTo(
    aCP1x: number,
    aCP1y: number,
    aCP2x: number,
    aCP2y: number,
    x: number,
    y: number,
  ): this {
    const control1 = new Vector2(aCP1x, aCP1y);
    const control2 = new Vector2(aCP2x, aCP2y);
    const to = new Vector2(x, y);
    this.add(new CubicBezierCurve(this.currentPoint.clone(), control1, control2, to));
    this.currentPoint.copy(to);
    return this;
  }

  splineThru(points: Vector2[]): this {
    const splinePoints = [this.currentPoint.clone(), ...points.map((point) => point.clone())];
    this.add(new SplineCurve(splinePoints));
    if (points.length > 0) this.currentPoint.copy(points[points.length - 1]);
    return this;
  }

  setFromPoints(points: ReadonlyArray<{ x: number; y: number }>): this {
    this.curves = [];
    this.cacheLengths = null;
    this.cacheArcLengths = null;
    this.needsUpdate = true;
    if (points.length > 0) {
      this.moveTo(points[0].x, points[0].y);
      for (let i = 1; i < points.length; i += 1) {
        this.lineTo(points[i].x, points[i].y);
      }
    }
    return this;
  }

  override closePath(): this {
    if (this.curves.length === 0) return this;
    const first = this.curves[0].getPoint(0);
    if (!this.currentPoint.equals(first, EPSILON)) {
      this.add(new LineCurve(this.currentPoint.clone(), first.clone()));
    }
    this.currentPoint.copy(first);
    this.cacheLengths = null;
    this.cacheArcLengths = null;
    return this;
  }

  /** Append a circular arc (three.js `Path.absarc`). */
  absarc(
    aX: number,
    aY: number,
    aRadius: number,
    aStartAngle: number,
    aEndAngle: number,
    aClockwise = false,
  ): this {
    return this.absellipse(aX, aY, aRadius, aRadius, aStartAngle, aEndAngle, aClockwise);
  }

  /** Append an elliptical arc (three.js `Path.absellipse`). */
  absellipse(
    aX: number,
    aY: number,
    xRadius: number,
    yRadius: number,
    aStartAngle: number,
    aEndAngle: number,
    aClockwise = false,
    aRotation = 0,
  ): this {
    const curve = new EllipseCurve(
      aX,
      aY,
      xRadius,
      yRadius,
      aStartAngle,
      aEndAngle,
      aClockwise,
      aRotation,
    );
    if (this.curves.length > 0) {
      const firstPoint = curve.getPoint(0);
      if (!firstPoint.equals(this.currentPoint, EPSILON)) {
        this.lineTo(firstPoint.x, firstPoint.y);
      }
    }
    this.add(curve);
    this.currentPoint.copy(curve.getPoint(1));
    return this;
  }
}

/** Sample every segment of a 2D path into an open polyline (no closing duplicate). */
function samplePath(path: Path, divisions: number): Vector2[] {
  const points: Vector2[] = [];
  const steps = Math.max(1, Math.floor(divisions));
  const push = (point: Vector2): void => {
    const last = points[points.length - 1];
    if (!last || !last.equals(point, 1e-9)) points.push(point.clone());
  };
  for (const curve of path.curves) {
    const count = curve instanceof LineCurve ? 1 : steps;
    for (let i = 0; i <= count; i += 1) push(curve.getPoint(i / count));
  }
  if (points.length > 1 && points[0].equals(points[points.length - 1], 1e-9)) {
    points.pop();
  }
  return points;
}

/**
 * 2D shape for `ShapeGeometry` / `ExtrudeGeometry` (three.js `Shape`).
 *
 * A `Shape` is a `Path` plus optional `holes`. `extractPoints()` samples the
 * outline and holes into plain `Vector2` rings; polygon rings are implicitly
 * closed (the closing duplicate is dropped).
 */
export class Shape extends Path {
  holes: Path[] = [];

  constructor() {
    super();
    this.type = 'Shape';
  }

  /** Sample outline + holes into `Vector2` rings. */
  extractPoints(divisions = 12): { shape: Vector2[]; holes: Vector2[][] } {
    return {
      shape: samplePath(this, divisions),
      holes: this.holes.map((hole) => samplePath(hole, divisions)),
    };
  }

  /** Sampled hole rings (three.js `Shape.getPointsHoles`). */
  getPointsHoles(divisions = 12): Vector2[][] {
    return this.holes.map((hole) => samplePath(hole, divisions));
  }
}
