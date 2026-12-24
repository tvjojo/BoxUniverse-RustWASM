/**
 * Vec3: 3D vector class
 */

/**
 * 3D vector class
 */
export class Vec3 {
  public x: number;
  public y: number;
  public z: number;

  /**
   * Create a new Vec3
   *
   * @param x - X component
   * @param y - Y component
   * @param z - Z component
   */
  constructor(x: number = 0, y: number = 0, z: number = 0) {
    this.x = x;
    this.y = y;
    this.z = z;
  }

  /**
   * Set vector components
   *
   * @param x - X component
   * @param y - Y component
   * @param z - Z component
   */
  set(x: number, y: number, z: number): this {
    this.x = x;
    this.y = y;
    this.z = z;
    return this;
  }

  /**
   * Copy from another vector
   *
   * @param v - Source vector
   */
  copy(v: Vec3): this {
    this.x = v.x;
    this.y = v.y;
    this.z = v.z;
    return this;
  }

  /**
   * Clone this vector
   */
  clone(): Vec3 {
    return new Vec3(this.x, this.y, this.z);
  }

  /**
   * Add another vector
   *
   * @param v - Vector to add
   */
  add(v: Vec3): this {
    this.x += v.x;
    this.y += v.y;
    this.z += v.z;
    return this;
  }

  /**
   * Subtract another vector
   *
   * @param v - Vector to subtract
   */
  subtract(v: Vec3): this {
    this.x -= v.x;
    this.y -= v.y;
    this.z -= v.z;
    return this;
  }

  /**
   * Multiply by scalar
   *
   * @param s - Scalar value
   */
  multiplyScalar(s: number): this {
    this.x *= s;
    this.y *= s;
    this.z *= s;
    return this;
  }

  /**
   * Multiply by scalar (alias for multiplyScalar)
   *
   * @param s - Scalar value
   */
  multiply(s: number): this {
    return this.multiplyScalar(s);
  }

  /**
   * Divide by scalar
   *
   * @param s - Scalar value
   */
  divideScalar(s: number): this {
    if (s === 0) {
      throw new Error('Division by zero');
    }
    return this.multiplyScalar(1 / s);
  }

  /**
   * Compute dot product
   *
   * @param v - Other vector
   */
  dot(v: Vec3): number {
    return this.x * v.x + this.y * v.y + this.z * v.z;
  }

  /**
   * Compute cross product
   *
   * @param v - Other vector
   */
  cross(v: Vec3): this {
    const x = this.y * v.z - this.z * v.y;
    const y = this.z * v.x - this.x * v.z;
    const z = this.x * v.y - this.y * v.x;
    this.x = x;
    this.y = y;
    this.z = z;
    return this;
  }

  /**
   * Get length
   */
  length(): number {
    return Math.sqrt(this.x * this.x + this.y * this.y + this.z * this.z);
  }

  /**
   * Get squared length
   */
  lengthSq(): number {
    return this.x * this.x + this.y * this.y + this.z * this.z;
  }

  /**
   * Normalize this vector
   */
  normalize(): this {
    const len = this.length();
    if (len === 0) {
      return this;
    }
    return this.divideScalar(len);
  }

  /**
   * Compute distance to another vector
   *
   * @param v - Other vector
   */
  distanceTo(v: Vec3): number {
    return this.clone().subtract(v).length();
  }

  /**
   * Compute squared distance to another vector
   *
   * @param v - Other vector
   */
  distanceToSq(v: Vec3): number {
    return this.clone().subtract(v).lengthSq();
  }

  /**
   * Linear interpolation
   *
   * @param v - Target vector
   * @param t - Interpolation factor (0-1)
   */
  lerp(v: Vec3, t: number): this {
    this.x += (v.x - this.x) * t;
    this.y += (v.y - this.y) * t;
    this.z += (v.z - this.z) * t;
    return this;
  }

  /**
   * Check equality
   *
   * @param v - Other vector
   */
  equals(v: Vec3): boolean {
    return this.x === v.x && this.y === v.y && this.z === v.z;
  }

  /**
   * Convert to array
   */
  toArray(): [number, number, number] {
    return [this.x, this.y, this.z];
  }

  /**
   * Create from array
   *
   * @param array - Source array
   */
  static fromArray(array: [number, number, number]): Vec3 {
    return new Vec3(array[0], array[1], array[2]);
  }

  /**
   * Zero vector
   */
  static get zero(): Vec3 {
    return new Vec3(0, 0, 0);
  }

  /**
   * One vector
   */
  static get one(): Vec3 {
    return new Vec3(1, 1, 1);
  }

  /**
   * Up vector
   */
  static get up(): Vec3 {
    return new Vec3(0, 1, 0);
  }

  /**
   * Down vector
   */
  static get down(): Vec3 {
    return new Vec3(0, -1, 0);
  }

  /**
   * Left vector
   */
  static get left(): Vec3 {
    return new Vec3(-1, 0, 0);
  }

  /**
   * Right vector
   */
  static get right(): Vec3 {
    return new Vec3(1, 0, 0);
  }

  /**
   * Forward vector
   */
  static get forward(): Vec3 {
    return new Vec3(0, 0, 1);
  }

  /**
   * Backward vector
   */
  static get backward(): Vec3 {
    return new Vec3(0, 0, -1);
  }
}
