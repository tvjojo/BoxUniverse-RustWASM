/**
 * three.js-shaped math for the compatibility layer (P1-E1/E2).
 *
 * Deliberately separate from `../math/Vec3` and `../math/Mat4`: those belong
 * to the legacy renderer and use a different API shape (`subtract` vs `sub`,
 * no quaternions, row-ish helpers). The compat layer has to accept the code
 * three.js users actually write, so these classes mirror the three.js names
 * and semantics — including column-major `Matrix4.elements` and **radians**
 * for every angle.
 */

/** Column-major 4×4 matrix, matching the layout WebGL expects. */
export class Matrix4 {
  /** 16 elements, column-major (`elements[col * 4 + row]`). */
  readonly elements: Float32Array;

  constructor(elements?: ArrayLike<number>) {
    this.elements = new Float32Array(16);
    if (elements) {
      this.elements.set(elements as Float32Array);
    } else {
      this.identity();
    }
  }

  identity(): this {
    this.elements.fill(0);
    this.elements[0] = 1;
    this.elements[5] = 1;
    this.elements[10] = 1;
    this.elements[15] = 1;
    return this;
  }

  /** Set all 16 elements using three.js' row-major argument order. */
  set(
    n11: number, n12: number, n13: number, n14: number,
    n21: number, n22: number, n23: number, n24: number,
    n31: number, n32: number, n33: number, n34: number,
    n41: number, n42: number, n43: number, n44: number,
  ): this {
    const te = this.elements;
    te[0] = n11; te[4] = n12; te[8] = n13; te[12] = n14;
    te[1] = n21; te[5] = n22; te[9] = n23; te[13] = n24;
    te[2] = n31; te[6] = n32; te[10] = n33; te[14] = n34;
    te[3] = n41; te[7] = n42; te[11] = n43; te[15] = n44;
    return this;
  }

  /** Build a rotation/scale basis from three column vectors. */
  makeBasis(xAxis: Vector3, yAxis: Vector3, zAxis: Vector3): this {
    return this.set(
      xAxis.x, yAxis.x, zAxis.x, 0,
      xAxis.y, yAxis.y, zAxis.y, 0,
      xAxis.z, yAxis.z, zAxis.z, 0,
      0, 0, 0, 1,
    );
  }

  /** Extract the basis columns (three.js `extractBasis`). */
  extractBasis(xAxis: Vector3, yAxis: Vector3, zAxis: Vector3): this {
    xAxis.setFromMatrixColumn(this, 0);
    yAxis.setFromMatrixColumn(this, 1);
    zAxis.setFromMatrixColumn(this, 2);
    return this;
  }

  /** Largest absolute axis scale, used to transform bounding spheres. */
  getMaxScaleOnAxis(): number {
    const te = this.elements;
    const scaleXSq = te[0] * te[0] + te[1] * te[1] + te[2] * te[2];
    const scaleYSq = te[4] * te[4] + te[5] * te[5] + te[6] * te[6];
    const scaleZSq = te[8] * te[8] + te[9] * te[9] + te[10] * te[10];
    return Math.sqrt(Math.max(scaleXSq, scaleYSq, scaleZSq));
  }

  copy(m: Matrix4): this {
    this.elements.set(m.elements);
    return this;
  }

  clone(): Matrix4 {
    return new Matrix4(this.elements);
  }

  /** `this = this * m` (three.js order). */
  multiply(m: Matrix4): this {
    return this.multiplyMatrices(this, m);
  }

  /** `this = m * this`. */
  premultiply(m: Matrix4): this {
    return this.multiplyMatrices(m, this);
  }

  multiplyMatrices(a: Matrix4, b: Matrix4): this {
    const ae = a.elements;
    const be = b.elements;
    const te = this.elements;

    const a11 = ae[0], a12 = ae[4], a13 = ae[8], a14 = ae[12];
    const a21 = ae[1], a22 = ae[5], a23 = ae[9], a24 = ae[13];
    const a31 = ae[2], a32 = ae[6], a33 = ae[10], a34 = ae[14];
    const a41 = ae[3], a42 = ae[7], a43 = ae[11], a44 = ae[15];

    const b11 = be[0], b12 = be[4], b13 = be[8], b14 = be[12];
    const b21 = be[1], b22 = be[5], b23 = be[9], b24 = be[13];
    const b31 = be[2], b32 = be[6], b33 = be[10], b34 = be[14];
    const b41 = be[3], b42 = be[7], b43 = be[11], b44 = be[15];

    te[0] = a11 * b11 + a12 * b21 + a13 * b31 + a14 * b41;
    te[4] = a11 * b12 + a12 * b22 + a13 * b32 + a14 * b42;
    te[8] = a11 * b13 + a12 * b23 + a13 * b33 + a14 * b43;
    te[12] = a11 * b14 + a12 * b24 + a13 * b34 + a14 * b44;

    te[1] = a21 * b11 + a22 * b21 + a23 * b31 + a24 * b41;
    te[5] = a21 * b12 + a22 * b22 + a23 * b32 + a24 * b42;
    te[9] = a21 * b13 + a22 * b23 + a23 * b33 + a24 * b43;
    te[13] = a21 * b14 + a22 * b24 + a23 * b34 + a24 * b44;

    te[2] = a31 * b11 + a32 * b21 + a33 * b31 + a34 * b41;
    te[6] = a31 * b12 + a32 * b22 + a33 * b32 + a34 * b42;
    te[10] = a31 * b13 + a32 * b23 + a33 * b33 + a34 * b43;
    te[14] = a31 * b14 + a32 * b24 + a33 * b34 + a34 * b44;

    te[3] = a41 * b11 + a42 * b21 + a43 * b31 + a44 * b41;
    te[7] = a41 * b12 + a42 * b22 + a43 * b32 + a44 * b42;
    te[11] = a41 * b13 + a42 * b23 + a43 * b33 + a44 * b43;
    te[15] = a41 * b14 + a42 * b24 + a43 * b34 + a44 * b44;

    return this;
  }

  /** `T * R * S`, matching the engine's `SceneInstance.model_matrix()`. */
  compose(position: Vector3, quaternion: Quaternion, scale: Vector3): this {
    const te = this.elements;
    const { x, y, z, w } = quaternion;
    const { x: sx, y: sy, z: sz } = scale;

    const x2 = x + x, y2 = y + y, z2 = z + z;
    const xx = x * x2, xy = x * y2, xz = x * z2;
    const yy = y * y2, yz = y * z2, zz = z * z2;
    const wx = w * x2, wy = w * y2, wz = w * z2;

    te[0] = (1 - (yy + zz)) * sx;
    te[1] = (xy + wz) * sx;
    te[2] = (xz - wy) * sx;
    te[3] = 0;

    te[4] = (xy - wz) * sy;
    te[5] = (1 - (xx + zz)) * sy;
    te[6] = (yz + wx) * sy;
    te[7] = 0;

    te[8] = (xz + wy) * sz;
    te[9] = (yz - wx) * sz;
    te[10] = (1 - (xx + yy)) * sz;
    te[11] = 0;

    te[12] = position.x;
    te[13] = position.y;
    te[14] = position.z;
    te[15] = 1;
    return this;
  }

  /** Decompose into translation, rotation and scale (three.js order). */
  decompose(position: Vector3, quaternion: Quaternion, scale: Vector3): this {
    const te = this.elements;
    position.set(te[12], te[13], te[14]);

    let sx = Math.hypot(te[0], te[1], te[2]);
    let sy = Math.hypot(te[4], te[5], te[6]);
    let sz = Math.hypot(te[8], te[9], te[10]);
    if (this.determinant() < 0) sx = -sx;

    scale.set(sx, sy, sz);

    const invX = 1 / sx, invY = 1 / sy, invZ = 1 / sz;
    // Row-major 3×3: row 0 is [M00, M01, M02], etc. (three.js layout).
    const r = [
      te[0] * invX, te[4] * invY, te[8] * invZ,
      te[1] * invX, te[5] * invY, te[9] * invZ,
      te[2] * invX, te[6] * invY, te[10] * invZ,
    ];
    quaternion.setFromRotationMatrix(r);
    return this;
  }

  determinant(): number {
    const e = this.elements;
    const n11 = e[0], n12 = e[4], n13 = e[8], n14 = e[12];
    const n21 = e[1], n22 = e[5], n23 = e[9], n24 = e[13];
    const n31 = e[2], n32 = e[6], n33 = e[10], n34 = e[14];
    const n41 = e[3], n42 = e[7], n43 = e[11], n44 = e[15];

    return (
      n41 * (+n14 * n23 * n32 - n13 * n24 * n32 - n14 * n22 * n33 + n12 * n24 * n33 + n13 * n22 * n34 - n12 * n23 * n34) +
      n42 * (+n11 * n23 * n34 - n11 * n24 * n33 + n14 * n21 * n33 - n13 * n21 * n34 + n13 * n24 * n31 - n14 * n23 * n31) +
      n43 * (+n11 * n24 * n32 - n11 * n22 * n34 - n14 * n21 * n32 + n12 * n21 * n34 + n14 * n22 * n31 - n12 * n24 * n31) +
      n44 * (-n13 * n22 * n31 - n11 * n23 * n32 - n12 * n21 * n33 + n11 * n22 * n33 + n12 * n23 * n31 + n13 * n21 * n32)
    );
  }

  /** Invert in place; falls back to the identity when singular. */
  invert(): this {
    const te = this.elements;
    const n11 = te[0], n21 = te[1], n31 = te[2], n41 = te[3];
    const n12 = te[4], n22 = te[5], n32 = te[6], n42 = te[7];
    const n13 = te[8], n23 = te[9], n33 = te[10], n43 = te[11];
    const n14 = te[12], n24 = te[13], n34 = te[14], n44 = te[15];

    const t11 = n23 * n34 * n42 - n24 * n33 * n42 + n24 * n32 * n43 - n22 * n34 * n43 - n23 * n32 * n44 + n22 * n33 * n44;
    const t12 = n14 * n33 * n42 - n13 * n34 * n42 - n14 * n32 * n43 + n12 * n34 * n43 + n13 * n32 * n44 - n12 * n33 * n44;
    const t13 = n13 * n24 * n42 - n14 * n23 * n42 + n14 * n22 * n43 - n12 * n24 * n43 - n13 * n22 * n44 + n12 * n23 * n44;
    const t14 = n14 * n23 * n32 - n13 * n24 * n32 - n14 * n22 * n33 + n12 * n24 * n33 + n13 * n22 * n34 - n12 * n23 * n34;

    const det = n11 * t11 + n21 * t12 + n31 * t13 + n41 * t14;
    if (det === 0) return this.identity();
    const detInv = 1 / det;

    te[0] = t11 * detInv;
    te[1] = (n24 * n33 * n41 - n23 * n34 * n41 - n24 * n31 * n43 + n21 * n34 * n43 + n23 * n31 * n44 - n21 * n33 * n44) * detInv;
    te[2] = (n22 * n34 * n41 - n24 * n32 * n41 + n24 * n31 * n42 - n21 * n34 * n42 - n22 * n31 * n44 + n21 * n32 * n44) * detInv;
    te[3] = (n23 * n32 * n41 - n22 * n33 * n41 - n23 * n31 * n42 + n21 * n33 * n42 + n22 * n31 * n43 - n21 * n32 * n43) * detInv;

    te[4] = t12 * detInv;
    te[5] = (n13 * n34 * n41 - n14 * n33 * n41 + n14 * n31 * n43 - n11 * n34 * n43 - n13 * n31 * n44 + n11 * n33 * n44) * detInv;
    te[6] = (n14 * n32 * n41 - n12 * n34 * n41 - n14 * n31 * n42 + n11 * n34 * n42 + n12 * n31 * n44 - n11 * n32 * n44) * detInv;
    te[7] = (n12 * n33 * n41 - n13 * n32 * n41 + n13 * n31 * n42 - n11 * n33 * n42 - n12 * n31 * n43 + n11 * n32 * n43) * detInv;

    te[8] = t13 * detInv;
    te[9] = (n14 * n23 * n41 - n13 * n24 * n41 - n14 * n21 * n43 + n11 * n24 * n43 + n13 * n21 * n44 - n11 * n23 * n44) * detInv;
    te[10] = (n12 * n24 * n41 - n14 * n22 * n41 + n14 * n21 * n42 - n11 * n24 * n42 - n12 * n21 * n44 + n11 * n22 * n44) * detInv;
    te[11] = (n13 * n22 * n41 - n12 * n23 * n41 - n13 * n21 * n42 + n11 * n23 * n42 + n12 * n21 * n43 - n11 * n22 * n43) * detInv;

    te[12] = t14 * detInv;
    te[13] = (n13 * n24 * n31 - n14 * n23 * n31 + n14 * n21 * n33 - n11 * n24 * n33 - n13 * n21 * n34 + n11 * n23 * n34) * detInv;
    te[14] = (n14 * n22 * n31 - n12 * n24 * n31 - n14 * n21 * n32 + n11 * n24 * n32 + n12 * n21 * n34 - n11 * n22 * n34) * detInv;
    te[15] = (n12 * n23 * n31 - n13 * n22 * n31 + n13 * n21 * n32 - n11 * n23 * n32 - n12 * n21 * n33 + n11 * n22 * n33) * detInv;

    return this;
  }

  transpose(): this {
    const te = this.elements;
    let tmp: number;
    tmp = te[1]; te[1] = te[4]; te[4] = tmp;
    tmp = te[2]; te[2] = te[8]; te[8] = tmp;
    tmp = te[6]; te[6] = te[9]; te[9] = tmp;
    tmp = te[3]; te[3] = te[12]; te[12] = tmp;
    tmp = te[7]; te[7] = te[13]; te[13] = tmp;
    tmp = te[11]; te[11] = te[14]; te[14] = tmp;
    return this;
  }

  makeTranslation(x: number, y: number, z: number): this {
    this.identity();
    this.elements[12] = x;
    this.elements[13] = y;
    this.elements[14] = z;
    return this;
  }

  makeScale(x: number, y: number, z: number): this {
    this.identity();
    this.elements[0] = x;
    this.elements[5] = y;
    this.elements[10] = z;
    return this;
  }

  makeRotationFromQuaternion(q: Quaternion): this {
    return this.compose(new Vector3(0, 0, 0), q, new Vector3(1, 1, 1));
  }

  /** Right-handed perspective projection; `fov` is the vertical FOV in degrees. */
  makePerspective(fovDegrees: number, aspect: number, near: number, far: number): this {
    const te = this.elements;
    const f = 1.0 / Math.tan((fovDegrees * Math.PI) / 360);
    const nf = 1 / (near - far);

    te.fill(0);
    te[0] = f / aspect;
    te[5] = f;
    te[10] = (far + near) * nf;
    te[11] = -1;
    te[14] = 2 * far * near * nf;
    return this;
  }

  /** Right-handed orthographic projection (GL clip range [-1, 1]). */
  makeOrthographic(left: number, right: number, top: number, bottom: number, near: number, far: number): this {
    const te = this.elements;
    const w = 1 / (right - left);
    const h = 1 / (top - bottom);
    const p = 1 / (far - near);

    te.fill(0);
    te[0] = 2 * w;
    te[5] = 2 * h;
    te[10] = -2 * p;
    te[12] = -(right + left) * w;
    te[13] = -(top + bottom) * h;
    te[14] = -(far + near) * p;
    te[15] = 1;
    return this;
  }

  /** View matrix looking from `eye` towards `target`. */
  lookAt(eye: Vector3, target: Vector3, up: Vector3): this {
    const z = eye.clone().sub(target);
    if (z.lengthSq() === 0) z.z = 1;
    z.normalize();

    const x = up.clone().cross(z);
    if (x.lengthSq() === 0) {
      // `up` and the view direction are parallel: nudge to recover a basis.
      if (Math.abs(up.z) === 1) z.x += 0.0001;
      else z.z += 0.0001;
      z.normalize();
      x.copy(up).cross(z);
    }
    x.normalize();
    const y = z.clone().cross(x);

    // View matrix = R^T * T(-eye): rows of the rotation are the camera axes.
    const te = this.elements;
    te[0] = x.x; te[4] = x.y; te[8] = x.z; te[12] = -x.dot(eye);
    te[1] = y.x; te[5] = y.y; te[9] = y.z; te[13] = -y.dot(eye);
    te[2] = z.x; te[6] = z.y; te[10] = z.z; te[14] = -z.dot(eye);
    te[3] = 0; te[7] = 0; te[11] = 0; te[15] = 1;
    return this;
  }

  /** Transform a point (w = 1), dividing by w. */
  applyToPosition<T extends Vector3>(v: T): T {
    const e = this.elements;
    const { x, y, z } = v;
    const w = e[3] * x + e[7] * y + e[11] * z + e[15] || 1;
    v.x = (e[0] * x + e[4] * y + e[8] * z + e[12]) / w;
    v.y = (e[1] * x + e[5] * y + e[9] * z + e[13]) / w;
    v.z = (e[2] * x + e[6] * y + e[10] * z + e[14]) / w;
    return v;
  }

  /** Transform a direction (w = 0): translation is ignored. */
  applyToDirection<T extends Vector3>(v: T): T {
    const e = this.elements;
    const { x, y, z } = v;
    v.x = e[0] * x + e[4] * y + e[8] * z;
    v.y = e[1] * x + e[5] * y + e[9] * z;
    v.z = e[2] * x + e[6] * y + e[10] * z;
    return v;
  }

  toArray(): number[] {
    return Array.from(this.elements);
  }
}

/** three.js-style mutable 2D vector (texture `repeat` / `offset`). */
export class Vector2 {
  x: number;
  y: number;

  constructor(x = 0, y = 0) {
    this.x = x;
    this.y = y;
  }

  set(x: number, y: number): this {
    this.x = x;
    this.y = y;
    return this;
  }

  copy(v: Vector2): this {
    this.x = v.x;
    this.y = v.y;
    return this;
  }

  clone(): Vector2 {
    return new Vector2(this.x, this.y);
  }

  add(v: Vector2): this {
    this.x += v.x;
    this.y += v.y;
    return this;
  }

  sub(v: Vector2): this {
    this.x -= v.x;
    this.y -= v.y;
    return this;
  }

  addVectors(a: Vector2, b: Vector2): this {
    this.x = a.x + b.x;
    this.y = a.y + b.y;
    return this;
  }

  subVectors(a: Vector2, b: Vector2): this {
    this.x = a.x - b.x;
    this.y = a.y - b.y;
    return this;
  }

  multiplyScalar(s: number): this {
    this.x *= s;
    this.y *= s;
    return this;
  }

  divideScalar(s: number): this {
    return this.multiplyScalar(1 / s);
  }

  negate(): this {
    this.x = -this.x;
    this.y = -this.y;
    return this;
  }

  dot(v: Vector2): number {
    return this.x * v.x + this.y * v.y;
  }

  cross(v: Vector2): number {
    return this.x * v.y - this.y * v.x;
  }

  lengthSq(): number {
    return this.x * this.x + this.y * this.y;
  }

  length(): number {
    return Math.sqrt(this.lengthSq());
  }

  normalize(): this {
    return this.divideScalar(this.length() || 1);
  }

  distanceToSquared(v: Vector2): number {
    const dx = this.x - v.x;
    const dy = this.y - v.y;
    return dx * dx + dy * dy;
  }

  distanceTo(v: Vector2): number {
    return Math.sqrt(this.distanceToSquared(v));
  }

  lerp(v: Vector2, alpha: number): this {
    this.x += (v.x - this.x) * alpha;
    this.y += (v.y - this.y) * alpha;
    return this;
  }

  lerpVectors(v1: Vector2, v2: Vector2, alpha: number): this {
    this.x = v1.x + (v2.x - v1.x) * alpha;
    this.y = v1.y + (v2.y - v1.y) * alpha;
    return this;
  }

  equals(v: Vector2, epsilon = 0): boolean {
    return Math.abs(this.x - v.x) <= epsilon && Math.abs(this.y - v.y) <= epsilon;
  }

  toArray(array: number[] = [], offset = 0): number[] {
    array[offset] = this.x;
    array[offset + 1] = this.y;
    return array;
  }

  /** three.js aliases, kept so existing code that reads `width`/`height` works. */
  get width(): number {
    return this.x;
  }

  set width(value: number) {
    this.x = value;
  }

  get height(): number {
    return this.y;
  }

  set height(value: number) {
    this.y = value;
  }
}

/** three.js-style mutable 3D vector. */
export class Vector3 {
  x: number;
  y: number;
  z: number;

  constructor(x = 0, y = 0, z = 0) {
    this.x = x;
    this.y = y;
    this.z = z;
  }

  set(x: number, y: number, z: number): this {
    this.x = x;
    this.y = y;
    this.z = z;
    return this;
  }

  copy(v: Vector3): this {
    this.x = v.x;
    this.y = v.y;
    this.z = v.z;
    return this;
  }

  clone(): Vector3 {
    return new Vector3(this.x, this.y, this.z);
  }

  add(v: Vector3): this {
    this.x += v.x;
    this.y += v.y;
    this.z += v.z;
    return this;
  }

  sub(v: Vector3): this {
    this.x -= v.x;
    this.y -= v.y;
    this.z -= v.z;
    return this;
  }

  multiplyScalar(s: number): this {
    this.x *= s;
    this.y *= s;
    this.z *= s;
    return this;
  }

  divideScalar(s: number): this {
    return this.multiplyScalar(1 / s);
  }

  dot(v: Vector3): number {
    return this.x * v.x + this.y * v.y + this.z * v.z;
  }

  cross(v: Vector3): this {
    const { x, y, z } = this;
    this.x = y * v.z - z * v.y;
    this.y = z * v.x - x * v.z;
    this.z = x * v.y - y * v.x;
    return this;
  }

  length(): number {
    return Math.sqrt(this.lengthSq());
  }

  lengthSq(): number {
    return this.x * this.x + this.y * this.y + this.z * this.z;
  }

  normalize(): this {
    const len = this.length();
    if (len > 0) this.divideScalar(len);
    return this;
  }

  distanceTo(v: Vector3): number {
    return Math.sqrt(this.distanceToSq(v));
  }

  distanceToSq(v: Vector3): number {
    const dx = this.x - v.x;
    const dy = this.y - v.y;
    const dz = this.z - v.z;
    return dx * dx + dy * dy + dz * dz;
  }

  /** three.js spelling of `distanceToSq`. */
  distanceToSquared(v: Vector3): number {
    return this.distanceToSq(v);
  }

  lerp(v: Vector3, t: number): this {
    this.x += (v.x - this.x) * t;
    this.y += (v.y - this.y) * t;
    this.z += (v.z - this.z) * t;
    return this;
  }

  equals(v: Vector3, epsilon = 0): boolean {
    return (
      Math.abs(this.x - v.x) <= epsilon &&
      Math.abs(this.y - v.y) <= epsilon &&
      Math.abs(this.z - v.z) <= epsilon
    );
  }

  applyMatrix4(m: Matrix4): this {
    return m.applyToPosition(this);
  }

  applyQuaternion(q: Quaternion): this {
    // v' = v + 2 * cross(q.xyz, cross(q.xyz, v) + q.w * v)
    const { x, y, z } = this;
    const { x: qx, y: qy, z: qz, w: qw } = q;

    const tx = 2 * (qy * z - qz * y);
    const ty = 2 * (qz * x - qx * z);
    const tz = 2 * (qx * y - qy * x);

    this.x = x + qw * tx + qy * tz - qz * ty;
    this.y = y + qw * ty + qz * tx - qx * tz;
    this.z = z + qw * tz + qx * ty - qy * tx;
    return this;
  }

  setFromMatrixPosition(m: Matrix4): this {
    const e = m.elements;
    this.x = e[12];
    this.y = e[13];
    this.z = e[14];
    return this;
  }

  setFromMatrixColumn(m: Matrix4, index: number): this {
    const e = m.elements;
    this.x = e[index * 4];
    this.y = e[index * 4 + 1];
    this.z = e[index * 4 + 2];
    return this;
  }

  addVectors(a: Vector3, b: Vector3): this {
    this.x = a.x + b.x;
    this.y = a.y + b.y;
    this.z = a.z + b.z;
    return this;
  }

  subVectors(a: Vector3, b: Vector3): this {
    this.x = a.x - b.x;
    this.y = a.y - b.y;
    this.z = a.z - b.z;
    return this;
  }

  addScaledVector(v: Vector3, scale: number): this {
    this.x += v.x * scale;
    this.y += v.y * scale;
    this.z += v.z * scale;
    return this;
  }

  negate(): this {
    this.x = -this.x;
    this.y = -this.y;
    this.z = -this.z;
    return this;
  }

  setScalar(value: number): this {
    this.x = value;
    this.y = value;
    this.z = value;
    return this;
  }

  /** Component-wise minimum (three.js `Vector3.min`). */
  min(v: Vector3): this {
    this.x = Math.min(this.x, v.x);
    this.y = Math.min(this.y, v.y);
    this.z = Math.min(this.z, v.z);
    return this;
  }

  /** Component-wise maximum (three.js `Vector3.max`). */
  max(v: Vector3): this {
    this.x = Math.max(this.x, v.x);
    this.y = Math.max(this.y, v.y);
    this.z = Math.max(this.z, v.z);
    return this;
  }

  /** Clamp each component to `[min, max]` (three.js `Vector3.clamp`). */
  clamp(min: Vector3, max: Vector3): this {
    this.x = Math.max(min.x, Math.min(max.x, this.x));
    this.y = Math.max(min.y, Math.min(max.y, this.y));
    this.z = Math.max(min.z, Math.min(max.z, this.z));
    return this;
  }

  /** Rotate around a normalised axis by `angle` radians. */
  applyAxisAngle(axis: Vector3, angle: number): this {
    return this.applyQuaternion(new Quaternion().setFromAxisAngle(axis, angle));
  }

  crossVectors(a: Vector3, b: Vector3): this {
    const ax = a.x, ay = a.y, az = a.z;
    const bx = b.x, by = b.y, bz = b.z;
    this.x = ay * bz - az * by;
    this.y = az * bx - ax * bz;
    this.z = ax * by - ay * bx;
    return this;
  }

  /** Apply a 3×3 matrix (column-major elements, like `Matrix3`). */
  applyMatrix3(m: { elements: ArrayLike<number> }): this {
    const e = m.elements;
    const { x, y, z } = this;
    this.x = e[0] * x + e[3] * y + e[6] * z;
    this.y = e[1] * x + e[4] * y + e[7] * z;
    this.z = e[2] * x + e[5] * y + e[8] * z;
    return this;
  }

  /** Transform a direction by a 3×3 normal matrix (three.js `applyNormalMatrix`). */
  applyNormalMatrix(m: { elements: ArrayLike<number> }): this {
    const e = m.elements;
    const { x, y, z } = this;
    this.x = e[0] * x + e[3] * y + e[6] * z;
    this.y = e[1] * x + e[4] * y + e[7] * z;
    this.z = e[2] * x + e[5] * y + e[8] * z;
    return this.normalize();
  }

  fromArray(array: number[], offset = 0): this {
    this.x = array[offset];
    this.y = array[offset + 1];
    this.z = array[offset + 2];
    return this;
  }

  toArray(array: number[] = [], offset = 0): number[] {
    array[offset] = this.x;
    array[offset + 1] = this.y;
    array[offset + 2] = this.z;
    return array;
  }
}

export type EulerOrder = 'XYZ' | 'YXZ' | 'ZYX';

/** Euler angles in **radians** (three.js defaults to `XYZ` order). */
export class Euler {
  private _x: number;
  private _y: number;
  private _z: number;
  private _order: EulerOrder;
  /**
   * Fired after any mutation. `Object3D` uses it to keep the paired
   * quaternion in sync — the same mechanism three.js relies on.
   */
  onChange?: () => void;

  constructor(x = 0, y = 0, z = 0, order: EulerOrder = 'XYZ') {
    this._x = x;
    this._y = y;
    this._z = z;
    this._order = order;
  }

  // Accessors (not plain fields) so `euler.x = 1` notifies, like three.js.
  get x(): number {
    return this._x;
  }

  set x(value: number) {
    this._x = value;
    this.onChange?.();
  }

  get y(): number {
    return this._y;
  }

  set y(value: number) {
    this._y = value;
    this.onChange?.();
  }

  get z(): number {
    return this._z;
  }

  set z(value: number) {
    this._z = value;
    this.onChange?.();
  }

  get order(): EulerOrder {
    return this._order;
  }

  set order(value: EulerOrder) {
    this._order = value;
    this.onChange?.();
  }

  /**
   * @param update - when `false`, `onChange` is suppressed. Used by the
   * quaternion→euler sync so the two callbacks cannot recurse.
   */
  set(x: number, y: number, z: number, order: EulerOrder = this._order, update = true): this {
    this._x = x;
    this._y = y;
    this._z = z;
    this._order = order;
    if (update) this.onChange?.();
    return this;
  }

  copy(e: Euler): this {
    return this.set(e.x, e.y, e.z, e.order);
  }

  clone(): Euler {
    return new Euler(this._x, this._y, this._z, this._order);
  }

  /** Extraction for the supported euler orders (inverse of `setFromEuler`). */
  setFromQuaternion(q: Quaternion, order: EulerOrder = this._order, update = true): this {
    const te = new Matrix4().makeRotationFromQuaternion(q).elements;
    const m11 = te[0], m12 = te[4], m13 = te[8];
    const m21 = te[1], m22 = te[5], m23 = te[9];
    const m31 = te[2], m32 = te[6], m33 = te[10];

    let x = 0;
    let y = 0;
    let z = 0;

    switch (order) {
      case 'YXZ': {
        const m23c = Math.max(-1, Math.min(1, m23));
        x = Math.asin(-m23c);
        if (Math.abs(m23) < 0.9999999) {
          y = Math.atan2(m13, m33);
          z = Math.atan2(m21, m22);
        } else {
          y = Math.atan2(-m31, m11);
          z = 0;
        }
        break;
      }
      case 'ZYX': {
        const m31c = Math.max(-1, Math.min(1, m31));
        y = Math.asin(-m31c);
        if (Math.abs(m31) < 0.9999999) {
          z = Math.atan2(m21, m11);
          x = Math.atan2(m32, m33);
        } else {
          // Gimbal lock: fold the remaining rotation into Z and zero X.
          x = 0;
          z = Math.atan2(-m12, m22);
        }
        break;
      }
      default: {
        const m13c = Math.max(-1, Math.min(1, m13));
        y = Math.asin(m13c);
        if (Math.abs(m13) < 0.9999999) {
          x = Math.atan2(-m23, m33);
          z = Math.atan2(-m12, m11);
        } else {
          // Gimbal lock: fold the remaining rotation into X and zero Z.
          x = Math.atan2(m32, m22);
          z = 0;
        }
        break;
      }
    }
    return this.set(x, y, z, order, update);
  }

  equals(e: Euler, epsilon = 0): boolean {
    return (
      Math.abs(this._x - e.x) <= epsilon &&
      Math.abs(this._y - e.y) <= epsilon &&
      Math.abs(this._z - e.z) <= epsilon &&
      this._order === e.order
    );
  }
}

/** Unit quaternion (three.js semantics: always normalised after mutation). */
export class Quaternion {
  private _x: number;
  private _y: number;
  private _z: number;
  private _w: number;
  /** Fired after any mutation; see `Euler.onChange`. */
  onChange?: () => void;

  constructor(x = 0, y = 0, z = 0, w = 1) {
    this._x = x;
    this._y = y;
    this._z = z;
    this._w = w;
  }

  // Accessors (not plain fields) so `q.x = ...` notifies, like three.js.
  get x(): number {
    return this._x;
  }

  set x(value: number) {
    this._x = value;
    this.onChange?.();
  }

  get y(): number {
    return this._y;
  }

  set y(value: number) {
    this._y = value;
    this.onChange?.();
  }

  get z(): number {
    return this._z;
  }

  set z(value: number) {
    this._z = value;
    this.onChange?.();
  }

  get w(): number {
    return this._w;
  }

  set w(value: number) {
    this._w = value;
    this.onChange?.();
  }

  /**
   * @param update - when `false`, `onChange` is suppressed so the
   * euler→quaternion callback cannot recurse back into the euler.
   */
  set(x: number, y: number, z: number, w: number, update = true): this {
    this._x = x;
    this._y = y;
    this._z = z;
    this._w = w;
    if (update) this.onChange?.();
    return this;
  }

  copy(q: Quaternion): this {
    return this.set(q.x, q.y, q.z, q.w);
  }

  clone(): Quaternion {
    return new Quaternion(this._x, this._y, this._z, this._w);
  }

  identity(): this {
    return this.set(0, 0, 0, 1);
  }

  /** Euler (radians) → quaternion; `XYZ` matches `Quat::from_euler(XYZ)`. */
  setFromEuler(e: Euler, update = true): this {
    const { x, y, z } = e;
    const c1 = Math.cos(x / 2);
    const c2 = Math.cos(y / 2);
    const c3 = Math.cos(z / 2);
    const s1 = Math.sin(x / 2);
    const s2 = Math.sin(y / 2);
    const s3 = Math.sin(z / 2);

    switch (e.order) {
      case 'XYZ':
        this._x = s1 * c2 * c3 + c1 * s2 * s3;
        this._y = c1 * s2 * c3 - s1 * c2 * s3;
        this._z = c1 * c2 * s3 + s1 * s2 * c3;
        this._w = c1 * c2 * c3 - s1 * s2 * s3;
        break;
      case 'YXZ':
        this._x = s1 * c2 * c3 + c1 * s2 * s3;
        this._y = c1 * s2 * c3 - s1 * c2 * s3;
        this._z = c1 * c2 * s3 - s1 * s2 * c3;
        this._w = c1 * c2 * c3 + s1 * s2 * s3;
        break;
      default:
        this._x = s1 * c2 * c3 - c1 * s2 * s3;
        this._y = c1 * s2 * c3 + s1 * c2 * s3;
        this._z = c1 * c2 * s3 - s1 * s2 * c3;
        this._w = c1 * c2 * c3 + s1 * s2 * s3;
        break;
    }
    if (update) this.onChange?.();
    return this;
  }

  setFromAxisAngle(axis: Vector3, angle: number, update = true): this {
    const half = angle / 2;
    const s = Math.sin(half);
    return this.set(axis.x * s, axis.y * s, axis.z * s, Math.cos(half), update);
  }

  /** Build from a row-major upper-left 3×3 rotation matrix. */
  setFromRotationMatrix(m: ArrayLike<number>, update = true): this {
    const m11 = m[0], m12 = m[1], m13 = m[2];
    const m21 = m[3], m22 = m[4], m23 = m[5];
    const m31 = m[6], m32 = m[7], m33 = m[8];
    const trace = m11 + m22 + m33;

    if (trace > 0) {
      const s = 0.5 / Math.sqrt(trace + 1.0);
      this._w = 0.25 / s;
      this._x = (m32 - m23) * s;
      this._y = (m13 - m31) * s;
      this._z = (m21 - m12) * s;
    } else if (m11 > m22 && m11 > m33) {
      const s = 2.0 * Math.sqrt(1.0 + m11 - m22 - m33);
      this._w = (m32 - m23) / s;
      this._x = 0.25 * s;
      this._y = (m12 + m21) / s;
      this._z = (m13 + m31) / s;
    } else if (m22 > m33) {
      const s = 2.0 * Math.sqrt(1.0 + m22 - m11 - m33);
      this._w = (m13 - m31) / s;
      this._x = (m12 + m21) / s;
      this._y = 0.25 * s;
      this._z = (m23 + m32) / s;
    } else {
      const s = 2.0 * Math.sqrt(1.0 + m33 - m11 - m22);
      this._w = (m21 - m12) / s;
      this._x = (m13 + m31) / s;
      this._y = (m23 + m32) / s;
      this._z = 0.25 * s;
    }
    if (update) this.onChange?.();
    return this;
  }

  /** `this = this * q` (three.js order). */
  multiply(q: Quaternion): this {
    return this.multiplyQuaternions(this, q);
  }

  /** `this = q * this`. */
  premultiply(q: Quaternion): this {
    return this.multiplyQuaternions(q, this);
  }

  multiplyQuaternions(a: Quaternion, b: Quaternion, update = true): this {
    const qax = a.x, qay = a.y, qaz = a.z, qaw = a.w;
    const qbx = b.x, qby = b.y, qbz = b.z, qbw = b.w;

    this._x = qax * qbw + qaw * qbx + qay * qbz - qaz * qby;
    this._y = qay * qbw + qaw * qby + qaz * qbx - qax * qbz;
    this._z = qaz * qbw + qaw * qbz + qax * qby - qay * qbx;
    this._w = qaw * qbw - qax * qbx - qay * qby - qaz * qbz;
    if (update) this.onChange?.();
    return this;
  }

  /** Inverse of a unit quaternion is its conjugate. */
  invert(): this {
    return this.conjugate();
  }

  conjugate(): this {
    this._x *= -1;
    this._y *= -1;
    this._z *= -1;
    this.onChange?.();
    return this;
  }

  normalize(): this {
    let len = Math.sqrt(this._x * this._x + this._y * this._y + this._z * this._z + this._w * this._w);
    if (len === 0) return this.identity();
    len = 1 / len;
    this._x *= len;
    this._y *= len;
    this._z *= len;
    this._w *= len;
    this.onChange?.();
    return this;
  }

  dot(q: Quaternion): number {
    return this._x * q.x + this._y * q.y + this._z * q.z + this._w * q.w;
  }

  /** Spherical linear interpolation towards `q` (three.js implementation). */
  slerp(q: Quaternion, t: number): this {
    if (t === 0) return this;
    if (t === 1) return this.copy(q);

    const x = this._x, y = this._y, z = this._z, w = this._w;
    let cosHalfTheta = w * q.w + x * q.x + y * q.y + z * q.z;

    let target = q;
    if (cosHalfTheta < 0) {
      this._w = -q.w;
      this._x = -q.x;
      this._y = -q.y;
      this._z = -q.z;
      cosHalfTheta = -cosHalfTheta;
      target = this;
    } else {
      this._x = q.x;
      this._y = q.y;
      this._z = q.z;
      this._w = q.w;
    }

    if (cosHalfTheta >= 1.0) {
      this._w = w;
      this._x = x;
      this._y = y;
      this._z = z;
      return this;
    }

    const sqrSinHalfTheta = 1.0 - cosHalfTheta * cosHalfTheta;
    if (sqrSinHalfTheta <= Number.EPSILON) {
      const s = 1 - t;
      this._w = s * w + t * target.w;
      this._x = s * x + t * target.x;
      this._y = s * y + t * target.y;
      this._z = s * z + t * target.z;
      return this.normalize();
    }

    const sinHalfTheta = Math.sqrt(sqrSinHalfTheta);
    const halfTheta = Math.atan2(sinHalfTheta, cosHalfTheta);
    const ratioA = Math.sin((1 - t) * halfTheta) / sinHalfTheta;
    const ratioB = Math.sin(t * halfTheta) / sinHalfTheta;

    this._w = w * ratioA + target.w * ratioB;
    this._x = x * ratioA + target.x * ratioB;
    this._y = y * ratioA + target.y * ratioB;
    this._z = z * ratioA + target.z * ratioB;
    this.onChange?.();
    return this;
  }

  equals(q: Quaternion, epsilon = 0): boolean {
    return (
      Math.abs(this._x - q.x) <= epsilon &&
      Math.abs(this._y - q.y) <= epsilon &&
      Math.abs(this._z - q.z) <= epsilon &&
      Math.abs(this._w - q.w) <= epsilon
    );
  }

  fromArray(array: number[], offset = 0): this {
    this._x = array[offset];
    this._y = array[offset + 1];
    this._z = array[offset + 2];
    this._w = array[offset + 3];
    this.onChange?.();
    return this;
  }

  toArray(array: number[] = [], offset = 0): number[] {
    array[offset] = this._x;
    array[offset + 1] = this._y;
    array[offset + 2] = this._z;
    array[offset + 3] = this._w;
    return array;
  }
}

function clockNow(): number {
  return typeof performance !== 'undefined' && typeof performance.now === 'function'
    ? performance.now()
    : Date.now();
}

/**
 * three.js-style `Clock` (seconds).
 *
 * `getDelta()` returns the time since the previous call and accumulates
 * `elapsedTime`; with `autoStart` (default) the first call starts the clock.
 * An optional `now` provider can be supplied for deterministic tests.
 */
export class Clock {
  autoStart: boolean;
  running = false;
  startTime = 0;
  oldTime = 0;
  elapsedTime = 0;

  private readonly nowProvider: () => number;

  constructor(autoStart = true, now?: () => number) {
    this.autoStart = autoStart;
    this.nowProvider = now ?? clockNow;
  }

  start(): void {
    this.startTime = this.nowProvider();
    this.oldTime = this.startTime;
    this.elapsedTime = 0;
    this.running = true;
  }

  stop(): void {
    this.getElapsedTime();
    this.running = false;
    this.autoStart = false;
  }

  /** Seconds since the previous `getDelta()`/`getElapsedTime()` call. */
  getDelta(): number {
    if (!this.running) {
      if (this.autoStart) {
        this.start();
        return 0;
      }
      return 0;
    }
    const newTime = this.nowProvider();
    const diff = (newTime - this.oldTime) / 1000;
    this.oldTime = newTime;
    this.elapsedTime += diff;
    return diff;
  }

  /** Total running seconds (advances the clock like three.js). */
  getElapsedTime(): number {
    this.getDelta();
    return this.elapsedTime;
  }
}

/** three.js-style scalar helpers (pure functions, no state). */
export const MathUtils = {
  clamp(value: number, min: number, max: number): number {
    return Math.max(min, Math.min(max, value));
  },

  euclideanModulo(n: number, m: number): number {
    return ((n % m) + m) % m;
  },

  lerp(x: number, y: number, t: number): number {
    return x + (y - x) * t;
  },

  inverseLerp(x: number, y: number, value: number): number {
    return x !== y ? (value - x) / (y - x) : 0;
  },

  /** Frame-rate independent exponential approach (`x` → `y`). */
  damp(x: number, y: number, lambda: number, dt: number): number {
    return MathUtils.lerp(x, y, 1 - Math.exp(-lambda * dt));
  },

  mapLinear(x: number, a1: number, a2: number, b1: number, b2: number): number {
    return b1 + ((x - a1) * (b2 - b1)) / (a2 - a1);
  },

  smoothstep(x: number, min: number, max: number): number {
    if (x <= min) return 0;
    if (x >= max) return 1;
    const t = (x - min) / (max - min);
    return t * t * (3 - 2 * t);
  },

  smootherstep(x: number, min: number, max: number): number {
    if (x <= min) return 0;
    if (x >= max) return 1;
    const t = (x - min) / (max - min);
    return t * t * t * (t * (t * 6 - 15) + 10);
  },

  pingpong(x: number, length = 1): number {
    if (length <= 0) return 0;
    const t = MathUtils.euclideanModulo(x, length * 2);
    return length - Math.abs(t - length);
  },

  degToRad(degrees: number): number {
    return (degrees * Math.PI) / 180;
  },

  radToDeg(radians: number): number {
    return (radians * 180) / Math.PI;
  },

  isPowerOfTwo(value: number): boolean {
    return value > 0 && (value & (value - 1)) === 0;
  },

  ceilPowerOfTwo(value: number): number {
    return Math.pow(2, Math.ceil(Math.log2(Math.max(1, value))));
  },

  floorPowerOfTwo(value: number): number {
    return Math.pow(2, Math.floor(Math.log2(Math.max(1, value))));
  },

  randFloat(low: number, high: number): number {
    return low + Math.random() * (high - low);
  },

  /** Inclusive integer range. */
  randInt(low: number, high: number): number {
    return Math.floor(low + Math.random() * (high - low + 1));
  },

  randFloatSpread(range: number): number {
    return range * (0.5 - Math.random());
  },

  /** Deterministic `[0, 1)` sequence for a seed (three.js formula). */
  seededRandom(seed: number): number {
    const x = Math.sin(seed) * 10000;
    return x - Math.floor(x);
  },

  generateUUID(): string {
    const hex = '0123456789abcdef';
    let out = '';
    for (let i = 0; i < 36; i += 1) {
      if (i === 8 || i === 13 || i === 18 || i === 23) {
        out += '-';
      } else if (i === 14) {
        out += '4';
      } else if (i === 19) {
        out += hex[(Math.random() * 4) | 8];
      } else {
        out += hex[(Math.random() * 16) | 0];
      }
    }
    return out;
  },
};

