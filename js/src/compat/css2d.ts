/**
 * three.js-compatible CSS2D overlay (`CSS2DRenderer` + `CSS2DObject`).
 *
 * Labels are ordinary DOM elements positioned from the projected 3D world
 * position of their `CSS2DObject`. This is pure DOM/JS: the WebGL pixels still
 * come from the Rust/WASM renderer, while the overlay is ideal for annotations,
 * product callouts and dashboards. Nothing here touches WebGL.
 */

import type { Camera } from './cameras.js';
import { Object3D } from './Object3D.js';
import { Matrix4, Vector2 } from './math.js';

export interface CSS2DRendererParameters {
  /** Container element; a new absolutely-positioned-free `<div>` is created when omitted. */
  element?: HTMLElement;
}

/** A DOM element anchored to a node in the compat scene graph. */
export class CSS2DObject extends Object3D {
  readonly isCSS2DObject = true;
  element: HTMLElement;
  /** Pivot inside the element (`0.5, 0.5` = centred on the 3D point). */
  readonly center: Vector2;
  disposed = false;

  constructor(element?: HTMLElement) {
    super('CSS2DObject');
    if (!element) {
      if (typeof document === 'undefined') {
        throw new Error('CSS2DObject: no DOM available; pass an element');
      }
      element = document.createElement('div');
    }
    this.element = element;
    this.center = new Vector2(0.5, 0.5);
    this.element.style.position = 'absolute';
    this.element.style.userSelect = 'none';
    this.element.setAttribute?.('draggable', 'false');
  }

  /** Remove the label element from the DOM; the renderer skips it afterwards. */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.element.parentNode?.removeChild(this.element);
    this.element.style.display = 'none';
  }
}

/**
 * Projects `CSS2DObject` labels from a compat scene into a DOM container.
 *
 * The renderer follows three.js semantics: labels are appended to
 * `domElement`, hidden when their node or an ancestor is invisible, when they
 * are behind the camera or outside the near/far clip range, and stale labels
 * (removed from the scene) are hidden on the next render.
 */
export class CSS2DRenderer {
  readonly domElement: HTMLElement;
  private readonly ownsElement: boolean;
  private width = 0;
  private height = 0;
  private widthHalf = 0;
  private heightHalf = 0;
  private disposed = false;

  private readonly tracked = new Set<HTMLElement>();
  private readonly seen = new Set<HTMLElement>();
  private readonly viewProjection = new Matrix4();
  private readonly inverseWorld = new Matrix4();

  constructor(parameters: CSS2DRendererParameters = {}) {
    if (parameters.element) {
      this.domElement = parameters.element;
      this.ownsElement = false;
    } else {
      if (typeof document === 'undefined') {
        throw new Error('CSS2DRenderer: no DOM available; pass { element }');
      }
      this.domElement = document.createElement('div');
      this.ownsElement = true;
    }
    this.domElement.style.overflow = 'hidden';
  }

  setSize(width: number, height: number): void {
    this.width = Math.max(0, width);
    this.height = Math.max(0, height);
    this.widthHalf = this.width / 2;
    this.heightHalf = this.height / 2;
    this.domElement.style.width = `${width}px`;
    this.domElement.style.height = `${height}px`;
  }

  getSize(): { width: number; height: number } {
    return { width: this.width, height: this.height };
  }

  /** Project and position every visible label for one frame. */
  render(scene: Object3D, camera: Camera): void {
    if (this.disposed) return;

    scene.updateMatrixWorld();
    camera.updateWorldMatrix(true, false);
    this.inverseWorld.copy(camera.matrixWorld).invert();
    this.viewProjection.multiplyMatrices(camera.projectionMatrix, this.inverseWorld);

    this.seen.clear();
    this.renderObject(scene, true);

    for (const element of this.tracked) {
      if (!this.seen.has(element)) element.style.display = 'none';
    }
  }

  /**
   * Remove all label elements managed by this renderer. An auto-created
   * container is also removed from the document; a caller-supplied container
   * stays in place.
   */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    for (const element of this.tracked) {
      element.style.display = 'none';
      if (element.parentNode === this.domElement) this.domElement.removeChild(element);
    }
    this.tracked.clear();
    this.seen.clear();
    if (this.ownsElement && this.domElement.parentNode) {
      this.domElement.parentNode.removeChild(this.domElement);
    }
  }

  get isDisposed(): boolean {
    return this.disposed;
  }

  private renderObject(object: Object3D, ancestorsVisible: boolean): void {
    const visible = ancestorsVisible && object.visible;

    if (object instanceof CSS2DObject) {
      if (visible && !object.disposed) {
        this.positionLabel(object);
      } else {
        object.element.style.display = 'none';
      }
    }

    for (const child of object.children) {
      this.renderObject(child, visible);
    }
  }

  private positionLabel(object: CSS2DObject): void {
    const element = object.element;
    const e = object.matrixWorld.elements;
    const wx = e[12];
    const wy = e[13];
    const wz = e[14];

    const p = this.viewProjection.elements;
    const cw = p[3] * wx + p[7] * wy + p[11] * wz + p[15];
    if (cw <= 1e-6) {
      element.style.display = 'none';
      return;
    }
    const cx = (p[0] * wx + p[4] * wy + p[8] * wz + p[12]) / cw;
    const cy = (p[1] * wx + p[5] * wy + p[9] * wz + p[13]) / cw;
    const cz = (p[2] * wx + p[6] * wy + p[10] * wz + p[14]) / cw;
    if (cz < -1 || cz > 1) {
      element.style.display = 'none';
      return;
    }

    const sx = cx * this.widthHalf + this.widthHalf;
    const sy = -cy * this.heightHalf + this.heightHalf;
    const pivotX = -100 * object.center.x;
    const pivotY = -100 * object.center.y;

    if (element.parentNode !== this.domElement) {
      this.domElement.appendChild(element);
    }
    element.style.display = '';
    element.style.transform = `translate(${pivotX}%,${pivotY}%) translate(${sx}px,${sy}px)`;
    element.style.zIndex = String(Math.round((1 - cz) * 500000));

    this.tracked.add(element);
    this.seen.add(element);
  }
}
