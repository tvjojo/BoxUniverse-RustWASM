import { describe, expect, it } from 'vitest';
import { Vec3 } from '../src/math/Vec3';
import { Mat4 } from '../src/math/Mat4';

describe('Vec3', () => {
  it('adds and subtracts vectors', () => {
    const a = new Vec3(1, 2, 3);
    const b = new Vec3(4, 5, 6);
    expect(a.clone().add(b).toArray()).toEqual([5, 7, 9]);
    expect(a.clone().subtract(b).toArray()).toEqual([-3, -3, -3]);
  });

  it('normalizes a vector', () => {
    const v = new Vec3(3, 0, 4).normalize();
    expect(v.length()).toBeCloseTo(1, 6);
    expect(v.x).toBeCloseTo(0.6, 6);
    expect(v.z).toBeCloseTo(0.8, 6);
  });

  it('computes a right-handed cross product', () => {
    const result = new Vec3(1, 0, 0).cross(new Vec3(0, 1, 0));
    expect(result.toArray()).toEqual([0, 0, 1]);
  });
});

describe('Mat4', () => {
  it('creates an identity matrix', () => {
    const m = new Mat4();
    const values = m.toArray();
    expect(values).toHaveLength(16);
    expect(values[0]).toBe(1);
    expect(values[5]).toBe(1);
    expect(values[10]).toBe(1);
    expect(values[15]).toBe(1);
  });

  it('multiplies identity by a translation', () => {
    const identity = new Mat4();
    const translation = Mat4.translation(2, 3, 4);
    const result = identity.multiply(translation);
    expect(result.toArray()[12]).toBe(2);
    expect(result.toArray()[13]).toBe(3);
    expect(result.toArray()[14]).toBe(4);
  });
});
