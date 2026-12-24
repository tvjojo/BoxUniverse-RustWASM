/**
 * Mesh: 3D mesh object
 */

import { Vec3 } from './math/Vec3.js';
import { Mat4 } from './math/Mat4.js';
import { Renderer } from './Renderer.js';
import { Geometry } from './Geometry.js';
import { Material } from './Material.js';

/**
 * Mesh class for 3D objects
 */
export class Mesh {
  private name: string;
  private position: Vec3 = new Vec3(0, 0, 0);
  private rotation: Vec3 = new Vec3(0, 0, 0);
  private scale: Vec3 = new Vec3(1, 1, 1);
  private visible: boolean = true;
  private castShadow: boolean = true;
  private receiveShadow: boolean = true;
  private modelMatrix: Mat4 = new Mat4();
  private matrixDirty: boolean = true;
  private geometry: Geometry | null = null;
  private material: Material | null = null;

  /**
   * Create a new Mesh
   *
   * @param name - Mesh name
   */
  constructor(name: string) {
    this.name = name;
  }

  /**
   * Get the mesh name
   */
  getName(): string {
    return this.name;
  }

  /**
   * Set position
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setPosition(x: number, y: number, z: number): this {
    this.position.set(x, y, z);
    this.matrixDirty = true;
    return this;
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
  setRotation(x: number, y: number, z: number): this {
    this.rotation.set(x, y, z);
    this.matrixDirty = true;
    return this;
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
  setScale(x: number, y: number, z: number): this {
    this.scale.set(x, y, z);
    this.matrixDirty = true;
    return this;
  }

  /**
   * Get scale
   */
  getScale(): Vec3 {
    return this.scale;
  }

  /**
   * Set geometry
   *
   * @param geometry - The geometry data
   */
  setGeometry(geometry: Geometry): this {
    this.geometry = geometry;
    return this;
  }

  /**
   * Get geometry
   */
  getGeometry(): Geometry | null {
    return this.geometry;
  }

  /**
   * Set material
   *
   * @param material - The material
   */
  setMaterial(material: Material): this {
    this.material = material;
    return this;
  }

  /**
   * Get material
   */
  getMaterial(): Material | null {
    return this.material;
  }

  /**
   * Set visibility
   *
   * @param visible - Whether the mesh is visible
   */
  setVisible(visible: boolean): this {
    this.visible = visible;
    return this;
  }

  /**
   * Check if the mesh is visible
   */
  isVisible(): boolean {
    return this.visible;
  }

  /**
   * Set whether the mesh casts shadows
   */
  setCastShadow(castShadow: boolean): this {
    this.castShadow = castShadow;
    return this;
  }

  /**
   * Check if the mesh casts shadows
   */
  isCastShadow(): boolean {
    return this.castShadow;
  }

  /**
   * Set whether the mesh receives shadows
   */
  setReceiveShadow(receiveShadow: boolean): this {
    this.receiveShadow = receiveShadow;
    return this;
  }

  /**
   * Check if the mesh receives shadows
   */
  isReceiveShadow(): boolean {
    return this.receiveShadow;
  }

  /**
   * Get the model matrix
   */
  getModelMatrix(): Mat4 {
    if (this.matrixDirty) {
      this.updateModelMatrix();
    }
    return this.modelMatrix;
  }

  /**
   * Update the model matrix
   */
  private updateModelMatrix(): void {
    const translation = Mat4.translation(this.position.x, this.position.y, this.position.z);
    const rotationX = Mat4.rotationX(this.rotation.x * Math.PI / 180);
    const rotationY = Mat4.rotationY(this.rotation.y * Math.PI / 180);
    const rotationZ = Mat4.rotationZ(this.rotation.z * Math.PI / 180);
    const scaleMatrix = Mat4.scaling(this.scale.x, this.scale.y, this.scale.z);

    this.modelMatrix = translation
      .multiply(rotationZ)
      .multiply(rotationY)
      .multiply(rotationX)
      .multiply(scaleMatrix);

    this.matrixDirty = false;
  }

  /**
   * Render the mesh
   *
   * @param renderer - The renderer to use
   */
  render(renderer: Renderer): void {
    if (!this.visible) return;

    // TODO: Implement actual rendering
    // This would involve setting up shaders, buffers, and drawing
  }

  /**
   * Destroy the mesh and release resources
   */
  destroy(): void {
    // TODO: Clean up GPU resources
  }
}
