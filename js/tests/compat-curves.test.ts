import { describe, expect, it } from 'vitest';
import {
  CatmullRomCurve3,
  CubicBezierCurve,
  CubicBezierCurve3,
  Curve,
  CurvePath,
  EllipseCurve,
  LineCurve,
  LineCurve3,
  Path,
  QuadraticBezierCurve,
  QuadraticBezierCurve3,
  SplineCurve,
  Vector2,
  Vector3,
} from '../src/compat';

describe('compat Vector2 arithmetic and curves', () => {
  it('supports Vector2 arithmetic used by curves and overlays', () => {
    const a = new Vector2(3, 4);
    expect(a.length()).toBe(5);
    expect(a.lengthSq()).toBe(25);
    const normal = a.clone().normalize();
    expect(normal.x).toBeCloseTo(0.6, 6);
    expect(normal.y).toBeCloseTo(0.8, 6);

    const b = new Vector2(1, 2);
    expect(new Vector2().addVectors(a, b).toArray()).toEqual([4, 6]);
    expect(b.clone().sub(a).toArray()).toEqual([-2, -2]);
    expect(b.clone().multiplyScalar(3).toArray()).toEqual([3, 6]);
    expect(b.clone().divideScalar(2).toArray()).toEqual([0.5, 1]);
    expect(b.clone().negate().toArray()).toEqual([-1, -2]);
    expect(a.dot(b)).toBe(11);
    expect(new Vector2(1, 0).cross(new Vector2(0, 1))).toBe(1);
    expect(a.distanceTo(b)).toBeCloseTo(Math.sqrt(8), 6);
    expect(a.distanceToSquared(b)).toBeCloseTo(8, 6);
    expect(new Vector2(0, 0).lerpVectors(new Vector2(0, 0), new Vector2(10, 20), 0.25).toArray()).toEqual([2.5, 5]);
    expect(new Vector2(0, 0).lerp(new Vector2(4, 8), 0.5).toArray()).toEqual([2, 4]);
    expect(new Vector2(1, 2).add(new Vector2(3, 4)).sub(new Vector2(1, 1)).toArray()).toEqual([3, 5]);
    expect(new Vector3(1, 2, 3).distanceToSquared(new Vector3(4, 6, 3))).toBe(25);
  });

  it('samples 2D line, quadratic and cubic Bezier curves', () => {
    const line = new LineCurve(new Vector2(0, 0), new Vector2(2, 6));
    expect(line.getPoint(0.5).toArray()).toEqual([1, 3]);
    expect(line.getPoint(0).toArray()).toEqual([0, 0]);
    expect(line.getPoint(1).toArray()).toEqual([2, 6]);
    const target = new Vector2();
    expect(line.getPoint(0.25, target)).toBe(target);
    expect(target.toArray()).toEqual([0.5, 1.5]);
    expect(line.getLength()).toBeCloseTo(Math.sqrt(40), 5);
    const lineHalf = line.getPointAt(0.5);
    expect(lineHalf.x).toBeCloseTo(1, 6);
    expect(lineHalf.y).toBeCloseTo(3, 6);
    const tangent = line.getTangentAt(0.25);
    expect(tangent.x).toBeCloseTo(2 / Math.sqrt(40), 6);
    expect(tangent.y).toBeCloseTo(6 / Math.sqrt(40), 6);

    const quadratic = new QuadraticBezierCurve(
      new Vector2(0, 0),
      new Vector2(2, 4),
      new Vector2(4, 0),
    );
    expect(quadratic.getPoint(0.5).toArray()).toEqual([2, 2]);
    expect(quadratic.getPoint(0).toArray()).toEqual([0, 0]);
    expect(quadratic.getPoint(1).toArray()).toEqual([4, 0]);
    const qTarget = new Vector2();
    expect(quadratic.getPoint(0.25, qTarget)).toBe(qTarget);
    expect(qTarget.x).toBeCloseTo(1, 6);
    expect(qTarget.y).toBeCloseTo(1.5, 6);

    const straightQuadratic = new QuadraticBezierCurve(
      new Vector2(0, 0),
      new Vector2(1, 0),
      new Vector2(2, 0),
    );
    expect(straightQuadratic.getPoint(0.5).toArray()).toEqual([1, 0]);
    expect(straightQuadratic.getLength()).toBeCloseTo(2, 4);
    expect(straightQuadratic.getTangentAt(0.4).x).toBeCloseTo(1, 5);

    const cubic = new CubicBezierCurve(
      new Vector2(0, 0),
      new Vector2(1, 0),
      new Vector2(2, 1),
      new Vector2(3, 1),
    );
    const midpoint = cubic.getPoint(0.5);
    expect(midpoint.x).toBeCloseTo(1.5, 6);
    expect(midpoint.y).toBeCloseTo(0.5, 6);
    expect(cubic.getPoint(0).toArray()).toEqual([0, 0]);
    expect(cubic.getPoint(1).toArray()).toEqual([3, 1]);

    const straightCubic = new CubicBezierCurve(
      new Vector2(0, 0),
      new Vector2(1, 0),
      new Vector2(2, 0),
      new Vector2(3, 0),
    );
    expect(straightCubic.getLength()).toBeCloseTo(3, 4);
    expect(straightCubic.getPointAt(0.5).x).toBeCloseTo(1.5, 4);
  });

  it('samples 3D line, quadratic and cubic Bezier curves with target reuse', () => {
    const line = new LineCurve3(new Vector3(0, 0, 0), new Vector3(3, 4, 0));
    expect(line.getLength()).toBeCloseTo(5, 10);
    expect(line.getLengths(4).map((n) => Number(n.toFixed(5)))).toEqual([0, 1.25, 2.5, 3.75, 5]);
    const target = new Vector3();
    expect(line.getPoint(0.5, target)).toBe(target);
    expect(target.toArray()).toEqual([1.5, 2, 0]);
    const lineHalf = line.getPointAt(0.5);
    expect(lineHalf.x).toBeCloseTo(1.5, 6);
    expect(lineHalf.y).toBeCloseTo(2, 6);
    expect(lineHalf.z).toBe(0);
    expect(line.getSpacedPoints(4).map((p) => Number(p.x.toFixed(5)))).toEqual([0, 0.75, 1.5, 2.25, 3]);

    const quadratic = new QuadraticBezierCurve3(
      new Vector3(0, 0, 0),
      new Vector3(0, 2, 0),
      new Vector3(2, 2, 2),
    );
    const qMid = quadratic.getPoint(0.5);
    expect(qMid.x).toBeCloseTo(0.5, 6);
    expect(qMid.y).toBeCloseTo(1.5, 6);
    expect(qMid.z).toBeCloseTo(0.5, 6);
    expect(quadratic.getPoint(0).toArray()).toEqual([0, 0, 0]);
    expect(quadratic.getPoint(1).toArray()).toEqual([2, 2, 2]);

    const cubic = new CubicBezierCurve3(
      new Vector3(0, 0, 0),
      new Vector3(1, 0, 0),
      new Vector3(2, 1, 0),
      new Vector3(3, 1, 0),
    );
    const cMid = cubic.getPoint(0.5);
    expect(cMid.x).toBeCloseTo(1.5, 6);
    expect(cMid.y).toBeCloseTo(0.5, 6);
    expect(cMid.z).toBe(0);
    const cTarget = new Vector3();
    expect(cubic.getPoint(0.25, cTarget)).toBe(cTarget);
    expect(cTarget.x).toBeGreaterThan(0);
    expect(cTarget.x).toBeLessThan(1.5);

    const straight = new CubicBezierCurve3(
      new Vector3(0, 0, 0),
      new Vector3(1, 0, 0),
      new Vector3(2, 0, 0),
      new Vector3(3, 0, 0),
    );
    expect(straight.getLength()).toBeCloseTo(3, 4);
  });

  it('supports EllipseCurve circles, arcs, clockwise and rotation', () => {
    const circle = new EllipseCurve(1, 2, 2, 2);
    expect(circle.getPoint(0).x).toBeCloseTo(3, 6);
    expect(circle.getPoint(0).y).toBeCloseTo(2, 6);
    expect(circle.getPoint(0.25).x).toBeCloseTo(1, 6);
    expect(circle.getPoint(0.25).y).toBeCloseTo(4, 6);
    expect(circle.getPoint(0.5).x).toBeCloseTo(-1, 6);
    expect(circle.getPoint(0.5).y).toBeCloseTo(2, 6);
    expect(circle.getLength()).toBeCloseTo(Math.PI * 4, 1);

    const ellipse = new EllipseCurve(0, 0, 2, 1);
    expect(ellipse.getPoint(0).toArray()).toEqual([2, 0]);
    expect(ellipse.getPoint(0.25).x).toBeCloseTo(0, 6);
    expect(ellipse.getPoint(0.25).y).toBeCloseTo(1, 6);

    const rotated = new EllipseCurve(0, 0, 2, 1, 0, Math.PI * 2, false, Math.PI / 2);
    const start = rotated.getPoint(0);
    expect(start.x).toBeCloseTo(0, 6);
    expect(start.y).toBeCloseTo(2, 6);

    const cw = new EllipseCurve(0, 0, 1, 1, 0, Math.PI / 2, true);
    const cwEnd = cw.getPoint(1);
    expect(cwEnd.x).toBeCloseTo(0, 6);
    expect(cwEnd.y).toBeCloseTo(1, 6);
    const cwMid = cw.getPoint(0.5);
    expect(cwMid.x).toBeCloseTo(-Math.SQRT1_2, 5);
    expect(cwMid.y).toBeCloseTo(-Math.SQRT1_2, 5);

    const ccw = new EllipseCurve(0, 0, 1, 1, 0, Math.PI / 2, false);
    const ccwMid = ccw.getPoint(0.5);
    expect(ccwMid.x).toBeCloseTo(Math.SQRT1_2, 5);
    expect(ccwMid.y).toBeCloseTo(Math.SQRT1_2, 5);

    const target = new Vector2();
    expect(circle.getPoint(0.125, target)).toBe(target);
  });

  it('interpolates 2D SplineCurve control points', () => {
    const points = [
      new Vector2(0, 0),
      new Vector2(1, 2),
      new Vector2(2, 0),
      new Vector2(3, 2),
    ];
    const spline = new SplineCurve(points);
    expect(spline.getPoint(0).toArray()).toEqual([0, 0]);
    expect(spline.getPoint(1 / 3).x).toBeCloseTo(1, 6);
    expect(spline.getPoint(1 / 3).y).toBeCloseTo(2, 6);
    expect(spline.getPoint(2 / 3).x).toBeCloseTo(2, 6);
    expect(spline.getPoint(2 / 3).y).toBeCloseTo(0, 6);
    expect(spline.getPoint(1).x).toBeCloseTo(3, 6);
    expect(spline.getPoint(1).y).toBeCloseTo(2, 6);
    expect(spline.getLength()).toBeGreaterThan(3);
    expect(new SplineCurve().getPoint(0.5).toArray()).toEqual([0, 0]);
    expect(new SplineCurve([new Vector2(5, -2)]).getPoint(0.5).toArray()).toEqual([5, -2]);
  });
});

describe('compat CatmullRomCurve3 and arc-length sampling', () => {
  it('passes through control points on open Catmull-Rom curves', () => {
    const points = [
      new Vector3(0, 0, 0),
      new Vector3(1, 0, 0),
      new Vector3(2, 0, 0),
      new Vector3(3, 0, 0),
    ];
    const curve = new CatmullRomCurve3(points, false, 'centripetal');
    expect(curve.getPoint(0).toArray()).toEqual([0, 0, 0]);
    expect(curve.getPoint(1).toArray()).toEqual([3, 0, 0]);
    expect(curve.getPoint(0.5).x).toBeCloseTo(1.5, 6);
    expect(curve.getPoint(1 / 3).x).toBeCloseTo(1, 5);
    expect(curve.getPoint(2 / 3).x).toBeCloseTo(2, 5);
    expect(curve.getLength()).toBeCloseTo(3, 4);
    expect(curve.getPointAt(0.5).x).toBeCloseTo(1.5, 5);
    const target = new Vector3();
    expect(curve.getPoint(0.5, target)).toBe(target);
  });

  it('distinguishes centripetal, chordal and uniform Catmull-Rom variants', () => {
    const points = [
      new Vector3(0, 0, 0),
      new Vector3(1, 0, 0),
      new Vector3(8, 2, 0),
      new Vector3(9, 2, 0),
    ];
    const centripetal = new CatmullRomCurve3(points, false, 'centripetal');
    const chordal = new CatmullRomCurve3(points, false, 'chordal');
    const uniform = new CatmullRomCurve3(points, false, 'catmullrom', 0.5);
    for (const curve of [centripetal, chordal, uniform]) {
      for (const t of [0, 0.25, 0.5, 0.75, 1]) {
        const p = curve.getPoint(t);
        expect(Number.isFinite(p.x) && Number.isFinite(p.y) && Number.isFinite(p.z)).toBe(true);
      }
      expect(curve.getPoint(1 / 3).x).toBeCloseTo(1, 5);
      expect(curve.getPoint(2 / 3).x).toBeCloseTo(8, 5);
    }
    const c = centripetal.getPoint(0.25);
    const ch = chordal.getPoint(0.25);
    const u = uniform.getPoint(0.25);
    expect(Math.abs(c.x - ch.x) + Math.abs(c.x - u.x)).toBeGreaterThan(1e-3);
    expect(Math.abs(ch.x - u.x)).toBeGreaterThan(1e-3);

    const loose = new CatmullRomCurve3(points, false, 'catmullrom', 0);
    expect(Math.abs(loose.getPoint(0.25).y - uniform.getPoint(0.25).y)).toBeGreaterThan(1e-4);
  });

  it('closes Catmull-Rom loops and tolerates duplicate points', () => {
    const points = [
      new Vector3(0, 0, 0),
      new Vector3(4, 1, 0),
      new Vector3(2, 3, 1),
    ];
    const curve = new CatmullRomCurve3(points, true, 'centripetal');
    expect(curve.getPoint(0).toArray()).toEqual([0, 0, 0]);
    expect(curve.getPoint(1 / 3).x).toBeCloseTo(4, 5);
    expect(curve.getPoint(1 / 3).y).toBeCloseTo(1, 5);
    expect(curve.getPoint(2 / 3).x).toBeCloseTo(2, 5);
    expect(curve.getPoint(2 / 3).y).toBeCloseTo(3, 5);
    const nearEnd = curve.getPoint(1);
    expect(nearEnd.x).toBeCloseTo(0, 5);
    expect(nearEnd.y).toBeCloseTo(0, 5);
    expect(nearEnd.z).toBeCloseTo(0, 5);
    expect(curve.getPoint(0.5, new Vector3()).distanceTo(curve.getPoint(0.5))).toBe(0);
    expect(curve.getLength()).toBeGreaterThan(10);
    expect(curve.getTangentAt(0.25).length()).toBeCloseTo(1, 5);

    const duplicated = new CatmullRomCurve3([
      new Vector3(0, 0, 0),
      new Vector3(0, 0, 0),
      new Vector3(2, 0, 0),
    ]);
    for (const t of [0, 0.2, 0.5, 0.8, 1]) {
      const p = duplicated.getPoint(t);
      expect(Number.isFinite(p.x) && Number.isFinite(p.y) && Number.isFinite(p.z)).toBe(true);
    }
  });

  it('caches arc lengths and refreshes after control-point edits', () => {
    const line = new LineCurve3(new Vector3(0, 0, 0), new Vector3(3, 4, 0));
    line.arcLengthDivisions = 20;
    const first = line.getLengths();
    expect(line.getLengths()).toBe(first);
    expect(line.cacheArcLengths).toBe(first);

    line.v2.set(6, 8, 0);
    // The cached table is stale until updateArcLengths() is called.
    expect(line.getLength()).toBeCloseTo(5, 10);
    line.updateArcLengths();
    expect(line.getLength()).toBeCloseTo(10, 10);
    expect(line.getPointAt(0.5).x).toBeCloseTo(3, 5);
    expect(line.getPointAt(0.5).y).toBeCloseTo(4, 5);

    const tangent = new Vector3();
    expect(line.getTangentAt(0.5, tangent)).toBe(tangent);
    expect(tangent.length()).toBeCloseTo(1, 6);
    expect(tangent.x).toBeCloseTo(0.6, 5);
    expect(tangent.y).toBeCloseTo(0.8, 5);

    expect(line.getPoints(4)).toHaveLength(5);
    expect(line.getSpacedPoints(4)).toHaveLength(5);
    expect(line.getUtoTmapping(0.5)).toBeCloseTo(0.5, 4);
    expect(new LineCurve3(new Vector3(), new Vector3()).getUtoTmapping(0.5)).toBe(0);
  });

  it('spaces points evenly by arc length on a curved path', () => {
    const curve = new QuadraticBezierCurve3(
      new Vector3(0, 0, 0),
      new Vector3(2, 4, 0),
      new Vector3(4, 0, 0),
    );
    // The parabola is symmetric, so the arc-length midpoint is the t=0.5 point.
    const half = curve.getPointAt(0.5);
    expect(half.x).toBeCloseTo(2, 5);
    expect(half.y).toBeCloseTo(2, 5);

    const spaced = curve.getSpacedPoints(8);
    const segmentLengths: number[] = [];
    for (let i = 1; i < spaced.length; i += 1) {
      segmentLengths.push(spaced[i].distanceTo(spaced[i - 1]));
    }
    const min = Math.min(...segmentLengths);
    const max = Math.max(...segmentLengths);
    expect(max / min).toBeLessThan(1.02);
    expect(spaced[0].toArray()).toEqual([0, 0, 0]);
    expect(spaced[8].x).toBeCloseTo(4, 5);
    const tangent = curve.getTangentAt(0);
    expect(tangent.length()).toBeCloseTo(1, 5);
    expect(tangent.x).toBeCloseTo(2 / Math.sqrt(20), 3);
    expect(tangent.y).toBeCloseTo(4 / Math.sqrt(20), 3);
  });

  it('allows custom Curve subclasses', () => {
    class Parabola extends Curve<Vector3> {
      getPoint(t: number, optionalTarget = new Vector3()): Vector3 {
        return optionalTarget.set(t, t * t, 0);
      }
    }
    const curve = new Parabola();
    expect(curve.type).toBe('Curve');
    expect(curve.getPoint(0.5).toArray()).toEqual([0.5, 0.25, 0]);
    expect(curve.getPointAt(0)).toEqual(new Vector3(0, 0, 0));
    expect(curve.getPointAt(1).x).toBeCloseTo(1, 6);
    const copy = new Parabola().copy(curve);
    expect(copy.arcLengthDivisions).toBe(curve.arcLengthDivisions);
  });
});

describe('compat CurvePath and Path', () => {
  it('chains 3D curves with segment lookup and arc-length mapping', () => {
    const path = new CurvePath<Vector3>();
    path.add(new LineCurve3(new Vector3(0, 0, 0), new Vector3(1, 0, 0)));
    path.add(new LineCurve3(new Vector3(1, 0, 0), new Vector3(1, 3, 0)));
    expect(path.getLength()).toBeCloseTo(4, 6);
    expect(path.getPoint(0).toArray()).toEqual([0, 0, 0]);
    expect(path.getPoint(1).toArray()).toEqual([1, 3, 0]);
    const boundary = path.getPoint(0.25);
    expect(boundary.x).toBeCloseTo(1, 5);
    expect(boundary.y).toBeCloseTo(0, 5);
    const mid = path.getPoint(0.5);
    expect(mid.x).toBeCloseTo(1, 5);
    expect(mid.y).toBeCloseTo(1, 5);
    const at = path.getPointAt(0.75);
    expect(at.x).toBeCloseTo(1, 5);
    expect(at.y).toBeCloseTo(2, 5);
    const spaced = path.getSpacedPoints(4);
    expect(spaced).toHaveLength(5);
    for (const [index, [x, y]] of [
      [0, 0],
      [1, 0],
      [1, 1],
      [1, 2],
      [1, 3],
    ].entries()) {
      expect(spaced[index].x).toBeCloseTo(x, 5);
      expect(spaced[index].y).toBeCloseTo(y, 5);
    }

    const triangle = new CurvePath<Vector3>();
    triangle.add(new LineCurve3(new Vector3(0, 0, 0), new Vector3(3, 0, 0)));
    triangle.add(new LineCurve3(new Vector3(3, 0, 0), new Vector3(3, 4, 0)));
    expect(triangle.closePath().getLength()).toBeCloseTo(12, 5);
    const closedMid = triangle.getPointAt(0.5);
    expect(closedMid.x).toBeCloseTo(3, 5);
    expect(closedMid.y).toBeCloseTo(3, 5);

    const target = new Vector3();
    expect(path.getPoint(0.5, target)).toBe(target);
    expect(new CurvePath<Vector3>().getLength()).toBe(0);
  });

  it('invalidates path lengths when adding segments or updating', () => {
    const path = new CurvePath<Vector3>();
    path.add(new LineCurve3(new Vector3(0, 0, 0), new Vector3(1, 0, 0)));
    expect(path.getLength()).toBeCloseTo(1, 6);
    path.add(new LineCurve3(new Vector3(1, 0, 0), new Vector3(1, 2, 0)));
    expect(path.getLength()).toBeCloseTo(3, 6);
    (path.curves[1] as LineCurve3).v2.set(1, 5, 0);
    path.updateArcLengths();
    expect(path.getLength()).toBeCloseTo(6, 6);
  });

  it('builds 2D paths with line/quadratic/cubic/spline/close commands', () => {
    const square = new Path();
    square.setFromPoints([
      { x: 0, y: 0 },
      { x: 1, y: 0 },
      { x: 1, y: 1 },
      { x: 0, y: 1 },
    ]);
    expect(square.curves).toHaveLength(3);
    square.closePath();
    expect(square.curves).toHaveLength(4);
    expect(square.getLength()).toBeCloseTo(4, 5);
    const mid = square.getPointAt(0.5);
    expect(mid.x).toBeCloseTo(1, 5);
    expect(mid.y).toBeCloseTo(1, 5);
    const quarter = square.getPointAt(0.25);
    expect(quarter.x).toBeCloseTo(1, 5);
    expect(quarter.y).toBeCloseTo(0, 5);
    expect(square.currentPoint.x).toBe(0);
    expect(square.currentPoint.y).toBe(0);

    const mixed = new Path();
    mixed.moveTo(0, 0).lineTo(2, 0).quadraticCurveTo(2, 2, 0, 2);
    expect(mixed.curves).toHaveLength(2);
    expect(mixed.getPoint(0).toArray()).toEqual([0, 0]);
    const end = mixed.getPoint(1);
    expect(end.x).toBeCloseTo(0, 5);
    expect(end.y).toBeCloseTo(2, 5);
    expect(mixed.getLength()).toBeGreaterThan(4);

    mixed.bezierCurveTo(-1, 2, -1, 0, 0, 0);
    expect(mixed.curves).toHaveLength(3);
    expect(mixed.curves[2]).toBeInstanceOf(CubicBezierCurve);
    const closedEnd = mixed.getPoint(1);
    expect(closedEnd.x).toBeCloseTo(0, 5);
    expect(closedEnd.y).toBeCloseTo(0, 5);

    const spline = new Path();
    spline.moveTo(0, 0).splineThru([new Vector2(1, 2), new Vector2(2, 0)]);
    expect(spline.curves).toHaveLength(1);
    expect(spline.curves[0]).toBeInstanceOf(SplineCurve);
    expect(spline.currentPoint.toArray()).toEqual([2, 0]);
    expect(spline.getLength()).toBeGreaterThan(2);
    expect(new Path().closePath().curves).toHaveLength(0);
  });

  it('closes 2D CurvePath chains by appending a line segment', () => {
    const path = new CurvePath<Vector2>();
    path.add(new LineCurve(new Vector2(0, 0), new Vector2(3, 0)));
    path.add(new LineCurve(new Vector2(3, 0), new Vector2(3, 4)));
    path.closePath();
    expect(path.curves).toHaveLength(3);
    expect(path.getLength()).toBeCloseTo(12, 5);
    const p = path.getPoint(1);
    expect(p.x).toBeCloseTo(0, 5);
    expect(p.y).toBeCloseTo(0, 5);
    expect(path.getPoint(0)).toEqual(new Vector2(0, 0));
    expect(new CurvePath<Vector2>().closePath().curves).toHaveLength(0);
  });
});
