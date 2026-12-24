/**
 * TextureLoader: Loads textures from URLs
 */

import { Texture } from './Texture.js';

/**
 * Texture loader class
 */
export class TextureLoader {
  private gl: WebGL2RenderingContext;
  private cache: Map<string, Texture> = new Map();

  /**
   * Create a new TextureLoader
   *
   * @param gl - WebGL2 rendering context
   */
  constructor(gl: WebGL2RenderingContext) {
    this.gl = gl;
  }

  /**
   * Load texture from URL
   *
   * @param url - Texture URL
   * @param options - Loading options
   * @returns Promise that resolves with the texture
   */
  async load(
    url: string,
    options: {
      flipY?: boolean;
      wrapS?: 'repeat' | 'clamp' | 'mirror';
      wrapT?: 'repeat' | 'clamp' | 'mirror';
      minFilter?: 'nearest' | 'linear' | 'mipmap';
      magFilter?: 'nearest' | 'linear';
    } = {}
  ): Promise<Texture> {
    // Check cache
    if (this.cache.has(url)) {
      return this.cache.get(url)!;
    }

    // Create texture
    const texture = new Texture(this.gl);

    // Apply options
    if (options.flipY !== undefined) {
      texture.setFlipY(options.flipY);
    }
    if (options.wrapS && options.wrapT) {
      texture.setWrap(options.wrapS, options.wrapT);
    }
    if (options.minFilter && options.magFilter) {
      texture.setFilter(options.minFilter, options.magFilter);
    }

    // Load texture
    await texture.loadFromURL(url);

    // Cache texture
    this.cache.set(url, texture);

    return texture;
  }

  /**
   * Load multiple textures
   *
   * @param urls - Array of texture URLs
   * @returns Promise that resolves with array of textures
   */
  async loadMultiple(urls: string[]): Promise<Texture[]> {
    const promises = urls.map((url) => this.load(url));
    return Promise.all(promises);
  }

  /**
   * Get cached texture
   *
   * @param url - Texture URL
   * @returns Cached texture or null
   */
  getCached(url: string): Texture | null {
    return this.cache.get(url) || null;
  }

  /**
   * Check if texture is cached
   *
   * @param url - Texture URL
   * @returns True if cached
   */
  isCached(url: string): boolean {
    return this.cache.has(url);
  }

  /**
   * Clear texture cache
   */
  clearCache(): void {
    for (const texture of this.cache.values()) {
      texture.destroy();
    }
    this.cache.clear();
  }

  /**
   * Destroy the texture loader
   */
  destroy(): void {
    this.clearCache();
  }
}
