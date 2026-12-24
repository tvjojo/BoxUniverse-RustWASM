/**
 * three.js-compatible camera controls for the compat layer.
 *
 * `OrbitControls` (P1-E3) and its `MapControls` variant drive a camera through
 * spherical coordinates around a target. `PointerLockControls` implements
 * first-person mouse look, and `FlyControls` adds six-degrees-of-freedom
 * keyboard + drag flight. Everything is pure JS (input → camera transform) and
 * leaves rendering to the Rust/WASM engine; without a DOM element the controls
 * remain usable programmatically and `dispose()` is safe to call repeatedly.
 */

import { Camera } from './cameras.js';
import { Spherical } from './geometry.js';
import { Euler, Quaternion, Vector3 } from './math.js';

/** three.js `MOUSE` button/action map. */
export const MOUSE = {
  LEFT: 0,
  MIDDLE: 1,
  RIGHT: 2,
  ROTATE: 0,
  DOLLY: 1,
  PAN: 2,
} as const;

/** three.js `TOUCH` action map. */
export const TOUCH = {
  ROTATE: 0,
  PAN: 1,
  DOLLY_PAN: 2,
  DOLLY_ROTATE: 3,
} as const;

export interface MouseButtons {
  LEFT: number;
  MIDDLE: number;
  RIGHT: number;
}

export interface TouchActions {
  ONE: number;
  TWO: number;
}

type DragState =
  | 'none'
  | 'rotate'
  | 'pan'
  | 'dolly'
  | 'touch-rotate'
  | 'touch-zoom'
  | 'touch-pan';

const TWO_PI = Math.PI * 2;

export class OrbitControls {
  readonly camera: Camera;
  readonly domElement: HTMLElement | null;

  target = new Vector3();

  enabled = true;
  enableDamping = false;
  dampingFactor = 0.05;

  enableRotate = true;
  rotateSpeed = 1.0;
  enableZoom = true;
  zoomSpeed = 1.0;
  enablePan = true;
  panSpeed = 1.0;

  /** Mouse-button → action map (`MOUSE.ROTATE`, `MOUSE.DOLLY`, `MOUSE.PAN`). */
  mouseButtons: MouseButtons = {
    LEFT: MOUSE.ROTATE,
    MIDDLE: MOUSE.DOLLY,
    RIGHT: MOUSE.PAN,
  };

  /** Touch gesture → action map. */
  touches: TouchActions = {
    ONE: TOUCH.ROTATE,
    TWO: TOUCH.DOLLY_PAN,
  };

  /**
   * When `true`, panning moves along the camera's screen plane. When `false`
   * (the `MapControls` default), vertical drags pan along the ground plane.
   */
  screenSpacePanning = true;

  minDistance = 0;
  maxDistance = Infinity;
  minPolarAngle = 0;
  maxPolarAngle = Math.PI;
  minAzimuthAngle = -Infinity;
  maxAzimuthAngle = Infinity;

  private readonly spherical = new Spherical();
  private readonly offset = new Vector3();
  private readonly sphericalDelta = { phi: 0, theta: 0 };
  private panScale = 1;
  private readonly panOffset = new Vector3();
  private state: DragState = 'none';
  private readonly pointers: Map<number, { x: number; y: number }> = new Map();
  private pinchDistance = 0;
  private readonly rotateStart = { x: 0, y: 0 };
  private readonly panStart = { x: 0, y: 0 };
  private readonly dollyStart = { y: 0 };
  private connected = false;

  constructor(camera: Camera, domElement: HTMLElement | null = null) {
    this.camera = camera;
    this.domElement = domElement;
    this.spherical.setFromVector3(
      camera.getWorldPosition(new Vector3()).sub(this.target),
    );
    this.connect();
  }

  // --- input -------------------------------------------------------------

  /** Attach DOM listeners (called by the constructor; idempotent). */
  connect(): void {
    if (this.connected) return;
    const element = this.domElement;
    if (!element) return;

    this.connected = true;
    if (element.style) element.style.touchAction = 'none';
    element.addEventListener('pointerdown', this.onPointerDown as EventListener);
    element.addEventListener('pointermove', this.onPointerMove as EventListener);
    element.addEventListener('pointerup', this.onPointerUp as EventListener);
    element.addEventListener('pointercancel', this.onPointerUp as EventListener);
    element.addEventListener('wheel', this.onWheel as EventListener, { passive: false });
  }

  /** Detach every listener, keeping the controls usable programmatically. */
  disconnect(): void {
    const element = this.domElement;
    this.connected = false;
    this.pointers.clear();
    this.state = 'none';
    if (!element) return;

    element.removeEventListener('pointerdown', this.onPointerDown as EventListener);
    element.removeEventListener('pointermove', this.onPointerMove as EventListener);
    element.removeEventListener('pointerup', this.onPointerUp as EventListener);
    element.removeEventListener('pointercancel', this.onPointerUp as EventListener);
    element.removeEventListener('wheel', this.onWheel as EventListener);
  }

  /** Detach listeners and drop transient input (safe to call repeatedly). */
  dispose(): void {
    this.disconnect();
    this.sphericalDelta.theta = 0;
    this.sphericalDelta.phi = 0;
    this.panOffset.set(0, 0, 0);
    this.panScale = 1;
  }

  private pointerAction(event: PointerEvent): DragState {
    if ((event.pointerType ?? 'mouse') === 'touch') {
      switch (this.touches.ONE) {
        case TOUCH.PAN:
          return 'touch-pan';
        default:
          return 'touch-rotate';
      }
    }
    let action: number | undefined;
    switch (event.button) {
      case 0:
        action = this.mouseButtons.LEFT;
        break;
      case 1:
        action = this.mouseButtons.MIDDLE;
        break;
      case 2:
        action = this.mouseButtons.RIGHT;
        break;
      default:
        action = undefined;
    }
    if (event.ctrlKey) action = MOUSE.PAN;
    if (action === MOUSE.PAN) return 'pan';
    if (action === MOUSE.DOLLY) return 'dolly';
    if (action === MOUSE.ROTATE) return 'rotate';
    return 'none';
  }

  private readonly onPointerDown = (event: PointerEvent): void => {
    if (!this.enabled) return;
    const pointerId = event.pointerId ?? 0;
    this.pointers.set(pointerId, { x: event.clientX, y: event.clientY });

    if (this.pointers.size === 1) {
      this.rotateStart.x = event.clientX;
      this.rotateStart.y = event.clientY;
      this.panStart.x = event.clientX;
      this.panStart.y = event.clientY;
      this.dollyStart.y = event.clientY;
      this.state = this.pointerAction(event);
      this.domElement?.setPointerCapture?.(pointerId);
    } else if (this.pointers.size === 2) {
      // Two fingers: pinch to zoom, drag to pan (three.js convention).
      const [a, b] = [...this.pointers.values()];
      this.pinchDistance = Math.hypot(a.x - b.x, a.y - b.y);
      this.state = 'touch-zoom';
      const midpoint = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      this.panStart.x = midpoint.x;
      this.panStart.y = midpoint.y;
    }
  };

  private readonly onPointerMove = (event: PointerEvent): void => {
    if (!this.enabled) return;
    const pointerId = event.pointerId ?? 0;
    if (!this.pointers.has(pointerId)) return;
    this.pointers.set(pointerId, { x: event.clientX, y: event.clientY });
    const element = this.domElement;
    const elementWidth = element?.clientWidth || 1;
    const elementHeight = element?.clientHeight || 1;

    if (this.state === 'rotate' && this.enableRotate) {
      const dx = event.clientX - this.rotateStart.x;
      const dy = event.clientY - this.rotateStart.y;
      this.rotateStart.x = event.clientX;
      this.rotateStart.y = event.clientY;
      this.sphericalDelta.theta -= (TWO_PI * dx * this.rotateSpeed) / elementWidth;
      this.sphericalDelta.phi -= (TWO_PI * dy * this.rotateSpeed) / elementHeight;
    } else if (this.state === 'pan' && this.enablePan) {
      const dx = event.clientX - this.panStart.x;
      const dy = event.clientY - this.panStart.y;
      this.panStart.x = event.clientX;
      this.panStart.y = event.clientY;
      this.pan(dx, dy);
    } else if (this.state === 'dolly' && this.enableZoom) {
      const dy = event.clientY - this.dollyStart.y;
      this.dollyStart.y = event.clientY;
      if (dy !== 0) this.panScale *= Math.pow(0.98, -dy * this.zoomSpeed);
    } else if (this.state === 'touch-rotate' && this.enableRotate) {
      const dx = event.clientX - this.rotateStart.x;
      const dy = event.clientY - this.rotateStart.y;
      this.rotateStart.x = event.clientX;
      this.rotateStart.y = event.clientY;
      this.sphericalDelta.theta -= (TWO_PI * dx * this.rotateSpeed) / elementWidth;
      this.sphericalDelta.phi -= (TWO_PI * dy * this.rotateSpeed) / elementHeight;
    } else if (this.state === 'touch-pan' && this.enablePan) {
      const dx = event.clientX - this.panStart.x;
      const dy = event.clientY - this.panStart.y;
      this.panStart.x = event.clientX;
      this.panStart.y = event.clientY;
      this.pan(dx, dy);
    } else if (this.state === 'touch-zoom' && this.pointers.size === 2) {
      const [a, b] = [...this.pointers.values()];
      const distance = Math.hypot(a.x - b.x, a.y - b.y);
      if (this.pinchDistance > 0 && this.enableZoom) {
        this.panScale *= this.pinchDistance / Math.max(distance, 1e-6);
      }
      this.pinchDistance = distance;
      if (this.enablePan) {
        const midpoint = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
        const dx = midpoint.x - this.panStart.x;
        const dy = midpoint.y - this.panStart.y;
        this.panStart.x = midpoint.x;
        this.panStart.y = midpoint.y;
        this.pan(dx, dy);
      }
    }
  };

  private readonly onPointerUp = (event: PointerEvent): void => {
    const pointerId = event.pointerId ?? 0;
    this.pointers.delete(pointerId);
    this.domElement?.releasePointerCapture?.(pointerId);
    if (this.pointers.size === 2) {
      const [a, b] = [...this.pointers.values()];
      this.pinchDistance = Math.hypot(a.x - b.x, a.y - b.y);
      this.state = 'touch-zoom';
    } else if (this.pointers.size === 1) {
      const remaining = [...this.pointers.values()][0];
      this.rotateStart.x = remaining.x;
      this.rotateStart.y = remaining.y;
      this.panStart.x = remaining.x;
      this.panStart.y = remaining.y;
      this.state = 'touch-rotate';
    } else {
      this.state = 'none';
      this.pinchDistance = 0;
    }
  };

  private readonly onWheel = (event: WheelEvent): void => {
    if (!this.enabled || !this.enableZoom) return;
    event.preventDefault?.();
    const magnitude =
      event.deltaMode === 1 ? event.deltaY * 16 : event.deltaY;
    if (magnitude < 0) this.panScale *= Math.pow(0.95, this.zoomSpeed);
    else if (magnitude > 0) this.panScale *= Math.pow(1.05, this.zoomSpeed);
  };

  /** Pan: moves both camera and target, preserving the orbit. */
  private pan(dx: number, dy: number): void {
    const element = this.domElement;
    const height = element?.clientHeight || 1;

    const offset = this.camera.getWorldPosition(new Vector3()).sub(this.target);
    let distance = offset.length();
    distance *= Math.tan((((this.camera as { fov?: number }).fov ?? 50) * Math.PI) / 360);

    const panX = (2 * dx * distance) / height;
    const panY = (2 * dy * distance) / height;

    const quaternion = this.camera.getWorldQuaternion(new Quaternion());
    const right = new Vector3(1, 0, 0).applyQuaternion(quaternion);
    let up = new Vector3(0, 1, 0).applyQuaternion(quaternion);
    if (!this.screenSpacePanning) {
      // Ground-plane panning: use the camera forward projected onto XZ as
      // the vertical drag axis (MapControls uses this so dragging never
      // changes the orbit altitude).
      const forward = new Vector3(0, 0, -1).applyQuaternion(quaternion);
      forward.y = 0;
      if (forward.lengthSq() < 1e-8) forward.set(0, 0, -1);
      up = forward.normalize();
    }

    this.panOffset
      .addScaledVector(right, -panX)
      .addScaledVector(up, panY);
  }

  // --- simulation --------------------------------------------------------

  /**
   * Apply pending input (and damping) to the camera.
   *
   * Returns `true` when the camera actually moved, so a caller can skip the
   * engine round-trip on idle frames.
   */
  update(_deltaTime?: number): boolean {
    if (!this.enabled) return false;

    this.offset.copy(this.camera.getWorldPosition(new Vector3())).sub(this.target);
    this.spherical.setFromVector3(this.offset);

    this.spherical.theta += this.sphericalDelta.theta;
    this.spherical.phi += this.sphericalDelta.phi;

    this.spherical.theta = Math.max(
      this.minAzimuthAngle,
      Math.min(this.maxAzimuthAngle, this.spherical.theta),
    );
    this.spherical.phi = Math.max(
      this.minPolarAngle,
      Math.min(this.maxPolarAngle, this.spherical.phi),
    );
    this.spherical.makeSafe();

    if (this.panScale !== 1) {
      this.spherical.radius *= this.panScale;
      this.panScale = 1;
    }
    this.spherical.radius = Math.max(
      this.minDistance,
      Math.min(this.maxDistance, this.spherical.radius),
    );

    if (this.panOffset.lengthSq() > 0) {
      this.target.add(this.panOffset);
      this.panOffset.set(0, 0, 0);
    }

    const position = new Vector3(
      this.spherical.radius * Math.sin(this.spherical.phi) * Math.sin(this.spherical.theta),
      this.spherical.radius * Math.cos(this.spherical.phi),
      this.spherical.radius * Math.sin(this.spherical.phi) * Math.cos(this.spherical.theta),
    ).add(this.target);

    const moved = !position.equals(this.camera.position, 1e-6);
    this.camera.position.copy(position);
    this.camera.lookAt(this.target);

    if (this.enableDamping) {
      // Exponential decay: the deltas shrink each frame instead of stopping
      // abruptly, which is what makes orbiting feel inertial.
      this.sphericalDelta.theta *= 1 - this.dampingFactor;
      this.sphericalDelta.phi *= 1 - this.dampingFactor;
      if (Math.abs(this.sphericalDelta.theta) < 1e-6) this.sphericalDelta.theta = 0;
      if (Math.abs(this.sphericalDelta.phi) < 1e-6) this.sphericalDelta.phi = 0;
    } else {
      this.sphericalDelta.theta = 0;
      this.sphericalDelta.phi = 0;
    }

    return moved;
  }
}

/**
 * Map-style orbit controls: left drag pans along the ground, right drag
 * orbits, wheel zooms. Same API and limits as `OrbitControls`.
 */
export class MapControls extends OrbitControls {
  constructor(camera: Camera, domElement: HTMLElement | null = null) {
    super(camera, domElement);
    this.screenSpacePanning = false;
    this.mouseButtons = {
      LEFT: MOUSE.PAN,
      MIDDLE: MOUSE.DOLLY,
      RIGHT: MOUSE.ROTATE,
    };
    this.touches = {
      ONE: TOUCH.PAN,
      TWO: TOUCH.DOLLY_ROTATE,
    };
  }
}

// ---------------------------------------------------------------------------
// PointerLockControls
// ---------------------------------------------------------------------------

export interface ControlEvent {
  type: string;
  [key: string]: unknown;
}

type ControlListener = (event: ControlEvent) => void;

interface EventTargetLike {
  addEventListener(type: string, listener: (event: any) => void, options?: any): void;
  removeEventListener(type: string, listener: (event: any) => void, options?: any): void;
}

interface LockDocument extends EventTargetLike {
  pointerLockElement?: Element | null;
  exitPointerLock?: () => void;
}

interface LockElement extends EventTargetLike {
  ownerDocument?: LockDocument;
  requestPointerLock?: () => unknown;
  style?: { touchAction?: string };
  clientWidth?: number;
  clientHeight?: number;
  setPointerCapture?: (pointerId: number) => void;
  releasePointerCapture?: (pointerId: number) => void;
}

function globalDocument(): LockDocument | null {
  return typeof document !== 'undefined' ? (document as unknown as LockDocument) : null;
}

/**
 * First-person mouse-look controls (three.js `PointerLockControls`).
 *
 * `lock()` asks the browser for pointer lock; while locked, `mousemove`
 * updates the camera quaternion using YXZ euler angles clamped by
 * `minPolarAngle`/`maxPolarAngle`. `moveForward`/`moveRight` translate along
 * the camera axes so a game loop can drive walking and strafing.
 */
export class PointerLockControls {
  readonly camera: Camera;
  readonly domElement: HTMLElement | null;
  enabled = true;
  isLocked = false;
  pointerSpeed = 1.0;
  minPolarAngle = 0;
  maxPolarAngle = Math.PI;

  private readonly euler = new Euler(0, 0, 0, 'YXZ');
  private readonly listeners = new Map<string, Set<ControlListener>>();
  private connected = false;

  constructor(camera: Camera, domElement: HTMLElement | null = null) {
    this.camera = camera;
    this.domElement = domElement;
    this.connect();
  }

  // --- events ------------------------------------------------------------

  addEventListener(type: string, listener: ControlListener): this {
    let set = this.listeners.get(type);
    if (!set) {
      set = new Set();
      this.listeners.set(type, set);
    }
    set.add(listener);
    return this;
  }

  removeEventListener(type: string, listener: ControlListener): this {
    this.listeners.get(type)?.delete(listener);
    return this;
  }

  dispatchEvent(event: ControlEvent): this {
    const set = this.listeners.get(event.type);
    if (!set) return this;
    for (const listener of [...set]) listener(event);
    return this;
  }

  private get ownerDocument(): LockDocument | null {
    const element = this.domElement as unknown as LockElement | null;
    if (element?.ownerDocument) return element.ownerDocument;
    return globalDocument();
  }

  /** Attach document listeners (idempotent). */
  connect(): void {
    if (this.connected) return;
    const doc = this.ownerDocument;
    if (!doc) return;
    this.connected = true;
    const mouseTarget: EventTargetLike = doc;
    doc.addEventListener('pointerlockchange', this.onPointerlockChange);
    doc.addEventListener('pointerlockerror', this.onPointerlockError);
    mouseTarget.addEventListener('mousemove', this.onMouseMove);
  }

  /** Detach document listeners (keeps pointer lock state intact). */
  disconnect(): void {
    if (!this.connected) return;
    this.connected = false;
    const doc = this.ownerDocument;
    if (!doc) return;
    doc.removeEventListener('pointerlockchange', this.onPointerlockChange);
    doc.removeEventListener('pointerlockerror', this.onPointerlockError);
    doc.removeEventListener('mousemove', this.onMouseMove);
  }

  /** Detach listeners, release pointer lock and clear event listeners. */
  dispose(): void {
    const wasLocked = this.isLocked;
    this.disconnect();
    if (wasLocked) this.unlock();
    this.listeners.clear();
    this.isLocked = false;
  }

  // --- lock state --------------------------------------------------------

  private readonly onPointerlockChange = (): void => {
    const doc = this.ownerDocument;
    const element = this.domElement as unknown as Element | null;
    const locked = Boolean(doc && element && doc.pointerLockElement === element);
    if (locked === this.isLocked) return;
    this.isLocked = locked;
    this.dispatchEvent({ type: locked ? 'lock' : 'unlock' });
    this.dispatchEvent({ type: 'change' });
  };

  private readonly onPointerlockError = (): void => {
    this.dispatchEvent({ type: 'error' });
  };

  /** Request pointer lock on the bound element. */
  lock(): void {
    if (!this.enabled) return;
    const element = this.domElement as unknown as LockElement | null;
    const result = element?.requestPointerLock?.();
    if (result && typeof (result as Promise<void>).catch === 'function') {
      (result as Promise<void>).catch(() => {
        this.dispatchEvent({ type: 'error' });
      });
    }
  }

  /** Release pointer lock. */
  unlock(): void {
    this.ownerDocument?.exitPointerLock?.();
  }

  // --- look --------------------------------------------------------------

  private readonly onMouseMove = (event: MouseEvent): void => {
    if (!this.enabled || !this.isLocked) return;
    const movementX = event.movementX ?? 0;
    const movementY = event.movementY ?? 0;
    if (movementX === 0 && movementY === 0) return;

    this.euler.setFromQuaternion(this.camera.quaternion, 'YXZ', false);
    this.euler.y -= movementX * 0.002 * this.pointerSpeed;
    this.euler.x -= movementY * 0.002 * this.pointerSpeed;
    // Clamp pitch so the player can never flip upside down.
    const minPitch = Math.PI / 2 - this.maxPolarAngle;
    const maxPitch = Math.PI / 2 - this.minPolarAngle;
    this.euler.x = Math.max(minPitch, Math.min(maxPitch, this.euler.x));
    this.camera.quaternion.setFromEuler(this.euler);
    this.dispatchEvent({ type: 'change' });
  };

  /** The camera controlled by these controls (three.js `getObject`). */
  getObject(): Camera {
    return this.camera;
  }

  /** World-space forward vector (three.js `getDirection`). */
  getDirection(target = new Vector3()): Vector3 {
    return this.camera.getWorldDirection(target);
  }

  /** Move along the camera's forward axis; negative goes backwards. */
  moveForward(distance: number): void {
    if (!Number.isFinite(distance) || distance === 0) return;
    const direction = this.camera.getWorldDirection(new Vector3());
    this.camera.position.addScaledVector(direction, distance);
    this.camera.matrixWorldNeedsUpdate = true;
  }

  /** Strafe along the camera's right axis. */
  moveRight(distance: number): void {
    if (!Number.isFinite(distance) || distance === 0) return;
    const quaternion = this.camera.getWorldQuaternion(new Quaternion());
    const right = new Vector3(1, 0, 0).applyQuaternion(quaternion).normalize();
    this.camera.position.addScaledVector(right, distance);
    this.camera.matrixWorldNeedsUpdate = true;
  }
}

// ---------------------------------------------------------------------------
// FlyControls
// ---------------------------------------------------------------------------

interface FlyDocument extends LockDocument {
  pointerLockElement?: Element | null;
}

const FLY_KEYS: Record<string, string> = {
  KeyW: 'forward',
  KeyS: 'back',
  KeyA: 'left',
  KeyD: 'right',
  KeyR: 'up',
  KeyF: 'down',
  KeyQ: 'rollLeft',
  KeyE: 'rollRight',
  ArrowUp: 'pitchUp',
  ArrowDown: 'pitchDown',
  ArrowLeft: 'yawLeft',
  ArrowRight: 'yawRight',
};

function flyKeyName(event: { code?: string; key?: string }): string | null {
  if (event.code && FLY_KEYS[event.code]) return event.code;
  if (!event.key) return null;
  switch (event.key) {
    case 'w': case 'W': return 'KeyW';
    case 's': case 'S': return 'KeyS';
    case 'a': case 'A': return 'KeyA';
    case 'd': case 'D': return 'KeyD';
    case 'r': case 'R': return 'KeyR';
    case 'f': case 'F': return 'KeyF';
    case 'q': case 'Q': return 'KeyQ';
    case 'e': case 'E': return 'KeyE';
    case 'ArrowUp': return 'ArrowUp';
    case 'ArrowDown': return 'ArrowDown';
    case 'ArrowLeft': return 'ArrowLeft';
    case 'ArrowRight': return 'ArrowRight';
    default: return null;
  }
}

/**
 * Six-degrees-of-freedom flight controls (three.js `FlyControls`).
 *
 * Keyboard: WASD moves, R/F rises/falls, Q/E rolls, arrow keys look around.
 * Pointer drag also rotates the view while `dragToLook` is enabled (default).
 * Call `update(deltaSeconds)` once per frame; `dispose()` removes all DOM
 * listeners and clears held keys.
 */
export class FlyControls {
  readonly camera: Camera;
  readonly domElement: HTMLElement | null;

  enabled = true;
  movementSpeed = 1.0;
  /** Radians of view rotation per pixel of pointer drag. */
  rollSpeed = 0.005;
  /** Radians per second for keyboard look/roll (arrow keys, Q/E). */
  rotationSpeed = 1.5;
  dragToLook = true;
  autoForward = false;

  private readonly keys = new Set<string>();
  private pointerDown = false;
  private activePointerId: number | null = null;
  private readonly lastPointer = { x: 0, y: 0 };
  private readonly pointerDelta = { x: 0, y: 0 };
  private connected = false;

  constructor(camera: Camera, domElement: HTMLElement | null = null) {
    this.camera = camera;
    this.domElement = domElement;
    this.connect();
  }

  private get ownerDocument(): FlyDocument | null {
    const element = this.domElement as unknown as LockElement | null;
    if (element?.ownerDocument) return element.ownerDocument as FlyDocument;
    return globalDocument();
  }

  private get moveTarget(): EventTargetLike | null {
    return (this.ownerDocument as EventTargetLike | null) ??
      (this.domElement as unknown as EventTargetLike | null);
  }

  /** Attach keyboard + pointer listeners (idempotent). */
  connect(): void {
    if (this.connected) return;
    const target = this.moveTarget;
    const element = this.domElement;
    if (!target && !element) return;
    this.connected = true;
    target?.addEventListener('keydown', this.onKeyDown as (event: any) => void);
    target?.addEventListener('keyup', this.onKeyUp as (event: any) => void);
    target?.addEventListener('pointermove', this.onPointerMove as (event: any) => void);
    target?.addEventListener('pointerup', this.onPointerUp as (event: any) => void);
    target?.addEventListener('pointercancel', this.onPointerUp as (event: any) => void);
    element?.addEventListener('pointerdown', this.onPointerDown as EventListener);
  }

  /** Detach every listener (idempotent). */
  disconnect(): void {
    if (!this.connected) return;
    this.connected = false;
    const target = this.moveTarget;
    const element = this.domElement;
    target?.removeEventListener('keydown', this.onKeyDown as (event: any) => void);
    target?.removeEventListener('keyup', this.onKeyUp as (event: any) => void);
    target?.removeEventListener('pointermove', this.onPointerMove as (event: any) => void);
    target?.removeEventListener('pointerup', this.onPointerUp as (event: any) => void);
    target?.removeEventListener('pointercancel', this.onPointerUp as (event: any) => void);
    element?.removeEventListener('pointerdown', this.onPointerDown as EventListener);
    this.pointerDown = false;
    this.activePointerId = null;
    this.pointerDelta.x = 0;
    this.pointerDelta.y = 0;
    this.keys.clear();
  }

  /** Free all listeners and input state; safe to call repeatedly. */
  dispose(): void {
    this.disconnect();
    this.keys.clear();
  }

  private readonly onKeyDown = (event: KeyboardEvent): void => {
    if (!this.enabled) return;
    const key = flyKeyName(event);
    if (!key) return;
    this.keys.add(key);
    event.preventDefault?.();
  };

  private readonly onKeyUp = (event: KeyboardEvent): void => {
    const key = flyKeyName(event);
    if (!key) return;
    this.keys.delete(key);
  };

  private readonly onPointerDown = (event: PointerEvent): void => {
    if (!this.enabled) return;
    if (event.button !== undefined && event.button !== 0) return;
    this.pointerDown = true;
    this.activePointerId = event.pointerId ?? 0;
    this.lastPointer.x = event.clientX;
    this.lastPointer.y = event.clientY;
    this.domElement?.setPointerCapture?.(this.activePointerId);
    event.preventDefault?.();
  };

  private readonly onPointerMove = (event: PointerEvent): void => {
    if (!this.enabled || !this.pointerDown || !this.dragToLook) return;
    if (
      this.activePointerId !== null &&
      event.pointerId !== undefined &&
      event.pointerId !== this.activePointerId
    ) {
      return;
    }
    const dx = event.clientX - this.lastPointer.x;
    const dy = event.clientY - this.lastPointer.y;
    this.lastPointer.x = event.clientX;
    this.lastPointer.y = event.clientY;
    this.pointerDelta.x += dx;
    this.pointerDelta.y += dy;
  };

  private readonly onPointerUp = (event: PointerEvent): void => {
    if (
      this.activePointerId !== null &&
      event.pointerId !== undefined &&
      event.pointerId !== this.activePointerId
    ) {
      return;
    }
    this.pointerDown = false;
    if (this.activePointerId !== null) {
      this.domElement?.releasePointerCapture?.(this.activePointerId);
    }
    this.activePointerId = null;
  };

  private localRotate(axis: Vector3, angle: number): void {
    if (angle === 0) return;
    const q = new Quaternion().setFromAxisAngle(axis, angle);
    this.camera.quaternion.multiply(q);
  }

  /** True while any movement or rotation key is held (for HUDs). */
  isMoving(): boolean {
    return this.keys.size > 0 || this.pointerDelta.x !== 0 || this.pointerDelta.y !== 0;
  }

  /** Apply pointer rotation plus keyboard movement/rotation for `delta` seconds. */
  update(delta = 0): void {
    if (!this.enabled) return;
    const dt = Number.isFinite(delta) && delta > 0 ? delta : 0;

    // Drag deltas are pixel-based and applied once per frame.
    if (this.pointerDelta.x !== 0 || this.pointerDelta.y !== 0) {
      const dx = this.pointerDelta.x;
      const dy = this.pointerDelta.y;
      this.pointerDelta.x = 0;
      this.pointerDelta.y = 0;
      if (this.dragToLook) {
        this.localRotate(new Vector3(0, 1, 0), -dx * this.rollSpeed);
        this.localRotate(new Vector3(1, 0, 0), -dy * this.rollSpeed);
      }
    }

    // Keyboard rotation (radians per second).
    if (dt > 0) {
      const lookup = this.rotationSpeed * dt;
      const yaw =
        (this.keys.has('ArrowLeft') ? 1 : 0) - (this.keys.has('ArrowRight') ? 1 : 0);
      const pitch =
        (this.keys.has('ArrowUp') ? 1 : 0) - (this.keys.has('ArrowDown') ? 1 : 0);
      const roll =
        (this.keys.has('KeyQ') ? 1 : 0) - (this.keys.has('KeyE') ? 1 : 0);
      if (yaw !== 0) this.localRotate(new Vector3(0, 1, 0), yaw * lookup);
      if (pitch !== 0) this.localRotate(new Vector3(1, 0, 0), pitch * lookup);
      if (roll !== 0) this.localRotate(new Vector3(0, 0, 1), roll * lookup);
    }

    // Translation along the camera's local axes.
    const forward =
      (this.keys.has('KeyW') ? 1 : 0) -
      (this.keys.has('KeyS') ? 1 : 0) +
      (this.autoForward ? 1 : 0);
    const right =
      (this.keys.has('KeyD') ? 1 : 0) - (this.keys.has('KeyA') ? 1 : 0);
    const up =
      (this.keys.has('KeyR') ? 1 : 0) - (this.keys.has('KeyF') ? 1 : 0);
    if (dt > 0 && (forward !== 0 || right !== 0 || up !== 0)) {
      const quaternion = this.camera.getWorldQuaternion(new Quaternion());
      const localForward = new Vector3(0, 0, -1).applyQuaternion(quaternion);
      const localRight = new Vector3(1, 0, 0).applyQuaternion(quaternion);
      const localUp = new Vector3(0, 1, 0).applyQuaternion(quaternion);
      const scale = this.movementSpeed * dt;
      this.camera.position
        .addScaledVector(localForward, forward * scale)
        .addScaledVector(localRight, right * scale)
        .addScaledVector(localUp, up * scale);
      this.camera.matrixWorldNeedsUpdate = true;
    }
  }
}
