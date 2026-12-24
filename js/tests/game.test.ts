import { describe, expect, it } from 'vitest';
import {
  ActionInput,
  FollowCamera,
  GameLoop,
  GameSession,
  KinematicCharacter,
  SaveStore,
  createMemoryStorage,
} from '../src/game';
import type { GameLoopScheduler, KeyboardEventLike, StorageLike } from '../src/game';
import { PerspectiveCamera, Vector3 } from '../src/compat';

class FakeScheduler implements GameLoopScheduler {
  nowValue = 0;
  nextHandle = 1;
  pending = new Map<number, (time: number) => void>();
  cancelled: number[] = [];

  request(callback: (time: number) => void): number {
    const handle = this.nextHandle++;
    this.pending.set(handle, callback);
    return handle;
  }

  cancel(handle: number): void {
    this.cancelled.push(handle);
    this.pending.delete(handle);
  }

  now(): number {
    return this.nowValue;
  }

  /** Fire the oldest pending rAF callback at `time` (ms). */
  fire(time: number): void {
    const entry = this.pending.entries().next().value as [number, (t: number) => void] | undefined;
    if (!entry) throw new Error('no pending animation frame');
    this.pending.delete(entry[0]);
    this.nowValue = time;
    entry[1](time);
  }
}

class FakeEventTarget {
  listeners = new Map<string, Set<(event: KeyboardEventLike) => void>>();

  addEventListener(type: string, listener: (event: KeyboardEventLike) => void): void {
    if (!this.listeners.has(type)) this.listeners.set(type, new Set());
    this.listeners.get(type)!.add(listener);
  }

  removeEventListener(type: string, listener: (event: KeyboardEventLike) => void): void {
    this.listeners.get(type)?.delete(listener);
  }

  emit(type: string, event: KeyboardEventLike = {}): void {
    for (const listener of this.listeners.get(type) ?? []) listener(event);
  }

  count(type: string): number {
    return this.listeners.get(type)?.size ?? 0;
  }
}

describe('game GameLoop', () => {
  it('runs fixed steps and reports an interpolation alpha', () => {
    const scheduler = new FakeScheduler();
    const updates: Array<[number, number]> = [];
    const renders: Array<[number, number]> = [];
    const loop = new GameLoop(
      {
        update: (dt, tick) => updates.push([dt, tick]),
        render: (alpha, delta) => renders.push([alpha, delta]),
      },
      { fixedStep: 0.05, maxFrameTime: 0.5, maxSubSteps: 10, scheduler },
    );

    scheduler.nowValue = 1000;
    loop.start();
    expect(loop.running).toBe(true);
    expect(scheduler.pending.size).toBe(1);

    scheduler.fire(1120);
    expect(updates).toEqual([
      [0.05, 1],
      [0.05, 2],
    ]);
    expect(loop.tick).toBe(2);
    expect(loop.elapsed).toBeCloseTo(0.1, 6);
    expect(loop.frame).toBe(1);
    expect(renders).toHaveLength(1);
    expect(renders[0][0]).toBeCloseTo((0.12 - 0.1) / 0.05, 5);
    expect(renders[0][1]).toBeCloseTo(0.12, 5);
    expect(scheduler.pending.size).toBe(1);

    // A static frame still renders with the leftover alpha.
    scheduler.fire(1140);
    expect(updates).toHaveLength(2);
    expect(loop.frame).toBe(2);
    expect(renders[1][0]).toBeCloseTo(0.04 / 0.05, 5);

    loop.stop();
    expect(loop.running).toBe(false);
    expect(scheduler.pending.size).toBe(0);
    expect(scheduler.cancelled).toHaveLength(1);
  });

  it('clamps long frames, caps catch-up steps and drops the excess', () => {
    const scheduler = new FakeScheduler();
    let updates = 0;
    const alpha: number[] = [];
    const loop = new GameLoop(
      {
        update: () => {
          updates += 1;
        },
        render: (a) => alpha.push(a),
      },
      { fixedStep: 0.1, maxFrameTime: 0.5, maxSubSteps: 3, scheduler },
    );
    scheduler.nowValue = 1000;
    loop.start();
    // 5 seconds pass: clamped to 0.5 s → 5 steps wanted, capped to 3.
    scheduler.fire(6000);
    expect(updates).toBe(3);
    expect(loop.elapsed).toBeCloseTo(0.3, 6);
    // Excess accumulator is dropped to a sub-step remainder.
    expect(alpha[0]).toBeGreaterThanOrEqual(0);
    expect(alpha[0]).toBeLessThan(1);
    expect(loop.frame).toBe(1);
    loop.dispose();
    expect(loop.isDisposed).toBe(true);
    expect(scheduler.pending.size).toBe(0);
  });

  it('applies timeScale, pauses rendering-only and resumes without catch-up', () => {
    const scheduler = new FakeScheduler();
    const ticks: number[] = [];
    const alphas: number[] = [];
    const loop = new GameLoop(
      { update: (_dt, tick) => ticks.push(tick), render: (a) => alphas.push(a) },
      { fixedStep: 0.1, timeScale: 2, scheduler },
    );
    scheduler.nowValue = 1000;
    loop.start();
    scheduler.fire(1100);
    expect(ticks).toEqual([1, 2]);
    expect(loop.elapsed).toBeCloseTo(0.2, 6);

    loop.pause();
    expect(loop.paused).toBe(true);
    scheduler.fire(6000);
    expect(ticks).toEqual([1, 2]);
    expect(alphas[alphas.length - 1]).toBe(0);
    expect(loop.frame).toBe(2);

    loop.resume();
    expect(loop.paused).toBe(false);
    scheduler.fire(6200); // only 200 ms since resume, not 4.2 s
    expect(ticks).toEqual([1, 2, 3, 4, 5, 6]);
    loop.timeScale = 0;
    scheduler.fire(6400);
    expect(ticks).toHaveLength(6);
    loop.timeScale = -1; // ignored
    expect(loop.timeScale).toBe(0);
    loop.timeScale = 1;
    loop.dispose();
  });

  it('advance() steps deterministically without rAF and respects pause', () => {
    const scheduler = new FakeScheduler();
    const ticks: number[] = [];
    const loop = new GameLoop(
      { update: (_dt, tick) => ticks.push(tick) },
      { fixedStep: 0.25, maxFrameTime: 1, scheduler },
    );
    loop.advance(0.6);
    expect(ticks).toEqual([1, 2]);
    expect(loop.elapsed).toBeCloseTo(0.5, 6);
    loop.advance(-1);
    loop.advance(Number.NaN);
    expect(ticks).toEqual([1, 2]);
    loop.pause();
    loop.advance(1);
    expect(ticks).toEqual([1, 2]);
    loop.resume();
    loop.advance(0.25);
    expect(ticks).toEqual([1, 2,3]);
    loop.dispose();
    loop.advance(1);
    expect(ticks).toEqual([1, 2, 3]);
    loop.start();
    expect(loop.running).toBe(false);
  });

  it('falls back to safe defaults for invalid options', () => {
    const loop = new GameLoop({ update: () => {} }, {
      fixedStep: 0,
      maxFrameTime: -1,
      maxSubSteps: 0,
    });
    expect(loop.fixedStep).toBeCloseTo(1 / 60, 8);
    expect(loop.maxFrameTime).toBe(0.25);
    expect(loop.maxSubSteps).toBe(5);
    loop.dispose();
  });
});

describe('game ActionInput', () => {
  function setup() {
    const target = new FakeEventTarget();
    const input = new ActionInput({
      target: target as never,
      bindings: {
        jump: ['Space'],
        pause: ['KeyP', 'Escape'],
        forward: ['KeyW', 'ArrowUp'],
      },
      axes: {
        moveX: { negative: ['KeyA', 'ArrowLeft'], positive: ['KeyD', 'ArrowRight'] },
        moveZ: { negative: ['KeyS', 'ArrowDown'], positive: ['KeyW', 'ArrowUp'] },
      },
    });
    return { target, input };
  }

  it('tracks held actions, edges and axis values', () => {
    const { target, input } = setup();
    expect(input.attached).toBe(true);
    expect(target.count('keydown')).toBe(1);
    expect(input.isDown('jump')).toBe(false);

    let prevented = 0;
    target.emit('keydown', { code: 'Space', key: ' ', preventDefault: () => (prevented += 1) });
    expect(prevented).toBe(1);
    expect(input.isDown('jump')).toBe(true);
    expect(input.pressed('jump')).toBe(true);
    expect(input.released('jump')).toBe(false);

    // Repeat events and the edge survive until endFrame().
    target.emit('keydown', { code: 'Space', key: ' ', repeat: true });
    expect(input.isDown('jump')).toBe(true);
    input.endFrame();
    expect(input.pressed('jump')).toBe(false);
    expect(input.isDown('jump')).toBe(true);

    target.emit('keydown', { code: 'KeyD', key: 'd' });
    expect(input.axis('moveX')).toBe(1);
    target.emit('keydown', { code: 'KeyA', key: 'a' });
    expect(input.axis('moveX')).toBe(0);
    target.emit('keyup', { code: 'KeyA', key: 'a' });
    expect(input.axis('moveX')).toBe(1);
    expect(input.released('moveX')).toBe(false);

    target.emit('keydown', { code: 'KeyW', key: 'w' });
    expect(input.axis('moveZ')).toBe(1);
    expect(input.isDown('forward')).toBe(true);

    input.endFrame();
    target.emit('keyup', { code: 'KeyD', key: 'd' });
    expect(input.axis('moveX')).toBe(0);
    target.emit('keyup', { code: 'ArrowRight', key: 'ArrowRight' });
    expect(input.isDown('jump')).toBe(true);
    target.emit('keyup', { code: 'Space', key: ' ' });
    expect(input.isDown('jump')).toBe(false);
    expect(input.released('jump')).toBe(true);
    input.endFrame();
    expect(input.released('jump')).toBe(false);
    input.dispose();
  });

  it('handles shared tokens, blur, detach and dispose', () => {
    const target = new FakeEventTarget();
    const input = new ActionInput({
      target: target as never,
      bindings: { left: ['KeyA'], altLeft: ['a'] },
      axes: { moveX: { negative: ['KeyA'], positive: ['KeyD'] } },
    });

    target.emit('keydown', { code: 'KeyA', key: 'a' });
    target.emit('keydown', { code: 'KeyD', key: 'd' });
    expect(input.axis('moveX')).toBe(0);
    expect(input.isDown('altLeft')).toBe(true);
    target.emit('keydown', { code: 'KeyA', key: 'a', repeat: false }); // duplicate code ignored
    expect(input.isDown('left')).toBe(true);

    // Unbound keys are not prevented.
    let prevented = false;
    target.emit('keydown', { code: 'KeyZ', key: 'z', preventDefault: () => (prevented = true) });
    expect(prevented).toBe(false);
    input.endFrame();

    target.emit('blur');
    expect(input.isDown('left')).toBe(false);
    expect(input.isDown('altLeft')).toBe(false);
    expect(input.released('left')).toBe(true);
    expect(input.axis('moveX')).toBe(0);

    // Releasing an unknown code is ignored.
    target.emit('keyup', { code: 'KeyQ', key: 'q' });

    input.detach();
    expect(input.attached).toBe(false);
    expect(target.count('keydown')).toBe(0);
    expect(target.count('keyup')).toBe(0);
    expect(target.count('blur')).toBe(0);

    input.attach(target as never);
    expect(input.attached).toBe(true);
    target.emit('keydown', { code: 'KeyD', key: 'd' });
    expect(input.axis('moveX')).toBe(1);

    input.dispose();
    input.dispose();
    expect(input.isDisposed).toBe(true);
    expect(input.attached).toBe(false);
    expect(target.count('keydown')).toBe(0);
    input.bind('late', 'KeyL').bindAxis('lateAxis', ['KeyA'], ['KeyD']);
    target.emit('keydown', { code: 'KeyL', key: 'l' });
    expect(input.isDown('late')).toBe(false);
    expect(input.axis('lateAxis')).toBe(0);
  });

  it('supports a detached target and preventDefault=false', () => {
    const input = new ActionInput({
      target: null,
      preventDefault: false,
      bindings: { jump: ['Space'] },
    });
    expect(input.attached).toBe(false);
    const target = new FakeEventTarget();
    input.attach(target as never);
    let prevented = false;
    target.emit('keydown', { code: 'Space', key: ' ', preventDefault: () => (prevented = true) });
    expect(prevented).toBe(false);
    expect(input.isDown('jump')).toBe(true);
    input.dispose();
  });
});

describe('game KinematicCharacter', () => {
  it('accelerates to max speed, clamps diagonals and damps to rest', () => {
    const character = new KinematicCharacter({
      x: 0,
      z: 0,
      maxSpeed: 4,
      acceleration: 10,
      damping: 4,
    });
    character.setMoveInput(1, 0);
    character.update(0.1);
    expect(character.velocity.x).toBeCloseTo(1, 5);
    expect(character.position.x).toBeCloseTo(0.1, 5);
    expect(character.heading).toBeCloseTo(Math.PI / 2, 5);

    for (let i = 0; i < 60; i += 1) character.update(0.1);
    expect(character.speed).toBeCloseTo(4, 4);
    expect(character.velocity.z).toBeCloseTo(0, 5);

    // Diagonal input is normalised, never faster than maxSpeed.
    character.teleport(0, 0, 0);
    character.setMoveInput(1, 1);
    for (let i = 0; i < 60; i += 1) character.update(0.1);
    expect(character.speed).toBeCloseTo(4, 4);
    expect(character.velocity.x).toBeCloseTo(Math.SQRT2 * 2, 4);
    expect(character.velocity.z).toBeCloseTo(Math.SQRT2 * 2, 4);

    character.setMoveInput(0, 0);
    for (let i = 0; i < 80; i += 1) character.update(0.1);
    expect(character.speed).toBe(0);
    expect(character.heading).toBe(0);
    character.dispose();
  });

  it('clamps to bounds and slides around circle and box colliders', () => {
    const character = new KinematicCharacter({
      x: 0,
      z: 0,
      radius: 0.5,
      maxSpeed: 10,
      acceleration: 1000,
      bounds: { minX: -5, maxX: 5, minZ: -3, maxZ: 3 },
      obstacles: [
        { kind: 'circle', x: 2, z: 0, radius: 1 },
        { kind: 'box', minX: -4, maxX: -2, minZ: -1, maxZ: 1 },
        { kind: 'circle', x: 0, z: 0, radius: 0 }, // filtered out
      ],
    });
    expect(character.obstacles).toHaveLength(2);

    // Walk into the circle at x=2: pushed back to radius sum 1.5.
    character.teleport(1.4, 0, 0);
    character.setMoveInput(1, 0);
    character.update(0.1);
    expect(character.position.x).toBeCloseTo(0.5, 4);
    expect(character.velocity.x).toBeLessThanOrEqual(0);

    // Approach the box from the left side: stopped at minX - radius = -4.5.
    character.teleport(-4.9, 0, 0);
    expect(character.position.x).toBeCloseTo(-4.5, 5);
    character.setMoveInput(1, 0);
    character.update(0.02);
    expect(character.position.x).toBeCloseTo(-4.5, 5);
    expect(character.velocity.x).toBe(0);

    // Teleporting inside the box exits through the nearest face (z = -1 - 0.5).
    character.teleport(-3, 0, -0.8);
    expect(character.position.z).toBeLessThanOrEqual(-1.49);
    expect(character.position.x).toBe(-3);

    // Bounds are inset by the radius.
    character.teleport(99, 0, -99);
    expect(character.position.x).toBeCloseTo(4.5, 5);
    expect(character.position.z).toBeCloseTo(-2.5, 5);
    expect(character.velocity.x).toBe(0);
    expect(character.velocity.z).toBe(0);
    character.dispose();
  });

  it('validates input, manages obstacles and no-ops after dispose', () => {
    const character = new KinematicCharacter({ bounds: { minX: -1, maxX: 1, minZ: -1, maxZ: 1 } });
    expect(character.position.x).toBe(0);
    character.setMoveInput(Number.NaN, 1);
    character.update(0.016);
    expect(character.velocity.x).toBe(0);
    expect(character.velocity.z).toBe(0);

    character.setMoveInput(0.5, 0);
    character.update(0.05);
    expect(character.velocity.x).toBeGreaterThan(0);

    character.addObstacle({ kind: 'circle', x: 0.2, z: 0, radius: 0.5 });
    expect(character.obstacles).toHaveLength(1);
    character.clearObstacles();
    expect(character.obstacles).toHaveLength(0);
    character.setBounds(null);
    expect(character.bounds).toBeNull();
    character.teleport(2, 0, 2);
    expect(character.position.x).toBe(2);

    character.dispose();
    character.dispose();
    expect(character.isDisposed).toBe(true);
    expect(character.obstacles).toHaveLength(0);
    character.setMoveInput(1, 0);
    character.update(0.1);
    character.teleport(0, 0, 0);
    expect(character.position.x).toBe(2);
    expect(character.isDisposed).toBe(true);
  });
});

describe('game FollowCamera', () => {
  it('snaps on the first update and smooths towards a moving target', () => {
    const camera = new PerspectiveCamera(50, 1, 0.1, 100);
    const follow = new FollowCamera(camera, {
      offset: [0, 6, 8],
      lookAtOffset: [0, 1, 0],
      damping: 10,
    });
    const target = new Vector3(0, 0, 0);
    expect(follow.update(0.016, target)).toBe(true);
    expect(camera.position.x).toBeCloseTo(0, 6);
    expect(camera.position.y).toBeCloseTo(6, 6);
    expect(camera.position.z).toBeCloseTo(8, 6);
    expect(follow.target.x).toBe(0);

    // Static target: nothing moves.
    expect(follow.update(0.016, target)).toBe(false);

    target.set(4, 0, 0);
    expect(follow.update(0.1, target)).toBe(true);
    expect(follow.target.x).toBeGreaterThan(0);
    expect(follow.target.x).toBeLessThan(4);
    expect(camera.position.x).toBeGreaterThan(0);
    expect(camera.position.x).toBeLessThan(4);
    expect(camera.position.y).toBeCloseTo(6, 5);

    // Large dt is clamped to 0.25 s but still converges over several updates.
    for (let i = 0; i < 200; i += 1) follow.update(0.25, target);
    expect(follow.target.x).toBeCloseTo(4, 3);
    expect(camera.position.x).toBeCloseTo(4, 3);
    expect(camera.position.y).toBeCloseTo(6, 3);
  });

  it('supports snap, damping 0, validation and dispose', () => {
    const camera = new PerspectiveCamera();
    const follow = new FollowCamera(camera, { diameter: 1 } as never);
    expect(follow.damping).toBe(8);
    follow.damping = 5;
    expect(follow.damping).toBe(5);
    follow.damping = -2;
    expect(follow.damping).toBe(5);
    follow.damping = 0;
    follow.snap({ x: 2, y: 1, z: -3 });
    expect(camera.position.x).toBeCloseTo(2, 6);
    expect(camera.position.y).toBeCloseTo(9, 6);
    expect(camera.position.z).toBeCloseTo(7, 6);
    expect(follow.update(0.1, { x: 10, y: 1, z: -3 })).toBe(true);
    expect(camera.position.x).toBeCloseTo(10, 6);

    follow.setOffset(1, 2, 3);
    expect(follow.offset.toArray()).toEqual([1, 2, 3]);
    follow.setOffset(Number.NaN, 0, 0);
    expect(follow.offset.x).toBe(1);
    follow.snap({ x: 0, y: 0, z: 0 });
    expect(camera.position.toArray()).toEqual([1, 2, 3]);

    follow.damping = 5;
    const before = camera.position.x;
    expect(follow.update(0.1, { x: Number.NaN, y: 0, z: 0 })).toBe(false);
    expect(follow.update(0, { x: 5, y: 0, z: 0 })).toBe(false);
    expect(camera.position.x).toBe(before);

    follow.dispose();
    follow.dispose();
    expect(follow.isDisposed).toBe(true);
    expect(follow.update(0.1, { x: 9, y: 9, z: 9 })).toBe(false);
    follow.snap({ x: 9, y: 9, z: 9 });
    follow.setOffset(9, 9, 9);
    expect(camera.position.x).toBe(before);
  });
});

describe('game SaveStore and GameSession', () => {
  it('persists namespaced JSON in memory and tracks keys', () => {
    const storage = createMemoryStorage();
    const store = new SaveStore({ namespace: 'my:game', storage });
    expect(store.namespace).toBe('my-game');
    expect(store.persistent).toBe(true);
    expect(store.has('slot')).toBe(false);
    expect(store.read('slot', { level: 1 })).toEqual({ level: 1 });
    expect(store.write('slot', { level: 3 })).toBe(true);
    expect(store.write('second', [1, 2])).toBe(true);
    expect(store.has('slot')).toBe(true);
    expect(store.read('slot', null)).toEqual({ level: 3 });
    expect(store.keys()).toEqual(['second', 'slot']);

    // A second store over the same storage reloads the key index.
    const reopened = new SaveStore({ namespace: 'my-game', storage });
    expect(reopened.keys()).toEqual(['second', 'slot']);
    expect(reopened.read('second', null)).toEqual([1, 2]);

    expect(store.remove('slot')).toBe(true);
    expect(store.remove('slot')).toBe(false);
    expect(store.has('slot')).toBe(false);
    store.write('slot', 7);
    expect(store.clear()).toBe(true);
    expect(store.keys()).toEqual([]);
    expect(store.read('second', 'gone')).toBe('gone');
  });

  it('falls back to memory, tolerates corrupt data and storage errors', () => {
    const noStorage = new SaveStore({ storage: null });
    expect(noStorage.persistent).toBe(false);
    expect(noStorage.write('best', 12)).toBe(true);
    expect(noStorage.read('best', 0)).toBe(12);
    expect(noStorage.write('', 1)).toBe(false);
    expect(noStorage.write('__index__', 1)).toBe(false);
    const cyclic: Record<string, unknown> = {};
    cyclic.self = cyclic;
    expect(noStorage.write('cyclic', cyclic)).toBe(false);
    expect(noStorage.lastError).toContain('write(cyclic)');

    const data = new Map<string, string>();
    const flaky: StorageLike = {
      getItem: (key) => data.get(key) ?? null,
      setItem: (key, value) => {
        if (value.includes('boom')) throw new Error('quota');
        data.set(key, value);
      },
      removeItem: (key) => {
        data.delete(key);
      },
    };
    const store = new SaveStore({ namespace: 'quota', storage: flaky });
    expect(store.write('good', 1)).toBe(true);
    expect(store.write('bad', 'boom')).toBe(false);
    expect(store.lastError).toContain('write(bad): quota');
    expect(store.read('bad', 'fallback')).toBe('fallback');
    data.set('quota:good', '{not json');
    expect(store.read('good', 'fallback')).toBe('fallback');
    expect(store.lastError).toContain('read(good)');
    data.set('quota:__index__', '{bad json');
    const reindexed = new SaveStore({ namespace: 'quota', storage: flaky });
    expect(reindexed.keys()).toEqual([]);
    expect(reindexed.read('good', 'none')).toBe('none');

    store.dispose();
    store.dispose();
    expect(store.isDisposed).toBe(true);
    expect(store.write('after', 1)).toBe(false);
    expect(store.read('after', 'x')).toBe('x');
    expect(store.has('good')).toBe(false);
  });

  it('drives score, best, lifecycle and persistence', () => {
    const storage = createMemoryStorage();
    const store = new SaveStore({ namespace: 'session-test', storage });
    const session = new GameSession({ store, bestKey: 'high', status: 'ready' });
    expect(session.status).toBe('ready');
    expect(session.score).toBe(0);
    expect(session.best).toBe(0);
    expect(session.active).toBe(false);

    session.start();
    expect(session.status).toBe('running');
    expect(session.active).toBe(true);
    expect(session.addScore(10)).toBe(10);
    expect(session.addScore(5)).toBe(15);
    expect(session.best).toBe(15);
    expect(store.read('high', 0)).toBe(15);
    expect(session.addScore(-3)).toBe(15);
    expect(session.addScore(Number.NaN)).toBe(15);

    session.pause();
    expect(session.paused).toBe(true);
    session.pause(); // idempotent outside running
    expect(session.status).toBe('paused');
    session.resume();
    expect(session.status).toBe('running');
    expect(session.togglePause()).toBe(true);
    expect(session.paused).toBe(true);
    expect(session.togglePause()).toBe(false);
    expect(session.resume()).toBe(session);
    session.restart();
    expect(session.score).toBe(0);
    expect(session.best).toBe(15);

    session.setScore(20.5);
    expect(session.score).toBe(20.5);
    expect(session.best).toBe(20.5);
    expect(store.read('high', 0)).toBe(20.5);
    session.finish();
    expect(session.over).toBe(true);
    expect(session.over).toBe(true);
    expect(session.pause().status).toBe('over');
    expect(session.togglePause()).toBe(false);
    expect(session.resume().status).toBe('over');
    expect(session.reset()).toMatchObject({ status: 'ready', score: 0, best: 20.5 });
    expect(session.setScore(-1).score).toBe(0);

    session.dispose();
    session.dispose();
    expect(session.isDisposed).toBe(true);
    session.addScore(100);
    session.restart();
    session.finish();
    expect(session.score).toBe(0);
    expect(session.best).toBe(20.5);
    expect(session.status).toBe('ready');
    // Shared store survives the session disposing.
    expect(store.read('high', 0)).toBe(20.5);
  });

  it('only disposes its own store and honours a disabled store', () => {
    const owned = new GameSession({ namespace: 'owned-session', best: 4 });
    expect(owned.best).toBe(4);
    expect(owned.addScore(3)).toBe(3);
    owned.dispose();
    // A fresh default store sees the saved best from the auto-created store
    // only when the same namespace is reused; the owned store is disposed.
    const shared = new SaveStore({ namespace: 'shared-session', storage: createMemoryStorage() });
    const session = new GameSession({ store: shared, bestKey: 'best' });
    session.setScore(9);
    session.dispose();
    expect(shared.isDisposed).toBe(false);
    expect(shared.read('best', 0)).toBe(9);

    const disabled = new GameSession({ store: null, best: 3 });
    expect(disabled.addScore(5)).toBe(5);
    expect(disabled.saveBest()).toBe(false);
    expect(disabled.best).toBe(5);
    disabled.dispose();

    const malformed = new SaveStore({ namespace: 'malformed', storage: createMemoryStorage() });
    malformed.write('best', 'not a number');
    const loaded = new GameSession({ store: malformed, best: 2 });
    expect(loaded.best).toBe(2);
    loaded.dispose();
  });
});
