/**
 * OrbitControls: Orbit camera controls
 */

import { Camera } from '../Camera.js';
import { InputManager } from '../InputManager.js';
import { Vec3 } from '../math/Vec3.js';

/**
 * OrbitControls class for orbiting camera around a target
 */
export class OrbitControls {
  private camera: Camera;
  private input: InputManager;
  private target: Vec3 = new Vec3(0, 0, 0);
  private distance: number = 5;
  private minDistance: number = 1;
  private maxDistance: number = 100;
  private theta: number = 0; // Horizontal angle
  private phi: number = Math.PI / 4; // Vertical angle
  private minPhi: number = 0.1;
  private maxPhi: number = Math.PI - 0.1;
  private rotateSpeed: number = 0.005;
  private zoomSpeed: number = 0.1;
  private panSpeed: number = 0.01;
  private damping: number = 0.1;
  private enabled: boolean = true;
  private isRotating: boolean = false;
  private isPanning: boolean = false;

  /**
   * Create new OrbitControls
   *
   * @param camera - Camera to control
   * @param input - Input manager
   */
  constructor(camera: Camera, input: InputManager) {
    this.camera = camera;
    this.input = input;
    this.setupEventListeners();
    this.updateCameraPosition();
  }

  /**
   * Set up event listeners
   */
  private setupEventListeners(): void {
    this.input.addHandler('mousedown', this.onMouseDown.bind(this));
    this.input.addHandler('mouseup', this.onMouseUp.bind(this));
    this.input.addHandler('mousemove', this.onMouseMove.bind(this));
    this.input.addHandler('wheel', this.onWheel.bind(this));
  }

  /**
   * Handle mouse down
   *
   * @param event - Mouse event
   */
  private onMouseDown(event: MouseEvent): void {
    if (!this.enabled) return;

    if (event.button === 0) {
      // Left button: rotate
      this.isRotating = true;
    } else if (event.button === 2) {
      // Right button: pan
      this.isPanning = true;
    }
  }

  /**
   * Handle mouse up
   *
   * @param event - Mouse event
   */
  private onMouseUp(event: MouseEvent): void {
    if (event.button === 0) {
      this.isRotating = false;
    } else if (event.button === 2) {
      this.isPanning = false;
    }
  }

  /**
   * Handle mouse move
   *
   * @param event - Mouse event
   */
  private onMouseMove(event: MouseEvent): void {
    if (!this.enabled) return;

    const delta = this.input.getMouseDelta();

    if (this.isRotating) {
      // Rotate
      this.theta -= delta.deltaX * this.rotateSpeed;
      this.phi -= delta.deltaY * this.rotateSpeed;

      // Clamp phi
      this.phi = Math.max(this.minPhi, Math.min(this.maxPhi, this.phi));

      this.updateCameraPosition();
    } else if (this.isPanning) {
      // Pan
      this.pan(delta.deltaX * this.panSpeed, delta.deltaY * this.panSpeed);
    }
  }

  /**
   * Handle wheel
   *
   * @param event - Wheel event
   */
  private onWheel(event: WheelEvent): void {
    if (!this.enabled) return;

    // Zoom
    this.distance += event.deltaY * this.zoomSpeed;
    this.distance = Math.max(this.minDistance, Math.min(this.maxDistance, this.distance));

    this.updateCameraPosition();
  }

  /**
   * Pan the camera
   *
   * @param dx - Horizontal pan
   * @param dy - Vertical pan
   */
  private pan(dx: number, dy: number): void {
    const forward = new Vec3(
      Math.sin(this.theta) * Math.sin(this.phi),
      Math.cos(this.phi),
      Math.cos(this.theta) * Math.sin(this.phi)
    ).normalize();

    const right = new Vec3(
      Math.cos(this.theta),
      0,
      -Math.sin(this.theta)
    ).normalize();

    const up = new Vec3(0, 1, 0);

    this.target.add(right.multiply(-dx * this.distance));
    this.target.add(up.multiply(dy * this.distance));

    this.updateCameraPosition();
  }

  /**
   * Update camera position based on spherical coordinates
   */
  private updateCameraPosition(): void {
    const x = this.distance * Math.sin(this.phi) * Math.sin(this.theta);
    const y = this.distance * Math.cos(this.phi);
    const z = this.distance * Math.sin(this.phi) * Math.cos(this.theta);

    this.camera.setPosition(
      this.target.x + x,
      this.target.y + y,
      this.target.z + z
    );

    this.camera.lookAt(this.target);
  }

  /**
   * Set target position
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setTarget(x: number, y: number, z: number): void {
    this.target.set(x, y, z);
    this.updateCameraPosition();
  }

  /**
   * Get target position
   *
   * @returns Target position
   */
  getTarget(): Vec3 {
    return this.target;
  }

  /**
   * Set distance from target
   *
   * @param distance - Distance
   */
  setDistance(distance: number): void {
    this.distance = Math.max(this.minDistance, Math.min(this.maxDistance, distance));
    this.updateCameraPosition();
  }

  /**
   * Get distance from target
   *
   * @returns Distance
   */
  getDistance(): number {
    return this.distance;
  }

  /**
   * Set rotation angles
   *
   * @param theta - Horizontal angle (radians)
   * @param phi - Vertical angle (radians)
   */
  setRotation(theta: number, phi: number): void {
    this.theta = theta;
    this.phi = Math.max(this.minPhi, Math.min(this.maxPhi, phi));
    this.updateCameraPosition();
  }

  /**
   * Get rotation angles
   *
   * @returns Rotation angles {theta, phi}
   */
  getRotation(): { theta: number; phi: number } {
    return { theta: this.theta, phi: this.phi };
  }

  /**
   * Set rotate speed
   *
   * @param speed - Rotate speed
   */
  setRotateSpeed(speed: number): void {
    this.rotateSpeed = speed;
  }

  /**
   * Set zoom speed
   *
   * @param speed - Zoom speed
   */
  setZoomSpeed(speed: number): void {
    this.zoomSpeed = speed;
  }

  /**
   * Set pan speed
   *
   * @param speed - Pan speed
   */
  setPanSpeed(speed: number): void {
    this.panSpeed = speed;
  }

  /**
   * Set min/max distance
   *
   * @param min - Minimum distance
   * @param max - Maximum distance
   */
  setDistanceLimits(min: number, max: number): void {
    this.minDistance = min;
    this.maxDistance = max;
    this.distance = Math.max(min, Math.min(max, this.distance));
    this.updateCameraPosition();
  }

  /**
   * Set min/max phi
   *
   * @param min - Minimum phi
   * @param max - Maximum phi
   */
  setPhiLimits(min: number, max: number): void {
    this.minPhi = min;
    this.maxPhi = max;
    this.phi = Math.max(min, Math.min(max, this.phi));
    this.updateCameraPosition();
  }

  /**
   * Enable/disable controls
   *
   * @param enabled - Whether controls are enabled
   */
  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
  }

  /**
   * Check if controls are enabled
   *
   * @returns True if enabled
   */
  isEnabled(): boolean {
    return this.enabled;
  }

  /**
   * Update controls (call each frame)
   */
  update(): void {
    // Damping could be applied here for smooth movement
  }

  /**
   * Destroy controls
   */
  destroy(): void {
    // Nothing to clean up
  }
}
