/**
 * Texture: WebGL texture wrapper
 */

/**
 * Texture wrap mode
 */
export type TextureWrap = 'repeat' | 'clamp' | 'mirror';

/**
 * Texture filter mode
 */
export type TextureFilter = 'nearest' | 'linear' | 'mipmap';

/**
 * Texture class for WebGL textures
 */
export class Texture {
  private gl: WebGL2RenderingContext;
  private texture: WebGLTexture | null = null;
  private width: number = 0;
  private height: number = 0;
  private wrapS: TextureWrap = 'repeat';
  private wrapT: TextureWrap = 'repeat';
  private filterMin: TextureFilter = 'linear';
  private filterMag: TextureFilter = 'linear';
  private flipY: boolean = true;
  private repeatU: number = 1;
  private repeatV: number = 1;
  private offsetU: number = 0;
  private offsetV: number = 0;

  /**
   * Create a new Texture
   *
   * @param gl - WebGL2 rendering context
   */
  constructor(gl: WebGL2RenderingContext) {
    this.gl = gl;
    this.texture = gl.createTexture();
  }

  /**
   * Load texture from image URL
   *
   * @param url - Image URL
   * @returns Promise that resolves when texture is loaded
   */
  async loadFromURL(url: string): Promise<void> {
    return new Promise((resolve, reject) => {
      const img = new Image();
      img.crossOrigin = 'anonymous';

      img.onload = () => {
        this.width = img.width;
        this.height = img.height;
        this.uploadImage(img);
        resolve();
      };

      img.onerror = () => {
        reject(new Error(`Failed to load texture: ${url}`));
      };

      img.src = url;
    });
  }

  /**
   * Load texture from HTML image element
   *
   * @param img - HTML image element
   */
  loadFromImage(img: HTMLImageElement): void {
    this.width = img.width;
    this.height = img.height;
    this.uploadImage(img);
  }

  /**
   * Load texture from HTML canvas element
   *
   * @param canvas - HTML canvas element
   */
  loadFromCanvas(canvas: HTMLCanvasElement): void {
    this.width = canvas.width;
    this.height = canvas.height;
    this.uploadImage(canvas);
  }

  /**
   * Create a solid color texture
   *
   * @param r - Red component (0-1)
   * @param g - Green component (0-1)
   * @param b - Blue component (0-1)
   * @param a - Alpha component (0-1)
   */
  createSolidColor(r: number, g: number, b: number, a: number = 1.0): void {
    this.width = 1;
    this.height = 1;
    const data = new Uint8Array([
      Math.floor(r * 255),
      Math.floor(g * 255),
      Math.floor(b * 255),
      Math.floor(a * 255),
    ]);

    this.gl.bindTexture(this.gl.TEXTURE_2D, this.texture);
    this.gl.texImage2D(
      this.gl.TEXTURE_2D,
      0,
      this.gl.RGBA,
      1,
      1,
      0,
      this.gl.RGBA,
      this.gl.UNSIGNED_BYTE,
      data
    );
    this.applySettings();
  }

  /**
   * Create a checkerboard texture
   *
   * @param size - Texture size
   * @param checkSize - Checker size
   * @param color1 - First color
   * @param color2 - Second color
   */
  createCheckerboard(
    size: number = 256,
    checkSize: number = 32,
    color1: [number, number, number] = [255, 255, 255],
    color2: [number, number, number] = [128, 128, 128]
  ): void {
    this.width = size;
    this.height = size;
    const data = new Uint8Array(size * size * 4);

    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const i = (y * size + x) * 4;
        const isWhite = (Math.floor(x / checkSize) + Math.floor(y / checkSize)) % 2 === 0;
        const color = isWhite ? color1 : color2;
        data[i] = color[0];
        data[i + 1] = color[1];
        data[i + 2] = color[2];
        data[i + 3] = 255;
      }
    }

    this.gl.bindTexture(this.gl.TEXTURE_2D, this.texture);
    this.gl.texImage2D(
      this.gl.TEXTURE_2D,
      0,
      this.gl.RGBA,
      size,
      size,
      0,
      this.gl.RGBA,
      this.gl.UNSIGNED_BYTE,
      data
    );
    this.applySettings();
  }

  /**
   * Upload image to GPU
   *
   * @param source - Image source
   */
  private uploadImage(source: TexImageSource): void {
    this.gl.bindTexture(this.gl.TEXTURE_2D, this.texture);

    if (this.flipY) {
      this.gl.pixelStorei(this.gl.UNPACK_FLIP_Y_WEBGL, 1);
    }

    this.gl.texImage2D(
      this.gl.TEXTURE_2D,
      0,
      this.gl.RGBA,
      this.gl.RGBA,
      this.gl.UNSIGNED_BYTE,
      source
    );

    this.gl.pixelStorei(this.gl.UNPACK_FLIP_Y_WEBGL, 0);

    this.applySettings();
  }

  /**
   * Apply texture settings
   */
  private applySettings(): void {
    this.gl.bindTexture(this.gl.TEXTURE_2D, this.texture);

    // Wrap modes
    const wrapS = this.getWrapMode(this.wrapS);
    const wrapT = this.getWrapMode(this.wrapT);
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_WRAP_S, wrapS);
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_WRAP_T, wrapT);

    // Filter modes
    const minFilter = this.getMinFilter(this.filterMin);
    const magFilter = this.getMagFilter(this.filterMag);
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_MIN_FILTER, minFilter);
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_MAG_FILTER, magFilter);

    // A mipmap min filter without a mip chain leaves the texture incomplete
    // (sampled as black), so build the chain whenever the image has been uploaded.
    if (this.filterMin === 'mipmap' && this.width > 0 && this.height > 0) {
      this.gl.generateMipmap(this.gl.TEXTURE_2D);
    }
  }

  /**
   * Get WebGL wrap mode
   *
   * @param wrap - Wrap mode
   * @returns WebGL wrap mode
   */
  private getWrapMode(wrap: TextureWrap): number {
    switch (wrap) {
      case 'repeat':
        return this.gl.REPEAT;
      case 'clamp':
        return this.gl.CLAMP_TO_EDGE;
      case 'mirror':
        return this.gl.MIRRORED_REPEAT;
      default:
        return this.gl.REPEAT;
    }
  }

  /**
   * Get WebGL min filter
   *
   * @param filter - Filter mode
   * @returns WebGL min filter
   */
  private getMinFilter(filter: TextureFilter): number {
    switch (filter) {
      case 'nearest':
        return this.gl.NEAREST;
      case 'linear':
        return this.gl.LINEAR;
      case 'mipmap':
        return this.gl.LINEAR_MIPMAP_LINEAR;
      default:
        return this.gl.LINEAR;
    }
  }

  /**
   * Get WebGL mag filter
   *
   * @param filter - Filter mode
   * @returns WebGL mag filter
   */
  private getMagFilter(filter: TextureFilter): number {
    switch (filter) {
      case 'nearest':
        return this.gl.NEAREST;
      case 'linear':
      case 'mipmap':
        return this.gl.LINEAR;
      default:
        return this.gl.LINEAR;
    }
  }

  /**
   * Set wrap mode
   *
   * @param s - S wrap mode
   * @param t - T wrap mode
   */
  setWrap(s: TextureWrap, t: TextureWrap): void {
    this.wrapS = s;
    this.wrapT = t;
    this.applySettings();
  }

  /**
   * Set filter mode
   *
   * @param min - Minification filter
   * @param mag - Magnification filter
   */
  setFilter(min: TextureFilter, mag: TextureFilter): void {
    this.filterMin = min;
    this.filterMag = mag;
    this.applySettings();
  }

  /**
   * Set flip Y
   *
   * @param flip - Whether to flip Y
   */
  setFlipY(flip: boolean): void {
    this.flipY = flip;
  }

  /**
   * Set UV repeat (scale) factors.
   */
  setRepeat(u: number, v: number = u): void {
    this.repeatU = u;
    this.repeatV = v;
  }

  /** Get UV repeat factors as [u, v]. */
  getRepeat(): [number, number] {
    return [this.repeatU, this.repeatV];
  }

  /**
   * Set UV offset factors.
   */
  setOffset(u: number, v: number): void {
    this.offsetU = u;
    this.offsetV = v;
  }

  /** Get UV offset factors as [u, v]. */
  getOffset(): [number, number] {
    return [this.offsetU, this.offsetV];
  }

  /**
   * Bind texture to texture unit
   *
   * @param unit - Texture unit (0-based)
   */
  bind(unit: number = 0): void {
    this.gl.activeTexture(this.gl.TEXTURE0 + unit);
    this.gl.bindTexture(this.gl.TEXTURE_2D, this.texture);
  }

  /**
   * Unbind texture
   */
  unbind(): void {
    this.gl.bindTexture(this.gl.TEXTURE_2D, null);
  }

  /**
   * Get texture width
   */
  getWidth(): number {
    return this.width;
  }

  /**
   * Get texture height
   */
  getHeight(): number {
    return this.height;
  }

  /**
   * Get the WebGL texture
   */
  getTexture(): WebGLTexture | null {
    return this.texture;
  }

  /**
   * Destroy the texture
   */
  destroy(): void {
    if (this.texture) {
      this.gl.deleteTexture(this.texture);
      this.texture = null;
    }
  }
}
