/**
 * `THREE.Raycaster` for the compatibility layer (P1-E4).
 *
 * The ray itself is pure JS (camera unprojection), but the intersection test
 * runs in Rust: `BoxEngineWasm::raycast_scene` rebuilds a BVH over the live
 * world transforms and tests triangles only for objects the ray crosses. The
 * façade only maps the returned object name back onto a JS node.
 *
 * `setFromCamera` mirrors three.js: NDC coordinates plus a camera produce a
 * world-space ray. `intersectObjects` returns hits sorted by distance and
 * respects `near`/`far` and object visibility, like three.js.
 */

import type { BoxEngine } from './bridge.js';
import { engineName } from './bridge.js';
import { Camera, OrthographicCamera } from './cameras.js';
import { Ray } from './geometry.js';
import { Layers } from './layers.js';
import { Mesh, Object3D } from './Object3D.js';
import { Quaternion, Vector3 } from './math.js';

/** Engine surface used by the picker (the real engine plus test doubles). */
export type RaycasterEngine = BoxEngine & {
  raycast_scene?(
    originX: number,
    originY: number,
    originZ: number,
    dirX: number,
    dirY: number,
    dirZ: number,
    minDistance: number,
    maxDistance: number,
  ): ArrayLike<number> | null | undefined;
  raycast_hit_name?(): string | null | undefined;
  object_count?(): number;
};

let activeEngine: RaycasterEngine | null = null;

/**
 * Register the engine every `new Raycaster()` picks up by default.
 *
 * `WebGLRenderer` calls this with its injected engine; pass `null` to detach.
 */
export function setRaycastEngine(engine: RaycasterEngine | null): void {
  activeEngine = engine;
}

/** One `Raycaster.intersectObjects` result (three.js shape). */
export interface Intersection {
  /** Distance from `ray.origin` along `ray.direction`. */
  distance: number;
  /** World-space hit point. */
  point: Vector3;
  /** World-space face normal at the hit (geometric, double-sided). */
  face: { normal: Vector3 } | null;
  /** Triangle index inside the primitive's index buffer; `-1` when unknown. */
  faceIndex: number;
  object: Object3D;
}

type NDC = { x: number; y: number };

export class Raycaster {
  readonly ray = new Ray();
  /** Only objects sharing a channel with this mask are hit (default layer 0). */
  readonly layers = new Layers();
  near = 0;
  far = Infinity;

  private readonly engine: RaycasterEngine | null;

  constructor(engine?: RaycasterEngine) {
    this.engine = engine ?? activeEngine;
  }

  /**
   * Aim the ray from the camera through NDC `coords` (three.js convention:
   * `(-1, -1)` bottom-left → `(1, 1)` top-right).
   */
  setFromCamera(coords: NDC, camera: Camera): this {
    const origin = camera.getWorldPosition(new Vector3());
    const orthographic = camera instanceof OrthographicCamera;
    // `z = 0.5` is the mid-depth plane in NDC; for an orthographic camera we
    // start on the near plane instead, matching three.js.
    const ndcZ = orthographic ? -1 : 0.5;

    const inverse = camera.projectionMatrixInverse.elements;
    const w =
      inverse[3] * coords.x +
      inverse[7] * coords.y +
      inverse[11] * ndcZ +
      inverse[15];
    if (Math.abs(w) < 1e-12) return this;
    const scale = 1 / w;
    const cameraPoint = new Vector3(
      (inverse[0] * coords.x + inverse[4] * coords.y + inverse[8] * ndcZ + inverse[12]) * scale,
      (inverse[1] * coords.x + inverse[5] * coords.y + inverse[9] * ndcZ + inverse[13]) * scale,
      (inverse[2] * coords.x + inverse[6] * coords.y + inverse[10] * ndcZ + inverse[14]) * scale,
    ).applyQuaternion(camera.getWorldQuaternion(new Quaternion()));

    if (orthographic) {
      this.ray.origin.copy(origin).add(cameraPoint);
      this.ray.direction.copy(camera.getWorldDirection(new Vector3()));
    } else {
      // `cameraPoint` is already the world-space offset from the camera, so it
      // *is* the ray direction once normalised.
      this.ray.origin.copy(origin);
      this.ray.direction.copy(cameraPoint).normalize();
    }
    return this;
  }

  /** Convenience wrapper for a single subtree. */
  intersectObject(object: Object3D, recursive = true): Intersection[] {
    return this.intersectObjects([object], recursive);
  }

  /**
   * Nearest-first intersections of `ray` with `objects`.
   *
   * The engine returns the nearest hit in the **whole scene**, so each hit
   * outside the requested set is skipped by advancing `min_distance` past it.
   * That keeps the BVH inside Rust while still honouring subtree filters.
   */
  intersectObjects(objects: Object3D[], recursive = true): Intersection[] {
    const engine = this.engine;
    if (!engine?.raycast_scene) {
      throw new Error(
        'Raycaster: engine has no raycast_scene(). Pass an engine to the ' +
          'constructor or call setRaycastEngine() after creating the renderer.',
      );
    }
    const direction = this.ray.direction;
    if (direction.lengthSq() < 1e-12) return [];

    // Map engine name -> JS mesh for the objects this query may return.
    const wanted = new Map<string, Mesh>();
    const collect = (node: Object3D): void => {
      if (
        node instanceof Mesh &&
        node.visible &&
        node.material.visible &&
        this.layers.test(node.layers) &&
        effectivelyVisible(node)
      ) {
        wanted.set(engineName(node), node);
      }
    };
    for (const root of objects) {
      if (recursive) root.traverse(collect);
      else collect(root);
    }
    if (wanted.size === 0) return [];

    const hits: Intersection[] = [];
    let minDistance = Math.max(0, this.near);
    // Each iteration consumes one scene hit (wanted or not), so the loop is
    // bounded by the scene size; the guard just stops a pathological engine.
    const budget = (engine.object_count?.() ?? wanted.size) + 8;

    // The engine's raycast honours `active_layers` (the renderer's camera
    // mask). Temporarily widen it so JS-side `raycaster.layers` is the only
    // filter, then restore it so the next frame still follows the camera.
    const previousLayers = engine.active_layers?.();
    const widen = Boolean(engine.set_active_layers) && typeof previousLayers === 'number';
    if (widen) engine.set_active_layers!(0xffffffff);
    try {
      for (let guard = 0; guard < budget; guard += 1) {
        const data = engine.raycast_scene(
          this.ray.origin.x,
          this.ray.origin.y,
          this.ray.origin.z,
          direction.x,
          direction.y,
          direction.z,
          minDistance,
          this.far,
        );
        if (!data || data.length < 7) break;
        const name = engine.raycast_hit_name?.();
        if (!name) break;

        const distance = data[0];
        const object = wanted.get(name);
        if (object) {
          hits.push({
            distance,
            point: new Vector3(data[1], data[2], data[3]),
            face: { normal: new Vector3(data[4], data[5], data[6]) },
            faceIndex: data.length > 7 ? Math.round(data[7]) : -1,
            object,
          });
        }
        // Continue past this hit so later (or filtered-out) objects are found.
        minDistance = distance + 1e-4;
      }
    } finally {
      if (widen) engine.set_active_layers!(previousLayers!);
    }

    hits.sort((a, b) => a.distance - b.distance);
    return hits;
  }
}

/** `visible` on this node and every ancestor (three.js semantics). */
function effectivelyVisible(object: Object3D): boolean {
  let node: Object3D | null = object;
  while (node) {
    if (!node.visible) return false;
    node = node.parent;
  }
  return true;
}
