import { describe, expect, it, vi } from 'vitest';

import { AutoPool, Mat4Pool, ObjectPool, Vec3Pool } from '../src/ObjectPool';

/**
 * P3-6: object pools exist to keep the steady state allocation-free. The
 * numbers below are the actual contract — a regression that starts calling the
 * factory (or re-allocating a reset object) on the hot path fails here.
 */
describe('ObjectPool (P3-6)', () => {
  function countingPool(initial = 8, max = 64) {
    let created = 0;
    const pool = new ObjectPool<{ v: number }>(
      () => {
        created += 1;
        return { v: 0 };
      },
      (object) => {
        object.v = 0;
      },
      initial,
      max,
    );
    return { pool, created: () => created };
  }

  it('pre-allocates once and never allocates again on the hot path', () => {
    const { pool, created } = countingPool(8);
    expect(created(), 'warmup allocates exactly `initialSize` objects').toBe(8);

    for (let i = 0; i < 10_000; i += 1) {
      const object = pool.acquire();
      object.v = i;
      pool.release(object);
    }

    expect(created(), '10k acquire/release cycles must allocate nothing').toBe(8);
    expect(pool.activeCount).toBe(0);
    expect(pool.available).toBe(8);
    expect(pool.total).toBe(8);
  });

  it('grows only when the caller holds more objects than the pool has', () => {
    const { pool, created } = countingPool(2, 16);

    const held = Array.from({ length: 6 }, () => pool.acquire());
    expect(created(), '2 free + 4 factory calls').toBe(6);
    expect(pool.activeCount).toBe(6);

    for (const object of held) pool.release(object);
    expect(pool.activeCount).toBe(0);
    expect(pool.available).toBe(6, 'every released object comes back');

    // The second round is allocation-free again.
    for (let i = 0; i < 100; i += 1) pool.release(pool.acquire());
    expect(created()).toBe(6);
  });

  it('caps the pool at maxSize instead of growing without bound', () => {
    const { pool, created } = countingPool(2, 4);
    const held = Array.from({ length: 20 }, () => pool.acquire());
    expect(created()).toBe(20);

    for (const object of held) pool.release(object);
    expect(pool.available, 'maxSize is a hard ceiling').toBe(4);
    expect(pool.total).toBeLessThanOrEqual(4);
    expect(pool.activeCount).toBe(0);
  });

  it('ignores double releases and foreign objects', () => {
    const { pool, created } = countingPool(2, 8);
    const object = pool.acquire();
    pool.release(object);
    pool.release(object); // second release must be a no-op

    expect(pool.available).toBe(2);
    expect(pool.activeCount).toBe(0);

    pool.release({ v: 42 } as never); // never acquired
    expect(pool.available).toBe(2);
    expect(created()).toBe(2);
  });

  it('releaseAll returns the whole active set', () => {
    const { pool, created } = countingPool(1, 10);
    Array.from({ length: 5 }, () => pool.acquire());
    expect(pool.activeCount).toBe(5);

    pool.releaseAll();
    expect(pool.activeCount).toBe(0);
    expect(pool.available).toBe(5);
    expect(created()).toBe(5);
  });

  it('prewarm and shrink are bounded, allocation-counted operations', () => {
    const { pool, created } = countingPool(0, 8);
    pool.prewarm(4);
    expect(created()).toBe(4);
    pool.prewarm(100); // cannot exceed maxSize
    expect(pool.available).toBe(8);
    expect(created()).toBe(8);

    pool.shrink(3);
    expect(pool.available).toBe(3);
  });

  it('resets values when an object is recycled', () => {
    const pool = new Vec3Pool(1, 4);
    const first = pool.get(1, 2, 3);
    expect([first.x, first.y, first.z]).toEqual([1, 2, 3]);

    pool.release(first);
    const second = pool.acquire();
    expect(second, 'the same object is handed back').toBe(first);
    expect([second.x, second.y, second.z]).toEqual([0, 0, 0], 'release must reset');
  });

  it('Mat4Pool hands out identity matrices', () => {
    const pool = new Mat4Pool(1, 2);
    const matrix = pool.getIdentity();
    expect(Array.from(matrix)).toEqual([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);

    matrix[0] = 99;
    pool.release(matrix);
    const again = pool.getIdentity();
    expect(again[0], 'reset restores the identity').toBe(1);
  });
});

describe('AutoPool (P3-6)', () => {
  it('recycles immediately when released', () => {
    let created = 0;
    const pool = new AutoPool<{ v: number }>(
      () => {
        created += 1;
        return { v: 0 };
      },
      (object) => {
        object.v = 0;
      },
      4,
      5_000,
    );

    const held = Array.from({ length: 3 }, () => pool.acquire());
    expect(created).toBe(3);
    for (const object of held) pool.release(object);
    expect(pool.activeCount).toBe(0);
    expect(pool.available).toBe(3);

    for (let i = 0; i < 50; i += 1) pool.release(pool.acquire());
    expect(created, 'the second round reuses the pool').toBe(3);
  });

  it('cleanup reclaims objects that were never released', () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    try {
      vi.setSystemTime(1_000);
      const pool = new AutoPool<{ v: number }>(
        () => ({ v: 0 }),
        (object) => {
          object.v = 0;
        },
        8,
        5_000,
      );

      const leaked = pool.acquire();
      leaked.v = 7;
      expect(pool.activeCount).toBe(1);

      expect(pool.cleanup(), 'too early to reclaim').toBe(0);
      vi.setSystemTime(1_000 + 5_001);
      expect(pool.cleanup(), 'past the deadline').toBe(1);
      expect(pool.activeCount).toBe(0);
      expect(pool.available).toBe(1);
      expect(leaked.v, 'reclaim must reset the object').toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });
});