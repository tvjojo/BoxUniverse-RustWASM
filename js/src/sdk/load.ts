/**
 * Async `.boxscene` loader: resolves `material.map` asset references before
 * handing the document to the Rust runtime.
 *
 * The Rust `boxscene_load()` call is synchronous, while fetching and decoding
 * images is not. `loadBoxScene()` bridges the two:
 *
 *  1. validate the document with the shared TypeScript validator;
 *  2. fetch every referenced `png` / `jpg` / `jpeg` asset (checking declared
 *     `bytes` and `sha256` when present);
 *  3. decode it to top-down RGBA8 pixels and upload it under the asset id via
 *     `upload_texture(assetId, ...)`;
 *  4. call `engine.boxscene_load(json)`, which binds each `material.map` to
 *     the uploaded texture and applies `uvRepeat` / `uvOffset` /
 *     `uvRotation` / `uvCenter`.
 *
 * Nothing in this module touches a GL context; pixels are decoded on the CPU
 * (ImageBitmap / 2D canvas) and always go through the Rust upload API.
 */

import { MAX_ASSET_BYTES, validateBoxScene, type Issue } from '../format/boxscene.js';
import type { BoxSceneData } from './scene.js';

/** Tightly packed RGBA8 pixels (row 0 = top of the image). */
export interface TexturePixels {
  width: number;
  height: number;
  data: Uint8Array;
}

/** One texture asset declared in `assets.files`. */
export interface BoxSceneAsset {
  id: string;
  url: string;
  type: string;
  bytes?: number;
  sha256?: string;
}

/** Structural subset of `BoxEngineWasm` needed by `loadBoxScene()`. */
export interface BoxSceneLoadEngine {
  boxscene_load(json: string): void;
  upload_texture(
    name: string,
    width: number,
    height: number,
    pixels: Uint8Array,
    wrapS: string,
    wrapT: string,
    filter: string,
  ): number;
  texture_slot(name: string): number | undefined;
  remove_texture?(name: string): boolean;
  boxscene_warnings?(): string[];
  boxscene_missing_textures?(): string[];
}

/** A `.boxscene` source accepted by `loadBoxScene()`. */
export type BoxSceneSource =
  | BoxSceneData
  | string
  | { buildValidated(): BoxSceneData };

export interface BoxSceneLoadOptions {
  /** Overrides `assets.baseUrl` (e.g. `'/cdn/scenes/'`). */
  baseUrl?: string;
  fetch?: typeof fetch;
  decode?: (bytes: Uint8Array, asset: BoxSceneAsset) => Promise<TexturePixels> | TexturePixels;
  /** Verify `sha256` when the manifest declares it (default `true`). */
  verifySha256?: boolean;
  /** Keep textures already uploaded under the same id (default `true`). */
  reuseTextures?: boolean;
  signal?: AbortSignal;
}

export interface LoadedTextureInfo {
  id: string;
  url: string;
  width: number;
  height: number;
  /** Encoded bytes fetched for this load (`0` when reused). */
  decodedBytes: number;
  reused: boolean;
}

export interface BoxSceneLoadReport {
  scene: BoxSceneData;
  textures: LoadedTextureInfo[];
  warnings: string[];
  missingTextures: string[];
}

export type BoxSceneLoadErrorCode =
  | 'invalid_scene'
  | 'unsupported_texture_type'
  | 'fetch_unavailable'
  | 'asset_fetch_failed'
  | 'asset_size_mismatch'
  | 'asset_hash_mismatch'
  | 'crypto_unavailable'
  | 'decode_unavailable'
  | 'asset_decode_failed'
  | 'texture_upload_failed'
  | 'texture_bind_failed';

/** Failure while resolving or uploading a `.boxscene` texture asset. */
export class BoxSceneLoadError extends Error {
  readonly code: BoxSceneLoadErrorCode;
  readonly assetId?: string;
  readonly issues: Issue[];

  constructor(
    code: BoxSceneLoadErrorCode,
    message: string,
    options: { assetId?: string; issues?: Issue[] } = {},
  ) {
    super(message);
    this.name = 'BoxSceneLoadError';
    this.code = code;
    this.assetId = options.assetId;
    this.issues = options.issues ?? [];
  }
}

const IMAGE_MIME: Record<string, string> = {
  png: 'image/png',
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
};

function isSceneBuilder(value: unknown): value is { buildValidated(): BoxSceneData } {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof (value as { buildValidated?: unknown }).buildValidated === 'function'
  );
}

/**
 * Unique texture assets referenced by `material.map`, in first-use order.
 * Unreferenced manifest entries are intentionally not fetched.
 */
export function boxSceneTextureAssets(scene: BoxSceneData): BoxSceneAsset[] {
  const refs = new Set<string>();
  for (const node of scene.scene?.nodes ?? []) {
    const map = node.material?.map;
    if (typeof map === 'string') refs.add(map);
  }
  const files = scene.assets?.files ?? [];
  const out: BoxSceneAsset[] = [];
  for (const id of refs) {
    const file = files.find((candidate) => candidate.id === id);
    if (!file) {
      throw new BoxSceneLoadError(
        'invalid_scene',
        `texture asset '${id}' is not declared in assets.files`,
        { assetId: id },
      );
    }
    out.push({ ...file });
  }
  return out;
}

/** Join `baseUrl` and a safe relative asset url without normalising it away. */
export function resolveBoxSceneAssetUrl(baseUrl: string, url: string): string {
  if (!baseUrl) return url;
  return baseUrl.endsWith('/') ? `${baseUrl}${url}` : `${baseUrl}/${url}`;
}

async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) {
    throw new BoxSceneLoadError('crypto_unavailable', 'crypto.subtle is unavailable');
  }
  const copy = new Uint8Array(bytes);
  const digest = await subtle.digest('SHA-256', copy);
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, '0')).join('');
}

function pixelsFromDrawable(
  source: CanvasImageSource,
  width: number,
  height: number,
): TexturePixels {
  if (width <= 0 || height <= 0) {
    throw new BoxSceneLoadError('asset_decode_failed', `image has invalid size ${width}x${height}`);
  }
  let canvas: OffscreenCanvas | HTMLCanvasElement;
  if (typeof OffscreenCanvas !== 'undefined') {
    canvas = new OffscreenCanvas(width, height);
  } else if (typeof document !== 'undefined') {
    canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
  } else {
    throw new BoxSceneLoadError(
      'decode_unavailable',
      'no image decoder in this environment; pass options.decode',
    );
  }
  const context = canvas.getContext('2d', { willReadFrequently: true }) as
    | CanvasRenderingContext2D
    | OffscreenCanvasRenderingContext2D
    | null;
  if (!context) {
    throw new BoxSceneLoadError('asset_decode_failed', '2D canvas context unavailable');
  }
  context.drawImage(source, 0, 0, width, height);
  const image = context.getImageData(0, 0, width, height);
  const data = new Uint8Array(image.data);
  return { width, height, data };
}

/** Default browser decoder: Blob -> ImageBitmap / HTMLImageElement -> RGBA8. */
async function decodeImageBytes(
  bytes: Uint8Array,
  asset: BoxSceneAsset,
): Promise<TexturePixels> {
  const mime = IMAGE_MIME[asset.type];
  if (!mime) {
    throw new BoxSceneLoadError(
      'unsupported_texture_type',
      `material.map asset '${asset.id}' has unsupported type '${asset.type}'`,
      { assetId: asset.id },
    );
  }
  const blobBytes = new Uint8Array(bytes);
  if (typeof createImageBitmap === 'function') {
    const bitmap = await createImageBitmap(new Blob([blobBytes], { type: mime }));
    try {
      return pixelsFromDrawable(bitmap, bitmap.width, bitmap.height);
    } finally {
      bitmap.close?.();
    }
  }
  if (typeof Image !== 'undefined' && typeof URL?.createObjectURL === 'function') {
    const objectUrl = URL.createObjectURL(new Blob([blobBytes], { type: mime }));
    try {
      const image = new Image();
      await new Promise<void>((resolve, reject) => {
        image.onload = () => resolve();
        image.onerror = () => reject(new Error('image decode failed'));
        image.src = objectUrl;
      });
      return pixelsFromDrawable(image, image.naturalWidth, image.naturalHeight);
    } finally {
      URL.revokeObjectURL(objectUrl);
    }
  }
  throw new BoxSceneLoadError(
    'decode_unavailable',
    'no image decoder in this environment; pass options.decode',
    { assetId: asset.id },
  );
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Load a `.boxscene` document with its declared texture assets.
 *
 * Texture uploads happen before `boxscene_load()` so the runtime can bind
 * `material.map` immediately. If loading fails after new textures were
 * uploaded, those textures are removed again.
 */
export async function loadBoxScene(
  engine: BoxSceneLoadEngine,
  source: BoxSceneSource,
  options: BoxSceneLoadOptions = {},
): Promise<BoxSceneLoadReport> {
  const document = isSceneBuilder(source) ? source.buildValidated() : source;
  let scene: BoxSceneData;
  if (typeof document === 'string') {
    let parsed: unknown;
    try {
      parsed = JSON.parse(document);
    } catch (error) {
      const issues: Issue[] = [
        { code: 'invalid_json', path: '$', message: errorMessage(error) },
      ];
      throw new BoxSceneLoadError('invalid_scene', 'invalid .boxscene JSON', { issues });
    }
    const report = validateBoxScene(parsed);
    if (!report.ok) {
      throw new BoxSceneLoadError('invalid_scene', 'invalid .boxscene document', {
        issues: report.errors,
      });
    }
    scene = parsed as BoxSceneData;
  } else {
    const report = validateBoxScene(document);
    if (!report.ok) {
      throw new BoxSceneLoadError('invalid_scene', 'invalid .boxscene document', {
        issues: report.errors,
      });
    }
    scene = document;
  }

  const json = JSON.stringify(scene);
  const assets = boxSceneTextureAssets(scene);
  const baseUrl = options.baseUrl ?? scene.assets?.baseUrl ?? '';
  const fetchImpl = options.fetch ?? globalThis.fetch?.bind(globalThis);
  const reuse = options.reuseTextures !== false;
  const textures: LoadedTextureInfo[] = [];
  const uploaded: string[] = [];

  try {
    for (const asset of assets) {
      const url = resolveBoxSceneAssetUrl(baseUrl, asset.url);
      if (reuse && engine.texture_slot(asset.id) !== undefined) {
        textures.push({
          id: asset.id,
          url,
          width: 0,
          height: 0,
          decodedBytes: 0,
          reused: true,
        });
        continue;
      }
      if (!fetchImpl) {
        throw new BoxSceneLoadError(
          'fetch_unavailable',
          'fetch is unavailable; pass options.fetch',
          { assetId: asset.id },
        );
      }
      let response: Response;
      try {
        response = await fetchImpl(url, { signal: options.signal });
      } catch (error) {
        throw new BoxSceneLoadError(
          'asset_fetch_failed',
          `failed to fetch texture '${asset.id}' (${url}): ${errorMessage(error)}`,
          { assetId: asset.id },
        );
      }
      if (!response.ok) {
        throw new BoxSceneLoadError(
          'asset_fetch_failed',
          `failed to fetch texture '${asset.id}' (${url}): HTTP ${response.status}`,
          { assetId: asset.id },
        );
      }
      const bytes = new Uint8Array(await response.arrayBuffer());
      if (bytes.byteLength > MAX_ASSET_BYTES) {
        throw new BoxSceneLoadError(
          'asset_size_mismatch',
          `texture '${asset.id}' is ${bytes.byteLength} bytes, limit is ${MAX_ASSET_BYTES}`,
          { assetId: asset.id },
        );
      }
      if (asset.bytes !== undefined && bytes.byteLength !== asset.bytes) {
        throw new BoxSceneLoadError(
          'asset_size_mismatch',
          `texture '${asset.id}' is ${bytes.byteLength} bytes, manifest declares ${asset.bytes}`,
          { assetId: asset.id },
        );
      }
      if (asset.sha256 && options.verifySha256 !== false) {
        const actual = await sha256Hex(bytes);
        if (actual.toLowerCase() !== asset.sha256.toLowerCase()) {
          throw new BoxSceneLoadError(
            'asset_hash_mismatch',
            `texture '${asset.id}' sha256 mismatch: expected ${asset.sha256}, got ${actual}`,
            { assetId: asset.id },
          );
        }
      }
      let pixels: TexturePixels;
      try {
        pixels = options.decode
          ? await options.decode(bytes, asset)
          : await decodeImageBytes(bytes, asset);
      } catch (error) {
        if (error instanceof BoxSceneLoadError) throw error;
        throw new BoxSceneLoadError(
          'asset_decode_failed',
          `failed to decode texture '${asset.id}': ${errorMessage(error)}`,
          { assetId: asset.id },
        );
      }
      if (
        !pixels ||
        !Number.isInteger(pixels.width) ||
        !Number.isInteger(pixels.height) ||
        pixels.width <= 0 ||
        pixels.height <= 0 ||
        pixels.data.length !== pixels.width * pixels.height * 4
      ) {
        throw new BoxSceneLoadError(
          'asset_decode_failed',
          `texture '${asset.id}' decoder returned invalid RGBA8 pixels`,
          { assetId: asset.id },
        );
      }
      let slot: number;
      try {
        slot = engine.upload_texture(
          asset.id,
          pixels.width,
          pixels.height,
          pixels.data,
          'repeat',
          'repeat',
          'linear',
        );
      } catch (error) {
        throw new BoxSceneLoadError(
          'texture_upload_failed',
          `failed to upload texture '${asset.id}': ${errorMessage(error)}`,
          { assetId: asset.id },
        );
      }
      if (engine.texture_slot(asset.id) === undefined) {
        throw new BoxSceneLoadError(
          'texture_upload_failed',
          `texture '${asset.id}' was not registered (slot ${slot})`,
          { assetId: asset.id },
        );
      }
      uploaded.push(asset.id);
      textures.push({
        id: asset.id,
        url,
        width: pixels.width,
        height: pixels.height,
        decodedBytes: bytes.byteLength,
        reused: false,
      });
    }

    engine.boxscene_load(json);
    const missing = engine.boxscene_missing_textures?.() ?? [];
    if (missing.length > 0) {
      throw new BoxSceneLoadError(
        'texture_bind_failed',
        `texture assets were not bound after load: ${missing.join(', ')}`,
        { assetId: missing[0] },
      );
    }
    return {
      scene,
      textures,
      warnings: engine.boxscene_warnings?.() ?? [],
      missingTextures: missing,
    };
  } catch (error) {
    if (engine.remove_texture) {
      for (const id of uploaded) {
        try {
          engine.remove_texture(id);
        } catch {
          // Best-effort cleanup; the original failure is more useful.
        }
      }
    }
    throw error;
  }
}
