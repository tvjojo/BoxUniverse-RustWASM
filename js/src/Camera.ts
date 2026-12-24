/**
 * Camera: View and projection management
 */

import { Vec3 } from './math/Vec3.js';
import { Mat4 } from './math/Mat4.js';

/**
 * Camera class for view and projection management
 */
export class Camera {
  private name: string;
  private position: Vec3 = new Vec3(0, 0, 5);
  private target: Vec3 = new Vec3(0, 0, 0);
  private up: Vec3 = new Vec3(0, 1, 0);

  // Perspective parameters
  private fov: number = 45;
  private near: number = 0.1;
  private far: number = 1000;

  // Orthographic parameters
  private isOrthographic: boolean = false;
  private orthoLeft: number = -1;
  private orthoRight: number = 1;
  private orthoTop: number = 1;
  private orthoBottom: number = -1;

  // Matrices
  private viewMatrix: Mat4 = new Mat4();
  private projectionMatrix: Mat4 = new Mat4();
  private viewProjectionMatrix: Mat4 = new Mat4();
  private matricesDirty: boolean = true;

  /**
   * Create a new Camera
   *
   * @param name - Camera name
   */
  constructor(name: string) {
    this.name = name;
    this.updateMatrices();
  }

  /**
   * Get the camera name
   */
  getName(): string {
    return this.name;
  }

  /**
   * Set camera position
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setPosition(x: number, y: number, z: number): this {
    this.position.set(x, y, z);
    this.matricesDirty = true;
    return this;
  }

  /**
   * Get camera position
   */
  getPosition(): Vec3 {
    return this.position;
  }

  /**
   * Set camera target
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setTarget(x: number, y: number, z: number): this {
    this.target.set(x, y, z);
    this.matricesDirty = true;
    return this;
  }

  /**
   * Get camera target
   */
  getTarget(): Vec3 {
    return this.target;
  }

  /**
   * Set camera up vector
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setUp(x: number, y: number, z: number): this {
    this.up.set(x, y, z);
    this.matricesDirty = true;
    return this;
  }

  /**
   * Get camera up vector
   */
  getUp(): Vec3 {
    return this.up;
  }

  /**
   * Set perspective projection
   *
   * @param fov - Field of view in degrees
   * @param near - Near clipping plane
   * @param far - Far clipping plane
   */
  setPerspective(fov: number, near: number, far: number): this {
    this.fov = fov;
    this.near = near;
    this.far = far;
    this.isOrthographic = false;
    this.matricesDirty = true;
    return this;
  }

  /**
   * Set orthographic projection
   *
   * @param left - Left plane
   * @param right - Right plane
   * @param top - Top plane
   * @param bottom - Bottom plane
   * @param near - Near clipping plane
   * @param far - Far clipping plane
   */
  setOrthographic(left: number, right: number, top: number, bottom: number, near: number = -1, far: number = 1): this {
    this.orthoLeft = left;
    this.orthoRight = right;
    this.orthoTop = top;
    this.orthoBottom = bottom;
    this.near = near;
    this.far = far;
    this.isOrthographic = true;
    this.matricesDirty = true;
    return this;
  }

  /**
   * Update projection matrix for aspect ratio
   *
   * @param aspect - Aspect ratio (width / height)
   */
  updateProjection(aspect: number): void {
    if (this.isOrthographic) {
      this.projectionMatrix = Mat4.orthographic(
        this.orthoLeft,
        this.orthoRight,
        this.orthoBottom,
        this.orthoTop,
        this.near,
        this.far
      );
    } else {
      this.projectionMatrix = Mat4.perspective(
        this.fov,
        aspect,
        this.near,
        this.far
      );
    }
    this.matricesDirty = true;
  }

  /**
   * Update view and projection matrices
   */
  private updateMatrices(): void {
    if (!this.matricesDirty) return;

    // Update view matrix
    this.viewMatrix = Mat4.lookAt(this.position, this.target, this.up);

    // Update view-projection matrix
    this.viewProjectionMatrix = this.projectionMatrix.multiply(this.viewMatrix);

    this.matricesDirty = false;
  }

  /**
   * Get the view matrix
   */
  getViewMatrix(): Mat4 {
    this.updateMatrices();
    return this.viewMatrix;
  }

  /**
   * Get the projection matrix
   */
  getProjectionMatrix(): Mat4 {
    this.updateMatrices();
    return this.projectionMatrix;
  }

  /**
   * Get the view-projection matrix
   */
  getViewProjectionMatrix(): Mat4 {
    this.updateMatrices();
    return this.viewProjectionMatrix;
  }

  /**
   * Get the camera forward direction
   */
  getForward(): Vec3 {
    return this.target.subtract(this.position).normalize();
  }

  /**
   * Get the camera right direction
   */
  getRight(): Vec3 {
    return this.getForward().cross(this.up).normalize();
  }

  /**
   * Get the camera up direction
   */
  getCameraUp(): Vec3 {
    return this.getRight().cross(this.getForward()).normalize();
  }

  /**
   * Look at target position
   *
   * @param target - Target position
   */
  lookAt(targetOrX: Vec3 | number, y?: number, z?: number): void {
    if (typeof targetOrX === 'number') {
      this.target.set(targetOrX, y ?? 0, z ?? 0);
    } else {
      this.target.set(targetOrX.x, targetOrX.y, targetOrX.z);
    }
    this.matricesDirty = true;
  }

  /**
   * Destroy the camera
   */
  destroy(): void {
    // Nothing to clean up
  }
}
