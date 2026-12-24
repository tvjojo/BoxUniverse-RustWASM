/**
 * three.js-compatible `LOD` (Level of Detail) node.
 *
 * An `LOD` holds several representations of the same object and toggles their
 * `visible` flags from the camera distance. `WebGLRenderer.render()` updates
 * every `LOD` in the scene before syncing the graph to the Rust engine, so the
 * engine only draws the selected level. Levels are ordinary children of the
 * `LOD` node (they inherit its transforms), matching three.js.
 */

import type { Camera } from './cameras.js';
import { Object3D } from './Object3D.js';
import { Vector3 } from './math.js';

export interface LODLevel {
  object: Object3D;
  /** World distance from the camera at which this level takes over. */
  distance: number;
  /** Extra distance band around the threshold to avoid flicker. */
  hysteresis: number;
}

const cameraPosition = new Vector3();
const lodPosition = new Vector3();

export class LOD extends Object3D {
  /** Levels sorted by ascending `distance`. */
  readonly levels: LODLevel[] = [];
  /** When false, `update()` keeps the current level (three.js parity). */
  autoUpdate = true;
  private currentLevel = -1;

  constructor() {
    super('LOD');
  }

  /**
   * Add a detail level. `object` becomes a child of this node; levels added
   * later with a smaller distance are sorted before it.
   */
  addLevel(object: Object3D, distance = 0, hysteresis = 0): this {
    const absDistance = Math.abs(distance);
    const band = Math.max(0, Math.abs(hysteresis));
    let index = 0;
    for (; index < this.levels.length; index += 1) {
      if (absDistance < this.levels[index].distance) break;
    }
    this.levels.splice(index, 0, { object, distance: absDistance, hysteresis: band });
    this.add(object);

    if (this.levels.length === 1) {
      this.currentLevel = 0;
      this.applyVisibility();
    } else {
      object.visible = false;
      const active = this.findVisibleLevel();
      if (active === -1) {
        this.currentLevel = 0;
        this.applyVisibility();
      } else {
        this.currentLevel = active;
      }
    }
    return this;
  }

  /** Remove a level (and its object from this node's children). */
  removeLevel(object: Object3D): this {
    const index = this.levels.findIndex((level) => level.object === object);
    if (index !== -1) {
      this.levels.splice(index, 1);
      if (object.parent === this) this.remove(object);
    }
    if (this.levels.length === 0) {
      this.currentLevel = -1;
      return this;
    }
    const active = this.findVisibleLevel();
    if (active === -1) {
      this.currentLevel = 0;
      this.applyVisibility();
    } else {
      this.currentLevel = active;
    }
    return this;
  }

  /** Index of the visible level, or `-1` when there are no levels. */
  getCurrentLevel(): number {
    return this.levels.length > 0 ? this.currentLevel : -1;
  }

  /** Level object three.js would pick for `distance` (no hysteresis). */
  getObjectForDistance(distance: number): Object3D | null {
    if (this.levels.length === 0) return null;
    let selected = 0;
    for (let i = 1; i < this.levels.length; i += 1) {
      if (distance >= this.levels[i].distance) selected = i;
      else break;
    }
    return this.levels[selected].object;
  }

  /**
   * Pick the level for the camera's current world position.
   *
   * Moving to a farther level requires `distance >= threshold + hysteresis`;
   * moving back to a closer level requires `distance < threshold - hysteresis`.
   * This keeps the active level stable inside the band around each threshold.
   */
  update(camera: Camera): void {
    if (!this.autoUpdate || this.levels.length === 0) return;

    this.updateWorldMatrix(true, false);
    camera.updateWorldMatrix(true, false);
    cameraPosition.setFromMatrixPosition(camera.matrixWorld);
    lodPosition.setFromMatrixPosition(this.matrixWorld);
    const zoom = (camera as Camera & { zoom?: number }).zoom;
    const scale = typeof zoom === 'number' && zoom > 0 ? zoom : 1;
    const distance = cameraPosition.distanceTo(lodPosition) / scale;

    let next = this.currentLevel < 0 ? 0 : this.currentLevel;
    while (
      next + 1 < this.levels.length &&
      distance >= this.levels[next + 1].distance + this.levels[next + 1].hysteresis
    ) {
      next += 1;
    }
    while (next > 0 && distance < this.levels[next].distance - this.levels[next].hysteresis) {
      next -= 1;
    }

    if (next !== this.currentLevel) {
      this.currentLevel = next;
      this.applyVisibility();
    }
  }

  /** Remove all levels and their child objects; safe to call repeatedly. */
  dispose(): void {
    for (const level of this.levels) {
      if (level.object.parent === this) this.remove(level.object);
    }
    this.levels.length = 0;
    this.currentLevel = -1;
  }

  private findVisibleLevel(): number {
    return this.levels.findIndex((level) => level.object.visible);
  }

  private applyVisibility(): void {
    for (let i = 0; i < this.levels.length; i += 1) {
      this.levels[i].object.visible = i === this.currentLevel;
    }
  }
}
