/**
 * Light: Scene lighting
 */

import { Vec3 } from './math/Vec3.js';
import { Color } from './math/Color.js';

/**
 * Light types
 */
export type LightType = 'directional' | 'point' | 'spot' | 'ambient';

/**
 * Light class for scene lighting
 */
export class Light {
  private name: string;
  private type: LightType;
  private position: Vec3 = new Vec3(0, 0, 0);
  private direction: Vec3 = new Vec3(0, -1, 0);
  private color: Color = new Color(1, 1, 1, 1);
  private intensity: number = 1.0;
  private range: number = 100;
  private spotAngle: number = 45;
  private castShadow: boolean = false;
  private castShadowExplicit: boolean = false;

  /**
   * Create a new Light
   *
   * @param name - Light name
   * @param type - Light type
   */
  constructor(name: string, type: LightType = 'directional') {
    this.name = name;
    this.type = type;
  }

  /**
   * Get the light name
   */
  getName(): string {
    return this.name;
  }

  /**
   * Get the light type
   */
  getType(): LightType {
    return this.type;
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
    return this;
  }

  /**
   * Get position
   */
  getPosition(): Vec3 {
    return this.position;
  }

  /**
   * Set direction
   *
   * @param x - X component
   * @param y - Y component
   * @param z - Z component
   */
  setDirection(x: number, y: number, z: number): this {
    this.direction.set(x, y, z).normalize();
    return this;
  }

  /**
   * Get direction
   */
  getDirection(): Vec3 {
    return this.direction;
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
   * Set intensity
   *
   * @param intensity - Light intensity
   */
  setIntensity(intensity: number): this {
    this.intensity = intensity;
    return this;
  }

  /**
   * Get intensity
   */
  getIntensity(): number {
    return this.intensity;
  }

  /**
   * Set range (for point and spot lights)
   *
   * @param range - Light range
   */
  setRange(range: number): this {
    this.range = range;
    return this;
  }

  /**
   * Get range
   */
  getRange(): number {
    return this.range;
  }

  /**
   * Set spot angle (for spot lights)
   *
   * @param angle - Spot angle in degrees
   */
  setSpotAngle(angle: number): this {
    this.spotAngle = angle;
    return this;
  }

  /**
   * Get spot angle
   */
  getSpotAngle(): number {
    return this.spotAngle;
  }

  /**
   * Set whether the light casts shadows
   *
   * @param castShadow - Whether to cast shadows
   */
  setCastShadow(castShadow: boolean): this {
    this.castShadow = castShadow;
    this.castShadowExplicit = true;
    return this;
  }

  /**
   * Check if the light casts shadows
   */
  isCastShadow(): boolean {
    return this.castShadow;
  }

  /**
   * Whether castShadow was explicitly configured by the caller.
   */
  isCastShadowExplicit(): boolean {
    return this.castShadowExplicit;
  }

  /**
   * Create a directional light
   *
   * @param name - Light name
   * @param direction - Light direction
   * @param color - Light color
   * @param intensity - Light intensity
   */
  static directional(name: string, direction?: Vec3, color?: Color, intensity?: number): Light {
    const light = new Light(name, 'directional');
    if (direction) light.setDirection(direction.x, direction.y, direction.z);
    if (color) light.setColor(color);
    if (intensity !== undefined) light.setIntensity(intensity);
    return light;
  }

  /**
   * Create a point light
   *
   * @param name - Light name
   * @param position - Light position
   * @param color - Light color
   * @param intensity - Light intensity
   * @param range - Light range
   */
  static point(name: string, position?: Vec3, color?: Color, intensity?: number, range?: number): Light {
    const light = new Light(name, 'point');
    if (position) light.setPosition(position.x, position.y, position.z);
    if (color) light.setColor(color);
    if (intensity !== undefined) light.setIntensity(intensity);
    if (range !== undefined) light.setRange(range);
    return light;
  }

  /**
   * Create a spot light
   *
   * @param name - Light name
   * @param position - Light position
   * @param direction - Light direction
   * @param color - Light color
   * @param intensity - Light intensity
   * @param range - Light range
   * @param spotAngle - Spot angle in degrees
   */
  static spot(
    name: string,
    position?: Vec3,
    direction?: Vec3,
    color?: Color,
    intensity?: number,
    range?: number,
    spotAngle?: number
  ): Light {
    const light = new Light(name, 'spot');
    if (position) light.setPosition(position.x, position.y, position.z);
    if (direction) light.setDirection(direction.x, direction.y, direction.z);
    if (color) light.setColor(color);
    if (intensity !== undefined) light.setIntensity(intensity);
    if (range !== undefined) light.setRange(range);
    if (spotAngle !== undefined) light.setSpotAngle(spotAngle);
    return light;
  }

  /**
   * Destroy the light
   */
  destroy(): void {
    // Nothing to clean up
  }
}
