/**
 * FlyControls: Free-flight camera controls
 */

import { Camera } from '../Camera.js';
import { InputManager } from '../InputManager.js';
import { Vec3 } from '../math/Vec3.js';

/**
 * FlyControls class for free-flight camera
 */
export class FlyControls {
  private camera: Camera;
  private input: InputManager;
  private moveSpeed: number = 10;
  private lookSpeed: number = 0.002;
  private pitch: number = 0;
  private yaw: number = 0;
  private enabled: boolean = true;
  private isFlying: boolean = false;

  /**
   * Create new FlyControls
   *
   * @param camera - Camera to control
   * @param input - Input manager
   */
  constructor(camera: Camera, input: InputManager) {
    this.camera = camera;
    this.input = input;
    this.setupEventListeners();
    this.initializeAngles();
  }

  /**
   * Initialize angles from camera orientation
   */
  private initializeAngles(): void {
    const forward = this.getForwardVector();
    this.yaw = Math.atan2(forward.x, forward.z);
    this.pitch = Math.asin(forward.y);
  }

  /**
   * Set up event listeners
   */
  private setupEventListeners(): void {
    this.input.addHandler('mousemove', this.onMouseMove.bind(this));
    this.input.addHandler('mousedown', this.onMouseDown.bind(this));
    this.input.addHandler('mouseup', this.onMouseUp.bind(this));
  }

  /**
   * Handle mouse down
   *
   * @param event - Mouse event
   */
  private onMouseDown(event: MouseEvent): void {
    if (!this.enabled) return;

    if (event.button === 2) {
      // Right click to enable flying
      this.isFlying = true;
    }
  }

  /**
   * Handle mouse up
   *
   * @param event - Mouse event
   */
  private onMouseUp(event: MouseEvent): void {
    if (event.button === 2) {
      this.isFlying = false;
    }
  }

  /**
   * Handle mouse move
   *
   * @param event - Mouse event
   */
  private onMouseMove(event: MouseEvent): void {
    if (!this.enabled || !this.isFlying) return;

    const delta = this.input.getMouseDelta();

    // Update yaw and pitch
    this.yaw -= delta.deltaX * this.lookSpeed;
    this.pitch -= delta.deltaY * this.lookSpeed;

    // Clamp pitch
    this.pitch = Math.max(-Math.PI / 2 + 0.1, Math.min(Math.PI / 2 - 0.1, this.pitch));

    this.updateCameraRotation();
  }

  /**
   * Update camera rotation from yaw and pitch
   */
  private updateCameraRotation(): void {
    const forward = this.getForwardVector();
    const target = new Vec3(
      this.camera.getPosition().x + forward.x,
      this.camera.getPosition().y + forward.y,
      this.camera.getPosition().z + forward.z
    );
    this.camera.lookAt(target);
  }

  /**
   * Get forward vector based on yaw and pitch
   *
   * @returns Forward vector
   */
  private getForwardVector(): Vec3 {
    return new Vec3(
      Math.sin(this.yaw) * Math.cos(this.pitch),
      Math.sin(this.pitch),
      Math.cos(this.yaw) * Math.cos(this.pitch)
    ).normalize();
  }

  /**
   * Get right vector based on yaw
   *
   * @returns Right vector
   */
  private getRightVector(): Vec3 {
    return new Vec3(
      Math.cos(this.yaw),
      0,
      -Math.sin(this.yaw)
    ).normalize();
  }

  /**
   * Get up vector
   *
   * @returns Up vector
   */
  private getUpVector(): Vec3 {
    return new Vec3(0, 1, 0);
  }

  /**
   * Move camera forward
   *
   * @param speed - Movement speed multiplier
   */
  forward(speed: number = 1): void {
    if (!this.enabled) return;

    const forward = this.getForwardVector();
    this.camera.setPosition(
      this.camera.getPosition().x + forward.x * this.moveSpeed * speed * 0.016,
      this.camera.getPosition().y + forward.y * this.moveSpeed * speed * 0.016,
      this.camera.getPosition().z + forward.z * this.moveSpeed * speed * 0.016
    );
  }

  /**
   * Move camera backward
   *
   * @param speed - Movement speed multiplier
   */
  backward(speed: number = 1): void {
    this.forward(-speed);
  }

  /**
   * Move camera left
   *
   * @param speed - Movement speed multiplier
   */
  left(speed: number = 1): void {
    if (!this.enabled) return;

    const right = this.getRightVector();
    this.camera.setPosition(
      this.camera.getPosition().x - right.x * this.moveSpeed * speed * 0.016,
      this.camera.getPosition().y - right.y * this.moveSpeed * speed * 0.016,
      this.camera.getPosition().z - right.z * this.moveSpeed * speed * 0.016
    );
  }

  /**
   * Move camera right
   *
   * @param speed - Movement speed multiplier
   */
  right(speed: number = 1): void {
    this.left(-speed);
  }

  /**
   * Move camera up
   *
   * @param speed - Movement speed multiplier
   */
  up(speed: number = 1): void {
    if (!this.enabled) return;

    const up = this.getUpVector();
    this.camera.setPosition(
      this.camera.getPosition().x + up.x * this.moveSpeed * speed * 0.016,
      this.camera.getPosition().y + up.y * this.moveSpeed * speed * 0.016,
      this.camera.getPosition().z + up.z * this.moveSpeed * speed * 0.016
    );
  }

  /**
   * Move camera down
   *
   * @param speed - Movement speed multiplier
   */
  down(speed: number = 1): void {
    this.up(-speed);
  }

  /**
   * Set move speed
   *
   * @param speed - Move speed
   */
  setMoveSpeed(speed: number): void {
    this.moveSpeed = speed;
  }

  /**
   * Get move speed
   *
   * @returns Move speed
   */
  getMoveSpeed(): number {
    return this.moveSpeed;
  }

  /**
   * Set look speed
   *
   * @param speed - Look speed
   */
  setLookSpeed(speed: number): void {
    this.lookSpeed = speed;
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
    // Handle continuous movement based on key state
    if (this.input.isKeyPressed('KeyW') || this.input.isKeyPressed('ArrowUp')) {
      this.forward();
    }
    if (this.input.isKeyPressed('KeyS') || this.input.isKeyPressed('ArrowDown')) {
      this.backward();
    }
    if (this.input.isKeyPressed('KeyA') || this.input.isKeyPressed('ArrowLeft')) {
      this.left();
    }
    if (this.input.isKeyPressed('KeyD') || this.input.isKeyPressed('ArrowRight')) {
      this.right();
    }
    if (this.input.isKeyPressed('Space')) {
      this.up();
    }
    if (this.input.isKeyPressed('ShiftLeft')) {
      this.down();
    }
  }

  /**
   * Destroy controls
   */
  destroy(): void {
    // Nothing to clean up
  }
}
