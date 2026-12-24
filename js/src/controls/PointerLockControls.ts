/**
 * PointerLockControls: First-person camera controls with pointer lock
 */

import { Camera } from '../Camera.js';
import { InputManager } from '../InputManager.js';
import { Vec3 } from '../math/Vec3.js';

/**
 * PointerLockControls class for first-person camera
 */
export class PointerLockControls {
  private camera: Camera;
  private input: InputManager;
  private pitch: number = 0;
  private yaw: number = 0;
  private pitchSpeed: number = 0.002;
  private yawSpeed: number = 0.002;
  private moveSpeed: number = 5;
  private enabled: boolean = true;
  private isLocked: boolean = false;

  /**
   * Create new PointerLockControls
   *
   * @param camera - Camera to control
   * @param input - Input manager
   */
  constructor(camera: Camera, input: InputManager) {
    this.camera = camera;
    this.input = input;
    this.setupEventListeners();
  }

  /**
   * Set up event listeners
   */
  private setupEventListeners(): void {
    this.input.addHandler('mousemove', this.onMouseMove.bind(this));
    this.input.addHandler('keydown', this.onKeyDown.bind(this));
  }

  /**
   * Handle mouse move
   *
   * @param event - Mouse event
   */
  private onMouseMove(event: MouseEvent): void {
    if (!this.enabled || !this.isLocked) return;

    const delta = this.input.getMouseDelta();

    // Update yaw and pitch
    this.yaw -= delta.deltaX * this.yawSpeed;
    this.pitch -= delta.deltaY * this.pitchSpeed;

    // Clamp pitch
    this.pitch = Math.max(-Math.PI / 2 + 0.1, Math.min(Math.PI / 2 - 0.1, this.pitch));

    this.updateCameraRotation();
  }

  /**
   * Handle key down
   *
   * @param event - Keyboard event
   */
  private onKeyDown(event: KeyboardEvent): void {
    if (!this.enabled || !this.isLocked) return;

    const forward = this.getForwardVector();
    const right = this.getRightVector();

    switch (event.code) {
      case 'KeyW':
      case 'ArrowUp':
        this.camera.setPosition(
          this.camera.getPosition().x + forward.x * this.moveSpeed * 0.016,
          this.camera.getPosition().y + forward.y * this.moveSpeed * 0.016,
          this.camera.getPosition().z + forward.z * this.moveSpeed * 0.016
        );
        break;
      case 'KeyS':
      case 'ArrowDown':
        this.camera.setPosition(
          this.camera.getPosition().x - forward.x * this.moveSpeed * 0.016,
          this.camera.getPosition().y - forward.y * this.moveSpeed * 0.016,
          this.camera.getPosition().z - forward.z * this.moveSpeed * 0.016
        );
        break;
      case 'KeyA':
      case 'ArrowLeft':
        this.camera.setPosition(
          this.camera.getPosition().x - right.x * this.moveSpeed * 0.016,
          this.camera.getPosition().y - right.y * this.moveSpeed * 0.016,
          this.camera.getPosition().z - right.z * this.moveSpeed * 0.016
        );
        break;
      case 'KeyD':
      case 'ArrowRight':
        this.camera.setPosition(
          this.camera.getPosition().x + right.x * this.moveSpeed * 0.016,
          this.camera.getPosition().y + right.y * this.moveSpeed * 0.016,
          this.camera.getPosition().z + right.z * this.moveSpeed * 0.016
        );
        break;
      case 'Space':
        this.camera.setPosition(
          this.camera.getPosition().x,
          this.camera.getPosition().y + this.moveSpeed * 0.016,
          this.camera.getPosition().z
        );
        break;
      case 'ShiftLeft':
        this.camera.setPosition(
          this.camera.getPosition().x,
          this.camera.getPosition().y - this.moveSpeed * 0.016,
          this.camera.getPosition().z
        );
        break;
    }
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
   * Request pointer lock
   */
  lock(): void {
    this.input.requestPointerLock();
    this.isLocked = true;
  }

  /**
   * Exit pointer lock
   */
  unlock(): void {
    this.input.exitPointerLock();
    this.isLocked = false;
  }

  /**
   * Check if pointer is locked
   *
   * @returns True if locked
   */
  isPointerLocked(): boolean {
    return this.isLocked;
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
   * Set sensitivity
   *
   * @param pitchSensitivity - Pitch sensitivity
   * @param yawSensitivity - Yaw sensitivity
   */
  setSensitivity(pitchSensitivity: number, yawSensitivity: number): void {
    this.pitchSpeed = pitchSensitivity;
    this.yawSpeed = yawSensitivity;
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
    // Handle continuous movement here if needed
  }

  /**
   * Destroy controls
   */
  destroy(): void {
    this.unlock();
  }
}
