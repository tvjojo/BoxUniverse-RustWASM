/**
 * Material: Surface material properties
 */

import { Color } from './math/Color.js';
import { Texture } from './Texture.js';

/**
 * Material class for surface properties
 */
export class Material {
  private name: string;
  private color: Color = new Color(1, 1, 1, 1);
  private roughness: number = 0.5;
  private metallic: number = 0.0;
  private emissive: Color = new Color(0, 0, 0, 1);
  private emissiveIntensity: number = 1.0;
  private opacity: number = 1.0;
  private transparent: boolean = false;
  private wireframe: boolean = false;
  private map: Texture | null = null;
  private normalMap: Texture | null = null;
  private normalScale: number = 1.0;
  private roughnessMap: Texture | null = null;
  private metallicMap: Texture | null = null;
  private emissiveMap: Texture | null = null;
  private occlusionMap: Texture | null = null;
  private occlusionStrength: number = 1.0;

  /**
   * Create a new Material
   *
   * @param name - Material name
   */
  constructor(name: string = 'default') {
    this.name = name;
  }

  /**
   * Get the material name
   */
  getName(): string {
    return this.name;
  }

  /**
   * Set color
   *
   * @param color - The color
   */
  setColor(color: Color): this {
    this.color = color;
    return this;
  }

  /**
   * Get color
   */
  getColor(): Color {
    return this.color;
  }

  /**
   * Set roughness
   *
   * @param roughness - Roughness value (0-1)
   */
  setRoughness(roughness: number): this {
    this.roughness = Math.max(0, Math.min(1, roughness));
    return this;
  }

  /**
   * Get roughness
   */
  getRoughness(): number {
    return this.roughness;
  }

  /**
   * Set metallic
   *
   * @param metallic - Metallic value (0-1)
   */
  setMetallic(metallic: number): this {
    this.metallic = Math.max(0, Math.min(1, metallic));
    return this;
  }

  /**
   * Get metallic
   */
  getMetallic(): number {
    return this.metallic;
  }

  /**
   * Set emissive color
   *
   * @param color - The emissive color
   */
  setEmissive(color: Color): this {
    this.emissive = color;
    return this;
  }

  /**
   * Get emissive color
   */
  getEmissive(): Color {
    return this.emissive;
  }

  /**
   * Set emissive intensity
   *
   * @param intensity - Emissive intensity
   */
  setEmissiveIntensity(intensity: number): this {
    this.emissiveIntensity = intensity;
    return this;
  }

  /**
   * Get emissive intensity
   */
  getEmissiveIntensity(): number {
    return this.emissiveIntensity;
  }

  /**
   * Set opacity
   *
   * @param opacity - Opacity value (0-1)
   */
  setOpacity(opacity: number): this {
    this.opacity = Math.max(0, Math.min(1, opacity));
    return this;
  }

  /**
   * Get opacity
   */
  getOpacity(): number {
    return this.opacity;
  }

  /**
   * Set transparent
   *
   * @param transparent - Whether the material is transparent
   */
  setTransparent(transparent: boolean): this {
    this.transparent = transparent;
    return this;
  }

  /**
   * Check if the material is transparent
   */
  isTransparent(): boolean {
    return this.transparent;
  }

  /**
   * Set wireframe
   *
   * @param wireframe - Whether to render in wireframe mode
   */
  setWireframe(wireframe: boolean): this {
    this.wireframe = wireframe;
    return this;
  }

  /**
   * Check if wireframe mode is enabled
   */
  isWireframe(): boolean {
    return this.wireframe;
  }

  /**
   * Set diffuse map
   *
   * @param texture - Diffuse texture
   */
  setMap(texture: Texture | null): this {
    this.map = texture;
    return this;
  }

  /**
   * Get diffuse map
   */
  getMap(): Texture | null {
    return this.map;
  }

  /**
   * Set normal map
   *
   * @param texture - Normal texture
   */
  setNormalMap(texture: Texture | null): this {
    this.normalMap = texture;
    return this;
  }

  /**
   * Get normal map
   */
  getNormalMap(): Texture | null {
    return this.normalMap;
  }

  /**
   * Set normal-map intensity (0 flattens the tangent-space perturbation).
   */
  setNormalScale(scale: number): this {
    this.normalScale = Math.max(0, scale);
    return this;
  }

  /** Get normal-map intensity. */
  getNormalScale(): number {
    return this.normalScale;
  }

  /**
   * Set roughness map
   *
   * @param texture - Roughness texture
   */
  setRoughnessMap(texture: Texture | null): this {
    this.roughnessMap = texture;
    return this;
  }

  /**
   * Get roughness map
   */
  getRoughnessMap(): Texture | null {
    return this.roughnessMap;
  }

  /**
   * Set metallic map
   *
   * @param texture - Metallic texture
   */
  setMetallicMap(texture: Texture | null): this {
    this.metallicMap = texture;
    return this;
  }

  /**
   * Get metallic map
   */
  getMetallicMap(): Texture | null {
    return this.metallicMap;
  }

  /**
   * Set emissive map
   *
   * @param texture - Emissive texture
   */
  setEmissiveMap(texture: Texture | null): this {
    this.emissiveMap = texture;
    return this;
  }

  /**
   * Get emissive map
   */
  getEmissiveMap(): Texture | null {
    return this.emissiveMap;
  }

  /**
   * Set ambient occlusion map (R channel attenuates indirect lighting).
   */
  setOcclusionMap(texture: Texture | null): this {
    this.occlusionMap = texture;
    return this;
  }

  /** Get ambient occlusion map. */
  getOcclusionMap(): Texture | null {
    return this.occlusionMap;
  }

  /**
   * Set ambient occlusion strength (0 disables AO attenuation).
   */
  setOcclusionStrength(strength: number): this {
    this.occlusionStrength = Math.max(0, Math.min(1, strength));
    return this;
  }

  /** Get ambient occlusion strength. */
  getOcclusionStrength(): number {
    return this.occlusionStrength;
  }

  /**
   * Create a standard material
   *
   * @param color - Base color
   * @param roughness - Roughness
   * @param metallic - Metallic
   */
  static standard(color?: Color, roughness?: number, metallic?: number): Material {
    const material = new Material('standard');
    if (color) material.setColor(color);
    if (roughness !== undefined) material.setRoughness(roughness);
    if (metallic !== undefined) material.setMetallic(metallic);
    return material;
  }

  /**
   * Create a basic material (no lighting)
   *
   * @param color - Base color
   */
  static basic(color?: Color): Material {
    const material = new Material('basic');
    if (color) material.setColor(color);
    material.setRoughness(1.0);
    material.setMetallic(0.0);
    return material;
  }

  /**
   * Destroy the material
   */
  destroy(): void {
    // Nothing to clean up
  }
}
