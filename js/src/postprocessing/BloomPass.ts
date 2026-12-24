/**
 * BloomPass: Bloom post-processing effect
 */

import { Shader } from '../Shader.js';

/**
 * Bloom pass vertex shader
 */
const BLOOM_VERTEX = `#version 300 es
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
 * Bloom pass fragment shader
 */
const BLOOM_FRAGMENT = `#version 300 es
precision highp float;

in vec2 v_texCoord;

uniform sampler2D u_inputTexture;
uniform vec2 u_texelSize;
uniform float u_threshold;
uniform float u_intensity;

out vec4 fragColor;

void main() {
    vec4 color = texture(u_inputTexture, v_texCoord);
    
    // Extract bright areas
    float brightness = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    vec3 brightColor = color.rgb * smoothstep(u_threshold - 0.1, u_threshold + 0.1, brightness);
    
    fragColor = vec4(brightColor * u_intensity, 1.0);
}
`;

/**
 * Blur pass fragment shader
 */
const BLUR_FRAGMENT = `#version 300 es
precision highp float;

in vec2 v_texCoord;

uniform sampler2D u_inputTexture;
uniform vec2 u_texelSize;
uniform vec2 u_direction;

out vec4 fragColor;

void main() {
    vec4 result = vec4(0.0);
    
    // 9-tap Gaussian blur
    float weights[5] = float[](0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
    
    result += texture(u_inputTexture, v_texCoord) * weights[0];
    
    for (int i = 1; i < 5; i++) {
        vec2 offset = u_direction * u_texelSize * float(i);
        result += texture(u_inputTexture, v_texCoord + offset) * weights[i];
        result += texture(u_inputTexture, v_texCoord - offset) * weights[i];
    }
    
    fragColor = result;
}
`;

/**
 * Combine pass fragment shader
 */
const COMBINE_FRAGMENT = `#version 300 es
precision highp float;

in vec2 v_texCoord;

uniform sampler2D u_sceneTexture;
uniform sampler2D u_bloomTexture;
uniform float u_bloomStrength;

out vec4 fragColor;

void main() {
    vec4 sceneColor = texture(u_sceneTexture, v_texCoord);
    vec4 bloomColor = texture(u_bloomTexture, v_texCoord);
    
    // Add bloom to scene
    vec3 result = sceneColor.rgb + bloomColor.rgb * u_bloomStrength;
    
    // Tone mapping (ACES approx)
    result = result / (result + vec3(1.0));
    
    // Gamma correction
    result = pow(result, vec3(1.0 / 2.2));
    
    fragColor = vec4(result, 1.0);
}
`;

/**
 * BloomPass class for bloom post-processing
 */
export class BloomPass {
  private gl: WebGL2RenderingContext;
  private bloomShader: Shader | null = null;
  private blurShader: Shader | null = null;
  private combineShader: Shader | null = null;
  private threshold: number = 0.8;
  private intensity: number = 1.0;
  private bloomStrength: number = 0.5;
  private enabled: boolean = true;
  private name: string = 'bloom';

  /**
   * Create a new BloomPass
   *
   * @param gl - WebGL2 rendering context
   */
  constructor(gl: WebGL2RenderingContext) {
    this.gl = gl;
    this.initShaders();
  }

  /**
   * Initialize shaders
   */
  private initShaders(): void {
    try {
      this.bloomShader = new Shader(this.gl, BLOOM_VERTEX, BLOOM_FRAGMENT);
      this.blurShader = new Shader(this.gl, BLOOM_VERTEX, BLUR_FRAGMENT);
      this.combineShader = new Shader(this.gl, BLOOM_VERTEX, COMBINE_FRAGMENT);
    } catch (e) {
      console.error('Failed to initialize bloom shaders:', e);
    }
  }

  /**
   * Set bloom threshold
   *
   * @param threshold - Brightness threshold (0-1)
   */
  setThreshold(threshold: number): void {
    this.threshold = Math.max(0, Math.min(1, threshold));
  }

  /**
   * Get bloom threshold
   */
  getThreshold(): number {
    return this.threshold;
  }

  /**
   * Set bloom intensity
   *
   * @param intensity - Bloom intensity
   */
  setIntensity(intensity: number): void {
    this.intensity = Math.max(0, Math.min(10, intensity));
  }

  /**
   * Get bloom intensity
   */
  getIntensity(): number {
    return this.intensity;
  }

  /**
   * Set bloom strength
   *
   * @param strength - Bloom strength
   */
  setBloomStrength(strength: number): void {
    this.bloomStrength = Math.max(0, Math.min(2, strength));
  }

  /**
   * Get bloom strength
   */
  getBloomStrength(): number {
    return this.bloomStrength;
  }

  /**
   * Enable/disable bloom
   *
   * @param enabled - Whether bloom is enabled
   */
  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
  }

  /**
   * Check if bloom is enabled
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
   * Render bloom pass
   *
   * @param inputTexture - Input texture
   * @returns Processed texture
   */
  render(inputTexture: WebGLTexture): WebGLTexture {
    if (!this.enabled || !this.bloomShader) return inputTexture;

    // TODO: Implement multi-pass bloom rendering
    // This is a simplified version - full implementation would require
    // multiple framebuffers for downsampling and upsampling

    return inputTexture;
  }

  /**
   * Destroy bloom pass
   */
  destroy(): void {
    if (this.bloomShader) {
      this.bloomShader.destroy();
      this.bloomShader = null;
    }
    if (this.blurShader) {
      this.blurShader.destroy();
      this.blurShader = null;
    }
    if (this.combineShader) {
      this.combineShader.destroy();
      this.combineShader = null;
    }
  }
}
