/**
 * three.js-style `Color` (P1-E5 support).
 *
 * Values live in **linear RGB** (three.js' working colour space). Numbers and
 * CSS strings are treated as sRGB-encoded and converted on the way in, exactly
 * like `THREE.Color`. Arrays and `{r,g,b}` objects are assumed to be linear,
 * which is what `Scene.background` and the engine API document.
 */

export type ColorRepresentation =
  | number
  | string
  | readonly [number, number, number]
  | { readonly r: number; readonly g: number; readonly b: number };

export class Color {
  r = 1;
  g = 1;
  b = 1;

  constructor(color?: ColorRepresentation) {
    if (color !== undefined) this.set(color);
  }

  set(color: ColorRepresentation): this {
    if (typeof color === 'number') return this.setHex(color);
    if (typeof color === 'string') return this.setStyle(color);
    if (isTuple(color)) {
      return this.setRGB(color[0], color[1], color[2]);
    }
    return this.setRGB(color.r, color.g, color.b);
  }

  setRGB(r: number, g: number, b: number): this {
    this.r = r;
    this.g = g;
    this.b = b;
    return this;
  }

  /**
   * @param colorSpace - `'srgb'` (default) converts the hex from sRGB;
   * `'srgb-linear'` keeps the numeric channels as-is.
   */
  setHex(hex: number, colorSpace: 'srgb' | 'srgb-linear' = 'srgb'): this {
    const r = ((hex >> 16) & 0xff) / 255;
    const g = ((hex >> 8) & 0xff) / 255;
    const b = (hex & 0xff) / 255;
    return colorSpace === 'srgb' ? this.setRGB(srgbToLinear(r), srgbToLinear(g), srgbToLinear(b)) : this.setRGB(r, g, b);
  }

  /** Accepts `#rgb` / `#rrggbb` (CSS `rgb()` is intentionally unsupported). */
  setStyle(style: string): this {
    const hex = style.trim().replace(/^#/, '');
    if (/^[0-9a-f]{3}$/i.test(hex)) {
      return this.setHex(
        parseInt(hex[0] + hex[0] + hex[1] + hex[1] + hex[2] + hex[2], 16),
      );
    }
    if (/^[0-9a-f]{6}$/i.test(hex)) return this.setHex(parseInt(hex, 16));
    throw new Error(`Color: unsupported colour '${style}'`);
  }

  getHex(colorSpace: 'srgb' | 'srgb-linear' = 'srgb'): number {
    const encode = colorSpace === 'srgb' ? linearToSrgb : (value: number) => value;
    const r = Math.round(Math.min(1, Math.max(0, encode(this.r))) * 255);
    const g = Math.round(Math.min(1, Math.max(0, encode(this.g))) * 255);
    const b = Math.round(Math.min(1, Math.max(0, encode(this.b))) * 255);
    return (r << 16) | (g << 8) | b;
  }

  copy(color: Color): this {
    return this.setRGB(color.r, color.g, color.b);
  }

  clone(): Color {
    return new Color([this.r, this.g, this.b]);
  }

  toArray(): [number, number, number] {
    return [this.r, this.g, this.b];
  }

  /** Linear RGB tuple (engine boundary format). */
  toLinearRGB(): [number, number, number] {
    return [this.r, this.g, this.b];
  }
}

/** Normalise any accepted colour into linear RGB. */
export function toLinearRGB(color: ColorRepresentation): [number, number, number] {
  if (typeof color === 'number') {
    return new Color(color).toLinearRGB();
  }
  if (typeof color === 'string') {
    return new Color(color).toLinearRGB();
  }
  if (isTuple(color)) return [color[0], color[1], color[2]];
  return [color.r, color.g, color.b];
}

function isTuple(value: ColorRepresentation): value is readonly [number, number, number] {
  return Array.isArray(value);
}

export function srgbToLinear(value: number): number {
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

export function linearToSrgb(value: number): number {
  return value <= 0.0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - 0.055;
}
