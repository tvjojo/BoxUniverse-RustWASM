/**
 * Mat4: 4x4 matrix class
 */

/**
 * 4x4 matrix class (column-major)
 */
export class Mat4 {
  public elements: Float32Array;

  /**
   * Create a new Mat4
   *
   * @param elements - Matrix elements (column-major)
   */
  constructor(elements?: Float32Array) {
    if (elements) {
      this.elements = elements;
    } else {
      this.elements = new Float32Array(16);
      this.identity();
    }
  }

  /**
   * Set to identity matrix
   */
  identity(): this {
    this.elements.set([
      1, 0, 0, 0,
      0, 1, 0, 0,
      0, 0, 1, 0,
      0, 0, 0, 1,
    ]);
    return this;
  }

  /**
   * Copy from another matrix
   *
   * @param m - Source matrix
   */
  copy(m: Mat4): this {
    this.elements.set(m.elements);
    return this;
  }

  /**
   * Clone this matrix
   */
  clone(): Mat4 {
    return new Mat4(new Float32Array(this.elements));
  }

  /**
   * Multiply by another matrix
   *
   * @param m - Matrix to multiply
   */
  multiply(m: Mat4): Mat4 {
    const a = this.elements;
    const b = m.elements;
    const result = new Float32Array(16);

    for (let i = 0; i < 4; i++) {
      for (let j = 0; j < 4; j++) {
        result[i * 4 + j] =
          a[0 * 4 + j] * b[i * 4 + 0] +
          a[1 * 4 + j] * b[i * 4 + 1] +
          a[2 * 4 + j] * b[i * 4 + 2] +
          a[3 * 4 + j] * b[i * 4 + 3];
      }
    }

    return new Mat4(result);
  }

  /**
   * Transpose this matrix
   */
  transpose(): this {
    const e = this.elements;
    let t: number;

    t = e[1]; e[1] = e[4]; e[4] = t;
    t = e[2]; e[2] = e[8]; e[8] = t;
    t = e[3]; e[3] = e[12]; e[12] = t;
    t = e[6]; e[6] = e[9]; e[9] = t;
    t = e[7]; e[7] = e[13]; e[13] = t;
    t = e[11]; e[11] = e[14]; e[14] = t;

    return this;
  }

  /**
   * Invert this matrix
   */
  invert(): this {
    const e = this.elements;

    const a00 = e[0], a01 = e[1], a02 = e[2], a03 = e[3];
    const a10 = e[4], a11 = e[5], a12 = e[6], a13 = e[7];
    const a20 = e[8], a21 = e[9], a22 = e[10], a23 = e[11];
    const a30 = e[12], a31 = e[13], a32 = e[14], a33 = e[15];

    const b00 = a00 * a11 - a01 * a10;
    const b01 = a00 * a12 - a02 * a10;
    const b02 = a00 * a13 - a03 * a10;
    const b03 = a01 * a12 - a02 * a11;
    const b04 = a01 * a13 - a03 * a11;
    const b05 = a02 * a13 - a03 * a12;
    const b06 = a20 * a31 - a21 * a30;
    const b07 = a20 * a32 - a22 * a30;
    const b08 = a20 * a33 - a23 * a30;
    const b09 = a21 * a32 - a22 * a31;
    const b10 = a21 * a33 - a23 * a31;
    const b11 = a22 * a33 - a23 * a32;

    let det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
    if (det === 0) {
      throw new Error('Matrix is not invertible');
    }
    det = 1.0 / det;

    e[0] = (a11 * b11 - a12 * b10 + a13 * b09) * det;
    e[1] = (a02 * b10 - a01 * b11 - a03 * b09) * det;
    e[2] = (a31 * b05 - a32 * b04 + a33 * b03) * det;
    e[3] = (a22 * b04 - a21 * b05 - a23 * b03) * det;
    e[4] = (a12 * b08 - a10 * b11 - a13 * b07) * det;
    e[5] = (a00 * b11 - a02 * b08 + a03 * b07) * det;
    e[6] = (a32 * b02 - a30 * b05 - a33 * b01) * det;
    e[7] = (a20 * b05 - a22 * b02 + a23 * b01) * det;
    e[8] = (a10 * b10 - a11 * b08 + a13 * b06) * det;
    e[9] = (a01 * b08 - a00 * b10 - a03 * b06) * det;
    e[10] = (a30 * b04 - a31 * b02 + a33 * b00) * det;
    e[11] = (a21 * b02 - a20 * b04 - a23 * b00) * det;
    e[12] = (a11 * b07 - a10 * b09 - a12 * b06) * det;
    e[13] = (a00 * b09 - a01 * b07 + a02 * b06) * det;
    e[14] = (a31 * b01 - a30 * b03 - a32 * b00) * det;
    e[15] = (a20 * b03 - a21 * b01 + a22 * b00) * det;

    return this;
  }

  /**
   * Create a translation matrix
   *
   * @param x - X translation
   * @param y - Y translation
   * @param z - Z translation
   */
  static translation(x: number, y: number, z: number): Mat4 {
    const m = new Mat4();
    m.elements.set([
      1, 0, 0, 0,
      0, 1, 0, 0,
      0, 0, 1, 0,
      x, y, z, 1,
    ]);
    return m;
  }

  /**
   * Create a rotation matrix around X axis
   *
   * @param angle - Angle in radians
   */
  static rotationX(angle: number): Mat4 {
    const c = Math.cos(angle);
    const s = Math.sin(angle);
    const m = new Mat4();
    m.elements.set([
      1, 0, 0, 0,
      0, c, s, 0,
      0, -s, c, 0,
      0, 0, 0, 1,
    ]);
    return m;
  }

  /**
   * Create a rotation matrix around Y axis
   *
   * @param angle - Angle in radians
   */
  static rotationY(angle: number): Mat4 {
    const c = Math.cos(angle);
    const s = Math.sin(angle);
    const m = new Mat4();
    m.elements.set([
      c, 0, -s, 0,
      0, 1, 0, 0,
      s, 0, c, 0,
      0, 0, 0, 1,
    ]);
    return m;
  }

  /**
   * Create a rotation matrix around Z axis
   *
   * @param angle - Angle in radians
   */
  static rotationZ(angle: number): Mat4 {
    const c = Math.cos(angle);
    const s = Math.sin(angle);
    const m = new Mat4();
    m.elements.set([
      c, s, 0, 0,
      -s, c, 0, 0,
      0, 0, 1, 0,
      0, 0, 0, 1,
    ]);
    return m;
  }

  /**
   * Create a scaling matrix
   *
   * @param x - X scale
   * @param y - Y scale
   * @param z - Z scale
   */
  static scaling(x: number, y: number, z: number): Mat4 {
    const m = new Mat4();
    m.elements.set([
      x, 0, 0, 0,
      0, y, 0, 0,
      0, 0, z, 0,
      0, 0, 0, 1,
    ]);
    return m;
  }

  /**
   * Create a look-at matrix
   *
   * @param eye - Eye position
   * @param target - Target position
   * @param up - Up vector
   */
  static lookAt(eye: { x: number; y: number; z: number }, target: { x: number; y: number; z: number }, up: { x: number; y: number; z: number }): Mat4 {
    const zx = eye.x - target.x;
    const zy = eye.y - target.y;
    const zz = eye.z - target.z;
    let len = 1 / Math.sqrt(zx * zx + zy * zy + zz * zz);
    const fz = zx * len;
    const fy = zy * len;
    const fz2 = zz * len;

    const sx = fy * up.z - fz2 * up.y;
    const sy = fz2 * up.x - fz * up.z;
    const sz = fz * up.y - fy * up.x;
    len = 1 / Math.sqrt(sx * sx + sy * sy + sz * sz);
    const fsx = sx * len;
    const fsy = sy * len;
    const fsz = sz * len;

    const ux = fy * fsz - fz2 * fsy;
    const uy = fz2 * fsx - fz * fsz;
    const uz = fz * fsy - fy * fsx;

    const m = new Mat4();
    m.elements.set([
      fsx, ux, fz, 0,
      fsy, uy, fy, 0,
      fsz, uz, fz2, 0,
      -(fsx * eye.x + fsy * eye.y + fsz * eye.z),
      -(ux * eye.x + uy * eye.y + uz * eye.z),
      -(fz * eye.x + fy * eye.y + fz2 * eye.z),
      1,
    ]);
    return m;
  }

  /**
   * Create a perspective projection matrix
   *
   * @param fov - Field of view in degrees
   * @param aspect - Aspect ratio
   * @param near - Near clipping plane
   * @param far - Far clipping plane
   */
  static perspective(fov: number, aspect: number, near: number, far: number): Mat4 {
    const f = 1.0 / Math.tan(fov * Math.PI / 360);
    const nf = 1 / (near - far);

    const m = new Mat4();
    m.elements.set([
      f / aspect, 0, 0, 0,
      0, f, 0, 0,
      0, 0, (far + near) * nf, -1,
      0, 0, 2 * far * near * nf, 0,
    ]);
    return m;
  }

  /**
   * Create an orthographic projection matrix
   *
   * @param left - Left plane
   * @param right - Right plane
   * @param bottom - Bottom plane
   * @param top - Top plane
   * @param near - Near clipping plane
   * @param far - Far clipping plane
   */
  static orthographic(left: number, right: number, bottom: number, top: number, near: number, far: number): Mat4 {
    const lr = 1 / (left - right);
    const bt = 1 / (bottom - top);
    const nf = 1 / (near - far);

    const m = new Mat4();
    m.elements.set([
      -2 * lr, 0, 0, 0,
      0, -2 * bt, 0, 0,
      0, 0, 2 * nf, 0,
      (left + right) * lr,
      (bottom + top) * bt,
      (near + far) * nf,
      1,
    ]);
    return m;
  }

  /**
   * Convert to Float32Array for WebGL
   *
   * @returns Float32Array of matrix elements
   */
  toArray(): Float32Array {
    return this.elements;
  }

  /**
   * Get element at row, column
   *
   * @param row - Row index (0-3)
   * @param col - Column index (0-3)
   * @returns Element value
   */
  get(row: number, col: number): number {
    return this.elements[col * 4 + row];
  }

  /**
   * Set element at row, column
   *
   * @param row - Row index (0-3)
   * @param col - Column index (0-3)
   * @param value - Value to set
   */
  set(row: number, col: number, value: number): void {
    this.elements[col * 4 + row] = value;
  }
}
