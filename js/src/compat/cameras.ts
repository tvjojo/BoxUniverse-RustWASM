/**
 * Cameras for the compatibility layer (P1-E2).
 *
 * `fov` is in **degrees** (three.js convention) because that is what every
 * three.js example writes; the engine converts to its internal radians at the
 * boundary. Orientation is expressed as a quaternion so `OrbitControls` can
 * drive it, and the bridge turns position + forward direction into the
 * engine's `set_camera(position, target)` pair.
 */

import { Object3D } from './Object3D.js';
import { Matrix4, Quaternion, Vector3 } from './math.js';

const FORWARD = new Vector3(0, 0, -1);

/** Shared projection-matrix plumbing. */
export abstract class Camera extends Object3D {
  readonly projectionMatrix = new Matrix4();
  readonly projectionMatrixInverse = new Matrix4();

  /** Rebuild `projectionMatrix` from the current lens parameters. */
  abstract updateProjectionMatrix(): void;

  /** World-space look direction (three.js `getWorldDirection`). */
  getWorldDirection(target = new Vector3()): Vector3 {
    const worldQuaternion = this.getWorldQuaternion(new Quaternion());
    return target.copy(FORWARD).applyQuaternion(worldQuaternion).normalize();
  }

  // `lookAt` is inherited from Object3D (it divides out parent rotations).
}

/** Perspective camera; `fov` is the vertical field of view in degrees. */
export class PerspectiveCamera extends Camera {
  fov: number;
  aspect: number;
  near: number;
  far: number;

  constructor(fov = 50, aspect = 1, near = 0.1, far = 2000) {
    super();
    this.type = 'PerspectiveCamera';
    this.name = 'PerspectiveCamera';
    this.fov = fov;
    this.aspect = aspect;
    this.near = near;
    this.far = far;
    this.updateProjectionMatrix();
  }

  updateProjectionMatrix(): void {
    this.projectionMatrix.makePerspective(this.fov, this.aspect, this.near, this.far);
    this.projectionMatrixInverse.copy(this.projectionMatrix).invert();
  }
}

/** Orthographic camera defined by its clipping planes. */
export class OrthographicCamera extends Camera {
  left: number;
  right: number;
  top: number;
  bottom: number;
  near: number;
  far: number;

  constructor(left = -1, right = 1, top = 1, bottom = -1, near = 0.1, far = 2000) {
    super();
    this.type = 'OrthographicCamera';
    this.name = 'OrthographicCamera';
    this.left = left;
    this.right = right;
    this.top = top;
    this.bottom = bottom;
    this.near = near;
    this.far = far;
    this.updateProjectionMatrix();
  }

  updateProjectionMatrix(): void {
    this.projectionMatrix.makeOrthographic(
      this.left,
      this.right,
      this.top,
      this.bottom,
      this.near,
      this.far,
    );
    this.projectionMatrixInverse.copy(this.projectionMatrix).invert();
  }
}
