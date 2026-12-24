/**
 * WebGLRenderer: WebGL2 rendering implementation
 *
 * The legacy TypeScript path supports Cook-Torrance GGX PBR with multi-light
 * shading and a 1024² directional shadow map (3×3 PCF). GL stays confined to
 * this file and the other legacy-island modules; new features belong in the
 * Rust WebGL2 renderer.
 */

import { Renderer } from './Renderer.js';
import { Shader } from './Shader.js';
import { ShaderSources } from './shaders/index.js';
import { Geometry } from './Geometry.js';
import { Material } from './Material.js';
import { Color } from './math/Color.js';
import { Mat4 } from './math/Mat4.js';
import { Light } from './Light.js';
import { Camera } from './Camera.js';
import { Mesh } from './Mesh.js';
import { Texture } from './Texture.js';

/**
 * Mesh data for GPU rendering
 */
interface MeshData {
  mesh: Mesh;
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  ebo: WebGLBuffer;
  indexCount: number;
  material: Material;
  geometry: Geometry;
}

interface GeometryBuffers {
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  ebo: WebGLBuffer;
  indexCount: number;
}

const MAX_LIGHTS = 8;
const DEFAULT_SHADOW_SIZE = 1024;
/** Above this many meshes the extra shadow depth pass would stall the main thread. */
const MAX_SHADOW_CASTERS = 1024;

/** Column-major inverse-transpose of the upper-left 3×3 of a column-major mat4. */
function normalMatrixFromModel(e: Float32Array): Float32Array {
  const a00 = e[0], a01 = e[4], a02 = e[8];
  const a10 = e[1], a11 = e[5], a12 = e[9];
  const a20 = e[2], a21 = e[6], a22 = e[10];

  const c00 = a11 * a22 - a12 * a21;
  const c01 = -(a10 * a22 - a12 * a20);
  const c02 = a10 * a21 - a11 * a20;
  const c10 = -(a01 * a22 - a02 * a21);
  const c11 = a00 * a22 - a02 * a20;
  const c12 = -(a00 * a21 - a01 * a20);
  const c20 = a01 * a12 - a02 * a11;
  const c21 = -(a00 * a12 - a02 * a10);
  const c22 = a00 * a11 - a01 * a10;

  const det = a00 * c00 + a01 * c01 + a02 * c02;
  if (Math.abs(det) < 1e-8) {
    return new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]);
  }
  const invDet = 1 / det;
  return new Float32Array([
    c00 * invDet, c01 * invDet, c02 * invDet,
    c10 * invDet, c11 * invDet, c12 * invDet,
    c20 * invDet, c21 * invDet, c22 * invDet,
  ]);
}

/** Compute smooth per-vertex normals for a geometry that did not provide them. */
function fallbackNormals(geometry: Geometry): Float32Array {
  const vertices = geometry.getVertices();
  const indices = geometry.getIndices();
  const normals = new Float32Array(vertices.length);
  for (let i = 0; i + 2 < indices.length; i += 3) {
    const i0 = indices[i] * 3, i1 = indices[i + 1] * 3, i2 = indices[i + 2] * 3;
    const ux = vertices[i1] - vertices[i0];
    const uy = vertices[i1 + 1] - vertices[i0 + 1];
    const uz = vertices[i1 + 2] - vertices[i0 + 2];
    const vx = vertices[i2] - vertices[i0];
    const vy = vertices[i2 + 1] - vertices[i0 + 1];
    const vz = vertices[i2 + 2] - vertices[i0 + 2];
    const nx = uy * vz - uz * vy;
    const ny = uz * vx - ux * vz;
    const nz = ux * vy - uy * vx;
    for (const idx of [i0, i1, i2]) {
      normals[idx] += nx;
      normals[idx + 1] += ny;
      normals[idx + 2] += nz;
    }
  }
  for (let i = 0; i < normals.length; i += 3) {
    const len = Math.hypot(normals[i], normals[i + 1], normals[i + 2]) || 1;
    normals[i] /= len;
    normals[i + 1] /= len;
    normals[i + 2] /= len;
  }
  return normals;
}

/**
 * WebGL2 renderer implementation
 */
export class WebGLRenderer extends Renderer {
  private basicShader: Shader | null = null;
  private phongShader: Shader | null = null;
  private pbrShader: Shader | null = null;
  private shadowShader: Shader | null = null;
  private meshDataMap: WeakMap<Mesh, MeshData> = new WeakMap();
  private geometryMap: WeakMap<Geometry, GeometryBuffers> = new WeakMap();
  private lights: Light[] = [];
  private camera: Camera | null = null;

  private pbrEnabled = true;
  private shadowsEnabled = true;
  private shadowSize = DEFAULT_SHADOW_SIZE;
  private shadowBias = 0.002;
  private shadowTexture: WebGLTexture | null = null;
  private shadowFBO: WebGLFramebuffer | null = null;
  private whiteTexture: WebGLTexture | null = null;
  private flatNormalTexture: WebGLTexture | null = null;
  private lightViewProj: Float32Array = new Float32Array(16);
  private shadowLightIndex = -1;
  private shadowPasses = 0;
  private boundTextures: Set<WebGLTexture> = new Set();
  private boundMapSlots: Set<string> = new Set();

  /**
   * Create a new WebGLRenderer
   *
   * @param canvas - The canvas element
   * @param options - Engine options
   */
  constructor(canvas: HTMLCanvasElement, options: any = {}) {
    super(canvas, options);

    if (!this.gl) {
      throw new Error('WebGL2 context not available');
    }

    this.initShaders();
    this.initShadowMap();
    this.initWhiteTexture();
    this.initFlatNormalTexture();
    this.initDefaultState();
  }

  /** Create a 1×1 fallback texture with the given RGBA bytes. */
  private initFallbackTexture(pixels: Uint8Array): WebGLTexture | null {
    const gl = this.gl;
    if (!gl) return null;
    const tex = gl.createTexture();
    if (!tex) return null;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    gl.bindTexture(gl.TEXTURE_2D, null);
    return tex;
  }

  /** 1×1 opaque white fallback for albedo, MR, emissive and occlusion maps. */
  private initWhiteTexture(): void {
    this.whiteTexture = this.initFallbackTexture(new Uint8Array([255, 255, 255, 255]));
  }

  /** 1×1 flat tangent-space normal (0, 0, 1) encoded as RGB (128, 128, 255). */
  private initFlatNormalTexture(): void {
    this.flatNormalTexture = this.initFallbackTexture(new Uint8Array([128, 128, 255, 255]));
  }

  /** Create a GPU-backed texture without exposing the WebGL context to demo pages. */
  createTexture(): Texture | null {
    return this.gl ? new Texture(this.gl) : null;
  }

  /**
   * Initialize shaders (PBR + shadow depth with graceful fallback)
   */
  private initShaders(): void {
    if (!this.gl) return;
    const gl = this.gl;

    const basic = ShaderSources.meshBasic;
    const phong = ShaderSources.meshPhong;

    this.basicShader = new Shader(gl, basic.vertex, basic.fragment);
    this.phongShader = new Shader(gl, phong.vertex, phong.fragment);

    try {
      const pbr = ShaderSources.meshPbr;
      this.pbrShader = new Shader(gl, pbr.vertex, pbr.fragment);
    } catch (e) {
      console.warn('PBR shader unavailable, falling back to Phong:', e);
      this.pbrShader = null;
    }

    try {
      const depth = ShaderSources.shadowDepth;
      this.shadowShader = new Shader(gl, depth.vertex, depth.fragment);
    } catch (e) {
      console.warn('Shadow depth shader unavailable:', e);
      this.shadowShader = null;
    }
  }

  /**
   * Initialize the directional-light shadow map (depth texture + FBO)
   */
  private initShadowMap(): void {
    const gl = this.gl;
    if (!gl || !this.shadowShader) return;

    this.releaseShadowMap();

    const size = Math.max(256, Math.min(2048, this.shadowSize));
    const tex = gl.createTexture();
    const fbo = gl.createFramebuffer();
    if (!tex || !fbo) {
      this.releaseShadowMap();
      return;
    }

    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, size, size, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);

    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, tex, 0);
    gl.drawBuffers([gl.NONE]);
    gl.readBuffer(gl.NONE);

    const status = gl.checkFramebufferStatus(gl.FRAMEBUFFER);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.bindTexture(gl.TEXTURE_2D, null);

    if (status !== gl.FRAMEBUFFER_COMPLETE) {
      gl.deleteFramebuffer(fbo);
      gl.deleteTexture(tex);
      this.shadowFBO = null;
      this.shadowTexture = null;
      return;
    }

    this.shadowFBO = fbo;
    this.shadowTexture = tex;
    this.shadowSize = size;
  }

  private releaseShadowMap(): void {
    const gl = this.gl;
    if (gl && this.shadowFBO) gl.deleteFramebuffer(this.shadowFBO);
    if (gl && this.shadowTexture) gl.deleteTexture(this.shadowTexture);
    this.shadowFBO = null;
    this.shadowTexture = null;
  }

  /**
   * Initialize default WebGL state
   */
  private initDefaultState(): void {
    if (!this.gl) return;
    this.gl.enable(this.gl.DEPTH_TEST);
    this.gl.depthFunc(this.gl.LEQUAL);
    this.gl.enable(this.gl.CULL_FACE);
    this.gl.cullFace(this.gl.BACK);
    this.gl.enable(this.gl.BLEND);
    this.gl.blendFunc(this.gl.SRC_ALPHA, this.gl.ONE_MINUS_SRC_ALPHA);
    this.gl.clearColor(0.0, 0.0, 0.0, 1.0);
  }

  /** Enable/disable PBR shading. */
  setPbrEnabled(enabled: boolean): void {
    this.pbrEnabled = enabled;
  }

  isPbrEnabled(): boolean {
    return this.pbrEnabled && this.pbrShader !== null;
  }

  /** Enable/disable directional shadow mapping. */
  setShadowsEnabled(enabled: boolean): void {
    this.shadowsEnabled = enabled;
  }

  isShadowsEnabled(): boolean {
    return this.shadowsEnabled && this.shadowFBO !== null && this.shadowShader !== null;
  }

  /** Resize the shadow map (recreates the depth texture). */
  setShadowMapSize(size: number): void {
    const next = Math.max(256, Math.min(2048, Math.floor(size)));
    if (next === this.shadowSize && this.shadowTexture) return;
    this.shadowSize = next;
    this.initShadowMap();
  }

  getShadowMapSize(): number {
    return this.shadowSize;
  }

  setShadowBias(bias: number): void {
    this.shadowBias = Math.max(0, bias);
  }

  /** Observability for tests and diagnostics. */
  getShadowStats(): {
    enabled: boolean;
    size: number;
    bias: number;
    lightIndex: number;
    passes: number;
    hasPbr: boolean;
    boundTextures: number;
  } {
    return {
      enabled: this.isShadowsEnabled(),
      size: this.shadowSize,
      bias: this.shadowBias,
      lightIndex: this.shadowLightIndex,
      passes: this.shadowPasses,
      hasPbr: this.pbrShader !== null,
      boundTextures: this.boundTextures.size,
    };
  }

  /** Which PBR map slots had real (non-fallback) textures bound in the last frame. */
  getTextureStats(): {
    boundTextures: number;
    slots: Record<string, boolean>;
  } {
    const slots: Record<string, boolean> = {};
    for (const name of ['albedo', 'normal', 'roughness', 'metallic', 'emissive', 'occlusion']) {
      slots[name] = this.boundMapSlots.has(name);
    }
    return { boundTextures: this.boundTextures.size, slots };
  }

  /**
   * Bind one material texture slot (real texture or neutral fallback) and set
   * its presence flag plus per-slot UV transform.
   */
  private bindMaterialTexture(
    shader: Shader,
    unit: number,
    texture: Texture | null,
    samplerUniform: string,
    flagUniform: string,
    uvUniform: string,
    fallback: WebGLTexture | null,
    slotName: string,
  ): void {
    if (!this.gl || !fallback) return;
    const gpuTexture = texture?.getTexture() ?? null;
    const [repeatU, repeatV] = texture ? texture.getRepeat() : [1, 1];
    const [offsetU, offsetV] = texture ? texture.getOffset() : [0, 0];
    shader.setUniform1i(flagUniform, gpuTexture ? 1 : 0);
    shader.setUniform4f(uvUniform, repeatU, repeatV, offsetU, offsetV);
    this.gl.activeTexture(this.gl.TEXTURE0 + unit);
    this.gl.bindTexture(this.gl.TEXTURE_2D, gpuTexture ?? fallback);
    shader.setUniform1i(samplerUniform, unit);
    if (gpuTexture) {
      this.boundTextures.add(gpuTexture);
      this.boundMapSlots.add(slotName);
    }
  }

  /**
   * Set camera for rendering
   *
   * @param camera - Camera to use
   */
  setCamera(camera: Camera): void {
    this.camera = camera;
  }

  /**
   * Set lights for rendering
   *
   * @param lights - Array of lights
   */
  setLights(lights: Light[]): void {
    this.lights = lights;
  }

  /**
   * Create mesh data for GPU rendering
   *
   * @param mesh - Mesh to create data for
   * @param geometry - Geometry data
   * @param material - Material to use
   * @returns MeshData
   */
  /** Upload (and cache) GPU buffers per Geometry so meshes can share a VAO. */
  private getGeometryBuffers(geometry: Geometry): GeometryBuffers {
    const cached = this.geometryMap.get(geometry);
    if (cached) return cached;
    if (!this.gl) throw new Error('WebGL2 context not available');
    const gl = this.gl;

    // Create VAO
    const vao = gl.createVertexArray();
    if (!vao) throw new Error('Failed to create VAO');

    gl.bindVertexArray(vao);

    // Create VBO for vertices
    const vbo = gl.createBuffer();
    if (!vbo) throw new Error('Failed to create VBO');

    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, geometry.getVertices(), gl.STATIC_DRAW);

    // Create EBO for indices
    const ebo = gl.createBuffer();
    if (!ebo) throw new Error('Failed to create EBO');

    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ebo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, geometry.getIndices(), gl.STATIC_DRAW);

    // Set vertex attributes
    const vertexSize = 3 * Float32Array.BYTES_PER_ELEMENT;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, vertexSize, 0);

    // Normals (generate fallback normals if the geometry omitted them)
    let normals = geometry.getNormals();
    if (normals.length !== geometry.getVertices().length) {
      normals = fallbackNormals(geometry);
    }
    const normalBuffer = gl.createBuffer();
    if (normalBuffer) {
      gl.bindBuffer(gl.ARRAY_BUFFER, normalBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, normals, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(1);
      gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 3 * Float32Array.BYTES_PER_ELEMENT, 0);
    }

    // Set UV attributes if available
    const uvs = geometry.getUVs();
    if (uvs.length > 0) {
      const uvBuffer = gl.createBuffer();
      if (uvBuffer) {
        gl.bindBuffer(gl.ARRAY_BUFFER, uvBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, uvs, gl.STATIC_DRAW);
        gl.enableVertexAttribArray(2);
        gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 2 * Float32Array.BYTES_PER_ELEMENT, 0);
      }
    }

    gl.bindVertexArray(null);

    const buffers: GeometryBuffers = {
      vao,
      vbo,
      ebo,
      indexCount: geometry.getIndices().length,
    };
    this.geometryMap.set(geometry, buffers);
    return buffers;
  }

  createMeshData(mesh: Mesh, geometry: Geometry, material: Material): MeshData {
    const buffers = this.getGeometryBuffers(geometry);
    const meshData: MeshData = {
      mesh,
      vao: buffers.vao,
      vbo: buffers.vbo,
      ebo: buffers.ebo,
      indexCount: buffers.indexCount,
      material,
      geometry,
    };
    this.meshDataMap.set(mesh, meshData);
    return meshData;
  }

  /** Lights that participate in the direct-lighting arrays (ambient is separate). */
  private effectiveLights(): Light[] {
    return this.lights.filter((light) => light.getType() !== 'ambient');
  }

  /** Choose the directional light that owns the shadow map. */
  private selectShadowLight(): number {
    const lights = this.effectiveLights();
    let firstDirectional = -1;
    let hasExplicit = false;
    for (let i = 0; i < lights.length && i < MAX_LIGHTS; i++) {
      const light = lights[i];
      if (light.getType() !== 'directional') continue;
      if (light.isCastShadowExplicit()) hasExplicit = true;
      if (firstDirectional < 0) firstDirectional = i;
    }
    // Historical demos rarely call setCastShadow: honour explicit settings,
    // otherwise default to the first directional light.
    if (!hasExplicit) return firstDirectional;
    for (let i = 0; i < lights.length && i < MAX_LIGHTS; i++) {
      const light = lights[i];
      if (light.getType() === 'directional' && light.isCastShadow()) return i;
    }
    return -1;
  }

  /**
   * Surface→light vector for a directional light.
   *
   * Historical examples use both conventions: `setDirection(-1, -2, -1)` for
   * the light travel direction and `setDirection(0.5, 1, 0.3)` for the vector
   * pointing at the sun. Normalise both to an upward light vector.
   */
  private directionalSurfaceToLight(light: Light): { x: number; y: number; z: number } {
    const dir = light.getDirection();
    const len = Math.hypot(dir.x, dir.y, dir.z) || 1;
    const sign = dir.y > 0 ? 1 : -1;
    return {
      x: (sign * dir.x) / len,
      y: (sign * dir.y) / len,
      z: (sign * dir.z) / len,
    };
  }

  /** Fit an orthographic light frustum around all visible shadow casters. */
  private computeLightViewProj(meshes: Mesh[], light: Light): void {
    let minX = Infinity, minY = Infinity, minZ = Infinity;
    let maxX = -Infinity, maxY = -Infinity, maxZ = -Infinity;

    const transformPoint = (e: Float32Array, x: number, y: number, z: number) => ({
      x: e[0] * x + e[4] * y + e[8] * z + e[12],
      y: e[1] * x + e[5] * y + e[9] * z + e[13],
      z: e[2] * x + e[6] * y + e[10] * z + e[14],
    });

    for (const mesh of meshes) {
      if (!mesh.isVisible() || !mesh.isCastShadow()) continue;
      const geometry = mesh.getGeometry();
      if (!geometry) continue;
      const e = mesh.getModelMatrix().toArray();
      const verts = geometry.getVertices();
      const stride = Math.max(1, Math.floor(verts.length / 3 / 512));
      for (let v = 0; v + 2 < verts.length; v += 3 * stride) {
        const p = transformPoint(e, verts[v], verts[v + 1], verts[v + 2]);
        if (p.x < minX) minX = p.x;
        if (p.y < minY) minY = p.y;
        if (p.z < minZ) minZ = p.z;
        if (p.x > maxX) maxX = p.x;
        if (p.y > maxY) maxY = p.y;
        if (p.z > maxZ) maxZ = p.z;
      }
    }

    if (!Number.isFinite(minX)) {
      minX = minY = minZ = -1;
      maxX = maxY = maxZ = 1;
    }

    const cx = (minX + maxX) * 0.5;
    const cy = (minY + maxY) * 0.5;
    const cz = (minZ + maxZ) * 0.5;
    const radius = Math.max(1, 0.5 * Math.hypot(maxX - minX, maxY - minY, maxZ - minZ));

    const toLight = this.directionalSurfaceToLight(light);
    const dist = radius * 2 + 5;
    const eye = {
      x: cx + toLight.x * dist,
      y: cy + toLight.y * dist,
      z: cz + toLight.z * dist,
    };
    const target = { x: cx, y: cy, z: cz };
    const up = Math.abs(toLight.y) > 0.95 ? { x: 0, y: 0, z: 1 } : { x: 0, y: 1, z: 0 };

    const lightView = Mat4.lookAt(eye, target, up);
    const lightProj = Mat4.orthographic(-radius, radius, -radius, radius, 0.1, dist * 2 + radius);
    this.lightViewProj = lightProj.multiply(lightView).toArray();
  }

  /**
   * Render the directional shadow depth pass. Called once per frame before
   * rendering scene meshes.
   */
  renderShadows(meshes: Mesh[]): void {
    this.shadowPasses = 0;
    this.shadowLightIndex = -1;
    if (!this.isShadowsEnabled() || !this.gl || !this.shadowShader || !this.shadowFBO) return;
    // Huge object-count stress demos (10k separate meshes) already spend their
    // frame budget on draw calls; a second full-scene depth pass would stall.
    if (meshes.length > MAX_SHADOW_CASTERS) return;

    const index = this.selectShadowLight();
    if (index < 0) return;
    const light = this.lights[index];
    this.computeLightViewProj(meshes, light);

    const gl = this.gl;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.shadowFBO);
    gl.viewport(0, 0, this.shadowSize, this.shadowSize);
    gl.clearDepth(1.0);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(1.5, 3.0);
    gl.disable(gl.BLEND);
    gl.disable(gl.CULL_FACE);

    const shader = this.shadowShader;
    shader.use();
    shader.setUniformMatrix4fv('u_lightViewProj', this.lightViewProj);

    for (const mesh of meshes) {
      if (!mesh.isVisible() || !mesh.isCastShadow()) continue;
      const material = mesh.getMaterial();
      if (material && (material.getOpacity() < 1 || material.isTransparent())) continue;
      let data = this.meshDataMap.get(mesh);
      if (!data) {
        const geometry = mesh.getGeometry();
        if (!geometry || !material) continue;
        try {
          data = this.createMeshData(mesh, geometry, material);
        } catch (e) {
          console.warn('Failed to create mesh data:', e);
          continue;
        }
      }
      shader.setUniformMatrix4fv('u_modelMatrix', mesh.getModelMatrix().toArray());
      gl.bindVertexArray(data.vao);
      gl.drawElements(gl.TRIANGLES, data.indexCount, gl.UNSIGNED_INT, 0);
    }

    gl.bindVertexArray(null);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.enable(gl.CULL_FACE);
    gl.enable(gl.BLEND);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, width, height);

    this.shadowLightIndex = index;
    this.shadowPasses = 1;
  }

  /** Upload the light array shared by the Phong and PBR shaders. */
  private uploadLights(shader: Shader, includePbrParams: boolean): void {
    const lights = this.effectiveLights();
    let ambientR = 0, ambientG = 0, ambientB = 0;
    for (const light of this.lights) {
      if (light.getType() !== 'ambient') continue;
      const c = light.getColor();
      const k = light.getIntensity() * 0.6;
      ambientR += c.r * k;
      ambientG += c.g * k;
      ambientB += c.b * k;
    }

    shader.setUniform1i('u_numLights', Math.min(lights.length, MAX_LIGHTS));
    for (let i = 0; i < lights.length && i < MAX_LIGHTS; i++) {
      const light = lights[i];
      const pos = light.getPosition();
      const toLight = light.getType() === 'directional' ? this.directionalSurfaceToLight(light) : null;
      const dir = toLight
        ? { x: -toLight.x, y: -toLight.y, z: -toLight.z }
        : light.getDirection();
      const lightColor = light.getColor();

      shader.setUniform3f(`u_lightPositions[${i}]`, pos.x, pos.y, pos.z);
      shader.setUniform3f(`u_lightDirections[${i}]`, dir.x, dir.y, dir.z);
      shader.setUniform3f(`u_lightColors[${i}]`, lightColor.r, lightColor.g, lightColor.b);
      shader.setUniform1f(`u_lightIntensities[${i}]`, light.getIntensity());
      shader.setUniform1i(
        `u_lightTypes[${i}]`,
        light.getType() === 'directional' ? 0 : light.getType() === 'point' ? 1 : 2,
      );
      if (includePbrParams) {
        shader.setUniform1f(`u_lightRanges[${i}]`, light.getRange());
        shader.setUniform1f(`u_lightSpotCos[${i}]`, Math.cos(light.getSpotAngle() * Math.PI / 360));
      }
    }
    if (includePbrParams) {
      shader.setUniform3f('u_ambientColor', ambientR, ambientG, ambientB);
    }
  }

  private bindAndDraw(data: MeshData): void {
    if (!this.gl) return;
    const gl = this.gl;
    const material = data.material;
    const transparent = material.getOpacity() < 1 || material.isTransparent();
    gl.depthMask(!transparent);
    gl.bindVertexArray(data.vao);
    gl.drawElements(gl.TRIANGLES, data.indexCount, gl.UNSIGNED_INT, 0);
    gl.bindVertexArray(null);
    gl.depthMask(true);
  }

  /**
   * Render a mesh using the active lighting/PBR pipeline.
   *
   * @param mesh - Mesh to render
   */
  renderMesh(mesh: Mesh): void {
    let meshData = this.meshDataMap.get(mesh);

    if (!meshData) {
      const geometry = mesh.getGeometry();
      const material = mesh.getMaterial();

      if (!geometry || !material) return;

      try {
        meshData = this.createMeshData(mesh, geometry, material);
      } catch (e) {
        console.warn('Failed to create mesh data:', e);
        return;
      }
    }

    const shader = this.pbrEnabled && this.pbrShader ? this.pbrShader
      : this.phongShader || this.basicShader;
    if (!shader) return;

    shader.use();

    // Set matrices
    const modelMatrix = mesh.getModelMatrix();
    shader.setUniformMatrix4fv('u_modelMatrix', modelMatrix.toArray());
    shader.setUniformMatrix3fv('u_normalMatrix', normalMatrixFromModel(modelMatrix.toArray()));

    if (this.camera) {
      shader.setUniformMatrix4fv('u_viewMatrix', this.camera.getViewMatrix().toArray());
      shader.setUniformMatrix4fv('u_projectionMatrix', this.camera.getProjectionMatrix().toArray());
      const camPos = this.camera.getPosition();
      shader.setUniform3f('u_cameraPosition', camPos.x, camPos.y, camPos.z);
    }

    // Set material uniforms
    const material = meshData.material;
    const color = material.getColor();
    shader.setUniform4f('u_color', color.r, color.g, color.b, color.a);
    shader.setUniform1f('u_opacity', material.getOpacity());

    const isPbr = shader === this.pbrShader;
    if (isPbr || shader === this.phongShader) {
      shader.setUniform1f('u_roughness', material.getRoughness());
      shader.setUniform1f('u_metallic', material.getMetallic());
      const emissive: Color = material.getEmissive();
      shader.setUniform3f('u_emissive', emissive.r, emissive.g, emissive.b);
      shader.setUniform1f('u_emissiveIntensity', material.getEmissiveIntensity());
      this.uploadLights(shader, isPbr);
    }

    if (isPbr && this.gl && this.shadowTexture) {
      shader.setUniformMatrix4fv('u_lightViewProj', this.lightViewProj);
      shader.setUniform1i('u_shadowEnabled', this.isShadowsEnabled() && mesh.isReceiveShadow() ? 1 : 0);
      shader.setUniform1i('u_shadowLightIndex', this.shadowLightIndex);
      shader.setUniform1f('u_shadowBias', this.shadowBias);
      this.gl.activeTexture(this.gl.TEXTURE0);
      this.gl.bindTexture(this.gl.TEXTURE_2D, this.shadowTexture);
      shader.setUniform1i('u_shadowMap', 0);
    }

    if (isPbr && this.gl && this.whiteTexture && this.flatNormalTexture) {
      // Unit 0 is the directional shadow map; units 1..6 are PBR material maps.
      this.bindMaterialTexture(shader, 1, material.getMap(),
        'u_albedoMap', 'u_hasAlbedoMap', 'u_uvTransform',
        this.whiteTexture, 'albedo');
      shader.setUniform1f('u_normalScale', material.getNormalScale());
      this.bindMaterialTexture(shader, 2, material.getNormalMap(),
        'u_normalMap', 'u_hasNormalMap', 'u_normalUvTransform',
        this.flatNormalTexture, 'normal');
      this.bindMaterialTexture(shader, 3, material.getRoughnessMap(),
        'u_roughnessMap', 'u_hasRoughnessMap', 'u_roughnessUvTransform',
        this.whiteTexture, 'roughness');
      this.bindMaterialTexture(shader, 4, material.getMetallicMap(),
        'u_metallicMap', 'u_hasMetallicMap', 'u_metallicUvTransform',
        this.whiteTexture, 'metallic');
      this.bindMaterialTexture(shader, 5, material.getEmissiveMap(),
        'u_emissiveMap', 'u_hasEmissiveMap', 'u_emissiveUvTransform',
        this.whiteTexture, 'emissive');
      shader.setUniform1f('u_occlusionStrength', material.getOcclusionStrength());
      this.bindMaterialTexture(shader, 6, material.getOcclusionMap(),
        'u_occlusionMap', 'u_hasOcclusionMap', 'u_occlusionUvTransform',
        this.whiteTexture, 'occlusion');
    }

    this.bindAndDraw(meshData);
  }

  /**
   * Render a mesh with lighting (alias kept for API compatibility).
   *
   * @param mesh - Mesh to render
   */
  renderMeshPhong(mesh: Mesh): void {
    const meshData = this.meshDataMap.get(mesh);
    if (!meshData) {
      this.renderMesh(mesh);
      return;
    }
    this.renderMesh(mesh);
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
    this.boundTextures.clear();
    this.boundMapSlots.clear();
    this.gl.clearColor(r, g, b, a);
    this.gl.clear(this.gl.COLOR_BUFFER_BIT | this.gl.DEPTH_BUFFER_BIT);
  }

  /**
   * Present the frame
   */
  present(): void {
    // WebGL automatically presents when drawing to the canvas
  }

  /**
   * Resize the renderer
   *
   * @param width - New width in pixels
   * @param height - New height in pixels
   */
  resize(width: number, height: number): void {
    super.resize(width, height);
  }

  /**
   * Destroy the renderer and release resources
   */
  destroy(): void {
    // Destroy shaders
    if (this.basicShader) {
      this.basicShader.destroy();
      this.basicShader = null;
    }
    if (this.phongShader) {
      this.phongShader.destroy();
      this.phongShader = null;
    }
    if (this.pbrShader) {
      this.pbrShader.destroy();
      this.pbrShader = null;
    }
    if (this.shadowShader) {
      this.shadowShader.destroy();
      this.shadowShader = null;
    }
    this.releaseShadowMap();
    if (this.gl && this.whiteTexture) {
      this.gl.deleteTexture(this.whiteTexture);
      this.whiteTexture = null;
    }
    if (this.gl && this.flatNormalTexture) {
      this.gl.deleteTexture(this.flatNormalTexture);
      this.flatNormalTexture = null;
    }
    this.boundTextures.clear();
    this.boundMapSlots.clear();

    // Note: WeakMap doesn't have a direct way to iterate all entries
    // The mesh data will be garbage collected when the WeakMap is collected
    this.meshDataMap = new WeakMap();
    this.geometryMap = new WeakMap();

    // Lose context
    if (this.gl) {
      const ext = this.gl.getExtension('WEBGL_lose_context');
      if (ext) {
        ext.loseContext();
      }
    }
  }
}
