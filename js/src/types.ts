/**
 * Type definitions for BoxEngine
 */

/**
 * Engine options
 */
export interface EngineOptions {
  /** Rendering backend */
  backend?: 'webgpu' | 'webgl' | 'auto';
  /** Enable antialiasing */
  antialias?: boolean;
  /** Enable alpha channel */
  alpha?: boolean;
  /** Pixel ratio */
  pixelRatio?: number;
  /** Enable debug mode */
  debug?: boolean;
  /** Maximum FPS */
  maxFps?: number;
}

/**
 * Scene options
 */
export interface SceneOptions {
  /** Scene name */
  name?: string;
  /** Background color */
  backgroundColor?: [number, number, number, number];
}

/**
 * Camera options
 */
export interface CameraOptions {
  /** Camera name */
  name?: string;
  /** Camera type */
  type?: 'perspective' | 'orthographic';
  /** Field of view (perspective) */
  fov?: number;
  /** Near clipping plane */
  near?: number;
  /** Far clipping plane */
  far?: number;
}

/**
 * Light options
 */
export interface LightOptions {
  /** Light name */
  name?: string;
  /** Light type */
  type?: 'directional' | 'point' | 'spot';
  /** Light color */
  color?: [number, number, number];
  /** Light intensity */
  intensity?: number;
  /** Light position */
  position?: [number, number, number];
  /** Light direction */
  direction?: [number, number, number];
}

/**
 * Material options
 */
export interface MaterialOptions {
  /** Material name */
  name?: string;
  /** Base color */
  color?: [number, number, number, number];
  /** Roughness */
  roughness?: number;
  /** Metallic */
  metallic?: number;
  /** Emissive color */
  emissive?: [number, number, number];
  /** Emissive intensity */
  emissiveIntensity?: number;
}

/**
 * Geometry options
 */
export interface GeometryOptions {
  /** Geometry type */
  type?: 'box' | 'sphere' | 'plane' | 'cylinder' | 'cone' | 'torus';
  /** Size parameters */
  size?: number | [number, number, number];
  /** Segments */
  segments?: number;
}
