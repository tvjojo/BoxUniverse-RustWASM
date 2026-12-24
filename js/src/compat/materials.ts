/**
 * Material facade for the compat layer (P1-E5).
 *
 * Consumed fields: the shade model (Basic / Lambert / Phong / Standard), base
 * colour, opacity, `map` plus the secondary PBR maps (`normalMap`,
 * `roughnessMap`, `metalnessMap`, `aoMap`, `emissiveMap`, `alphaMap`),
 * `normalScale`, `aoMapIntensity`, `emissive`/`emissiveIntensity`, `side`
 * (`DoubleSide` disables culling) and `alphaTest` (cutout). Everything else
 * exists so three.js code keeps type-checking and running.
 */

import { Color, type ColorRepresentation } from './color.js';
import { EventDispatcher } from './events.js';
import { Vector2 } from './math.js';
import type { Texture } from './textures.js';

/** three.js side constants (BackSide is approximated as FrontSide). */
export const FrontSide = 0;
export const BackSide = 1;
export const DoubleSide = 2;

export interface MaterialParameters {
  color?: ColorRepresentation;
  opacity?: number;
  transparent?: boolean;
  visible?: boolean;
  side?: number;
  /** Base-colour texture; decoded RGBA8 pixels are uploaded once per version. */
  map?: Texture | null;
  /** Secondary PBR maps; each sampled with its own texture transform. */
  normalMap?: Texture | null;
  roughnessMap?: Texture | null;
  metalnessMap?: Texture | null;
  aoMap?: Texture | null;
  emissiveMap?: Texture | null;
  alphaMap?: Texture | null;
  normalScale?: Vector2;
  aoMapIntensity?: number;
  emissive?: ColorRepresentation;
  emissiveIntensity?: number;
  /** Discard fragments below this alpha (0 = off), shadow/depth passes included. */
  alphaTest?: number;
}

export abstract class Material extends EventDispatcher {
  readonly type: string;
  /** Engine shade model name: basic | lambert | phong | standard. */
  readonly shade: string;
  readonly color = new Color(0xffffff);
  readonly emissive = new Color(0x000000);

  visible = true;
  transparent = false;
  opacity = 1;
  /** Base-colour texture, or `null` for a flat colour. */
  map: Texture | null = null;
  /** Tangent-space normal map and strength. */
  normalMap: Texture | null = null;
  readonly normalScale = new Vector2(1, 1);
  /** Separate roughness / metalness maps (three.js G / B channels). */
  roughnessMap: Texture | null = null;
  metalnessMap: Texture | null = null;
  /** Ambient-occlusion map and strength (`0..1`). */
  aoMap: Texture | null = null;
  aoMapIntensity = 1;
  /** Emissive map and colour multiplier. */
  emissiveMap: Texture | null = null;
  emissiveIntensity = 1;
  /** Alpha map (green channel); use with `alphaTest` or `opacity < 1`. */
  alphaMap: Texture | null = null;
  /** Alpha cutoff in 0..1 (0 = off). */
  alphaTest = 0;
  /** FrontSide / BackSide cull back faces; DoubleSide disables culling. */
  side = FrontSide;
  /** three.js dirty flag; the bridge diffs values every frame anyway. */
  needsUpdate = false;

  protected constructor(type: string, shade: string, parameters: MaterialParameters = {}) {
    super();
    this.type = type;
    this.shade = shade;
    if (parameters.color !== undefined) this.color.set(parameters.color);
    if (parameters.opacity !== undefined) this.opacity = parameters.opacity;
    if (parameters.transparent !== undefined) this.transparent = parameters.transparent;
    if (parameters.visible !== undefined) this.visible = parameters.visible;
    if (parameters.side !== undefined) this.side = parameters.side;
    if (parameters.map !== undefined) this.map = parameters.map;
    if (parameters.normalMap !== undefined) this.normalMap = parameters.normalMap;
    if (parameters.roughnessMap !== undefined) this.roughnessMap = parameters.roughnessMap;
    if (parameters.metalnessMap !== undefined) this.metalnessMap = parameters.metalnessMap;
    if (parameters.aoMap !== undefined) this.aoMap = parameters.aoMap;
    if (parameters.emissiveMap !== undefined) this.emissiveMap = parameters.emissiveMap;
    if (parameters.alphaMap !== undefined) this.alphaMap = parameters.alphaMap;
    if (parameters.normalScale !== undefined) this.normalScale.copy(parameters.normalScale);
    if (parameters.aoMapIntensity !== undefined) this.aoMapIntensity = parameters.aoMapIntensity;
    if (parameters.emissive !== undefined) this.emissive.set(parameters.emissive);
    if (parameters.emissiveIntensity !== undefined) {
      this.emissiveIntensity = parameters.emissiveIntensity;
    }
    if (parameters.alphaTest !== undefined) this.alphaTest = parameters.alphaTest;
  }
}

export class MeshBasicMaterial extends Material {
  constructor(parameters: MaterialParameters = {}) {
    super('MeshBasicMaterial', 'basic', parameters);
  }
}

export class MeshLambertMaterial extends Material {
  constructor(parameters: MaterialParameters = {}) {
    super('MeshLambertMaterial', 'lambert', parameters);
  }
}

export class MeshPhongMaterial extends Material {
  shininess = 30;
  specular = new Color(0x111111);

  constructor(parameters: MaterialParameters & { shininess?: number; specular?: ColorRepresentation } = {}) {
    super('MeshPhongMaterial', 'phong', parameters);
    if (parameters.shininess !== undefined) this.shininess = parameters.shininess;
    if (parameters.specular !== undefined) this.specular.set(parameters.specular);
  }
}

export class MeshStandardMaterial extends Material {
  roughness = 1;
  metalness = 0;

  constructor(parameters: MaterialParameters & { roughness?: number; metalness?: number } = {}) {
    super('MeshStandardMaterial', 'standard', parameters);
    if (parameters.roughness !== undefined) this.roughness = parameters.roughness;
    if (parameters.metalness !== undefined) this.metalness = parameters.metalness;
  }
}
