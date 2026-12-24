import { describe, expect, it } from 'vitest';
import {
  Box3,
  Frustum,
  Group,
  Matrix3,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  Plane,
  Quaternion,
  Ray,
  Raycaster,
  Sphere,
  Spherical,
  Vector2,
  Vector3,
  Vector4,
} from '../src/compat';

function expectVec3(v: Vector3, x: number, y: number, z: number, digits = 5): void {
  expect(v.x).toBeCloseTo(x, digits);
  expect(v.y).toBeCloseTo(y, digits);
  expect(v.z).toBeCloseTo(z, digits);
}

describe('compat math primitives', () => {
  it('supports three.js-style Matrix4 set/basis/maxScale helpers', () => {
    const m = new Matrix4().set(
      1, 2, 3, 4,
      5, 6, 7, 8,
      9, 10, 11, 12,
      13, 14, 15, 16,
    );
    // Row-major arguments map into column-major storage (te[col * 4 + row]).
    expect(m.elements[0]).toBe(1);
    expect(m.elements[1]).toBe(5);
    expect(m.elements[4]).toBe(2);
    expect(m.elements[12]).toBe(4);
    expect(m.elements[3]).toBe(13);
    expect(m.elements[15]).toBe(16);

    const basis = new Matrix4().makeBasis(
      new Vector3(1, 0, 0),
      new Vector3(0, 2, 0),
      new Vector3(0, 0, 3),
    );
    const x = new Vector3();
    const y = new Vector3();
    const z = new Vector3();
    basis.extractBasis(x, y, z);
    expectVec3(x, 1, 0, 0);
    expectVec3(y, 0, 2, 0);
    expectVec3(z, 0, 0, 3);
    expect(basis.getMaxScaleOnAxis()).toBeCloseTo(3, 5);

    const point = new Vector3(1, 2, 3).applyMatrix4(new Matrix4().compose(
      new Vector3(10, 0, 0),
      new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2),
      new Vector3(1, 1, 1),
    ));
    expectVec3(point, 13, 2, -1);
  });

  it('builds a real view matrix for arbitrary lookAt angles', () => {
    const view = new Matrix4().lookAt(
      new Vector3(5, 0, 0),
      new Vector3(0, 0, 0),
      new Vector3(0, 1, 0),
    );
    // Origin is 5 units in front of the camera → camera-space (0, 0, -5).
    expectVec3(new Vector3(0, 0, 0).applyMatrix4(view), 0, 0, -5);
    // World -Z is the camera's right (+X local) when looking from +X to origin.
    expectVec3(view.applyToDirection(new Vector3(0, 0, -1)), 1, 0, 0);
    // Camera forward (local -Z) maps to world -X.
    expectVec3(view.applyToDirection(new Vector3(-1, 0, 0)), 0, 0, -1);
    // A point at +Z world from a camera on +X looking at origin lies to the left.
    expectVec3(new Vector3(0, 0, 1).applyMatrix4(view), -1, 0, -5);
  });

  it('adds Vector3 min/max/clamp/axis-angle helpers', () => {
    const v = new Vector3(2, -3, 0.5);
    expect(v.clone().min(new Vector3(1, 0, 1)).toArray()).toEqual([1, -3, 0.5]);
    expect(v.clone().max(new Vector3(1, 0, 1)).toArray()).toEqual([2, 0, 1]);
    expect(v.clone().clamp(new Vector3(-1, -1, 0), new Vector3(1, 1, 1)).toArray()).toEqual([
      1, -1, 0.5,
    ]);
    expect(v.clone().negate().toArray()).toEqual([-2, 3, -0.5]);
    expectVec3(new Vector3(1, 0, 0).applyAxisAngle(new Vector3(0, 0, 1), Math.PI / 2), 0, 1, 0);
    expect(new Vector3().setScalar(4).length()).toBeCloseTo(Math.sqrt(48), 6);
  });

  it('implements Vector4 arithmetic and homogeneous transforms', () => {
    const a = new Vector4(1, 2, 3, 4);
    const b = new Vector4(4, 3, 2, 1);
    expect(a.clone().add(b).toArray()).toEqual([5, 5, 5, 5]);
    expect(a.clone().sub(b).toArray()).toEqual([-3, -1, 1, 3]);
    expect(a.dot(b)).toBe(20);
    expect(a.length()).toBeCloseTo(Math.sqrt(30), 6);
    expect(a.clone().multiplyScalar(2).divideScalar(4).toArray()).toEqual([0.5, 1, 1.5, 2]);
    const normalized4 = new Vector4(3, 4, 0, 0).normalize();
    expect(normalized4.x).toBeCloseTo(0.6, 6);
    expect(normalized4.y).toBeCloseTo(0.8, 6);
    expect(normalized4.z).toBe(0);
    expect(normalized4.w).toBe(0);
    expect(a.equals(new Vector4(1, 2, 3, 4))).toBe(true);
    expect(a.equals(new Vector4(1.1, 2, 3, 4), 0.2)).toBe(true);

    const translated = new Vector4(1, 2, 3, 1).applyMatrix4(
      new Matrix4().makeTranslation(10, 20, 30),
    );
    expect(translated.toArray()).toEqual([11, 22, 33, 1]);
    const restored = new Vector4().fromArray([7, 8, 9, 10]);
    expect(restored.toArray()).toEqual([7, 8, 9, 10]);
  });

  it('implements Matrix3 multiplication, inverse, transpose and normal matrices', () => {
    const a = new Matrix3().set(1, 2, 3, 0, 1, 4, 5, 6, 0);
    expect(a.determinant()).toBeCloseTo(1, 6);
    const identity = a.clone().multiply(a.clone().invert());
    for (let i = 0; i < 9; i += 1) {
      expect(identity.elements[i]).toBeCloseTo(i % 4 === 0 ? 1 : 0, 5);
    }

    const m = new Matrix3().set(1, 2, 3, 4, 5, 6, 7, 8, 10);
    expect(m.determinant()).toBeCloseTo(-3, 5);
    const transposed = m.clone().transpose();
    expect(transposed.elements[1]).toBeCloseTo(m.elements[3], 6);
    expect(transposed.elements[3]).toBeCloseTo(m.elements[1], 6);

    const from4 = new Matrix3().setFromMatrix4(
      new Matrix4().set(
        1, 2, 3, 4,
        5, 6, 7, 8,
        9, 10, 11, 12,
        13, 14, 15, 16,
      ),
    );
    expect(Array.from(from4.elements)).toEqual([1, 5, 9, 2, 6, 10, 3, 7, 11]);
    const round = new Matrix3().fromArray(from4.toArray());
    expect(round.equals(from4)).toBe(true);

    // Normal matrix of a scale(2, 1, 1) is diag(0.5, 1, 1).
    const normal = new Matrix3().getNormalMatrix(new Matrix4().makeScale(2, 1, 1));
    expect(normal.elements[0]).toBeCloseTo(0.5, 5);
    expect(normal.elements[4]).toBeCloseTo(1, 5);
    expect(new Vector3(1, 0, 0).applyMatrix3(from4).toArray()).toEqual([1, 5, 9]);
    expectVec3(new Vector3(2, 0, 0).applyNormalMatrix(new Matrix3().getNormalMatrix(
      new Matrix4().makeScale(2, 1, 1),
    )), 1, 0, 0);
  });

  it('converts between cartesian and spherical coordinates', () => {
    const spherical = new Spherical().setFromVector3(new Vector3(0, 5, 0));
    expect(spherical.radius).toBeCloseTo(5, 5);
    expect(spherical.phi).toBeCloseTo(0, 5);

    const diagonal = new Spherical().setFromVector3(new Vector3(1, 1, 1));
    expect(diagonal.radius).toBeCloseTo(Math.sqrt(3), 5);
    expect(diagonal.phi).toBeCloseTo(Math.acos(1 / Math.sqrt(3)), 5);
    expect(diagonal.theta).toBeCloseTo(Math.PI / 4, 5);

    const back = new Vector3(
      diagonal.radius * Math.sin(diagonal.phi) * Math.sin(diagonal.theta),
      diagonal.radius * Math.cos(diagonal.phi),
      diagonal.radius * Math.sin(diagonal.phi) * Math.cos(diagonal.theta),
    );
    expectVec3(back, 1, 1, 1);

    const pole = new Spherical(1, 0, 0).makeSafe();
    expect(pole.phi).toBeGreaterThan(0);
    expect(pole.phi).toBeLessThan(Math.PI);
    expect(new Spherical().setFromCartesianCoords(0, 0, 0).radius).toBe(0);
    expect(new Spherical(2, 1, 0.5).clone().copy(pole).equals(pole)).toBe(true);
  });
});

describe('compat bounds primitives', () => {
  it('computes Box3 from points, objects, unions and intersections', () => {
    const box = new Box3(
      new Vector3(-1, -2, -3),
      new Vector3(4, 5, 6),
    );
    expect(box.isEmpty()).toBe(false);
    expect(box.getCenter().toArray()).toEqual([1.5, 1.5, 1.5]);
    expect(box.getSize().toArray()).toEqual([5, 7, 9]);
    expect(box.containsPoint(new Vector3(0, 0, 0))).toBe(true);
    expect(box.containsPoint(new Vector3(5, 0, 0))).toBe(false);
    expect(box.containsBox(new Box3(new Vector3(0, 0, 0), new Vector3(1, 1, 1)))).toBe(true);

    const points = new Box3().setFromPoints([
      new Vector3(1, 1, 1),
      new Vector3(-2, 4, 0),
    ]);
    expect(points.min.toArray()).toEqual([-2, 1, 0]);
    expect(points.max.toArray()).toEqual([1, 4, 1]);
    expect(new Box3().makeEmpty().isEmpty()).toBe(true);

    const merged = new Box3(new Vector3(0, 0, 0), new Vector3(1, 1, 1))
      .union(new Box3(new Vector3(-1, -1, -1), new Vector3(0.5, 0.5, 0.5)));
    expect(merged.min.toArray()).toEqual([-1, -1, -1]);
    expect(merged.max.toArray()).toEqual([1, 1, 1]);
    merged.intersect(new Box3(new Vector3(0, 0, 0), new Vector3(2, 2, 2)));
    expect(merged.min.toArray()).toEqual([0, 0, 0]);
    expect(merged.max.toArray()).toEqual([1, 1, 1]);
    expect(merged.intersectsBox(new Box3(new Vector3(1, 1, 1), new Vector3(2, 2, 2)))).toBe(true);
    expect(merged.intersectsBox(new Box3(new Vector3(1.1, 0, 0), new Vector3(2, 2, 2)))).toBe(false);

    expect(merged.clampPoint(new Vector3(5, -5, 0.5)).toArray()).toEqual([1, 0, 0.5]);
    expect(merged.distanceToPoint(new Vector3(4, 0, 0))).toBeCloseTo(3, 6);

    const sphere = merged.getBoundingSphere();
    expect(sphere.center.toArray()).toEqual([0.5, 0.5, 0.5]);
    expect(sphere.radius).toBeCloseTo(Math.sqrt(0.75), 5);
    expect(merged.intersectsSphere(new Sphere(new Vector3(2, 0.5, 0.5), 1))).toBe(true);
    expect(merged.intersectsSphere(new Sphere(new Vector3(4, 0.5, 0.5), 1))).toBe(false);
    expect(merged.intersectsPlane(new Plane(new Vector3(0, 1, 0), 0))).toBe(true);
    expect(merged.intersectsPlane(new Plane(new Vector3(0, 1, 0), -3))).toBe(false);

    const translated = merged.clone().translate(new Vector3(1, 2, 3));
    expect(translated.min.toArray()).toEqual([1, 2, 3]);
    expect(translated.max.toArray()).toEqual([2, 3, 4]);
    expect(merged.clone().equals(merged)).toBe(true);

    const rotated = new Box3(
      new Vector3(-1, -1, -1),
      new Vector3(1, 1, 1),
    ).applyMatrix4(new Matrix4().compose(
      new Vector3(0, 0, 0),
      new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2),
      new Vector3(2, 1, 1),
    ));
    expect(rotated.min.x).toBeCloseTo(-1, 5);
    expect(rotated.max.x).toBeCloseTo(1, 5);
    expect(rotated.min.z).toBeCloseTo(-2, 5);
    expect(rotated.max.z).toBeCloseTo(2, 5);
  });

  it('computes Box3 of an Object3D hierarchy using world transforms', () => {
    const group = new Group();
    group.position.set(10, 0, 0);
    const first = new Mesh('box', new MeshBasicMaterial());
    const second = new Mesh('box', new MeshBasicMaterial());
    second.position.set(2, 0, 0);
    first.scale.set(2, 2, 2);
    group.add(first, second);

    const box = new Box3().setFromObject(group);
    // first mesh: [9, 11] on x; second: [11.5, 12.5] on x.
    expect(box.min.x).toBeCloseTo(9, 5);
    expect(box.max.x).toBeCloseTo(12.5, 5);
    expect(box.min.y).toBeCloseTo(-1, 5);
    expect(box.max.y).toBeCloseTo(1, 5);

    const empty = new Box3().setFromObject(new Group());
    expect(empty.isEmpty()).toBe(true);
  });

  it('implements Sphere operations', () => {
    const sphere = new Sphere(new Vector3(1, 2, 3), 2);
    expect(sphere.isEmpty()).toBe(false);
    expect(sphere.containsPoint(new Vector3(1, 2, 4.5))).toBe(true);
    expect(sphere.containsPoint(new Vector3(1, 2, 5.5))).toBe(false);
    expect(sphere.distanceToPoint(new Vector3(1, 2, 6))).toBeCloseTo(1, 6);
    expect(sphere.clampPoint(new Vector3(1, 2, 6)).toArray()).toEqual([1, 2, 5]);

    const box = sphere.getBoundingBox();
    expect(box.min.toArray()).toEqual([-1, 0, 1]);
    expect(box.max.toArray()).toEqual([3, 4, 5]);

    expect(sphere.intersectsSphere(new Sphere(new Vector3(1, 2, 6), 1))).toBe(true);
    expect(sphere.intersectsSphere(new Sphere(new Vector3(1, 2, 7), 1))).toBe(false);
    expect(sphere.intersectsBox(new Box3(new Vector3(3, 2, 3), new Vector3(4, 3, 4)))).toBe(true);
    expect(sphere.intersectsBox(new Box3(new Vector3(3.1, 2, 3), new Vector3(4, 3, 4)))).toBe(false);
    expect(sphere.intersectsPlane(new Plane(new Vector3(0, 0, 1), -5))).toBe(true);
    expect(sphere.intersectsPlane(new Plane(new Vector3(0, 0, 1), -6))).toBe(false);

    const pointsSphere = new Sphere().setFromPoints([
      new Vector3(-1, 0, 0),
      new Vector3(1, 0, 0),
      new Vector3(0, 1, 0),
    ]);
    // Box [-1,0,0]–[1,1,0]: center (0, 0.5, 0), radius = half diagonal.
    expect(pointsSphere.center.toArray()).toEqual([0, 0.5, 0]);
    expect(pointsSphere.radius).toBeCloseTo(Math.sqrt(5) / 2, 5);

    const moved = sphere.clone().translate(new Vector3(1, 1, 1));
    expect(moved.center.toArray()).toEqual([2, 3, 4]);
    const scaled = sphere.clone().applyMatrix4(new Matrix4().makeScale(2, 2, 2));
    expect(scaled.center.toArray()).toEqual([2, 4, 6]);
    expect(scaled.radius).toBeCloseTo(4, 5);
    expect(sphere.clone().equals(sphere)).toBe(true);
    expect(new Sphere().makeEmpty().isEmpty()).toBe(true);
  });

  it('implements Plane distances, projections and intersections', () => {
    const plane = new Plane().setFromNormalAndCoplanarPoint(
      new Vector3(0, 1, 0),
      new Vector3(0, 2, 0),
    );
    expect(plane.normal.toArray()).toEqual([0, 1, 0]);
    expect(plane.constant).toBe(-2);
    expect(plane.distanceToPoint(new Vector3(0, 5, 0))).toBeCloseTo(3, 6);
    expect(plane.distanceToPoint(new Vector3(0, -1, 0))).toBeCloseTo(-3, 6);
    expect(plane.projectPoint(new Vector3(3, 5, 4)).toArray()).toEqual([3, 2, 4]);
    expect(plane.coplanarPoint().toArray()).toEqual([0, 2, 0]);

    const diagonal = new Plane().setFromCoplanarPoints(
      new Vector3(1, 0, 0),
      new Vector3(0, 0, 1),
      new Vector3(0, 0, 0),
    );
    expect(diagonal.normal.length()).toBeCloseTo(1, 6);
    expect(diagonal.distanceToPoint(new Vector3(0, 0, 0))).toBeCloseTo(0, 6);
    expect(diagonal.distanceToPoint(new Vector3(1, 0, 0))).toBeCloseTo(0, 6);

    const scaled = new Plane(new Vector3(0, 2, 0), -4);
    scaled.normalize();
    expect(scaled.normal.toArray()).toEqual([0, 1, 0]);
    expect(scaled.constant).toBeCloseTo(-2, 6);

    expect(plane.intersectLine({
      start: new Vector3(0, 0, 0),
      end: new Vector3(0, 4, 0),
    })?.toArray()).toEqual([0, 2, 0]);
    expect(plane.intersectsLine({
      start: new Vector3(0, 0, 0),
      end: new Vector3(1, 0, 0),
    })).toBe(false);
    expect(plane.intersectsBox(new Box3(
      new Vector3(0, 1, 0),
      new Vector3(1, 3, 1),
    ))).toBe(true);
    expect(plane.intersectsBox(new Box3(
      new Vector3(0, 3, 0),
      new Vector3(1, 4, 1),
    ))).toBe(false);
    expect(plane.intersectsSphere(new Sphere(new Vector3(0, 4, 0), 2))).toBe(true);
    expect(plane.intersectsSphere(new Sphere(new Vector3(0, 4, 0), 1.9))).toBe(false);

    const shifted = plane.clone().translate(new Vector3(0, 3, 0));
    expect(shifted.distanceToPoint(new Vector3(0, 2, 0))).toBeCloseTo(-3, 6);

    const transformed = new Plane(new Vector3(0, 0, 1), -1).applyMatrix4(
      new Matrix4().compose(
        new Vector3(0, 0, 5),
        new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2),
        new Vector3(1, 1, 1),
      ),
    );
    // Original plane z = 1 has coplanar point (0,0,1); +90° Y rotation maps it
    // to (1,0,0) and translation moves it to (1,0,5), normal becomes +X.
    expect(transformed.normal.x).toBeCloseTo(1, 5);
    expect(transformed.distanceToPoint(new Vector3(1, 0, 5))).toBeCloseTo(0, 5);
    expect(transformed.distanceToPoint(new Vector3(5, 0, 1))).toBeCloseTo(4, 5);
    expect(plane.clone().equals(plane)).toBe(true);
    expect(plane.clone().setComponents(0, 1, 0, -2).equals(plane)).toBe(true);
  });
});

describe('compat Ray and Frustum', () => {
  it('implements Ray queries and primitive intersections', () => {
    const ray = new Ray(new Vector3(0, 0, 5), new Vector3(0, 0, -1));
    expect(ray.at(2).toArray()).toEqual([0, 0, 3]);
    expect(ray.closestPointToPoint(new Vector3(4, 0, 0)).toArray()).toEqual([0, 0, 0]);
    expect(ray.closestPointToPoint(new Vector3(0, 0, 10)).toArray()).toEqual([0, 0, 5]);
    expect(ray.distanceToPoint(new Vector3(3, 0, 0))).toBeCloseTo(3, 6);
    expect(ray.distanceToPoint(new Vector3(3, 0, 1))).toBeCloseTo(3, 6);
    // Behind the origin the closest point is the origin itself.
    expect(ray.distanceToPoint(new Vector3(3, 0, 6))).toBeCloseTo(Math.sqrt(10), 6);

    const sphere = new Sphere(new Vector3(0, 0, 0), 1);
    expect(ray.intersectSphere(sphere)?.toArray()).toEqual([0, 0, 1]);
    expect(ray.intersectsSphere(sphere)).toBe(true);
    expect(new Ray(new Vector3(5, 0, 0), new Vector3(0, 1, 0)).intersectSphere(sphere)).toBeNull();
    // Ray starting inside the sphere exits through the front.
    const inside = new Ray(new Vector3(0, 0, 0), new Vector3(0, 0, -1)).intersectSphere(sphere);
    expect(inside?.toArray()).toEqual([0, 0, -1]);

    const box = new Box3(new Vector3(-1, -1, -1), new Vector3(1, 1, 1));
    expect(ray.intersectBox(box)?.toArray()).toEqual([0, 0, 1]);
    expect(ray.intersectsBox(box)).toBe(true);
    const miss = new Ray(new Vector3(5, 0, 5), new Vector3(0, 0, -1));
    expect(miss.intersectBox(box)).toBeNull();

    const plane = new Plane(new Vector3(0, 0, 1), 0);
    expect(ray.intersectPlane(plane)?.toArray()).toEqual([0, 0, 0]);
    expect(ray.intersectsPlane(plane)).toBe(true);
    expect(new Ray(new Vector3(0, 0, 5), new Vector3(0, 1, 0)).intersectPlane(plane)).toBeNull();

    const transformed = new Ray(new Vector3(0, 0, 0), new Vector3(0, 0, -1)).applyMatrix4(
      new Matrix4().makeTranslation(1, 2, 3),
    );
    expect(transformed.origin.toArray()).toEqual([1, 2, 3]);
    expect(transformed.direction.toArray()).toEqual([0, 0, -1]);
    const looked = new Ray().lookAt(new Vector3(0, 0, -1));
    expect(looked.direction.toArray()).toEqual([0, 0, -1]);
    const recast = looked.clone().recast(2);
    expect(recast.origin.toArray()).toEqual([0, 0, -2]);
    expect(recast.equals(new Ray(new Vector3(0, 0, -2), new Vector3(0, 0, -1)))).toBe(true);
    expect(new Ray().clone().copy(ray).equals(ray)).toBe(true);

    // Raycaster exposes the same Ray class.
    const raycaster = new Raycaster();
    expect(raycaster.ray).toBeInstanceOf(Ray);
  });

  it('extracts frustum planes and tests points, spheres, boxes and objects', () => {
    const cameraPosition = new Vector3(0, 0, 5);
    const view = new Matrix4().lookAt(cameraPosition, new Vector3(0, 0, 0), new Vector3(0, 1, 0));
    const projection = new Matrix4().makePerspective(60, 1, 1, 100);
    const viewProjection = projection.clone().multiply(view);
    const frustum = new Frustum().setFromProjectionMatrix(viewProjection);

    expect(frustum.containsPoint(new Vector3(0, 0, 0))).toBe(true);
    expect(frustum.containsPoint(new Vector3(0, 0, 2))).toBe(true);
    // Behind the camera.
    expect(frustum.containsPoint(new Vector3(0, 0, 10))).toBe(false);
    // Beyond the far plane.
    expect(frustum.containsPoint(new Vector3(0, 0, -200))).toBe(false);
    // Outside the horizontal FOV at close range.
    expect(frustum.containsPoint(new Vector3(10, 0, 0))).toBe(false);

    expect(frustum.intersectsSphere(new Sphere(new Vector3(0, 0, 0), 0.5))).toBe(true);
    expect(frustum.intersectsSphere(new Sphere(new Vector3(0, 0, 20), 1))).toBe(false);
    expect(frustum.intersectsBox(new Box3(
      new Vector3(-0.5, -0.5, -0.5),
      new Vector3(0.5, 0.5, 0.5),
    ))).toBe(true);
    expect(frustum.intersectsBox(new Box3(
      new Vector3(50, 50, 50),
      new Vector3(60, 60, 60),
    ))).toBe(false);

    const visibleMesh = new Mesh('box', new MeshBasicMaterial());
    const hiddenMesh = new Mesh('box', new MeshBasicMaterial());
    hiddenMesh.position.set(0, 0, 30);
    expect(frustum.intersectsObject(visibleMesh)).toBe(true);
    expect(frustum.intersectsObject(hiddenMesh)).toBe(false);
    expect(frustum.intersectsObject(new Group())).toBe(false);

    const copied = new Frustum().copy(frustum);
    expect(copied.planes[0].equals(frustum.planes[0])).toBe(true);
    expect(copied.clone().planes[5].equals(frustum.planes[5])).toBe(true);
    const rebuilt = new Frustum().set(
      frustum.planes[0],
      frustum.planes[1],
      frustum.planes[2],
      frustum.planes[3],
      frustum.planes[4],
      frustum.planes[5],
    );
    expect(rebuilt.containsPoint(new Vector3(0, 0, 0))).toBe(true);
    expect(new Matrix3().identity().equals(new Matrix3())).toBe(true);
    expect(new Vector2(2, 3).equals(new Vector2(2, 3))).toBe(true);
  });
});
