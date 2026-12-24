import { describe, expect, it, vi } from 'vitest';
import {
  Euler,
  FlyControls,
  MOUSE,
  MapControls,
  OrbitControls,
  PerspectiveCamera,
  PointerLockControls,
  Quaternion,
  TOUCH,
  Vector3,
} from '../src/compat';

type Listener = (event: any) => void;

class FakeTarget {
  listeners = new Map<string, Set<Listener>>();

  addEventListener(type: string, listener: Listener): void {
    let set = this.listeners.get(type);
    if (!set) {
      set = new Set();
      this.listeners.set(type, set);
    }
    set.add(listener);
  }

  removeEventListener(type: string, listener: Listener): void {
    this.listeners.get(type)?.delete(listener);
  }

  emit(type: string, event: Record<string, unknown> = {}): void {
    for (const listener of [...(this.listeners.get(type) ?? [])]) {
      listener({ type, ...event });
    }
  }

  count(type: string): number {
    return this.listeners.get(type)?.size ?? 0;
  }

  totalListeners(): number {
    let total = 0;
    for (const set of this.listeners.values()) total += set.size;
    return total;
  }
}

class FakeDocument extends FakeTarget {
  pointerLockElement: object | null = null;

  exitPointerLock(): void {
    this.pointerLockElement = null;
    this.emit('pointerlockchange');
  }
}

class FakeElement extends FakeTarget {
  ownerDocument: FakeDocument;
  style: { touchAction?: string } = {};
  clientWidth = 800;
  clientHeight = 600;
  capturedPointers: number[] = [];

  constructor(doc: FakeDocument) {
    super();
    this.ownerDocument = doc;
  }

  requestPointerLock(): Promise<void> {
    this.ownerDocument.pointerLockElement = this;
    this.ownerDocument.emit('pointerlockchange');
    return Promise.resolve();
  }

  setPointerCapture(pointerId: number): void {
    this.capturedPointers.push(pointerId);
  }

  releasePointerCapture(pointerId: number): void {
    this.capturedPointers = this.capturedPointers.filter((id) => id !== pointerId);
  }
}

function createDom(): { doc: FakeDocument; element: FakeElement; htmlElement: HTMLElement } {
  const doc = new FakeDocument();
  const element = new FakeElement(doc);
  return { doc, element, htmlElement: element as unknown as HTMLElement };
}

function pointerEvent(overrides: Record<string, unknown> = {}): PointerEvent {
  return {
    pointerId: 1,
    pointerType: 'mouse',
    button: 0,
    clientX: 0,
    clientY: 0,
    ctrlKey: false,
    preventDefault: vi.fn(),
    ...overrides,
  } as unknown as PointerEvent;
}

function makeCamera(): PerspectiveCamera {
  const camera = new PerspectiveCamera(50, 800 / 600, 0.1, 200);
  camera.position.set(0, 0, 10);
  camera.lookAt(new Vector3(0, 0, 0));
  return camera;
}

function eulerOf(camera: PerspectiveCamera): Euler {
  return new Euler().setFromQuaternion(camera.quaternion, 'YXZ');
}

describe('compat OrbitControls / MapControls', () => {
  it('OrbitControls rotates, pans and zooms then detaches on dispose', () => {
    const { element, htmlElement } = createDom();
    const camera = makeCamera();
    const controls = new OrbitControls(camera, htmlElement);
    expect(element.style.touchAction).toBe('none');
    expect(element.count('pointerdown')).toBe(1);
    expect(element.count('wheel')).toBe(1);

    // Left drag orbits around the target.
    element.emit('pointerdown', pointerEvent({ clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ clientX: 500, clientY: 300 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    expect(controls.update()).toBe(true);
    expect(camera.position.x).not.toBeCloseTo(0, 3);
    expect(camera.position.length()).toBeCloseTo(10, 3);

    // Right drag pans the target.
    const beforeTarget = controls.target.clone();
    element.emit('pointerdown', pointerEvent({ button: 2, clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ button: 2, clientX: 450, clientY: 300 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    expect(controls.update()).toBe(true);
    expect(controls.target.equals(beforeTarget)).toBe(false);

    // Ctrl+left drag also pans.
    const beforeCtrlPan = controls.target.clone();
    element.emit('pointerdown', pointerEvent({ ctrlKey: true, clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ ctrlKey: true, clientX: 400, clientY: 330 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    controls.update();
    expect(controls.target.equals(beforeCtrlPan)).toBe(false);

    // Wheel zoom changes distance within limits.
    controls.minDistance = 4;
    controls.maxDistance = 8;
    const wheel = { deltaY: -200, deltaMode: 0, preventDefault: vi.fn() } as unknown as WheelEvent;
    element.emit('wheel', wheel);
    expect(wheel.preventDefault).toHaveBeenCalled();
    expect(controls.update()).toBe(true);
    const distance = camera.position.distanceTo(controls.target);
    expect(distance).toBeGreaterThanOrEqual(4 - 1e-5);
    expect(distance).toBeLessThanOrEqual(8 + 1e-5);

    // A single-frame mouse dolly drag (middle button) changes radius too.
    const beforeDolly = camera.position.distanceTo(controls.target);
    element.emit('pointerdown', pointerEvent({ button: 1, clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ button: 1, clientX: 400, clientY: 360 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    controls.update();
    expect(camera.position.distanceTo(controls.target)).toBeGreaterThan(beforeDolly);

    // dispose removes listeners and is idempotent; later events are ignored.
    const snapshot = camera.position.clone();
    const targetSnapshot = controls.target.clone();
    controls.dispose();
    controls.dispose();
    expect(element.totalListeners()).toBe(0);
    element.emit('pointerdown', pointerEvent({ clientX: 100, clientY: 100 }));
    element.emit('pointermove', pointerEvent({ clientX: 700, clientY: 500 }));
    element.emit('wheel', wheel);
    expect(controls.update()).toBe(false);
    expect(camera.position.equals(snapshot, 1e-6)).toBe(true);
    expect(controls.target.equals(targetSnapshot, 1e-6)).toBe(true);

    // Reconnecting works after dispose.
    controls.connect();
    expect(element.count('pointerdown')).toBe(1);
    controls.disconnect();
    expect(element.totalListeners()).toBe(0);
  });

  it('OrbitControls applies damping after pointer release and enforces polar/azimuth limits', () => {
    const { element, htmlElement } = createDom();
    const camera = makeCamera();
    const controls = new OrbitControls(camera, htmlElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.2;
    controls.minPolarAngle = 0.4;
    controls.maxPolarAngle = Math.PI - 0.4;
    controls.minAzimuthAngle = -0.6;
    controls.maxAzimuthAngle = 0.6;

    element.emit('pointerdown', pointerEvent({ clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ clientX: 440, clientY: 320 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    expect(controls.update()).toBe(true);
    const first = camera.position.clone();
    // Residual rotational velocity keeps moving the camera after pointerup.
    expect(controls.update()).toBe(true);
    const second = camera.position.clone();
    expect(second.equals(first, 1e-7)).toBe(false);

    const offset = second.clone().sub(controls.target);
    const phi = Math.acos(offset.y / offset.length());
    const theta = Math.atan2(offset.x, offset.z);
    expect(phi).toBeGreaterThanOrEqual(0.4 - 1e-5);
    expect(phi).toBeLessThanOrEqual(Math.PI - 0.4 + 1e-5);
    expect(theta).toBeGreaterThanOrEqual(-0.6 - 1e-5);
    expect(theta).toBeLessThanOrEqual(0.6 + 1e-5);

    // Damping shrinks the residual delta; the camera converges within limits.
    let previous = second.clone();
    let movedDuringDamping = false;
    for (let i = 0; i < 200; i += 1) {
      if (controls.update()) {
        movedDuringDamping = true;
        expect(camera.position.equals(previous, 1e-9)).toBe(false);
      }
      previous = camera.position.clone();
    }
    expect(movedDuringDamping).toBe(true);

    for (let i = 0; i < 120; i += 1) controls.update();
    expect(controls.update()).toBe(false);
    controls.dispose();
  });

  it('MapControls uses left drag for ground panning and right drag for orbiting', () => {
    const { element, htmlElement } = createDom();
    const camera = makeCamera();
    const controls = new MapControls(camera, htmlElement);
    expect(controls).toBeInstanceOf(OrbitControls);
    expect(controls.screenSpacePanning).toBe(false);
    expect(controls.mouseButtons).toEqual({
      LEFT: MOUSE.PAN,
      MIDDLE: MOUSE.DOLLY,
      RIGHT: MOUSE.ROTATE,
    });
    expect(controls.touches).toEqual({ ONE: TOUCH.PAN, TWO: TOUCH.DOLLY_ROTATE });

    // Left drag across the screen pans the target on the ground plane.
    element.emit('pointerdown', pointerEvent({ button: 0, clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ button: 0, clientX: 480, clientY: 300 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    expect(controls.update()).toBe(true);
    expect(controls.target.x).toBeLessThan(-0.5);
    expect(controls.target.y).toBeCloseTo(0, 6);
    expect(controls.target.z).toBeCloseTo(0, 6);
    // Camera translated with the target, preserving orbit distance/height.
    expect(camera.position.x).toBeCloseTo(controls.target.x, 5);
    expect(camera.position.y).toBeCloseTo(0, 5);
    expect(camera.position.z).toBeCloseTo(10, 5);

    // Vertical left drag also pans along ground (camera forward −Z → target z decreases).
    const beforeZ = controls.target.z;
    element.emit('pointerdown', pointerEvent({ button: 0, clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ button: 0, clientX: 400, clientY: 360 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    controls.update();
    expect(controls.target.y).toBeCloseTo(0, 6);
    expect(controls.target.z).toBeLessThan(beforeZ);

    // Right drag orbits instead of panning the target.
    const targetBeforeOrbit = controls.target.clone();
    element.emit('pointerdown', pointerEvent({ button: 2, clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ button: 2, clientX: 500, clientY: 300 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1 }));
    expect(controls.update()).toBe(true);
    expect(controls.target.equals(targetBeforeOrbit, 1e-6)).toBe(true);
    expect(camera.position.distanceTo(controls.target)).toBeCloseTo(10, 3);
    expect(Math.atan2(
      camera.position.x - controls.target.x,
      camera.position.z - controls.target.z,
    )).not.toBeCloseTo(0, 2);

    // One-finger touch pans, two-finger touch pinches to zoom.
    element.emit('pointerdown', pointerEvent({ pointerType: 'touch', button: 0, clientX: 400, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ pointerType: 'touch', button: 0, clientX: 440, clientY: 300 }));
    element.emit('pointerup', pointerEvent({ pointerType: 'touch', pointerId: 1 }));
    controls.update();
    expect(controls.target.x).toBeLessThan(0);

    const radiusBeforePinch = camera.position.distanceTo(controls.target);
    element.emit('pointerdown', pointerEvent({ pointerId: 1, pointerType: 'touch', clientX: 300, clientY: 300 }));
    element.emit('pointerdown', pointerEvent({ pointerId: 2, pointerType: 'touch', clientX: 500, clientY: 300 }));
    element.emit('pointermove', pointerEvent({ pointerId: 2, pointerType: 'touch', clientX: 700, clientY: 300 }));
    element.emit('pointerup', pointerEvent({ pointerId: 1, pointerType: 'touch' }));
    element.emit('pointerup', pointerEvent({ pointerId: 2, pointerType: 'touch' }));
    controls.update();
    expect(camera.position.distanceTo(controls.target)).toBeLessThan(radiusBeforePinch);

    controls.dispose();
    expect(element.totalListeners()).toBe(0);
  });

  it('OrbitControls can run headless and ignore input when disabled', () => {
    const camera = makeCamera();
    const controls = new OrbitControls(camera, null);
    expect(controls.update()).toBe(false);
    controls.enabled = false;
    expect(controls.update()).toBe(false);
    controls.enabled = true;
    controls.dispose();
    controls.dispose();
  });
});

describe('compat PointerLockControls', () => {
  it('locks, rotates with YXZ mouse look, clamps pitch and unlocks', () => {
    const { doc, element, htmlElement } = createDom();
    const camera = makeCamera();
    camera.position.set(0, 0, 0);
    // Align camera forward exactly with -Z so yaw/pitch assertions are simple.
    camera.quaternion.identity();
    const controls = new PointerLockControls(camera, htmlElement);
    expect(doc.count('pointerlockchange')).toBe(1);
    expect(doc.count('pointerlockerror')).toBe(1);
    expect(doc.count('mousemove')).toBe(1);
    expect(controls.isLocked).toBe(false);

    const events: string[] = [];
    controls.addEventListener('lock', () => events.push('lock'));
    controls.addEventListener('unlock', () => events.push('unlock'));
    controls.addEventListener('change', () => events.push('change'));

    // Mouse movement is ignored before pointer lock.
    doc.emit('mousemove', { movementX: 100, movementY: 0 });
    expect(camera.quaternion.toArray()).toEqual([0, 0, 0, 1]);

    const lock = vi.spyOn(element, 'requestPointerLock');
    controls.lock();
    expect(lock).toHaveBeenCalledTimes(1);
    expect(controls.isLocked).toBe(true);
    expect(events).toEqual(['lock', 'change']);

    // 100px to the right turns the camera right (negative Y in YXZ).
    doc.emit('mousemove', { movementX: 100, movementY: 0 });
    expect(eulerOf(camera).y).toBeCloseTo(-0.2, 5);
    expect(camera.quaternion.x).toBeCloseTo(0, 5);
    expect(camera.quaternion.y).toBeCloseTo(Math.sin(-0.1), 5);
    expect(camera.quaternion.z).toBeCloseTo(0, 5);
    expect(camera.quaternion.w).toBeCloseTo(Math.cos(0.1), 5);
    expect(events.filter((entry) => entry === 'change')).toHaveLength(2);

    // pointerSpeed scales the rotation.
    controls.pointerSpeed = 2;
    const yawBefore = eulerOf(camera).y;
    doc.emit('mousemove', { movementX: 50, movementY: 0 });
    expect(eulerOf(camera).y - yawBefore).toBeCloseTo(-0.2, 5);
    controls.pointerSpeed = 1;

    // Reset yaw to isolate pitch clamping.
    camera.quaternion.identity();
    controls.minPolarAngle = 0.5;
    controls.maxPolarAngle = 2.5;
    doc.emit('mousemove', { movementX: 0, movementY: -100000 });
    const up = camera.getWorldDirection(new Vector3());
    expect(up.y).toBeCloseTo(Math.cos(0.5), 4);
    expect(up.y).toBeLessThanOrEqual(Math.cos(0.5) + 1e-5);
    doc.emit('mousemove', { movementX: 0, movementY: 100000 });
    const down = camera.getWorldDirection(new Vector3());
    expect(down.y).toBeCloseTo(Math.cos(2.5), 4);
    expect(down.y).toBeGreaterThanOrEqual(Math.cos(2.5) - 1e-5);

    // Unlock releases the lock and fires the event once.
    const exit = vi.spyOn(doc, 'exitPointerLock');
    controls.unlock();
    expect(exit).toHaveBeenCalledTimes(1);
    expect(controls.isLocked).toBe(false);
    expect(events).toContain('unlock');
    const afterUnlock = camera.quaternion.toArray();
    doc.emit('mousemove', { movementX: 500, movementY: 500 });
    expect(camera.quaternion.toArray()).toEqual(afterUnlock);

    controls.dispose();
    expect(doc.totalListeners()).toBe(0);
    controls.dispose();
    expect(doc.totalListeners()).toBe(0);
  });

  it('moves forward/right along the camera axes and handles event listeners', () => {
    const { doc, htmlElement } = createDom();
    const camera = makeCamera();
    camera.position.set(0, 0, 0);
    const controls = new PointerLockControls(camera, htmlElement);
    expect(controls.getObject()).toBe(camera);

    // Default forward = -Z, right = +X.
    controls.moveForward(3);
    expect(camera.position.toArray()).toEqual([0, 0, -3]);
    controls.moveRight(2);
    expect(camera.position.toArray()).toEqual([2, 0, -3]);
    controls.moveForward(-1);
    expect(camera.position.toArray()).toEqual([2, 0, -2]);
    expect(controls.getDirection().toArray().map((v: number) => Math.round(v))).toEqual([0, 0, -1]);

    // Turn 90° left (+Y rotation): forward becomes -X, right becomes -Z.
    camera.quaternion.setFromEuler(new Euler(0, Math.PI / 2, 0, 'YXZ'));
    const forward = controls.getDirection();
    expect(forward.x).toBeCloseTo(-1, 5);
    expect(forward.z).toBeCloseTo(0, 5);
    camera.position.set(0, 0, 0);
    controls.moveForward(4);
    expect(camera.position.x).toBeCloseTo(-4, 5);
    controls.moveRight(2);
    expect(camera.position.z).toBeCloseTo(-2, 5);

    // Ignored moves are no-ops (NaN/Infinity/0).
    const beforeIgnored = camera.position.clone();
    controls.moveForward(0);
    controls.moveRight(Number.NaN);
    controls.moveForward(Infinity);
    expect(camera.position.equals(beforeIgnored)).toBe(true);

    // Event listener add/remove and disabled lock.
    const listener = vi.fn();
    controls.addEventListener('change', listener);
    controls.removeEventListener('change', listener);
    controls.dispatchEvent({ type: 'change' });
    expect(listener).not.toHaveBeenCalled();
    controls.enabled = false;
    controls.lock();
    expect(controls.isLocked).toBe(false);
    controls.disconnect();
    expect(doc.totalListeners()).toBe(0);
    controls.connect();
    expect(doc.count('mousemove')).toBe(1);
    controls.dispose();
  });

  it('handles pointer-lock rejection by dispatching an error event', async () => {
    const doc = new FakeDocument();
    const element = new FakeElement(doc);
    element.requestPointerLock = () => Promise.reject(new Error('denied'));
    const camera = makeCamera();
    const controls = new PointerLockControls(camera, element as unknown as HTMLElement);
    const onError = vi.fn();
    controls.addEventListener('error', onError);
    controls.lock();
    await Promise.resolve();
    await Promise.resolve();
    expect(onError).toHaveBeenCalledTimes(1);
    controls.dispose();
  });
});

describe('compat FlyControls', () => {
  function setup() {
    const { doc, element, htmlElement } = createDom();
    const camera = new PerspectiveCamera(60, 1, 0.1, 100);
    camera.position.set(0, 0, 0);
    const controls = new FlyControls(camera, htmlElement);
    return { doc, element, htmlElement, camera, controls };
  }

  it('moves with WASD/RF and respects movementSpeed/local axes', () => {
    const { doc, htmlElement, camera, controls } = setup();
    expect(doc.count('keydown')).toBe(1);
    expect(doc.count('keyup')).toBe(1);
    expect(doc.count('pointermove')).toBe(1);
    expect(htmlElement.count('pointerdown')).toBe(1);

    const preventDefault = vi.fn();
    doc.emit('keydown', { code: 'KeyW', preventDefault });
    expect(preventDefault).toHaveBeenCalled();
    controls.update(0.5);
    expect(camera.position.z).toBeCloseTo(-0.5, 6);
    // Unrelated keys are ignored.
    doc.emit('keydown', { code: 'KeyZ', preventDefault });
    controls.update(0.5);
    expect(camera.position.z).toBeCloseTo(-1, 6);
    doc.emit('keyup', { code: 'KeyW' });
    controls.update(0.5);
    expect(camera.position.z).toBeCloseTo(-1, 6);

    // S/D/R/F/A map to back/right/up/down/left in local space.
    camera.position.set(0, 0, 0);
    controls.movementSpeed = 2;
    doc.emit('keydown', { code: 'KeyS' });
    doc.emit('keydown', { code: 'KeyD' });
    doc.emit('keydown', { code: 'KeyR' });
    controls.update(0.5);
    expect(camera.position.toArray()).toEqual([1, 1, 1]);
    doc.emit('keyup', { code: 'KeyS' });
    doc.emit('keyup', { code: 'KeyD' });
    doc.emit('keyup', { code: 'KeyR' });

    camera.position.set(0, 0, 0);
    doc.emit('keydown', { code: 'KeyF' });
    doc.emit('keydown', { code: 'KeyA' });
    controls.update(0.5);
    expect(camera.position.toArray()).toEqual([-1, -1, 0]);
    doc.emit('keyup', { code: 'KeyF' });
    doc.emit('keyup', { code: 'KeyA' });

    // Rotated camera moves along its own forward/right axes.
    camera.position.set(0, 0, 0);
    camera.quaternion.setFromEuler(new Euler(0, Math.PI / 2, 0, 'YXZ'));
    doc.emit('keydown', { key: 'w' });
    controls.update(0.5);
    expect(camera.position.x).toBeCloseTo(-1, 5);
    expect(camera.position.y).toBeCloseTo(0, 5);
    expect(camera.position.z).toBeCloseTo(0, 5);
    doc.emit('keyup', { key: 'w' });

    // autoForward flies without input.
    camera.quaternion.identity();
    camera.position.set(0, 0, 0);
    controls.autoForward = true;
    controls.update(1);
    expect(camera.position.z).toBeCloseTo(-2, 5);
    controls.autoForward = false;

    controls.dispose();
  });

  it('rotates with arrow keys, Q/E roll and pointer dragging', () => {
    const { doc, element, camera, controls } = setup();
    controls.rotationSpeed = 1;

    // Arrow keys turn at rotationSpeed rad/s.
    doc.emit('keydown', { code: 'ArrowLeft' });
    controls.update(0.25);
    expect(eulerOf(camera).y).toBeCloseTo(0.25, 4);
    doc.emit('keyup', { code: 'ArrowLeft' });
    doc.emit('keydown', { code: 'ArrowRight' });
    controls.update(0.25);
    expect(eulerOf(camera).y).toBeCloseTo(0, 4);
    doc.emit('keyup', { code: 'ArrowRight' });

    camera.quaternion.identity();
    doc.emit('keydown', { code: 'ArrowUp' });
    controls.update(0.25);
    expect(eulerOf(camera).x).toBeCloseTo(0.25, 4);
    doc.emit('keyup', { code: 'ArrowUp' });
    doc.emit('keydown', { code: 'ArrowDown' });
    controls.update(0.25);
    expect(eulerOf(camera).x).toBeCloseTo(0, 4);
    doc.emit('keyup', { code: 'ArrowDown' });

    camera.quaternion.identity();
    doc.emit('keydown', { code: 'KeyQ' });
    controls.update(0.25);
    const expectedQ = new Quaternion().setFromAxisAngle(new Vector3(0, 0, 1), 0.25);
    expect(camera.quaternion.equals(expectedQ, 1e-5)).toBe(true);
    doc.emit('keyup', { code: 'KeyQ' });
    doc.emit('keydown', { code: 'KeyE' });
    controls.update(0.25);
    expect(camera.quaternion.w).toBeGreaterThan(0.999);
    doc.emit('keyup', { code: 'KeyE' });

    // Drag rotates the camera by rollSpeed radians per pixel; update(0) applies it.
    camera.quaternion.identity();
    controls.rollSpeed = 0.01;
    element.emit('pointerdown', pointerEvent({ clientX: 100, clientY: 100 }));
    expect(element.capturedPointers).toEqual([1]);
    doc.emit('pointermove', pointerEvent({ clientX: 130, clientY: 100 }));
    doc.emit('pointermove', pointerEvent({ clientX: 130, clientY: 110 }));
    controls.update(0);
    expect(eulerOf(camera).y).toBeCloseTo(-0.3, 4);
    expect(eulerOf(camera).x).toBeCloseTo(-0.1, 4);
    // Right click doesn't start dragging.
    doc.emit('pointerup', pointerEvent({ pointerId: 1 }));
    expect(element.capturedPointers).toEqual([]);
    const quaternionBefore = camera.quaternion.clone();
    doc.emit('pointermove', pointerEvent({ clientX: 300, clientY: 300 }));
    controls.update(0.1);
    expect(camera.quaternion.equals(quaternionBefore, 1e-6)).toBe(true);

    // dragToLook = false suppresses pointer look but keeps keyboard movement.
    controls.dragToLook = false;
    element.emit('pointerdown', pointerEvent({ clientX: 100, clientY: 100 }));
    doc.emit('pointermove', pointerEvent({ clientX: 200, clientY: 150 }));
    controls.update(0);
    expect(camera.quaternion.equals(quaternionBefore, 1e-6)).toBe(true);
    doc.emit('pointerup', pointerEvent({ pointerId: 1 }));

    // isMoving reflects held keys / pending pointer deltas.
    expect(controls.isMoving()).toBe(false);
    doc.emit('keydown', { code: 'KeyW' });
    expect(controls.isMoving()).toBe(true);
    doc.emit('keyup', { code: 'KeyW' });
    expect(controls.isMoving()).toBe(false);

    controls.dispose();
  });

  it('disposes listeners and state, and obeys enabled = false', () => {
    const { doc, element, htmlElement, camera, controls } = setup();
    doc.emit('keydown', { code: 'KeyW' });
    controls.update(0.5);
    expect(camera.position.z).toBeCloseTo(-0.5, 6);

    controls.enabled = false;
    const frozen = camera.position.clone();
    doc.emit('keydown', { code: 'KeyD' });
    element.emit('pointerdown', pointerEvent({ clientX: 10, clientY: 10 }));
    doc.emit('pointermove', pointerEvent({ clientX: 200, clientY: 200 }));
    controls.update(1);
    expect(camera.position.equals(frozen)).toBe(true);
    expect(camera.quaternion.toArray()).toEqual([0, 0, 0, 1]);
    doc.emit('keyup', { code: 'KeyD' });
    doc.emit('pointerup', pointerEvent({ pointerId: 1 }));

    controls.dispose();
    controls.dispose();
    expect(doc.totalListeners()).toBe(0);
    expect(htmlElement.totalListeners()).toBe(0);
    controls.enabled = true;
    controls.update(1);
    expect(camera.position.equals(frozen)).toBe(true);

    // Reconnect after dispose restores keyboard control.
    controls.connect();
    expect(doc.count('keydown')).toBe(1);
    doc.emit('keydown', { code: 'KeyW' });
    controls.update(1);
    expect(camera.position.z).toBeCloseTo(-1.5, 5);
    controls.disconnect();
    expect(doc.totalListeners()).toBe(0);
  });
});
