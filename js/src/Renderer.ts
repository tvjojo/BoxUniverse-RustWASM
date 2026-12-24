/**
 * Renderer: WebGL/WebGPU rendering abstraction
 */

import { EngineOptions } from './types.js';

/**
 * Renderer class for WebGL/WebGPU rendering
 */
export class Renderer {
  private canvas: HTMLCanvasElement;
  protected gl: WebGL2RenderingContext | null = null;
  private width: number;
  private height: number;
  private options: EngineOptions;

  /**
   * Create a new Renderer
   *
   * @param canvas - The canvas element
   * @param options - Engine options
   */
  constructor(canvas: HTMLCanvasElement, options: EngineOptions = {}) {
    this.canvas = canvas;
    this.options = options;
    this.width = canvas.width;
    this.height = canvas.height;

    this.initWebGL();
  }

  /**
   * Initialize WebGL context
   */
  private initWebGL(): void {
    const contextOptions: WebGLContextAttributes = {
      alpha: this.options.alpha || false,
      antialias: this.options.antialias !== false,
      depth: true,
      stencil: false,
      premultipliedAlpha: false,
      preserveDrawingBuffer: false,
    };

    this.gl = this.canvas.getContext('webgl2', contextOptions);

    if (!this.gl) {
      throw new Error('WebGL2 is not supported');
    }

    // Set up WebGL state
    this.gl.enable(this.gl.DEPTH_TEST);
    this.gl.depthFunc(this.gl.LEQUAL);
    this.gl.enable(this.gl.CULL_FACE);
    this.gl.cullFace(this.gl.BACK);

    console.log('WebGL2 renderer initialized');
  }

  /**
   * Clear the screen
   *
   * @param r - Red component (0-1)
   * @param g - Green component (0-1)
   * @param b - Blue component (0-1)
   * @param a - Alpha component (0-1)
   */
  clear(r: number, g: number, b: number, a: number): void {
    if (!this.gl) return;

    this.gl.clearColor(r, g, b, a);
    this.gl.clear(this.gl.COLOR_BUFFER_BIT | this.gl.DEPTH_BUFFER_BIT);
  }

  /**
   * Present the frame
   */
  present(): void {
    // WebGL automatically presents when drawing to the canvas
    // This method is here for API compatibility
  }

  /**
   * Resize the renderer
   *
   * @param width - New width in pixels
   * @param height - New height in pixels
   */
  resize(width: number, height: number): void {
    console.log('Renderer.resize called with:', width, height);
    this.width = width;
    this.height = height;

    // Must set canvas size before viewport
    this.canvas.width = width;
    this.canvas.height = height;
    console.log('Canvas size after set:', this.canvas.width, this.canvas.height, 'expected:', width, height);

    if (this.gl) {
      this.gl.viewport(0, 0, width, height);
      console.log('Viewport set to:', width, height);
    }
  }

  /**
   * Get the rendering width
   */
  getWidth(): number {
    return this.width;
  }

  /**
   * Get the rendering height
   */
  getHeight(): number {
    return this.height;
  }

  /**
   * Get the WebGL context
   */
  getGL(): WebGL2RenderingContext | null {
    return this.gl;
  }

  /**
   * Get the canvas element
   */
  getCanvas(): HTMLCanvasElement {
    return this.canvas;
  }

  /**
   * Get the backend name
   */
  getBackend(): string {
    return 'WebGL2';
  }

  /**
   * Destroy the renderer and release resources
   */
  destroy(): void {
    if (this.gl) {
      const ext = this.gl.getExtension('WEBGL_lose_context');
      if (ext) {
        ext.loseContext();
      }
      this.gl = null;
    }
  }
}
