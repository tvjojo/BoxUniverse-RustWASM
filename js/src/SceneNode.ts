/**
 * SceneNode: Scene graph node with parent-child relationships
 */

import { Vec3 } from './math/Vec3.js';
import { Mat4 } from './math/Mat4.js';

/**
 * SceneNode class for hierarchical scene management
 */
export class SceneNode {
  private name: string;
  private parent: SceneNode | null = null;
  private children: Map<string, SceneNode> = new Map();
  private position: Vec3 = new Vec3(0, 0, 0);
  private rotation: Vec3 = new Vec3(0, 0, 0);
  private scale: Vec3 = new Vec3(1, 1, 1);
  private localMatrix: Mat4 = new Mat4();
  private worldMatrix: Mat4 = new Mat4();
  private matrixDirty: boolean = true;
  private worldMatrixDirty: boolean = true;

  /**
   * Create a new SceneNode
   *
   * @param name - Node name
   */
  constructor(name: string) {
    this.name = name;
  }

  /**
   * Get node name
   */
  getName(): string {
    return this.name;
  }

  /**
   * Set name
   *
   * @param name - New name
   */
  setName(name: string): void {
    this.name = name;
  }

  /**
   * Get parent node
   */
  getParent(): SceneNode | null {
    return this.parent;
  }

  /**
   * Set parent node
   *
   * @param parent - Parent node
   */
  setParent(parent: SceneNode | null): void {
    this.parent = parent;
    this.worldMatrixDirty = true;
  }

  /**
   * Add child node
   *
   * @param child - Child node to add
   */
  addChild(child: SceneNode): void {
    if (child.parent) {
      child.parent.removeChild(child.name);
    }
    child.parent = this;
    child.worldMatrixDirty = true;
    this.children.set(child.name, child);
  }

  /**
   * Remove child node
   *
   * @param name - Child node name
   */
  removeChild(name: string): void {
    const child = this.children.get(name);
    if (child) {
      child.parent = null;
      child.worldMatrixDirty = true;
      this.children.delete(name);
    }
  }

  /**
   * Get child node
   *
   * @param name - Child node name
   * @returns Child node or null
   */
  getChild(name: string): SceneNode | null {
    return this.children.get(name) || null;
  }

  /**
   * Get all children
   *
   * @returns Array of child nodes
   */
  getChildren(): SceneNode[] {
    return Array.from(this.children.values());
  }

  /**
   * Get number of children
   *
   * @returns Number of children
   */
  getChildCount(): number {
    return this.children.size;
  }

  /**
   * Check if node has children
   *
   * @returns True if node has children
   */
  hasChildren(): boolean {
    return this.children.size > 0;
  }

  /**
   * Set position
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setPosition(x: number, y: number, z: number): void {
    this.position.set(x, y, z);
    this.matrixDirty = true;
    this.worldMatrixDirty = true;
  }

  /**
   * Get position
   */
  getPosition(): Vec3 {
    return this.position;
  }

  /**
   * Set rotation (in degrees)
   *
   * @param x - X rotation
   * @param y - Y rotation
   * @param z - Z rotation
   */
  setRotation(x: number, y: number, z: number): void {
    this.rotation.set(x, y, z);
    this.matrixDirty = true;
    this.worldMatrixDirty = true;
  }

  /**
   * Get rotation
   */
  getRotation(): Vec3 {
    return this.rotation;
  }

  /**
   * Set scale
   *
   * @param x - X scale
   * @param y - Y scale
   * @param z - Z scale
   */
  setScale(x: number, y: number, z: number): void {
    this.scale.set(x, y, z);
    this.matrixDirty = true;
    this.worldMatrixDirty = true;
  }

  /**
   * Get scale
   */
  getScale(): Vec3 {
    return this.scale;
  }

  /**
   * Get local matrix
   */
  getLocalMatrix(): Mat4 {
    if (this.matrixDirty) {
      this.updateLocalMatrix();
    }
    return this.localMatrix;
  }

  /**
   * Get world matrix
   */
  getWorldMatrix(): Mat4 {
    if (this.worldMatrixDirty) {
      this.updateWorldMatrix();
    }
    return this.worldMatrix;
  }

  /**
   * Update local matrix
   */
  private updateLocalMatrix(): void {
    const translation = Mat4.translation(this.position.x, this.position.y, this.position.z);
    const rotationX = Mat4.rotationX(this.rotation.x * Math.PI / 180);
    const rotationY = Mat4.rotationY(this.rotation.y * Math.PI / 180);
    const rotationZ = Mat4.rotationZ(this.rotation.z * Math.PI / 180);
    const scaleMatrix = Mat4.scaling(this.scale.x, this.scale.y, this.scale.z);

    this.localMatrix = translation
      .multiply(rotationZ)
      .multiply(rotationY)
      .multiply(rotationX)
      .multiply(scaleMatrix);

    this.matrixDirty = false;
  }

  /**
   * Update world matrix
   */
  private updateWorldMatrix(): void {
    const localMatrix = this.getLocalMatrix();
    
    if (this.parent) {
      const parentWorldMatrix = this.parent.getWorldMatrix();
      this.worldMatrix = parentWorldMatrix.multiply(localMatrix);
    } else {
      this.worldMatrix = localMatrix;
    }

    this.worldMatrixDirty = false;

    // Update children's world matrices
    for (const child of this.children.values()) {
      child.worldMatrixDirty = true;
      child.updateWorldMatrix();
    }
  }

  /**
   * Mark world matrix as dirty
   */
  markDirty(): void {
    this.worldMatrixDirty = true;
    for (const child of this.children.values()) {
      child.markDirty();
    }
  }

  /**
   * Find node by name (recursive)
   *
   * @param name - Node name to find
   * @returns Found node or null
   */
  find(name: string): SceneNode | null {
    if (this.name === name) {
      return this;
    }

    for (const child of this.children.values()) {
      const found = child.find(name);
      if (found) {
        return found;
      }
    }

    return null;
  }

  /**
   * Get world position
   *
   * @returns World position
   */
  getWorldPosition(): Vec3 {
    const worldMatrix = this.getWorldMatrix();
    return new Vec3(
      worldMatrix.get(0, 3),
      worldMatrix.get(1, 3),
      worldMatrix.get(2, 3)
    );
  }

  /**
   * Get forward vector (local space)
   *
   * @returns Forward vector
   */
  getForward(): Vec3 {
    const rotation = this.getRotation();
    const radX = rotation.x * Math.PI / 180;
    const radY = rotation.y * Math.PI / 180;

    return new Vec3(
      Math.sin(radY) * Math.cos(radX),
      Math.sin(radX),
      Math.cos(radY) * Math.cos(radX)
    ).normalize();
  }

  /**
   * Get right vector (local space)
   *
   * @returns Right vector
   */
  getRight(): Vec3 {
    const rotation = this.getRotation();
    const radY = rotation.y * Math.PI / 180;

    return new Vec3(
      Math.cos(radY),
      0,
      -Math.sin(radY)
    ).normalize();
  }

  /**
   * Get up vector (local space)
   *
   * @returns Up vector
   */
  getUp(): Vec3 {
    return new Vec3(0, 1, 0);
  }

  /**
   * Look at target position
   *
   * @param target - Target position
   */
  lookAt(target: Vec3): void {
    const forward = target.subtract(this.position).normalize();
    const up = new Vec3(0, 1, 0);
    
    // Calculate rotation from forward vector
    const yaw = Math.atan2(forward.x, forward.z);
    const pitch = Math.asin(forward.y);
    
    this.setRotation(
      pitch * 180 / Math.PI,
      yaw * 180 / Math.PI,
      0
    );
  }

  /**
   * Destroy node and all children
   */
  destroy(): void {
    for (const child of this.children.values()) {
      child.destroy();
    }
    this.children.clear();
    this.parent = null;
  }
}
