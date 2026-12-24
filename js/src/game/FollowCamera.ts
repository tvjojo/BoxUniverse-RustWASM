/**
 * Smooth follow camera for compat cameras.
 *
 * Drives `camera.position` and `camera.lookAt(...)` with frame-rate
 * independent exponential smoothing. `update()` returns `true` only when the
 * camera moved, so callers can skip a render when nothing changed.
 */

import type { Camera } from '../compat/cameras.js';
import { Vector3 } from '../compat/math.js';

export interface Vector3Like {
  x: number;
  y: number;
  z: number;
}

export interface FollowCameraOptions {
  /** Camera offset from the target in world space (default `(0, 8, 10)`). */
  offset?: Vector3Like | readonly [number, number, number];
  /** Focus point offset above the target (default `(0, 1, 0)`). */
  lookAtOffset?: Vector3Like | readonly [number, number, number];
  /** Exponential smoothing rate (default 8); `0` snaps immediately. */
  damping?: number;
}

function readVec3(
  value: Vector3Like | readonly [number, number, number] | undefined,
  x: number,
  y: number,
  z: number,
): Vector3 {
  if (!value) return new Vector3(x, y, z);
  if (Array.isArray(value)) {
    return new Vector3(finite(value[0], x), finite(value[1], y), finite(value[2], z));
  }
  const vec = value as Vector3Like;
  return new Vector3(finite(vec.x, x), finite(vec.y, y), finite(vec.z, z));
}

function finite(value: number | undefined, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
}

export class FollowCamera {
  readonly camera: Camera;
  readonly offset: Vector3;
  readonly lookAtOffset: Vector3;
  /** Smoothed follow target in world space. */
  readonly target = new Vector3();

  private dampingValue: number;
  private initialized = false;
  private disposedValue = false;
  private readonly desired = new Vector3();
  private readonly lookTarget = new Vector3();

  constructor(camera: Camera, options: FollowCameraOptions = {}) {
    this.camera = camera;
    this.offset = readVec3(options.offset, 0, 8, 10);
    this.lookAtOffset = readVec3(options.lookAtOffset, 0, 1, 0);
    const damping = options.damping ?? 8;
    this.dampingValue = Number.isFinite(damping) && damping >= 0 ? damping : 8;
  }

  get isDisposed(): boolean {
    return this.disposedValue;
  }

  get damping(): number {
    return this.dampingValue;
  }

  set damping(value: number) {
    if (Number.isFinite(value) && value >= 0) this.dampingValue = value;
  }

  setOffset(x: number, y: number, z: number): this {
    if (this.disposedValue) return this;
    if (Number.isFinite(x) && Number.isFinite(y) && Number.isFinite(z)) {
      this.offset.set(x, y, z);
    }
    return this;
  }

  /** Place the camera and smoothed target immediately (use on spawn/restart). */
  snap(target: Vector3Like): this {
    if (this.disposedValue) return this;
    if (!Number.isFinite(target.x) || !Number.isFinite(target.y) || !Number.isFinite(target.z)) {
      return this;
    }
    this.target.copy(target as Vector3);
    this.initialized = true;
    this.camera.position.copy(this.target).add(this.offset);
    this.lookTarget.copy(this.target).add(this.lookAtOffset);
    this.camera.lookAt(this.lookTarget);
    return this;
  }

  /**
   * Follow `target`. Returns `true` when the camera pose changed.
   */
  update(dt: number, target: Vector3Like): boolean {
    if (this.disposedValue) return false;
    if (!Number.isFinite(target.x) || !Number.isFinite(target.y) || !Number.isFinite(target.z)) {
      return false;
    }
    if (!this.initialized) {
      this.snap(target);
      return true;
    }

    const step = Number.isFinite(dt) && dt > 0 ? Math.min(dt, 0.25) : 0;
    const factor =
      this.dampingValue <= 0 || step === 0
        ? this.dampingValue <= 0
          ? 1
          : 0
        : 1 - Math.exp(-this.dampingValue * step);

    const prevX = this.camera.position.x;
    const prevY = this.camera.position.y;
    const prevZ = this.camera.position.z;
    const prevTargetX = this.target.x;
    const prevTargetY = this.target.y;
    const prevTargetZ = this.target.z;

    if (factor >= 1) {
      this.target.set(target.x, target.y, target.z);
    } else if (factor > 0) {
      this.target.x += (target.x - this.target.x) * factor;
      this.target.y += (target.y - this.target.y) * factor;
      this.target.z += (target.z - this.target.z) * factor;
    }

    this.desired.copy(this.target).add(this.offset);
    if (factor >= 1) {
      this.camera.position.copy(this.desired);
    } else {
      this.camera.position.lerp(this.desired, factor);
    }
    this.lookTarget.copy(this.target).add(this.lookAtOffset);
    this.camera.lookAt(this.lookTarget);

    return (
      Math.abs(this.camera.position.x - prevX) > 1e-5 ||
      Math.abs(this.camera.position.y - prevY) > 1e-5 ||
      Math.abs(this.camera.position.z - prevZ) > 1e-5 ||
      Math.abs(this.target.x - prevTargetX) > 1e-5 ||
      Math.abs(this.target.y - prevTargetY) > 1e-5 ||
      Math.abs(this.target.z - prevTargetZ) > 1e-5
    );
  }

  /** Stop following; later `snap`/`update` calls are no-ops. */
  dispose(): void {
    if (this.disposedValue) return;
    this.disposedValue = true;
  }
}
