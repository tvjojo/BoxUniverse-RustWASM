/**
 * FXAAPass: Fast Approximate Anti-Aliasing
 */

import { Shader } from '../Shader.js';

/**
 * FXAA vertex shader
 */
const FXAA_VERTEX = `#version 300 es
precision highp float;

layout(location = 0) in vec2 a_position;
layout(location = 1) in vec2 a_texCoord;

out vec2 v_texCoord;

void main() {
    v_texCoord = a_texCoord;
    gl_Position = vec4(a_position, 0.0, 1.0);
}
`;

/**
 * FXAA fragment shader
 */
const FXAA_FRAGMENT = `#version 300 es
precision highp float;

in vec2 v_texCoord;

uniform sampler2D u_inputTexture;
uniform vec2 u_texelSize;

out vec4 fragColor;

// FXAA parameters
#define FXAA_REDUCE_MIN   (1.0 / 128.0)
#define FXAA_REDUCE_MUL   (1.0 / 8.0)
#define FXAA_SPAN_MAX     8.0

void main() {
    vec3 rgbNW = texture(u_inputTexture, v_texCoord + vec2(-1.0, -1.0) * u_texelSize).xyz;
    vec3 rgbNE = texture(u_inputTexture, v_texCoord + vec2( 1.0, -1.0) * u_texelSize).xyz;
    vec3 rgbSW = texture(u_inputTexture, v_texCoord + vec2(-1.0,  1.0) * u_texelSize).xyz;
    vec3 rgbSE = texture(u_inputTexture, v_texCoord + vec2( 1.0,  1.0) * u_texelSize).xyz;
    vec3 rgbM  = texture(u_inputTexture, v_texCoord).xyz;
    
    vec3 luma = vec3(0.299, 0.587, 0.114);
    float lumaNW = dot(rgbNW, luma);
    float lumaNE = dot(rgbNE, luma);
    float lumaSW = dot(rgbSW, luma);
    float lumaSE = dot(rgbSE, luma);
    float lumaM  = dot(rgbM, luma);
    
    float lumaMin = min(lumaM, min(min(lumaNW, lumaNE), min(lumaSW, lumaSE)));
    float lumaMax = max(lumaM, max(max(lumaNW, lumaNE), max(lumaSW, lumaSE)));
    
    vec2 dir;
    dir.x = -((lumaNW + lumaNE) - (lumaSW + lumaSE));
    dir.y =  ((lumaNW + lumaSW) - (lumaNE + lumaSE));
    
    float dirReduce = max((lumaNW + lumaNE + lumaSW + lumaSE) * (0.25 * FXAA_REDUCE_MUL), FXAA_REDUCE_MIN);
    float rcpDirMin = 1.0 / (min(abs(dir.x), abs(dir.y)) + dirReduce);
    dir = min(vec2(FXAA_SPAN_MAX), max(vec2(-FXAA_SPAN_MAX), dir * rcpDirMin)) * u_texelSize;
    
    vec3 rgbA = 0.5 * (
        texture(u_inputTexture, v_texCoord + dir * (1.0 / 3.0 - 0.5)).xyz +
        texture(u_inputTexture, v_texCoord + dir * (2.0 / 3.0 - 0.5)).xyz);
    vec3 rgbB = rgbA * 0.5 + 0.25 * (
        texture(u_inputTexture, v_texCoord + dir * -0.5).xyz +
        texture(u_inputTexture, v_texCoord + dir *  0.5).xyz);
    
    float lumaB = dot(rgbB, luma);
    
    if (lumaB < lumaMin || lumaB > lumaMax) {
        fragColor = vec4(rgbA, 1.0);
    } else {
        fragColor = vec4(rgbB, 1.0);
    }
}
`;

/**
 * FXAAPass class for anti-aliasing
 */
export class FXAAPass {
  private gl: WebGL2RenderingContext;
  private shader: Shader | null = null;
  private enabled: boolean = true;
  private name: string = 'fxaa';

  /**
   * Create a new FXAAPass
   *
   * @param gl - WebGL2 rendering context
   */
  constructor(gl: WebGL2RenderingContext) {
    this.gl = gl;
    this.initShader();
  }

  /**
   * Initialize shader
   */
  private initShader(): void {
    try {
      this.shader = new Shader(this.gl, FXAA_VERTEX, FXAA_FRAGMENT);
    } catch (e) {
      console.error('Failed to initialize FXAA shader:', e);
    }
  }

  /**
   * Enable/disable FXAA
   *
   * @param enabled - Whether FXAA is enabled
   */
  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
  }

  /**
   * Check if FXAA is enabled
   */
  isEnabled(): boolean {
    return this.enabled;
  }

  /**
   * Get pass name
   */
  getName(): string {
    return this.name;
  }

  /**
   * Render FXAA pass
   *
   * @param inputTexture - Input texture
   * @returns Processed texture
   */
  render(inputTexture: WebGLTexture): WebGLTexture {
    if (!this.enabled || !this.shader) return inputTexture;

    this.shader.use();

    // Set uniforms
    this.shader.setUniform1i('u_inputTexture', 0);
    this.shader.setUniform2f('u_texelSize', 1.0 / this.gl.drawingBufferWidth, 1.0 / this.gl.drawingBufferHeight);

    // Render fullscreen quad
    // TODO: Implement quad rendering

    return inputTexture;
  }

  /**
   * Destroy FXAA pass
   */
  destroy(): void {
    if (this.shader) {
      this.shader.destroy();
      this.shader = null;
    }
  }
}
