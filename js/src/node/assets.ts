/**
 * Asset security for server-side tooling (P2-D4).
 *
 * A `.boxscene` may reference assets; anything that resolves those references
 * on a machine with a filesystem or a network must enforce:
 *
 *   - **path**: relative urls only, no traversal, no schemes, no escapes —
 *     resolved paths must stay inside a configured base directory;
 *   - **size**: per-file and total byte caps checked *before* reading;
 *   - **timeout**: remote fetches are aborted on a deadline, and streamed
 *     reads stop as soon as the cap is exceeded.
 *
 * Remote loading is **off by default** (SSRF posture): enabling it requires an
 * explicit host allowlist, and loopback / private addresses stay blocked
 * unless `allowPrivateHosts` is set (tests and trusted LAN tools only).
 */

import fs from 'node:fs';
import path from 'node:path';

import {
  MAX_ASSET_BYTES,
  unsafeAssetUrl,
} from '../format/boxscene.js';

export type AssetErrorCode =
  | 'unsafe_asset_url'
  | 'invalid_asset_url'
  | 'asset_missing'
  | 'asset_not_a_file'
  | 'asset_too_large'
  | 'assets_too_large'
  | 'unsupported_asset_type'
  | 'remote_blocked'
  | 'host_not_allowed'
  | 'private_host_blocked'
  | 'asset_timeout'
  | 'asset_fetch_failed'
  | 'base_dir_missing';

export class AssetError extends Error {
  readonly code: AssetErrorCode;
  readonly url: string;

  constructor(code: AssetErrorCode, url: string, message: string) {
    super(message);
    this.name = 'AssetError';
    this.code = code;
    this.url = url;
  }
}

export interface AssetPolicy {
  /** Local root directory. Required for local reads. */
  baseDir?: string;
  /** Per-file byte cap (default 64 MiB). */
  maxBytes?: number;
  /** Total byte cap across a manifest (default 256 MiB). */
  maxTotalBytes?: number;
  /** Lower-case extensions without the dot. */
  allowedExtensions?: string[];
  /** Permit `http(s)` fetches (default false). */
  allowRemote?: boolean;
  /** Hosts allowed for remote fetches; required when `allowRemote`. */
  allowedHosts?: string[];
  /** Allow loopback / RFC1918 hosts (tests and trusted LAN only). */
  allowPrivateHosts?: boolean;
  /** Remote deadline in milliseconds (default 10 000). */
  timeoutMs?: number;
}

export const DEFAULT_ALLOWED_EXTENSIONS = [
  'glb',
  'gltf',
  'png',
  'jpg',
  'jpeg',
  'ktx2',
  'bin',
  'hdr',
  'json',
  'wasm',
];

const DEFAULT_MAX_BYTES = MAX_ASSET_BYTES;
const DEFAULT_MAX_TOTAL_BYTES = 256 * 1024 * 1024;
const DEFAULT_TIMEOUT_MS = 10_000;

function policyValue<T>(policy: AssetPolicy, key: keyof AssetPolicy, fallback: T): T {
  const value = policy[key];
  return (value === undefined ? fallback : value) as T;
}

/**
 * Resolve a `.boxscene` asset url against a base directory, enforcing the
 * shared url safety rules plus containment inside `baseDir`.
 *
 * Returns the absolute path; throws [`AssetError`] with a structured code.
 */
export function resolveAssetPath(baseDir: string, url: string): string {
  // Local loaders never reach the network: a scheme means "remote" here.
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(url)) {
    throw new AssetError(
      'remote_blocked',
      url,
      `remote assets are rejected by the local loader: ${url}`,
    );
  }

  const safetyCode = unsafeAssetUrl(url);
  if (safetyCode) {
    throw new AssetError(
      safetyCode === 'invalid_asset_url' ? 'invalid_asset_url' : 'unsafe_asset_url',
      url,
      `unsafe asset url '${url}' (${safetyCode})`,
    );
  }

  const root = path.resolve(baseDir);
  if (!fs.existsSync(root)) {
    throw new AssetError('base_dir_missing', url, `base directory '${root}' does not exist`);
  }

  const relative = url.replace(/^\.\//, '');
  const resolved = path.resolve(root, relative);
  const rootWithSep = root.endsWith(path.sep) ? root : root + path.sep;
  if (resolved !== root && !resolved.startsWith(rootWithSep)) {
    throw new AssetError(
      'unsafe_asset_url',
      url,
      `resolved path '${resolved}' escapes base directory '${root}'`,
    );
  }

  // Follow symlinks too: a link *inside* baseDir must not point outside it.
  try {
    const realRoot = fs.realpathSync(root);
    const real = fs.realpathSync(resolved);
    const realRootSep = realRoot.endsWith(path.sep) ? realRoot : realRoot + path.sep;
    if (real !== realRoot && !real.startsWith(realRootSep)) {
      throw new AssetError(
        'unsafe_asset_url',
        url,
        `resolved path '${real}' escapes base directory '${realRoot}'`,
      );
    }
  } catch (error) {
    // Missing files are reported by the caller with more context.
    if (error instanceof AssetError) throw error;
  }
  return resolved;
}

function checkExtension(url: string, policy: AssetPolicy): void {
  const allowed = policyValue<string[]>(
    policy,
    'allowedExtensions',
    DEFAULT_ALLOWED_EXTENSIONS,
  );
  const ext = path.extname(url.split('?')[0]).replace('.', '').toLowerCase();
  if (!allowed.includes(ext)) {
    throw new AssetError(
      'unsupported_asset_type',
      url,
      `asset extension '${ext || '(none)'}' is not in the allowlist`,
    );
  }
}

/**
 * Read a local asset after enforcing path containment, extension allowlist and
 * the per-file size cap (checked from `stat` *and* after the read).
 */
export function readLocalAsset(
  baseDir: string,
  url: string,
  policy: AssetPolicy = {},
): Buffer {
  checkExtension(url, policy);
  const resolved = resolveAssetPath(baseDir, url);

  let stats: fs.Stats;
  try {
    stats = fs.statSync(resolved);
  } catch {
    throw new AssetError('asset_missing', url, `asset '${resolved}' does not exist`);
  }
  if (!stats.isFile()) {
    throw new AssetError('asset_not_a_file', url, `asset '${resolved}' is not a file`);
  }

  const maxBytes = policyValue<number>(policy, 'maxBytes', DEFAULT_MAX_BYTES);
  if (stats.size > maxBytes) {
    throw new AssetError(
      'asset_too_large',
      url,
      `asset is ${stats.size} bytes, cap is ${maxBytes}`,
    );
  }

  const buffer = fs.readFileSync(resolved);
  if (buffer.byteLength > maxBytes) {
    throw new AssetError(
      'asset_too_large',
      url,
      `asset grew to ${buffer.byteLength} bytes during read, cap is ${maxBytes}`,
    );
  }
  return buffer;
}

/** Loopback / link-local / RFC1918 / ULA addresses (SSRF guard). */
export function isPrivateHost(hostname: string): boolean {
  const host = hostname.replace(/^\[|\]$/g, '').toLowerCase();
  if (host === 'localhost' || host.endsWith('.localhost')) return true;
  if (host === '::1' || host === '::' || host === '0.0.0.0') return true;
  if (host.startsWith('fc') || host.startsWith('fd') || host.startsWith('fe80')) return true;

  const ipv4 = host.match(/^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/);
  if (!ipv4) return false;
  const [a, b] = [Number(ipv4[1]), Number(ipv4[2])];
  if (a === 10 || a === 127 || a === 0) return true;
  if (a === 172 && b >= 16 && b <= 31) return true;
  if (a === 192 && b === 168) return true;
  if (a === 169 && b === 254) return true;
  return false;
}

/**
 * Fetch a remote asset with deadline, size cap and host allowlist.
 *
 * Requires `allowRemote: true` plus a non-empty `allowedHosts` list; private
 * hosts stay blocked unless `allowPrivateHosts: true`.
 */
export async function fetchAsset(url: string, policy: AssetPolicy = {}): Promise<Buffer> {
  if (!policy.allowRemote) {
    throw new AssetError(
      'remote_blocked',
      url,
      'remote assets are disabled; set allowRemote plus allowedHosts to opt in',
    );
  }

  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    throw new AssetError('invalid_asset_url', url, ` '${url}' is not a valid URL`);
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
    throw new AssetError(
      'unsafe_asset_url',
      url,
      `protocol '${parsed.protocol}' is not allowed`,
    );
  }

  const allowedHosts = policy.allowedHosts ?? [];
  if (allowedHosts.length === 0) {
    throw new AssetError(
      'host_not_allowed',
      url,
      'allowedHosts is empty; refusing to fetch any host',
    );
  }
  if (!allowedHosts.includes(parsed.hostname)) {
    throw new AssetError(
      'host_not_allowed',
      url,
      `host '${parsed.hostname}' is not in allowedHosts`,
    );
  }
  if (!policy.allowPrivateHosts && isPrivateHost(parsed.hostname)) {
    throw new AssetError(
      'private_host_blocked',
      url,
      `host '${parsed.hostname}' resolves to a private/loopback address`,
    );
  }

  checkExtension(url, policy);
  const maxBytes = policyValue<number>(policy, 'maxBytes', DEFAULT_MAX_BYTES);
  const timeoutMs = policyValue<number>(policy, 'timeoutMs', DEFAULT_TIMEOUT_MS);

  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetch(url, { signal: controller.signal });
    if (!response.ok) {
      throw new AssetError(
        'asset_fetch_failed',
        url,
        `HTTP ${response.status} ${response.statusText}`,
      );
    }

    const declared = Number(response.headers.get('content-length') ?? '0');
    if (Number.isFinite(declared) && declared > maxBytes) {
      throw new AssetError(
        'asset_too_large',
        url,
        `server declares ${declared} bytes, cap is ${maxBytes}`,
      );
    }

    const chunks: Buffer[] = [];
    let total = 0;
    const body = response.body;
    if (body) {
      const reader = body.getReader();
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        total += value.byteLength;
        if (total > maxBytes) {
          await reader.cancel().catch(() => undefined);
          throw new AssetError(
            'asset_too_large',
            url,
            `stream exceeded ${maxBytes} bytes before completion`,
          );
        }
        chunks.push(Buffer.from(value));
      }
    }
    return Buffer.concat(chunks, total);
  } catch (error) {
    if (error instanceof AssetError) throw error;
    if ((error as Error)?.name === 'AbortError') {
      throw new AssetError(
        'asset_timeout',
        url,
        `fetch exceeded the ${timeoutMs}ms deadline`,
      );
    }
    throw new AssetError(
      'asset_fetch_failed',
      url,
      `fetch failed: ${error instanceof Error ? error.message : String(error)}`,
    );
  } finally {
    clearTimeout(timer);
  }
}

export interface ResolvedAsset {
  id: string;
  url: string;
  bytes: number;
  buffer: Buffer;
}

/**
 * Resolve every file of a `.boxscene` manifest against a local base directory,
 * enforcing the declared `bytes` (when present) and the policy caps.
 */
export function readSceneAssets(
  scene: {
    assets?: {
      baseUrl?: string;
      files: Array<{ id: string; url: string; type: string; bytes?: number }>;
    };
  },
  policy: AssetPolicy = {},
): ResolvedAsset[] {
  const files = scene.assets?.files ?? [];
  if (files.length === 0) return [];

  const baseDir = policy.baseDir;
  if (!baseDir) {
    throw new AssetError('base_dir_missing', '', 'policy.baseDir is required to read assets');
  }

  const maxTotal = policyValue<number>(policy, 'maxTotalBytes', DEFAULT_MAX_TOTAL_BYTES);
  const resolved: ResolvedAsset[] = [];
  let total = 0;

  for (const file of files) {
    const buffer = readLocalAsset(baseDir, file.url, policy);
    if (typeof file.bytes === 'number' && buffer.byteLength > file.bytes) {
      throw new AssetError(
        'asset_too_large',
        file.url,
        `asset is ${buffer.byteLength} bytes but the manifest declares ${file.bytes}`,
      );
    }
    total += buffer.byteLength;
    if (total > maxTotal) {
      throw new AssetError(
        'assets_too_large',
        file.url,
        `manifest total ${total} bytes exceeds cap ${maxTotal}`,
      );
    }
    resolved.push({ id: file.id, url: file.url, bytes: buffer.byteLength, buffer });
  }
  return resolved;
}