/**
 * three.js-style textures for the compat layer (P1-E5 follow-up).
 *
 * The Rust renderer owns the GPU, so a compat texture is just decoded RGBA8
 * bytes plus the sampler state three.js exposes. `CompatBridge` uploads the
 * pixels through `BoxEngineWasm.upload_texture()` and binds them with
 * `set_material_texture()`; nothing here touches a GL context.
 *
 * Pixel rows follow the engine's glTF convention: row 0 is the **top** of the
 * image (the engine's plane/box UVs put v = 0 at the top edge). three.js's own
 * geometries use the opposite convention and therefore default `flipY` to
 * true; here the engine geometry is fixed, so `Texture.flipY` defaults to
 * **false** and only flips when a caller asks for it.
 */

import { EventDispatcher } from './events.js';
import { DefaultLoadingManager, Loader, type LoadingManager } from './loaders.js';
import { Vector2 } from './math.js';

/** Tightly packed RGBA8 image data, ready for `upload_texture`. */
export interface TexturePixels {
  width: number;
  height: number;
  data: Uint8Array;
}

/** Anything a compat texture can hold as its `image`. */
export type TextureImage =
  | { width: number; height: number; data: ArrayLike<number> }
  | ImageData
  | ImageBitmap
  | HTMLImageElement
  | HTMLCanvasElement
  | OffscreenCanvas;

/** three.js wrapping constants (the values are part of the public API). */
export const RepeatWrapping = 1000;
export const ClampToEdgeWrapping = 1001;
export const MirroredRepeatWrapping = 1002;

/** three.js filter constants (the values are part of the public API). */
export const NearestFilter = 1003;
export const LinearFilter = 1004;
export const NearestMipmapNearestFilter = 1005;
export const LinearMipmapNearestFilter = 1006;
export const NearestMipmapLinearFilter = 1007;
export const LinearMipmapLinearFilter = 1008;

let nextTextureId = 1;

/**
 * three.js `Texture` subset backed by CPU pixels.
 *
 * Mutating `image` only takes effect after `needsUpdate = true`, exactly like
 * three.js: the bridge re-uploads when `version` advances.
 */
export class Texture extends EventDispatcher {
  type: string = 'Texture';
  readonly id: number;
  name = '';
  image: TextureImage | null;
  userData: Record<string, unknown> = {};

  wrapS = ClampToEdgeWrapping;
  wrapT = ClampToEdgeWrapping;
  magFilter = LinearFilter;
  minFilter = LinearMipmapLinearFilter;
  /** Flip rows before upload; defaults to false (see the module docs). */
  flipY = false;
  generateMipmaps = true;
  anisotropy = 1;
  colorSpace: 'srgb' | 'srgb-linear' = 'srgb';

  /** UV repeat; the bridge diffs it every frame and pushes `u_uv_transform`. */
  repeat = new Vector2(1, 1);
  /** UV offset, applied after the repeat (`uv * repeat + offset`). */
  offset = new Vector2(0, 0);
  /** UV rotation in radians around `center` (three.js `texture.rotation`). */
  rotation = 0;
  /** Pivot for `rotation` in UV space (three.js `texture.center`). */
  center = new Vector2(0, 0);

  /** Increments on every `needsUpdate = true`; the bridge diffs it. */
  private versionValue = 0;
  /** Set by `dispose()`; the bridge stops binding the texture. */
  disposed = false;

  constructor(image: TextureImage | null = null) {
    super();
    this.id = nextTextureId++;
    this.image = image;
  }

  get version(): number {
    return this.versionValue;
  }

  set needsUpdate(value: boolean) {
    if (value) this.versionValue += 1;
  }

  /** Release the CPU pixels; the engine copy is dropped on the next sync. */
  dispose(): void {
    this.disposed = true;
    this.image = null;
    this.versionValue += 1;
  }

  /** Per-frame refresh hook; `VideoTexture` overrides this to bump `needsUpdate`. */
  update(): void {}
}

/** `Texture` built from raw RGBA8 bytes (procedural patterns, tests). */
export class DataTexture extends Texture {
  constructor(data: ArrayLike<number>, width: number, height: number) {
    super({ width, height, data });
    this.type = 'DataTexture';
    // three.js DataTexture disables flipping and mipmap generation.
    this.flipY = false;
    this.generateMipmaps = false;
  }
}

/**
 * Texture backed by a 2D canvas (three.js `CanvasTexture`).
 *
 * Redraw the canvas and set `needsUpdate = true` (the constructor does it
 * once) to upload the new pixels on the next render.
 */
export class CanvasTexture extends Texture {
  readonly isCanvasTexture = true;

  constructor(canvas: HTMLCanvasElement | OffscreenCanvas) {
    super(canvas);
    this.type = 'CanvasTexture';
    this.needsUpdate = true;
  }
}

export interface VideoTextureOptions {
  wrapS?: number;
  wrapT?: number;
  magFilter?: number;
  minFilter?: number;
}

/**
 * Texture backed by a `<video>` element (three.js `VideoTexture`).
 *
 * The renderer calls `update()` for every material map before syncing; when
 * the video has a current frame (`readyState >= HAVE_CURRENT_DATA`) and its
 * `currentTime` advanced, `needsUpdate` bumps so the frame uploads. Linear
 * filtering and no mipmaps match three.js defaults.
 */
export class VideoTexture extends Texture {
  readonly isVideoTexture = true;
  private lastVideoTime: number | null = null;

  constructor(video: TextureImage, options: VideoTextureOptions = {}) {
    super(video);
    this.type = 'VideoTexture';
    this.minFilter = options.minFilter ?? LinearFilter;
    this.magFilter = options.magFilter ?? LinearFilter;
    if (options.wrapS !== undefined) this.wrapS = options.wrapS;
    if (options.wrapT !== undefined) this.wrapT = options.wrapT;
    this.generateMipmaps = false;
    this.needsUpdate = true;
  }

  override update(): void {
    const video = this.image as unknown as {
      readyState?: number;
      HAVE_CURRENT_DATA?: number;
      currentTime?: number;
    } | null;
    if (!video || typeof video.readyState !== 'number') return;
    const readyState = video.HAVE_CURRENT_DATA ?? 2;
    if (video.readyState < readyState) return;
    if (typeof video.currentTime === 'number') {
      if (this.lastVideoTime !== null && this.lastVideoTime === video.currentTime) return;
      this.lastVideoTime = video.currentTime;
    }
    this.needsUpdate = true;
  }
}

/**
 * Loads an image URL, decodes it and stores top-down RGBA8 pixels.
 *
 * Extends `Loader` so it shares `path`/`manager`/`loadAsync`/events with the
 * other compat loaders; `LoadingManager` item callbacks and URL modifiers are
 * applied around the fetch/decode step.
 */
export class TextureLoader extends Loader {
  private readonly cache = new Map<string, Texture>();
  private readonly pending = new Map<string, Promise<Texture>>();

  constructor(manager: LoadingManager = DefaultLoadingManager) {
    super(manager);
  }

  /**
   * Start loading `url` and return the (initially image-less) texture at once,
   * mirroring three.js. `needsUpdate` is set when decoding finishes, so the
   * bridge uploads it on the next frame.
   */
  override load(
    url: string,
    onLoad?: (texture: Texture) => void,
    _onProgress?: (event: ProgressEvent) => void,
    onError?: (error: unknown) => void,
  ): Texture {
    const cached = this.cache.get(url);
    if (cached) {
      onLoad?.(cached);
      this.dispatchEvent({ type: 'load', texture: cached, url });
      return cached;
    }

    const resolved = this.manager.resolveURL(`${this.path}${url}`);
    const texture = new Texture();
    texture.name = url;
    this.cache.set(url, texture);
    this.manager.itemStart(url);

    const promise = (async () => {
      try {
        const response = await fetch(resolved);
        if (!response.ok) {
          throw new Error(`TextureLoader: ${response.status} ${response.statusText} for ${url}`);
        }
        const pixels = await decodeBlob(await response.blob());
        texture.image = pixels;
        texture.needsUpdate = true;
        onLoad?.(texture);
        this.dispatchEvent({ type: 'load', texture, url });
        return texture;
      } catch (error) {
        this.dispatchEvent({ type: 'error', error, url });
        throw error;
      }
    })();

    this.pending.set(url, promise);
    promise.then(
      () => this.manager.itemEnd(url),
      (error) => {
        this.manager.itemError(url);
        onError?.(error);
      },
    );
    return texture;
  }

  /** `load()` plus a promise that resolves once the pixels are decoded. */
  override async loadAsync(url: string): Promise<Texture> {
    this.load(url);
    const task = this.pending.get(url);
    return task ? task : this.cache.get(url)!;
  }

  getCached(url: string): Texture | null {
    return this.cache.get(url) ?? null;
  }

  isCached(url: string): boolean {
    return this.cache.has(url);
  }

  /** Drop cached textures (their engine copies are released by the bridge). */
  dispose(): void {
    for (const texture of this.cache.values()) texture.dispose();
    this.cache.clear();
    this.pending.clear();
  }
}

/** Read `texture.image` into uploadable pixels, or `null` when not ready. */
export function texturePixels(texture: Texture): TexturePixels | null {
  const image = texture.image as Partial<TexturePixels> & Partial<ImageData> | null;
  if (!image) return null;

  const width = Math.floor(Number(image.width ?? 0));
  const height = Math.floor(Number(image.height ?? 0));
  if (!(width > 0) || !(height > 0)) return null;

  const data = image.data;
  if (data && typeof (data as ArrayLike<number>).length === 'number') {
    if ((data as ArrayLike<number>).length !== width * height * 4) return null;
    return {
      width,
      height,
      data:
        (data as unknown) instanceof Uint8Array
          ? (data as Uint8Array)
          : Uint8Array.from(data as ArrayLike<number>),
    };
  }

  return drawablePixels(texture.image);
}

/** Pixels ready for upload, applying `flipY` when requested. */
export function uploadPixels(texture: Texture): TexturePixels | null {
  const pixels = texturePixels(texture);
  if (!pixels) return null;
  return texture.flipY ? flipRows(pixels) : pixels;
}

/** Flip an RGBA8 image vertically (row 0 becomes the last row). */
export function flipRows(pixels: TexturePixels): TexturePixels {
  const { width, height, data } = pixels;
  const rowBytes = width * 4;
  const out = new Uint8Array(data.length);
  for (let y = 0; y < height; y += 1) {
    const source = (height - 1 - y) * rowBytes;
    out.set(data.subarray(source, source + rowBytes), y * rowBytes);
  }
  return { width, height, data: out };
}

/** three.js wrapping constant → engine `wrap_s`/`wrap_t` name. */
export function wrapModeName(mode: number): 'repeat' | 'clamp' | 'mirror' {
  switch (mode) {
    case RepeatWrapping:
      return 'repeat';
    case MirroredRepeatWrapping:
      return 'mirror';
    default:
      return 'clamp';
  }
}

/** three.js minification filter → engine `filter` name. */
export function filterModeName(mode: number): 'nearest' | 'linear' | 'mipmap' {
  switch (mode) {
    case NearestFilter:
      return 'nearest';
    case LinearFilter:
      return 'linear';
    default:
      return 'mipmap';
  }
}

async function decodeBlob(blob: Blob): Promise<TexturePixels> {
  if (typeof createImageBitmap === 'function') {
    const bitmap = await createImageBitmap(blob);
    try {
      const pixels = drawablePixels(bitmap);
      if (!pixels) throw new Error('TextureLoader: could not read decoded pixels');
      return pixels;
    } finally {
      bitmap.close?.();
    }
  }

  // Older browsers: decode through an <img> + object URL.
  if (typeof document === 'undefined') {
    throw new Error('TextureLoader: no image decoder available');
  }
  const url = URL.createObjectURL(blob);
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    const pixels = drawablePixels(image);
    if (!pixels) throw new Error('TextureLoader: could not read decoded pixels');
    return pixels;
  } finally {
    URL.revokeObjectURL(url);
  }
}

function drawablePixels(source: TextureImage | null): TexturePixels | null {
  if (!source) return null;
  const candidate = source as {
    naturalWidth?: number;
    naturalHeight?: number;
    displayWidth?: number;
    displayHeight?: number;
    width?: number;
    height?: number;
  };
  const width = Math.floor(
    Number(candidate.naturalWidth ?? candidate.displayWidth ?? candidate.width ?? 0),
  );
  const height = Math.floor(
    Number(candidate.naturalHeight ?? candidate.displayHeight ?? candidate.height ?? 0),
  );
  if (!(width > 0) || !(height > 0)) return null;

  try {
    let context: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D | null = null;
    if (typeof OffscreenCanvas !== 'undefined') {
      context = new OffscreenCanvas(width, height).getContext('2d');
    } else if (typeof document !== 'undefined') {
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      context = canvas.getContext('2d', { willReadFrequently: true });
    }
    if (!context) return null;
    context.drawImage(source as CanvasImageSource, 0, 0, width, height);
    const image = context.getImageData(0, 0, width, height);
    return { width, height, data: new Uint8Array(image.data) };
  } catch {
    return null;
  }
}
