/**
 * three.js-compatible 32-bit visibility mask (`Layers`).
 *
 * Every `Object3D` owns a `Layers` instance (default: only channel 0) and
 * cameras own one too. The bridge pushes both masks to the Rust engine, which
 * already filters meshes, instanced groups and lights by
 * `object.layers & camera.layers`. `Raycaster.layers` uses the same mask.
 */

export class Layers {
  /** Bitmask of enabled channels (always kept as an unsigned 32-bit number). */
  mask: number;

  constructor(channel = 0) {
    this.mask = (1 << (channel % 32)) >>> 0;
  }

  /** Enable only `channel`. */
  set(channel: number): this {
    this.mask = (1 << (channel % 32)) >>> 0;
    return this;
  }

  /** Add `channel` to the enabled set. */
  enable(channel: number): this {
    this.mask = (this.mask | (1 << (channel % 32))) >>> 0;
    return this;
  }

  /** Enable all 32 channels. */
  enableAll(): this {
    this.mask = 0xffffffff;
    return this;
  }

  /** Remove `channel` from the enabled set. */
  disable(channel: number): this {
    this.mask = (this.mask & ~(1 << (channel % 32))) >>> 0;
    return this;
  }

  /** Clear every channel. */
  disableAll(): this {
    this.mask = 0;
    return this;
  }

  /** Flip `channel`. */
  toggle(channel: number): this {
    this.mask = (this.mask ^ (1 << (channel % 32))) >>> 0;
    return this;
  }

  /** True when this mask and `layers` share at least one channel. */
  test(layers: Layers): boolean {
    return (this.mask & layers.mask) !== 0;
  }
}
