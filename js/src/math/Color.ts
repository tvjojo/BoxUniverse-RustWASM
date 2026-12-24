/**
 * Color: RGBA color class
 */

/**
 * RGBA color class
 */
export class Color {
  public r: number;
  public g: number;
  public b: number;
  public a: number;

  /**
   * Create a new Color
   *
   * @param r - Red component (0-1)
   * @param g - Green component (0-1)
   * @param b - Blue component (0-1)
   * @param a - Alpha component (0-1)
   */
  constructor(r: number = 1, g: number = 1, b: number = 1, a: number = 1) {
    this.r = r;
    this.g = g;
    this.b = b;
    this.a = a;
  }

  /**
   * Set color components
   *
   * @param r - Red component
   * @param g - Green component
   * @param b - Blue component
   * @param a - Alpha component
   */
  set(r: number, g: number, b: number, a: number = 1): this {
    this.r = r;
    this.g = g;
    this.b = b;
    this.a = a;
    return this;
  }

  /**
   * Copy from another color
   *
   * @param c - Source color
   */
  copy(c: Color): this {
    this.r = c.r;
    this.g = c.g;
    this.b = c.b;
    this.a = c.a;
    return this;
  }

  /**
   * Clone this color
   */
  clone(): Color {
    return new Color(this.r, this.g, this.b, this.a);
  }

  /**
   * Set from hex value
   *
   * @param hex - Hex color value (e.g., 0xff0000)
   */
  setHex(hex: number): this {
    this.r = ((hex >> 16) & 0xff) / 255;
    this.g = ((hex >> 8) & 0xff) / 255;
    this.b = (hex & 0xff) / 255;
    return this;
  }

  /**
   * Get hex value
   */
  getHex(): number {
    return (
      (Math.round(this.r * 255) << 16) |
      (Math.round(this.g * 255) << 8) |
      Math.round(this.b * 255)
    );
  }

  /**
   * Set from hex string
   *
   * @param hex - Hex color string (e.g., '#ff0000')
   */
  setHexString(hex: string): this {
    const match = hex.match(/^#?([0-9a-f]{6})$/i);
    if (match) {
      this.setHex(parseInt(match[1], 16));
    }
    return this;
  }

  /**
   * Get hex string
   */
  toHexString(): string {
    return '#' + ('000000' + this.getHex().toString(16)).slice(-6);
  }

  /**
   * Linear interpolation
   *
   * @param c - Target color
   * @param t - Interpolation factor (0-1)
   */
  lerp(c: Color, t: number): this {
    this.r += (c.r - this.r) * t;
    this.g += (c.g - this.g) * t;
    this.b += (c.b - this.b) * t;
    this.a += (c.a - this.a) * t;
    return this;
  }

  /**
   * Check equality
   *
   * @param c - Other color
   */
  equals(c: Color): boolean {
    return this.r === c.r && this.g === c.g && this.b === c.b && this.a === c.a;
  }

  /**
   * Convert to array
   */
  toArray(): [number, number, number, number] {
    return [this.r, this.g, this.b, this.a];
  }

  /**
   * Create from array
   *
   * @param array - Source array
   */
  static fromArray(array: [number, number, number, number]): Color {
    return new Color(array[0], array[1], array[2], array[3]);
  }

  /**
   * Create from hex
   *
   * @param hex - Hex color value
   */
  static fromHex(hex: number): Color {
    return new Color().setHex(hex);
  }

  /**
   * Create from hex string
   *
   * @param hex - Hex color string
   */
  static fromHexString(hex: string): Color {
    return new Color().setHexString(hex);
  }

  /**
   * White color
   */
  static get white(): Color {
    return new Color(1, 1, 1, 1);
  }

  /**
   * Black color
   */
  static get black(): Color {
    return new Color(0, 0, 0, 1);
  }

  /**
   * Red color
   */
  static get red(): Color {
    return new Color(1, 0, 0, 1);
  }

  /**
   * Green color
   */
  static get green(): Color {
    return new Color(0, 1, 0, 1);
  }

  /**
   * Blue color
   */
  static get blue(): Color {
    return new Color(0, 0, 1, 1);
  }

  /**
   * Yellow color
   */
  static get yellow(): Color {
    return new Color(1, 1, 0, 1);
  }

  /**
   * Cyan color
   */
  static get cyan(): Color {
    return new Color(0, 1, 1, 1);
  }

  /**
   * Magenta color
   */
  static get magenta(): Color {
    return new Color(1, 0, 1, 1);
  }
}
