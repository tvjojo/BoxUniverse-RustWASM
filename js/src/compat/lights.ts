/**
 * Light facade for the compat layer (P1-E5).
 *
 * Each class maps 1:1 onto an engine light kind. Directional and spot lights
 * keep a three.js-style `target` object; the bridge turns
 * `target.worldPosition - light.worldPosition` into the engine's world-space
 * propagation direction. `castShadow` is accepted for parity — the v1
 * renderer enables one global directional shadow pass via
 * `renderer.shadowMap.enabled`.
 */

import { Color, type ColorRepresentation } from './color.js';
import { Object3D } from './Object3D.js';

export abstract class Light extends Object3D {
  /** Engine kind: ambient | hemisphere | directional | point | spot. */
  readonly kind: string;
  readonly color: Color;
  intensity: number;
  castShadow = false;

  protected constructor(
    kind: string,
    type: string,
    color: ColorRepresentation,
    intensity: number,
  ) {
    super(type);
    this.kind = kind;
    this.color = new Color(color);
    this.intensity = intensity;
  }
}

/** Adds `color * intensity` to the engine's ambient term. */
export class AmbientLight extends Light {
  constructor(color: ColorRepresentation = 0xffffff, intensity = 1) {
    super('ambient', 'AmbientLight', color, intensity);
  }
}

/** Sky/ground ambient pair. */
export class HemisphereLight extends Light {
  readonly groundColor: Color;

  constructor(
    skyColor: ColorRepresentation = 0xffffff,
    groundColor: ColorRepresentation = 0x080820,
    intensity = 1,
  ) {
    super('hemisphere', 'HemisphereLight', skyColor, intensity);
    this.groundColor = new Color(groundColor);
  }
}

/** Parallel light; direction points from `position` to `target`. */
export class DirectionalLight extends Light {
  readonly target = new Object3D();

  constructor(color: ColorRepresentation = 0xffffff, intensity = 1) {
    super('directional', 'DirectionalLight', color, intensity);
    this.target.name = 'DirectionalLightTarget';
  }
}

/** Omnidirectional point light with inverse-square falloff. */
export class PointLight extends Light {
  /** Engine attenuation range; `0` = inverse-square only. */
  distance = 0;
  decay = 2;

  constructor(color: ColorRepresentation = 0xffffff, intensity = 1, distance = 0, decay = 2) {
    super('point', 'PointLight', color, intensity);
    this.distance = distance;
    this.decay = decay;
  }
}

/** Cone light; `angle` is the outer half-angle in radians. */
export class SpotLight extends Light {
  readonly target = new Object3D();
  distance = 0;
  angle = Math.PI / 3;
  penumbra = 0;
  decay = 2;

  constructor(
    color: ColorRepresentation = 0xffffff,
    intensity = 1,
    distance = 0,
    angle = Math.PI / 3,
    penumbra = 0,
    decay = 2,
  ) {
    super('spot', 'SpotLight', color, intensity);
    this.target.name = 'SpotLightTarget';
    this.distance = distance;
    this.angle = angle;
    this.penumbra = penumbra;
    this.decay = decay;
  }
}
