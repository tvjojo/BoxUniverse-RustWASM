/**
 * Shader: GLSL shader compilation and management
 */

/**
 * Shader type
 */
export type ShaderType = 'vertex' | 'fragment';

/**
 * Shader class for GLSL shader compilation
 */
export class Shader {
  private gl: WebGL2RenderingContext;
  private program: WebGLProgram | null = null;
  private vertexShader: WebGLShader | null = null;
  private fragmentShader: WebGLShader | null = null;
  private uniformCache: Map<string, WebGLUniformLocation> = new Map();
  private attributeCache: Map<string, number> = new Map();

  /**
   * Create a new Shader
   *
   * @param gl - WebGL2 rendering context
   * @param vertexSource - Vertex shader source code
   * @param fragmentSource - Fragment shader source code
   */
  constructor(gl: WebGL2RenderingContext, vertexSource: string, fragmentSource: string) {
    this.gl = gl;
    this.compile(vertexSource, fragmentSource);
  }

  /**
   * Compile and link shaders
   *
   * @param vertexSource - Vertex shader source
   * @param fragmentSource - Fragment shader source
   */
  private compile(vertexSource: string, fragmentSource: string): void {
    // Compile vertex shader
    this.vertexShader = this.createShader(this.gl.VERTEX_SHADER, vertexSource);
    if (!this.vertexShader) {
      throw new Error('Failed to compile vertex shader');
    }

    // Compile fragment shader
    this.fragmentShader = this.createShader(this.gl.FRAGMENT_SHADER, fragmentSource);
    if (!this.fragmentShader) {
      throw new Error('Failed to compile fragment shader');
    }

    // Create program
    this.program = this.gl.createProgram();
    if (!this.program) {
      throw new Error('Failed to create shader program');
    }

    // Attach shaders
    this.gl.attachShader(this.program, this.vertexShader);
    this.gl.attachShader(this.program, this.fragmentShader);

    // Link program
    this.gl.linkProgram(this.program);

    // Check link status
    if (!this.gl.getProgramParameter(this.program, this.gl.LINK_STATUS)) {
      const info = this.gl.getProgramInfoLog(this.program);
      this.gl.deleteProgram(this.program);
      throw new Error(`Failed to link shader program: ${info}`);
    }
  }

  /**
   * Create a shader from source
   *
   * @param type - Shader type (VERTEX_SHADER or FRAGMENT_SHADER)
   * @param source - Shader source code
   * @returns Compiled shader or null
   */
  private createShader(type: number, source: string): WebGLShader | null {
    const shader = this.gl.createShader(type);
    if (!shader) return null;

    this.gl.shaderSource(shader, source);
    this.gl.compileShader(shader);

    if (!this.gl.getShaderParameter(shader, this.gl.COMPILE_STATUS)) {
      const info = this.gl.getShaderInfoLog(shader);
      this.gl.deleteShader(shader);
      throw new Error(`Failed to compile shader: ${info}`);
    }

    return shader;
  }

  /**
   * Use this shader program
   */
  use(): void {
    if (this.program) {
      this.gl.useProgram(this.program);
    }
  }

  /**
   * Get uniform location
   *
   * @param name - Uniform name
   * @returns Uniform location
   */
  getUniformLocation(name: string): WebGLUniformLocation | null {
    if (this.uniformCache.has(name)) {
      return this.uniformCache.get(name)!;
    }

    if (!this.program) return null;

    const location = this.gl.getUniformLocation(this.program, name);
    if (location) {
      this.uniformCache.set(name, location);
    }
    return location;
  }

  /**
   * Get attribute location
   *
   * @param name - Attribute name
   * @returns Attribute location
   */
  getAttribLocation(name: string): number {
    if (this.attributeCache.has(name)) {
      return this.attributeCache.get(name)!;
    }

    if (!this.program) return -1;

    const location = this.gl.getAttribLocation(this.program, name);
    this.attributeCache.set(name, location);
    return location;
  }

  /**
   * Set uniform float
   *
   * @param name - Uniform name
   * @param value - Float value
   */
  setUniform1f(name: string, value: number): void {
    const location = this.getUniformLocation(name);
    if (location) {
      this.gl.uniform1f(location, value);
    }
  }

  /**
   * Set uniform vec2
   *
   * @param name - Uniform name
   * @param x - X component
   * @param y - Y component
   */
  setUniform2f(name: string, x: number, y: number): void {
    const location = this.getUniformLocation(name);
    if (location) {
      this.gl.uniform2f(location, x, y);
    }
  }

  /**
   * Set uniform vec3
   *
   * @param name - Uniform name
   * @param x - X component
   * @param y - Y component
   * @param z - Z component
   */
  setUniform3f(name: string, x: number, y: number, z: number): void {
    const location = this.getUniformLocation(name);
    if (location) {
      this.gl.uniform3f(location, x, y, z);
    }
  }

  /**
   * Set uniform vec4
   *
   * @param name - Uniform name
   * @param x - X component
   * @param y - Y component
   * @param z - Z component
   * @param w - W component
   */
  setUniform4f(name: string, x: number, y: number, z: number, w: number): void {
    const location = this.getUniformLocation(name);
    if (location) {
      this.gl.uniform4f(location, x, y, z, w);
    }
  }

  /**
   * Set uniform integer
   *
   * @param name - Uniform name
   * @param value - Integer value
   */
  setUniform1i(name: string, value: number): void {
    const location = this.getUniformLocation(name);
    if (location) {
      this.gl.uniform1i(location, value);
    }
  }

  /**
   * Set uniform mat4
   *
   * @param name - Uniform name
   * @param matrix - 4x4 matrix (Float32Array)
   */
  setUniformMatrix4fv(name: string, matrix: Float32Array): void {
    const location = this.getUniformLocation(name);
    if (location) {
      this.gl.uniformMatrix4fv(location, false, matrix);
    }
  }

  /**
   * Set uniform mat3 (column-major normal matrix)
   *
   * @param name - Uniform name
   * @param matrix - 3x3 matrix (Float32Array)
   */
  setUniformMatrix3fv(name: string, matrix: Float32Array): void {
    const location = this.getUniformLocation(name);
    if (location) {
      this.gl.uniformMatrix3fv(location, false, matrix);
    }
  }

  /**
   * Get the shader program
   */
  getProgram(): WebGLProgram | null {
    return this.program;
  }

  /**
   * Destroy the shader
   */
  destroy(): void {
    if (this.program) {
      this.gl.deleteProgram(this.program);
      this.program = null;
    }
    if (this.vertexShader) {
      this.gl.deleteShader(this.vertexShader);
      this.vertexShader = null;
    }
    if (this.fragmentShader) {
      this.gl.deleteShader(this.fragmentShader);
      this.fragmentShader = null;
    }
    this.uniformCache.clear();
    this.attributeCache.clear();
  }
}
