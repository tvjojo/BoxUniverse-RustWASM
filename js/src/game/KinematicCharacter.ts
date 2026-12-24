/**
 * Top-down kinematic character controller (XZ plane).
 *
 * Accelerates towards the requested move direction, damps to a stop, and
 * resolves circle/AABB colliders plus rectangular world bounds with sliding.
 * It is intentionally independent from the renderer: feed `position` into a
 * compat `Mesh` and a `FollowCamera` each frame.
 */

import { Vector3 } from '../compat/math.js';

export interface CharacterBounds {
  minX: number;
  maxX: number;
  minZ: number;
  maxZ: number;
}

export interface CircleCollider {
  kind: 'circle';
  x: number;
  z: number;
  radius: number;
}

export interface BoxCollider {
  kind: 'box';
  minX: number;
  minZ: number;
  maxX: number;
  maxZ: number;
}

export type CharacterCollider = CircleCollider | BoxCollider;

export interface KinematicCharacterOptions {
  x?: number;
  y?: number;
  z?: number;
  /** Collision radius (default 0.5). */
  radius?: number;
  /** Maximum horizontal speed in units/second (default 6). */
  maxSpeed?: number;
  /** Acceleration towards the requested velocity (default 40). */
  acceleration?: number;
  /** Exponential damping rate when there is no input (default 12). */
  damping?: number;
  bounds?: CharacterBounds | null;
  obstacles?: readonly CharacterCollider[];
}

function finiteOr(value: number | undefined, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
}

function positiveOr(value: number | undefined, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : fallback;
}

export class KinematicCharacter {
  readonly position: Vector3;
  readonly velocity = new Vector3();

  radius: number;
  maxSpeed: number;
  acceleration: number;
  damping: number;
  bounds: CharacterBounds | null;

  private obstaclesValue: CharacterCollider[];
  private inputX = 0;
  private inputZ = 0;
  private disposedValue = false;

  constructor(options: KinematicCharacterOptions = {}) {
    this.position = new Vector3(
      finiteOr(options.x, 0),
      finiteOr(options.y, 0),
      finiteOr(options.z, 0),
    );
    this.radius = positiveOr(options.radius, 0.5);
    this.maxSpeed = positiveOr(options.maxSpeed, 6);
    this.acceleration = positiveOr(options.acceleration, 40);
    this.damping = positiveOr(options.damping, 12);
    this.bounds = options.bounds ? { ...options.bounds } : null;
    this.obstaclesValue = [];
    if (options.obstacles) this.setObstacles(options.obstacles);
  }

  get isDisposed(): boolean {
    return this.disposedValue;
  }

  get obstacles(): readonly CharacterCollider[] {
    return this.obstaclesValue;
  }

  /** Horizontal speed (XZ magnitude). */
  get speed(): number {
    return Math.hypot(this.velocity.x, this.velocity.z);
  }

  /** Facing angle in radians (0 = +Z, positive towards +X). */
  get heading(): number {
    if (this.speed < 1e-5) return 0;
    return Math.atan2(this.velocity.x, this.velocity.z);
  }

  /** World-space desired direction; magnitude is clamped to 1. */
  setMoveInput(x: number, z: number): this {
    if (this.disposedValue) return this;
    if (!Number.isFinite(x) || !Number.isFinite(z)) {
      this.inputX = 0;
      this.inputZ = 0;
      return this;
    }
    const length = Math.hypot(x, z);
    if (length > 1) {
      this.inputX = x / length;
      this.inputZ = z / length;
    } else {
      this.inputX = x;
      this.inputZ = z;
    }
    return this;
  }

  setObstacles(obstacles: readonly CharacterCollider[]): this {
    if (this.disposedValue) return this;
    this.obstaclesValue = [];
    for (const obstacle of obstacles) {
      if (obstacle.kind === 'circle') {
        if (
          Number.isFinite(obstacle.x) &&
          Number.isFinite(obstacle.z) &&
          Number.isFinite(obstacle.radius) &&
          obstacle.radius > 0
        ) {
          this.obstaclesValue.push({ ...obstacle });
        }
      } else if (
        Number.isFinite(obstacle.minX) &&
        Number.isFinite(obstacle.maxX) &&
        Number.isFinite(obstacle.minZ) &&
        Number.isFinite(obstacle.maxZ)
      ) {
        this.obstaclesValue.push({ ...obstacle });
      }
    }
    return this;
  }

  addObstacle(obstacle: CharacterCollider): this {
    if (this.disposedValue) return this;
    this.setObstacles([...this.obstaclesValue, obstacle]);
    return this;
  }

  clearObstacles(): this {
    if (!this.disposedValue) this.obstaclesValue = [];
    return this;
  }

  setBounds(bounds: CharacterBounds | null): this {
    if (this.disposedValue) return this;
    this.bounds = bounds ? { ...bounds } : null;
    return this;
  }

  /** Move instantly and stop residual velocity. */
  teleport(x: number, y: number, z: number): this {
    if (this.disposedValue) return this;
    if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) return this;
    this.position.set(x, y, z);
    this.velocity.set(0, 0, 0);
    this.resolveCollisions();
    return this;
  }

  /** Advance one simulation step. */
  update(dt: number): void {
    if (this.disposedValue || !Number.isFinite(dt) || dt <= 0) return;
    const step = Math.min(dt, 0.25);

    const targetX = this.inputX * this.maxSpeed;
    const targetZ = this.inputZ * this.maxSpeed;
    if (this.inputX !== 0 || this.inputZ !== 0) {
      const deltaX = targetX - this.velocity.x;
      const deltaZ = targetZ - this.velocity.z;
      const deltaLength = Math.hypot(deltaX, deltaZ);
      const maxDelta = this.acceleration * step;
      if (deltaLength <= maxDelta || deltaLength < 1e-8) {
        this.velocity.x = targetX;
        this.velocity.z = targetZ;
      } else {
        const scale = maxDelta / deltaLength;
        this.velocity.x += deltaX * scale;
        this.velocity.z += deltaZ * scale;
      }
    } else {
      const decay = Math.exp(-this.damping * step);
      this.velocity.x *= decay;
      this.velocity.z *= decay;
      if (Math.abs(this.velocity.x) < 1e-4) this.velocity.x = 0;
      if (Math.abs(this.velocity.z) < 1e-4) this.velocity.z = 0;
    }

    this.position.x += this.velocity.x * step;
    this.position.z += this.velocity.z * step;
    this.resolveCollisions();
  }

  /** Release colliders and stop motion; later calls are no-ops. */
  dispose(): void {
    if (this.disposedValue) return;
    this.disposedValue = true;
    this.obstaclesValue = [];
    this.bounds = null;
    this.velocity.set(0, 0, 0);
    this.inputX = 0;
    this.inputZ = 0;
  }

  private resolveCollisions(): void {
    // Two passes settle corners where two colliders meet.
    for (let pass = 0; pass < 2; pass += 1) {
      for (const obstacle of this.obstaclesValue) {
        if (obstacle.kind === 'circle') this.resolveCircle(obstacle);
        else this.resolveBox(obstacle);
      }
      this.clampBounds();
    }
  }

  private removeInwardVelocity(nx: number, nz: number): void {
    const vn = this.velocity.x * nx + this.velocity.z * nz;
    if (vn < 0) {
      this.velocity.x -= vn * nx;
      this.velocity.z -= vn * nz;
    }
  }

  private resolveCircle(obstacle: CircleCollider): void {
    const dx = this.position.x - obstacle.x;
    const dz = this.position.z - obstacle.z;
    const minDistance = this.radius + obstacle.radius;
    const distanceSq = dx * dx + dz * dz;
    if (distanceSq >= minDistance * minDistance) return;
    const distance = Math.sqrt(distanceSq);
    let nx = 1;
    let nz = 0;
    if (distance >= 1e-6) {
      nx = dx / distance;
      nz = dz / distance;
    }
    const penetration = minDistance - distance;
    this.position.x += nx * penetration;
    this.position.z += nz * penetration;
    this.removeInwardVelocity(nx, nz);
  }

  private resolveBox(obstacle: BoxCollider): void {
    const minX = Math.min(obstacle.minX, obstacle.maxX);
    const maxX = Math.max(obstacle.minX, obstacle.maxX);
    const minZ = Math.min(obstacle.minZ, obstacle.maxZ);
    const maxZ = Math.max(obstacle.minZ, obstacle.maxZ);
    const closestX = Math.max(minX, Math.min(maxX, this.position.x));
    const closestZ = Math.max(minZ, Math.min(maxZ, this.position.z));
    const dx = this.position.x - closestX;
    const dz = this.position.z - closestZ;
    const distanceSq = dx * dx + dz * dz;
    if (distanceSq >= this.radius * this.radius) return;

    let nx = 0;
    let nz = 0;
    let penetration = 0;
    if (distanceSq > 1e-12) {
      const distance = Math.sqrt(distanceSq);
      nx = dx / distance;
      nz = dz / distance;
      penetration = this.radius - distance;
    } else {
      // Centre is inside the box: leave through the nearest face.
      const left = this.position.x - minX;
      const right = maxX - this.position.x;
      const top = this.position.z - minZ;
      const bottom = maxZ - this.position.z;
      const nearest = Math.min(left, right, top, bottom);
      if (nearest === left) {
        nx = -1;
        penetration = left + this.radius;
      } else if (nearest === right) {
        nx = 1;
        penetration = right + this.radius;
      } else if (nearest === top) {
        nz = -1;
        penetration = top + this.radius;
      } else {
        nz = 1;
        penetration = bottom + this.radius;
      }
    }
    this.position.x += nx * penetration;
    this.position.z += nz * penetration;
    this.removeInwardVelocity(nx, nz);
  }

  private clampBounds(): void {
    const bounds = this.bounds;
    if (!bounds) return;
    const minX = Math.min(bounds.minX, bounds.maxX) + this.radius;
    const maxX = Math.max(bounds.minX, bounds.maxX) - this.radius;
    const minZ = Math.min(bounds.minZ, bounds.maxZ) + this.radius;
    const maxZ = Math.max(bounds.minZ, bounds.maxZ) - this.radius;

    if (minX <= maxX) {
      if (this.position.x < minX) {
        this.position.x = minX;
        if (this.velocity.x < 0) this.velocity.x = 0;
      } else if (this.position.x > maxX) {
        this.position.x = maxX;
        if (this.velocity.x > 0) this.velocity.x = 0;
      }
    } else {
      this.position.x = (minX + maxX) / 2;
      this.velocity.x = 0;
    }

    if (minZ <= maxZ) {
      if (this.position.z < minZ) {
        this.position.z = minZ;
        if (this.velocity.z < 0) this.velocity.z = 0;
      } else if (this.position.z > maxZ) {
        this.position.z = maxZ;
        if (this.velocity.z > 0) this.velocity.z = 0;
      }
    } else {
      this.position.z = (minZ + maxZ) / 2;
      this.velocity.z = 0;
    }
  }
}
