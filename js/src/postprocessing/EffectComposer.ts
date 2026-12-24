/**
 * EffectComposer: Post-processing effect pipeline
 */

/**
 * Post-processing pass
 */
export interface PostPass {
  name: string;
  enabled: boolean;
  render: (input: WebGLTexture) => WebGLTexture;
}

/**
 * EffectComposer class for post-processing
 */
export class EffectComposer {
  private gl: WebGL2RenderingContext;
  private passes: PostPass[] = [];
  private framebufferA: WebGLFramebuffer | null = null;
  private framebufferB: WebGLFramebuffer | null = null;
  private textureA: WebGLTexture | null = null;
  private textureB: WebGLTexture | null = null;
  private width: number = 0;
  private height: number = 0;
  private quadVAO: WebGLVertexArrayObject | null = null;
  private quadVBO: WebGLBuffer | null = null;

  /**
   * Create a new EffectComposer
   *
   * @param gl - WebGL2 rendering context
   */
  constructor(gl: WebGL2RenderingContext) {
    this.gl = gl;
    this.initQuad();
  }

  /**
   * Initialize fullscreen quad
   */
  private initQuad(): void {
    this.quadVAO = this.gl.createVertexArray();
    this.gl.bindVertexArray(this.quadVAO);

    this.quadVBO = this.gl.createBuffer();
    this.gl.bindBuffer(this.gl.ARRAY_BUFFER, this.quadVBO);

    // Fullscreen quad vertices
    const vertices = new Float32Array([
      -1, -1, 0, 0,
       1, -1, 1, 0,
      -1,  1, 0, 1,
       1,  1, 1, 1,
    ]);

    this.gl.bufferData(this.gl.ARRAY_BUFFER, vertices, this.gl.STATIC_DRAW);

    // Position attribute
    this.gl.vertexAttribPointer(0, 2, this.gl.FLOAT, false, 16, 0);
    this.gl.enableVertexAttribArray(0);

    // TexCoord attribute
    this.gl.vertexAttribPointer(1, 2, this.gl.FLOAT, false, 16, 8);
    this.gl.enableVertexAttribArray(1);

    this.gl.bindVertexArray(null);
  }

  /**
   * Resize framebuffer textures
   *
   * @param width - Width
   * @param height - Height
   */
  resize(width: number, height: number): void {
    if (width === this.width && height === this.height) return;

    this.width = width;
    this.height = height;

    // Clean up existing framebuffers
    this.cleanupFramebuffers();

    // Create new framebuffers
    this.framebufferA = this.createFramebuffer();
    this.textureA = this.createTexture();
    this.gl.framebufferTexture2D(
      this.gl.FRAMEBUFFER,
      this.gl.COLOR_ATTACHMENT0,
      this.gl.TEXTURE_2D,
      this.textureA,
      0
    );

    this.framebufferB = this.createFramebuffer();
    this.textureB = this.createTexture();
    this.gl.framebufferTexture2D(
      this.gl.FRAMEBUFFER,
      this.gl.COLOR_ATTACHMENT0,
      this.gl.TEXTURE_2D,
      this.textureB,
      0
    );

    // Check framebuffer status
    this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, this.framebufferA);
    const status = this.gl.checkFramebufferStatus(this.gl.FRAMEBUFFER);
    if (status !== this.gl.FRAMEBUFFER_COMPLETE) {
      console.error('Framebuffer A incomplete:', status);
    }

    this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, null);
  }

  /**
   * Create framebuffer
   *
   * @returns Framebuffer
   */
  private createFramebuffer(): WebGLFramebuffer {
    const fb = this.gl.createFramebuffer();
    if (!fb) throw new Error('Failed to create framebuffer');
    return fb;
  }

  /**
   * Create texture for framebuffer
   *
   * @returns Texture
   */
  private createTexture(): WebGLTexture {
    const tex = this.gl.createTexture();
    if (!tex) throw new Error('Failed to create texture');

    this.gl.bindTexture(this.gl.TEXTURE_2D, tex);
    this.gl.texImage2D(
      this.gl.TEXTURE_2D,
      0,
      this.gl.RGBA16F,
      this.width,
      this.height,
      0,
      this.gl.RGBA,
      this.gl.FLOAT,
      null
    );
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_MIN_FILTER, this.gl.LINEAR);
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_MAG_FILTER, this.gl.LINEAR);
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_WRAP_S, this.gl.CLAMP_TO_EDGE);
    this.gl.texParameteri(this.gl.TEXTURE_2D, this.gl.TEXTURE_WRAP_T, this.gl.CLAMP_TO_EDGE);

    return tex;
  }

  /**
   * Add post-processing pass
   *
   * @param pass - Post-processing pass
   */
  addPass(pass: PostPass): void {
    this.passes.push(pass);
  }

  /**
   * Remove post-processing pass
   *
   * @param name - Pass name
   */
  removePass(name: string): void {
    this.passes = this.passes.filter(p => p.name !== name);
  }

  /**
   * Get pass by name
   *
   * @param name - Pass name
   * @returns Pass or null
   */
  getPass(name: string): PostPass | null {
    return this.passes.find(p => p.name === name) || null;
  }

  /**
   * Enable/disable pass
   *
   * @param name - Pass name
   * @param enabled - Whether pass is enabled
   */
  setPassEnabled(name: string, enabled: boolean): void {
    const pass = this.getPass(name);
    if (pass) {
      pass.enabled = enabled;
    }
  }

  /**
   * Render post-processing pipeline
   *
   * @param sceneTexture - Scene texture to process
   */
  render(sceneTexture: WebGLTexture): void {
    if (this.passes.length === 0) return;

    let inputTexture = sceneTexture;
    let readBuffer = this.framebufferA;
    let writeBuffer = this.framebufferB;
    let readTexture = this.textureA;
    let writeTexture = this.textureB;

    for (const pass of this.passes) {
      if (!pass.enabled) continue;

      // Bind write framebuffer
      this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, writeBuffer);
      this.gl.viewport(0, 0, this.width, this.height);

      // Clear
      this.gl.clearColor(0, 0, 0, 1);
      this.gl.clear(this.gl.COLOR_BUFFER_BIT);

      // Bind input texture
      this.gl.activeTexture(this.gl.TEXTURE0);
      this.gl.bindTexture(this.gl.TEXTURE_2D, inputTexture);

      // Render pass
      pass.render(inputTexture);

      // Swap buffers
      [readBuffer, writeBuffer] = [writeBuffer, readBuffer];
      [readTexture, writeTexture] = [writeTexture, readTexture];

      inputTexture = readTexture!;
    }

    // Bind default framebuffer
    this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, null);
  }

  /**
   * Render fullscreen quad
   */
  renderQuad(): void {
    this.gl.bindVertexArray(this.quadVAO);
    this.gl.drawArrays(this.gl.TRIANGLE_STRIP, 0, 4);
    this.gl.bindVertexArray(null);
  }

  /**
   * Cleanup framebuffers
   */
  private cleanupFramebuffers(): void {
    if (this.framebufferA) {
      this.gl.deleteFramebuffer(this.framebufferA);
      this.framebufferA = null;
    }
    if (this.framebufferB) {
      this.gl.deleteFramebuffer(this.framebufferB);
      this.framebufferB = null;
    }
    if (this.textureA) {
      this.gl.deleteTexture(this.textureA);
      this.textureA = null;
    }
    if (this.textureB) {
      this.gl.deleteTexture(this.textureB);
      this.textureB = null;
    }
  }

  /**
   * Destroy effect composer
   */
  destroy(): void {
    this.cleanupFramebuffers();

    if (this.quadVAO) {
      this.gl.deleteVertexArray(this.quadVAO);
      this.quadVAO = null;
    }
    if (this.quadVBO) {
      this.gl.deleteBuffer(this.quadVBO);
      this.quadVBO = null;
    }

    this.passes = [];
  }
}
