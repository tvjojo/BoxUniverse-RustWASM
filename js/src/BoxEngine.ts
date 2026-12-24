/**
 * BoxEngine: Main engine class
 */

import { Scene } from './Scene.js';
import { Camera } from './Camera.js';
import { Renderer } from './Renderer.js';
import { WebGLRenderer } from './WebGLRenderer.js';
import { Texture } from './Texture.js';
import { EngineOptions } from './types.js';

/**
 * BoxEngine main class
 *
 * @example
 * ```typescript
 * import { BoxEngine } from '@boxuniverse/boxengine';
 *
 * const engine = new BoxEngine('canvas3d');
 * await engine.initialize();
 *
 * const scene = engine.createScene();
 * const camera = scene.createCamera();
 *
 * function animate() {
 *   engine.render();
 *   requestAnimationFrame(animate);
 * }
 * animate();
 * ```
 */
export class BoxEngine {
  private canvasId: string;
  private canvas: HTMLCanvasElement | null = null;
  private renderer: Renderer | null = null;
  private webglRenderer: WebGLRenderer | null = null;
  private scenes: Map<string, Scene> = new Map();
  private activeScene: Scene | null = null;
  private options: EngineOptions;
  private initialized = false;
  private animationFrameId: number | null = null;
  private useWebGL: boolean = false;

  /**
   * Create a new BoxEngine instance
   *
   * @param canvasId - The ID of the canvas element
   * @param options - Engine configuration options
   */
  constructor(canvasId: string, options: EngineOptions = {}) {
    this.canvasId = canvasId;
    this.options = {
      backend: 'auto',
      antialias: true,
      alpha: false,
      pixelRatio: window.devicePixelRatio || 1,
      debug: false,
      maxFps: 60,
      ...options,
    };
  }

  /**
   * Initialize the engine
   */
  async initialize(): Promise<void> {
    if (this.initialized) {
      console.warn('BoxEngine already initialized');
      return;
    }

    // Get canvas element
    this.canvas = document.getElementById(this.canvasId) as HTMLCanvasElement;
    if (!this.canvas) {
      throw new Error(`Canvas element with id '${this.canvasId}' not found`);
    }

    // Try to create WebGL2 renderer first
    try {
      this.webglRenderer = new WebGLRenderer(this.canvas, this.options);
      this.renderer = this.webglRenderer;
      this.useWebGL = true;
      console.log('Using WebGL2 renderer');
    } catch (e) {
      console.warn('WebGL2 not available, falling back to Canvas 2D');
      this.renderer = new Renderer(this.canvas, this.options);
      this.useWebGL = false;
    }

    // Set up resize observer
    this.setupResizeObserver();

    // Set initial size immediately
    if (this.canvas) {
      try {
        // Force CSS size to fill container
        this.canvas.style.width = '100%';
        this.canvas.style.height = '100%';
        
        // Get the actual display size
        const rect = this.canvas.getBoundingClientRect();
        console.log('Canvas rect:', rect.width, rect.height);
        
        if (rect.width > 0 && rect.height > 0) {
          this.resize(rect.width, rect.height);
          console.log('Canvas after resize:', this.canvas.width, this.canvas.height);
        } else {
          this.resize(window.innerWidth, window.innerHeight);
          console.log('Canvas after resize (fallback):', this.canvas.width, this.canvas.height);
        }
      } catch (e) {
        console.error('Resize error:', e);
      }
    }

    this.initialized = true;
    (BoxEngine as unknown as { lastInstance: BoxEngine }).lastInstance = this;
    console.log('BoxEngine initialized');
  }

  /**
   * Set up resize observer for canvas
   */
  private setupResizeObserver(): void {
    if (!this.canvas) return;

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const { width, height } = entry.contentRect;
        this.resize(width, height);
      }
    });

    observer.observe(this.canvas);
  }

  /**
   * Create a new scene
   *
   * @param name - Scene name
   * @returns The created scene
   */
  createScene(name: string = 'default'): Scene {
    const scene = new Scene(name);
    this.scenes.set(name, scene);

    if (!this.activeScene) {
      this.activeScene = scene;
    }

    return scene;
  }

  /**
   * Get a scene by name
   *
   * @param name - Scene name
   * @returns The scene, or null if not found
   */
  getScene(name: string): Scene | null {
    return this.scenes.get(name) || null;
  }

  /**
   * Set the active scene
   *
   * @param name - Scene name
   */
  setActiveScene(name: string): void {
    const scene = this.scenes.get(name);
    if (!scene) {
      throw new Error(`Scene '${name}' not found`);
    }
    this.activeScene = scene;
  }

  /**
   * Get the active scene
   *
   * @returns The active scene, or null if no scene is active
   */
  getActiveScene(): Scene | null {
    return this.activeScene;
  }

  /**
   * Render a frame
   */
  render(): void {
    if (!this.initialized || !this.renderer) {
      console.warn('BoxEngine not initialized');
      return;
    }

    // Clear the screen
    this.renderer.clear(0.0, 0.0, 0.0, 1.0);

    // Render active scene
    if (this.activeScene) {
      if (this.useWebGL && this.webglRenderer) {
        // Use WebGL renderer
        const camera = this.activeScene.getActiveCamera();
        if (camera) {
          // Update camera projection with current aspect ratio
          if (this.canvas) {
            const aspect = this.canvas.width / this.canvas.height;
            camera.updateProjection(aspect);
          }
          this.webglRenderer.setCamera(camera);
        }
        this.webglRenderer.setLights(this.activeScene.getLights());
        this.activeScene.renderWebGL(this.webglRenderer);
      } else {
        // Use Canvas 2D renderer
        this.activeScene.render(this.renderer);
      }
    }

    // Present the frame
    this.renderer.present();
  }

  /**
   * Start the render loop
   *
   * @param callback - Optional callback called each frame
   */
  startRenderLoop(callback?: (time: number) => void): void {
    const animate = (time: number) => {
      this.render();
      callback?.(time);
      this.animationFrameId = requestAnimationFrame(animate);
    };

    this.animationFrameId = requestAnimationFrame(animate);
  }

  /**
   * Stop the render loop
   */
  stopRenderLoop(): void {
    if (this.animationFrameId !== null) {
      cancelAnimationFrame(this.animationFrameId);
      this.animationFrameId = null;
    }
  }

  /**
   * Resize the renderer
   *
   * @param width - New width in pixels
   * @param height - New height in pixels
   */
  resize(width: number, height: number): void {
    console.log('BoxEngine.resize called with:', width, height, 'renderer:', !!this.renderer);
    if (!this.renderer) return;

    const pixelRatio = this.options.pixelRatio || 1;
    const actualWidth = Math.floor(width * pixelRatio);
    const actualHeight = Math.floor(height * pixelRatio);
    console.log('BoxEngine.resize actual:', actualWidth, actualHeight);

    this.renderer.resize(actualWidth, actualHeight);
  }

  /**
   * Get the renderer
   *
   * @returns The renderer instance
   */
  getRenderer(): Renderer | null {
    return this.renderer;
  }

  /**
   * Get the canvas element
   *
   * @returns The canvas element
   */
  getCanvas(): HTMLCanvasElement | null {
    return this.canvas;
  }

  /**
   * Check if the engine is initialized
   *
   * @returns True if initialized
   */
  isInitialized(): boolean {
    return this.initialized;
  }

  /**
   * Get engine options
   *
   * @returns The engine options
   */
  getOptions(): EngineOptions {
    return { ...this.options };
  }

  /**
   * Check if using WebGL renderer
   *
   * @returns True if using WebGL
   */
  isUsingWebGL(): boolean {
    return this.useWebGL;
  }

  /**
   * Get the WebGL renderer (if available)
   *
   * @returns WebGL renderer or null
   */
  getWebGLRenderer(): WebGLRenderer | null {
    return this.webglRenderer;
  }

  /**
   * Enable/disable the directional shadow map on the legacy TypeScript path.
   */
  setShadowsEnabled(enabled: boolean): this {
    this.webglRenderer?.setShadowsEnabled(enabled);
    return this;
  }

  /**
   * Enable/disable Cook-Torrance GGX PBR on the legacy TypeScript path.
   */
  setPbrEnabled(enabled: boolean): this {
    this.webglRenderer?.setPbrEnabled(enabled);
    return this;
  }

  /** Resize the directional shadow map (256–2048). */
  setShadowMapSize(size: number): this {
    this.webglRenderer?.setShadowMapSize(size);
    return this;
  }

  /** Set the slope-scaled shadow bias. */
  setShadowBias(bias: number): this {
    this.webglRenderer?.setShadowBias(bias);
    return this;
  }

  /** Create a GPU-backed texture without exposing the WebGL context. */
  createTexture(): Texture | null {
    return this.webglRenderer?.createTexture() ?? null;
  }

  /** Diagnostics for the PBR/shadow pipeline. */
  getShadowStats(): {
    enabled: boolean;
    size: number;
    bias: number;
    lightIndex: number;
    passes: number;
    hasPbr: boolean;
    boundTextures: number;
  } {
    return this.webglRenderer?.getShadowStats() ?? {
      enabled: false,
      size: 0,
      bias: 0,
      lightIndex: -1,
      passes: 0,
      hasPbr: false,
      boundTextures: 0,
    };
  }

  /** Which PBR material map slots have real textures bound in the last frame. */
  getTextureStats(): { boundTextures: number; slots: Record<string, boolean> } {
    return this.webglRenderer?.getTextureStats() ?? {
      boundTextures: 0,
      slots: {
        albedo: false,
        normal: false,
        roughness: false,
        metallic: false,
        emissive: false,
        occlusion: false,
      },
    };
  }

  /**
   * Destroy the engine and release resources
   */
  destroy(): void {
    this.stopRenderLoop();

    // Destroy all scenes
    for (const scene of this.scenes.values()) {
      scene.destroy();
    }
    this.scenes.clear();
    this.activeScene = null;

    // Destroy WebGL renderer
    if (this.webglRenderer) {
      this.webglRenderer.destroy();
      this.webglRenderer = null;
    }

    // Destroy base renderer
    if (this.renderer && this.renderer !== this.webglRenderer) {
      this.renderer.destroy();
      this.renderer = null;
    }

    this.canvas = null;
    this.initialized = false;

    console.log('BoxEngine destroyed');
  }
}
