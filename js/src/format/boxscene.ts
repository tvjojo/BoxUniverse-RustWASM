/**
 * `.boxscene` v1 validator — the TypeScript twin of
 * `crates/boxengine-format/src/lib.rs`.
 *
 * The two implementations are held in lock-step by the shared fixture corpus
 * in `testdata/boxscene/cases.json` (see `js/tests/boxscene.test.ts` and
 * `crates/boxengine-format/tests/test_boxscene.rs`).
 *
 * Contract:
 *   - invalid input produces structured errors (`code` + `path` + `message`);
 *   - recognised-but-unsupported fields warn instead of failing;
 *   - asset URLs must be safe relative paths (no traversal / schemes / escapes).
 */

export const BOXSCENE_VERSION = '1.0';
export const MAX_NODES = 4096;
export const MAX_LIGHTS = 8;
export const MAX_CAMERAS = 8;
export const MAX_ASSETS = 256;
export const MAX_ASSET_BYTES = 64 * 1024 * 1024;
export const MAX_TOTAL_ASSET_BYTES = 256 * 1024 * 1024;
export const MAX_ID_LEN = 64;
export const MAX_URL_LEN = 512;
export const MAX_ASSET_URL_LEN = 256;

export const codes = {
  INVALID_JSON: 'invalid_json',
  INVALID_ROOT: 'invalid_root',
  MISSING_VERSION: 'missing_version',
  INVALID_VERSION: 'invalid_version',
  UNSUPPORTED_VERSION: 'unsupported_version',
  ENGINE_VERSION_UNSUPPORTED: 'engine_version_unsupported',
  TOO_MANY_NODES: 'too_many_nodes',
  TOO_MANY_LIGHTS: 'too_many_lights',
  TOO_MANY_CAMERAS: 'too_many_cameras',
  TOO_MANY_ASSETS: 'too_many_assets',
  INVALID_ID: 'invalid_id',
  DUPLICATE_ID: 'duplicate_id',
  UNKNOWN_NODE_TYPE: 'unknown_node_type',
  MISSING_GEOMETRY: 'missing_geometry',
  GEOMETRY_NOT_ALLOWED: 'geometry_not_allowed',
  UNSUPPORTED_GEOMETRY: 'unsupported_geometry',
  INVALID_GEOMETRY_PARAMS: 'invalid_geometry_params',
  INVALID_TRANSFORM: 'invalid_transform',
  INVALID_VISIBLE: 'invalid_visible',
  UNKNOWN_CHILD: 'unknown_child',
  DUPLICATE_CHILD: 'duplicate_child',
  CYCLIC_HIERARCHY: 'cyclic_hierarchy',
  INVALID_COLOR: 'invalid_color',
  INVALID_MATERIAL: 'invalid_material',
  INVALID_LIGHT_TYPE: 'invalid_light_type',
  INVALID_LIGHT: 'invalid_light',
  INVALID_BACKGROUND: 'invalid_background',
  INVALID_FIELD_TYPE: 'invalid_field_type',
  INVALID_ASSET_URL: 'invalid_asset_url',
  UNSAFE_ASSET_URL: 'unsafe_asset_url',
  DUPLICATE_ASSET_ID: 'duplicate_asset_id',
  UNSUPPORTED_ASSET_TYPE: 'unsupported_asset_type',
  ASSET_TOO_LARGE: 'asset_too_large',
  ASSETS_TOO_LARGE: 'assets_too_large',
  INVALID_SHA256: 'invalid_sha256',
  INVALID_TEXTURE: 'invalid_texture',
  UNKNOWN_ASSET: 'unknown_asset',

  UNKNOWN_FIELD: 'unknown_field',
  SHADOW_FLAGS_IGNORED: 'shadow_flags_ignored',
  ENVIRONMENT_UNSUPPORTED: 'environment_unsupported',
  ASSET_SIZE_UNKNOWN: 'asset_size_unknown',
} as const;

export type IssueCode = (typeof codes)[keyof typeof codes];

export interface Issue {
  code: string;
  path: string;
  message: string;
}

export interface Validation {
  ok: boolean;
  errors: Issue[];
  warnings: Issue[];
}

type JsonObject = Record<string, unknown>;

function issue(code: string, path: string, message: string): Issue {
  return { code, path, message };
}

function isObject(value: unknown): value is JsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value);
}

function unknownKeys(
  value: JsonObject,
  path: string,
  known: string[],
  warnings: Issue[],
): void {
  for (const key of Object.keys(value)) {
    if (!known.includes(key)) {
      warnings.push(
        issue(codes.UNKNOWN_FIELD, `${path}/${key}`, `unknown field '${key}' is ignored`),
      );
    }
  }
}

function parseHex(s: string): [number, number, number] | null {
  if (!s.startsWith('#')) return null;
  const body = s.slice(1);
  if (body.length === 3) {
    if (!/^[0-9a-fA-F]{3}$/.test(body)) return null;
    const r = parseInt(body[0] + body[0], 16);
    const g = parseInt(body[1] + body[1], 16);
    const b = parseInt(body[2] + body[2], 16);
    return [r / 255, g / 255, b / 255];
  }
  if (body.length === 6) {
    if (!/^[0-9a-fA-F]{6}$/.test(body)) return null;
    const r = parseInt(body.slice(0, 2), 16);
    const g = parseInt(body.slice(2, 4), 16);
    const b = parseInt(body.slice(4, 6), 16);
    return [r / 255, g / 255, b / 255];
  }
  return null;
}

export function parseHexColor(s: string): [number, number, number] | null {
  return parseHex(s);
}

function percentDecode(s: string): string {
  // Invalid escape sequences are kept as-is (still rejected by the raw
  // control-character pass).
  return s.replace(/%([0-9a-fA-F]{2})/g, (_match, hex: string) =>
    String.fromCharCode(parseInt(hex, 16)),
  );
}

function hasControlOrSeparator(c: string): boolean {
  const code = c.charCodeAt(0);
  return code < 0x20 || code === 0x7f || c === '\\';
}

function unsafeSharedUrl(url: string): string | null {
  for (const c of url) {
    if (hasControlOrSeparator(c)) return codes.UNSAFE_ASSET_URL;
  }
  // blocks "http:", "ws:", "file:", "data:" and drive letters "C:"
  if (url.includes(':')) return codes.UNSAFE_ASSET_URL;
  if (url.startsWith('//')) return codes.UNSAFE_ASSET_URL;
  const decoded = percentDecode(url);
  for (const seg of decoded.split('/')) {
    if (seg === '..' || seg === '.') return codes.UNSAFE_ASSET_URL;
  }
  if (decoded.includes('\\') || decoded.includes('//')) return codes.UNSAFE_ASSET_URL;
  return null;
}

/** Safety rules for asset file urls (must stay relative to `baseUrl`). */
export function unsafeAssetUrl(url: string): string | null {
  if (url.length === 0 || url.length > MAX_ASSET_URL_LEN) return codes.INVALID_ASSET_URL;
  const shared = unsafeSharedUrl(url);
  if (shared) return shared;
  if (url.startsWith('/')) return codes.UNSAFE_ASSET_URL;
  return null;
}

/** `baseUrl` may be relative (`assets/`) or root-relative (`/assets/`). */
export function unsafeBaseUrl(url: string): string | null {
  if (url.length === 0 || url.length > MAX_URL_LEN) return codes.INVALID_ASSET_URL;
  return unsafeSharedUrl(url);
}

/** Returns the error code when the id is invalid, `null` when valid. */
export function invalidId(id: string): string | null {
  if (id.length === 0 || id.length > MAX_ID_LEN) return codes.INVALID_ID;
  if (id === '.' || id === '..') return codes.INVALID_ID;
  if (!/^[A-Za-z0-9_]/.test(id)) return codes.INVALID_ID;
  if (!/^[A-Za-z0-9_.:-]+$/.test(id)) return codes.INVALID_ID;
  return null;
}

function vec3(value: unknown): [number, number, number] | null {
  if (!Array.isArray(value) || value.length !== 3) return null;
  if (!value.every(isFiniteNumber)) return null;
  return [value[0], value[1], value[2]];
}

function checkVec3(
  object: JsonObject,
  key: string,
  path: string,
  errors: Issue[],
): [number, number, number] | null {
  if (!(key in object)) return null;
  const value = vec3(object[key]);
  if (!value) {
    errors.push(
      issue(
        codes.INVALID_TRANSFORM,
        path,
        `'${key}' must be an array of 3 finite numbers`,
      ),
    );
  }
  return value;
}

// ---------------------------------------------------------------------------
// Section validators
// ---------------------------------------------------------------------------

function validateMeta(
  root: JsonObject,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (!('meta' in root)) return;
  const meta = root.meta;
  if (!isObject(meta)) {
    errors.push(issue(codes.INVALID_FIELD_TYPE, '$/meta', "'meta' must be an object"));
    return;
  }
  unknownKeys(meta, '$/meta', ['generator', 'created'], warnings);
  for (const key of ['generator', 'created']) {
    if (key in meta && typeof meta[key] !== 'string') {
      errors.push(
        issue(
          codes.INVALID_FIELD_TYPE,
          `$/meta/${key}`,
          `'meta.${key}' must be a string`,
        ),
      );
    }
  }
}

function validateEngine(
  root: JsonObject,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (!('engine' in root)) return;
  const engine = root.engine;
  if (!isObject(engine)) {
    errors.push(
      issue(codes.INVALID_FIELD_TYPE, '$/engine', "'engine' must be an object"),
    );
    return;
  }
  unknownKeys(engine, '$/engine', ['minVersion'], warnings);
  if (!('minVersion' in engine)) return;
  const minVersion = engine.minVersion;
  if (typeof minVersion !== 'string') {
    errors.push(
      issue(
        codes.INVALID_FIELD_TYPE,
        '$/engine/minVersion',
        "'engine.minVersion' must be a string like \"1.0\"",
      ),
    );
    return;
  }
  if (minVersion === BOXSCENE_VERSION) return;
  if (minVersion.startsWith('1.')) {
    warnings.push(
      issue(
        codes.ENGINE_VERSION_UNSUPPORTED,
        '$/engine/minVersion',
        `scene requests engine >= ${minVersion}, this build is ${BOXSCENE_VERSION}; some fields may not be honoured`,
      ),
    );
    return;
  }
  errors.push(
    issue(
      codes.ENGINE_VERSION_UNSUPPORTED,
      '$/engine/minVersion',
      `scene requires engine >= ${minVersion}; this build only supports ${BOXSCENE_VERSION}`,
    ),
  );
}

function validateGeometry(
  geometry: unknown,
  nodePath: string,
  errors: Issue[],
  warnings: Issue[],
): void {
  const path = `${nodePath}/geometry`;
  if (!isObject(geometry)) {
    errors.push(issue(codes.INVALID_FIELD_TYPE, path, "'geometry' must be an object"));
    return;
  }
  unknownKeys(geometry, path, ['kind', 'params'], warnings);

  const kind = typeof geometry.kind === 'string' ? geometry.kind : '';
  const expectedLen =
    kind === 'box'
      ? 3
      : kind === 'sphere'
        ? 1
        : kind === 'plane' || kind === 'cylinder' || kind === 'cone' || kind === 'capsule'
          ? 2
          : null;
  if (expectedLen === null) {
    errors.push(
      kind === 'torus'
        ? issue(
            codes.UNSUPPORTED_GEOMETRY,
            `${path}/kind`,
            "geometry 'torus' is not part of .boxscene v1 (use the JS create_mesh API)",
          )
        : issue(
            codes.UNSUPPORTED_GEOMETRY,
            `${path}/kind`,
            `unsupported geometry kind '${kind}'`,
          ),
    );
    return;
  }

  if (!('params' in geometry)) {
    errors.push(
      issue(
        codes.INVALID_GEOMETRY_PARAMS,
        `${path}/params`,
        `geometry '${kind}' requires ${expectedLen} param(s)`,
      ),
    );
    return;
  }
  const params = geometry.params;
  if (!Array.isArray(params)) {
    errors.push(
      issue(
        codes.INVALID_GEOMETRY_PARAMS,
        `${path}/params`,
        "'geometry.params' must be an array of numbers",
      ),
    );
    return;
  }
  if (params.length !== expectedLen) {
    errors.push(
      issue(
        codes.INVALID_GEOMETRY_PARAMS,
        `${path}/params`,
        `geometry '${kind}' expects ${expectedLen} param(s), got ${params.length}`,
      ),
    );
    return;
  }
  if (!params.every(isFiniteNumber)) {
    errors.push(
      issue(
        codes.INVALID_GEOMETRY_PARAMS,
        `${path}/params`,
        'geometry params must be finite numbers',
      ),
    );
    return;
  }
  if (params.some((v) => v <= 0)) {
    errors.push(
      issue(
        codes.INVALID_GEOMETRY_PARAMS,
        `${path}/params`,
        `geometry '${kind}' params must all be positive`,
      ),
    );
    return;
  }
  if (kind === 'capsule' && params[1] < params[0] * 2) {
    errors.push(
      issue(
        codes.INVALID_GEOMETRY_PARAMS,
        `${path}/params`,
        `capsule height ${params[1]} must be >= 2 * radius ${params[0]}`,
      ),
    );
  }
}

function validateMaterial(
  material: unknown,
  nodePath: string,
  errors: Issue[],
  warnings: Issue[],
): void {
  const path = `${nodePath}/material`;
  if (!isObject(material)) {
    errors.push(issue(codes.INVALID_MATERIAL, path, "'material' must be an object"));
    return;
  }
  unknownKeys(
    material,
    path,
    [
      'kind',
      'color',
      'opacity',
      'roughness',
      'metalness',
      'emissive',
      'shade',
      'alphaTest',
      'map',
      'uvRepeat',
      'uvOffset',
      'uvRotation',
      'uvCenter',
    ],
    warnings,
  );
  if ('kind' in material) {
    const kind = material.kind;
    if (typeof kind !== 'string') {
      errors.push(
        issue(codes.INVALID_MATERIAL, `${path}/kind`, "'material.kind' must be a string"),
      );
    } else if (!['basic', 'lambert', 'phong', 'standard'].includes(kind)) {
      errors.push(
        issue(
          codes.INVALID_MATERIAL,
          `${path}/kind`,
          `unsupported material kind '${kind}'`,
        ),
      );
    }
  }
  if ('color' in material) {
    const color = material.color;
    if (typeof color !== 'string' || parseHex(color) === null) {
      errors.push(
        issue(
          codes.INVALID_COLOR,
          `${path}/color`,
          `invalid colour '${typeof color === 'string' ? color : '?'}'; expected #rgb or #rrggbb`,
        ),
      );
    }
  }
  for (const key of ['opacity', 'roughness', 'metalness', 'alphaTest']) {
    if (!(key in material)) continue;
    const value = material[key];
    if (!isFiniteNumber(value) || value < 0 || value > 1) {
      errors.push(
        issue(
          codes.INVALID_MATERIAL,
          `${path}/${key}`,
          `'material.${key}' must be a finite number in 0..=1`,
        ),
      );
    }
  }
  if ('emissive' in material) {
    const emissive = material.emissive;
    if (typeof emissive !== 'string' || parseHex(emissive) === null) {
      errors.push(
        issue(
          codes.INVALID_COLOR,
          `${path}/emissive`,
          "'material.emissive' must be a hex colour string",
        ),
      );
    }
  }
  if ('map' in material) {
    const map = material.map;
    if (typeof map !== 'string') {
      errors.push(
        issue(codes.INVALID_TEXTURE, `${path}/map`, "'material.map' must be an asset id string"),
      );
    } else if (invalidId(map) !== null) {
      errors.push(
        issue(codes.INVALID_TEXTURE, `${path}/map`, `invalid texture asset id '${map}'`),
      );
    }
  }
  for (const key of ['uvRepeat', 'uvOffset', 'uvCenter']) {
    if (!(key in material)) continue;
    const value = material[key];
    const ok =
      Array.isArray(value) && value.length === 2 && value.every((v) => isFiniteNumber(v));
    if (!ok) {
      errors.push(
        issue(
          codes.INVALID_TEXTURE,
          `${path}/${key}`,
          `'material.${key}' must be an array of 2 finite numbers`,
        ),
      );
    }
  }
  if ('uvRotation' in material && !isFiniteNumber(material.uvRotation)) {
    errors.push(
      issue(
        codes.INVALID_TEXTURE,
        `${path}/uvRotation`,
        "'material.uvRotation' must be a finite number (radians)",
      ),
    );
  }
}

/**
 * Resolve `material.map` against `assets.files` after the manifest has been
 * validated; mirrors `validate_texture_references` in the Rust validator.
 */
function validateTextureReferences(root: JsonObject, errors: Issue[]): void {
  const nodes = isObject(root.scene) && Array.isArray(root.scene.nodes) ? root.scene.nodes : [];
  const files =
    isObject(root.assets) && Array.isArray(root.assets.files) ? root.assets.files : null;
  const types = new Map<string, string>();
  if (files) {
    for (const file of files) {
      if (!isObject(file)) continue;
      if (typeof file.id !== 'string' || typeof file.type !== 'string') continue;
      if (invalidId(file.id) === null) types.set(file.id, file.type);
    }
  }
  for (const node of nodes) {
    if (!isObject(node) || !isObject(node.material)) continue;
    const map = node.material.map;
    if (typeof map !== 'string' || invalidId(map) !== null) continue;
    const id = typeof node.id === 'string' ? node.id : '?';
    const path = `$/scene/nodes/${id}/material/map`;
    if (!files) {
      errors.push(
        issue(
          codes.UNKNOWN_ASSET,
          path,
          `texture asset '${map}' is not declared in assets.files`,
        ),
      );
      continue;
    }
    const type = types.get(map);
    if (type === undefined) {
      errors.push(
        issue(
          codes.UNKNOWN_ASSET,
          path,
          `texture asset '${map}' is not declared in assets.files`,
        ),
      );
    } else if (!['png', 'jpg', 'jpeg'].includes(type)) {
      errors.push(
        issue(
          codes.INVALID_TEXTURE,
          path,
          `asset '${map}' has type '${type}'; material.map requires png, jpg or jpeg`,
        ),
      );
    }
  }
}

function validateTransform(
  transform: unknown,
  nodePath: string,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (transform === undefined) return;
  const path = `${nodePath}/transform`;
  if (!isObject(transform)) {
    errors.push(issue(codes.INVALID_TRANSFORM, path, "'transform' must be an object"));
    return;
  }
  unknownKeys(transform, path, ['position', 'rotation', 'scale'], warnings);
  checkVec3(transform, 'position', `${path}/position`, errors);
  checkVec3(transform, 'rotation', `${path}/rotation`, errors);
  if (!('scale' in transform)) return;
  const scale = vec3(transform.scale);
  if (!scale) {
    errors.push(
      issue(
        codes.INVALID_TRANSFORM,
        `${path}/scale`,
        "'scale' must be an array of 3 finite numbers",
      ),
    );
    return;
  }
  const names = ['x', 'y', 'z'];
  for (let i = 0; i < 3; i += 1) {
    const value = scale[i];
    if (Math.abs(value) < 1e-4) {
      errors.push(
        issue(
          codes.INVALID_TRANSFORM,
          `${path}/scale/${names[i]}`,
          `scale.${names[i]} must be non-zero (got ${value})`,
        ),
      );
    }
    if (Math.abs(value) > 1e6) {
      errors.push(
        issue(
          codes.INVALID_TRANSFORM,
          `${path}/scale/${names[i]}`,
          `scale.${names[i]} must be a finite number with |v| <= 1e6`,
        ),
      );
    }
  }
}

function validateNodes(
  scene: JsonObject,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (!('nodes' in scene)) return;
  const nodes = scene.nodes;
  if (!Array.isArray(nodes)) {
    errors.push(
      issue(codes.INVALID_FIELD_TYPE, '$/scene/nodes', "'scene.nodes' must be an array"),
    );
    return;
  }
  if (nodes.length > MAX_NODES) {
    errors.push(
      issue(
        codes.TOO_MANY_NODES,
        '$/scene/nodes',
        `scene declares ${nodes.length} nodes, limit is ${MAX_NODES}`,
      ),
    );
  }

  for (const node of nodes) {
    const basePath = '$/scene/nodes';
    if (!isObject(node)) {
      errors.push(
        issue(codes.INVALID_FIELD_TYPE, basePath, 'each node must be an object'),
      );
      continue;
    }
    if (!('id' in node)) {
      errors.push(
        issue(codes.INVALID_ID, `${basePath}/node`, "node is missing required field 'id'"),
      );
      continue;
    }
    if (typeof node.id !== 'string') {
      errors.push(issue(codes.INVALID_ID, `${basePath}/id`, "'id' must be a string"));
      continue;
    }
    const id = node.id;
    const nodePath = `${basePath}/${id}`;
    const idCode = invalidId(id);
    if (idCode) {
      errors.push(issue(idCode, `${nodePath}/id`, `invalid id '${id}'`));
      continue;
    }
    unknownKeys(
      node,
      nodePath,
      [
        'id',
        'type',
        'transform',
        'children',
        'geometry',
        'material',
        'visible',
        'castShadow',
        'receiveShadow',
      ],
      warnings,
    );

    const nodeType = typeof node.type === 'string' ? node.type : '';
    if (nodeType !== 'Group' && nodeType !== 'Mesh') {
      errors.push(
        issue(
          codes.UNKNOWN_NODE_TYPE,
          `${nodePath}/type`,
          `unknown node type '${nodeType}'; expected 'Group' or 'Mesh'`,
        ),
      );
    }

    // castShadow is honoured per object; receiveShadow has no per-object
    // receiver flag in v1 and stays a warning.
    for (const key of ['castShadow', 'receiveShadow'] as const) {
      if (key in node && typeof node[key] !== 'boolean') {
        errors.push(
          issue(
            codes.INVALID_FIELD_TYPE,
            `${nodePath}/${key}`,
            `'node.${key}' must be a boolean`,
          ),
        );
      }
    }
    if ('receiveShadow' in node) {
      warnings.push(
        issue(
          codes.SHADOW_FLAGS_IGNORED,
          `${nodePath}/receiveShadow`,
          "'node.receiveShadow' accepted but ignored in v1 (shadow maps are light-level)",
        ),
      );
    }

    validateTransform(node.transform, nodePath, errors, warnings);

    if ('visible' in node && typeof node.visible !== 'boolean') {
      errors.push(
        issue(
          codes.INVALID_VISIBLE,
          `${nodePath}/visible`,
          "'node.visible' must be a boolean",
        ),
      );
    }

    const hasGeometry = 'geometry' in node;
    if (nodeType === 'Group') {
      if (hasGeometry) {
        errors.push(
          issue(
            codes.GEOMETRY_NOT_ALLOWED,
            `${nodePath}/geometry`,
            'a Group node cannot carry geometry',
          ),
        );
      }
    } else if (nodeType === 'Mesh') {
      if (!hasGeometry) {
        errors.push(
          issue(
            codes.MISSING_GEOMETRY,
            `${nodePath}/geometry`,
            "a Mesh node requires 'geometry'",
          ),
        );
      } else {
        validateGeometry(node.geometry, nodePath, errors, warnings);
      }
      if ('material' in node) {
        validateMaterial(node.material, nodePath, errors, warnings);
      }
    }

    if ('children' in node) {
      const children = node.children;
      if (!Array.isArray(children)) {
        errors.push(
          issue(
            codes.INVALID_FIELD_TYPE,
            `${nodePath}/children`,
            "'node.children' must be an array of ids",
          ),
        );
        continue;
      }
      const seen = new Set<string>();
      for (const child of children) {
        if (typeof child !== 'string') {
          errors.push(
            issue(
              codes.INVALID_FIELD_TYPE,
              `${nodePath}/children`,
              'child references must be strings',
            ),
          );
          continue;
        }
        if (seen.has(child)) {
          errors.push(
            issue(
              codes.DUPLICATE_CHILD,
              `${nodePath}/children/${child}`,
              `duplicate child '${child}'`,
            ),
          );
        }
        seen.add(child);
      }
    }
  }
}

function validateLights(
  scene: JsonObject,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (!('lights' in scene)) return;
  const lights = scene.lights;
  if (!Array.isArray(lights)) {
    errors.push(
      issue(codes.INVALID_LIGHT, '$/scene/lights', "'scene.lights' must be an array"),
    );
    return;
  }
  if (lights.length > MAX_LIGHTS) {
    errors.push(
      issue(
        codes.TOO_MANY_LIGHTS,
        '$/scene/lights',
        `scene declares ${lights.length} lights, limit is ${MAX_LIGHTS}`,
      ),
    );
  }

  for (const light of lights) {
    if (!isObject(light)) {
      errors.push(
        issue(codes.INVALID_LIGHT, '$/scene/lights', 'each light must be an object'),
      );
      continue;
    }
    if (!('id' in light) || typeof light.id !== 'string') {
      errors.push(
        issue(codes.INVALID_ID, '$/scene/lights/id', "light is missing 'id'"),
      );
      continue;
    }
    const id = light.id;
    const path = `$/scene/lights/${id}`;
    const idCode = invalidId(id);
    if (idCode) {
      errors.push(issue(idCode, `${path}/id`, `invalid id '${id}'`));
      continue;
    }
    unknownKeys(
      light,
      path,
      [
        'id',
        'type',
        'color',
        'intensity',
        'position',
        'direction',
        'range',
        'angle',
        'castShadow',
      ],
      warnings,
    );
    const lightType = typeof light.type === 'string' ? light.type : '';
    if (!['directional', 'point', 'spot', 'hemisphere'].includes(lightType)) {
      errors.push(
        issue(
          codes.INVALID_LIGHT_TYPE,
          `${path}/type`,
          `unknown light type '${lightType}'`,
        ),
      );
    }
    if ('color' in light) {
      const color = light.color;
      if (typeof color !== 'string' || parseHex(color) === null) {
        errors.push(
          issue(
            codes.INVALID_COLOR,
            `${path}/color`,
            'light colour must be a #rgb or #rrggbb hex string',
          ),
        );
      }
    }
    if ('intensity' in light) {
      const intensity = light.intensity;
      if (!isFiniteNumber(intensity) || intensity < 0 || intensity > 1e6) {
        errors.push(
          issue(
            codes.INVALID_LIGHT,
            `${path}/intensity`,
            "'light.intensity' must be a finite number in 0..1e6",
          ),
        );
      }
    }
    checkVec3(light, 'position', `${path}/position`, errors);
    if ('direction' in light) {
      const direction = vec3(light.direction);
      if (!direction || direction[0] ** 2 + direction[1] ** 2 + direction[2] ** 2 <= 1e-12) {
        errors.push(
          issue(
            codes.INVALID_LIGHT,
            `${path}/direction`,
            "'light.direction' must be a non-zero array of 3 numbers",
          ),
        );
      }
    }
    if ('range' in light) {
      const range = light.range;
      if (!isFiniteNumber(range) || range < 0 || range > 1e7) {
        errors.push(
          issue(
            codes.INVALID_LIGHT,
            `${path}/range`,
            "'light.range' must be a finite number in 0..1e7",
          ),
        );
      }
    }
    if ('angle' in light) {
      const angle = light.angle;
      if (!isFiniteNumber(angle) || angle <= 0 || angle >= 180) {
        errors.push(
          issue(
            codes.INVALID_LIGHT,
            `${path}/angle`,
            "'light.angle' must be a finite number in (0, 180) degrees",
          ),
        );
      }
    }
  }
}

function validateCameras(
  scene: JsonObject,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (!('cameras' in scene)) return;
  const cameras = scene.cameras;
  if (!Array.isArray(cameras)) {
    errors.push(
      issue(
        codes.INVALID_FIELD_TYPE,
        '$/scene/cameras',
        "'scene.cameras' must be an array",
      ),
    );
    return;
  }
  if (cameras.length > MAX_CAMERAS) {
    errors.push(
      issue(
        codes.TOO_MANY_CAMERAS,
        '$/scene/cameras',
        `scene declares ${cameras.length} cameras, limit is ${MAX_CAMERAS}`,
      ),
    );
  }

  for (const camera of cameras) {
    if (!isObject(camera)) {
      errors.push(
        issue(
          codes.INVALID_FIELD_TYPE,
          '$/scene/cameras',
          'each camera must be an object',
        ),
      );
      continue;
    }
    if (!('id' in camera) || typeof camera.id !== 'string') {
      errors.push(
        issue(codes.INVALID_ID, '$/scene/cameras/id', "camera is missing 'id'"),
      );
      continue;
    }
    const id = camera.id;
    const path = `$/scene/cameras/${id}`;
    const idCode = invalidId(id);
    if (idCode) {
      errors.push(issue(idCode, `${path}/id`, `invalid id '${id}'`));
      continue;
    }
    unknownKeys(
      camera,
      path,
      ['id', 'type', 'fov', 'near', 'far', 'position', 'target'],
      warnings,
    );
    if (typeof camera.type !== 'string' || camera.type !== 'perspective') {
      errors.push(
        issue(
          codes.INVALID_FIELD_TYPE,
          `${path}/type`,
          `camera type '${typeof camera.type === 'string' ? camera.type : '?'}' not supported; expected 'perspective'`,
        ),
      );
    }
    if ('fov' in camera) {
      const fov = camera.fov;
      if (!isFiniteNumber(fov) || fov <= 0 || fov >= 180) {
        errors.push(
          issue(
            codes.INVALID_FIELD_TYPE,
            `${path}/fov`,
            "'camera.fov' must be a finite number in (0, 180) degrees",
          ),
        );
      }
    }
    for (const key of ['near', 'far']) {
      if (!(key in camera)) continue;
      const value = camera[key];
      if (!isFiniteNumber(value) || value <= 0) {
        errors.push(
          issue(
            codes.INVALID_FIELD_TYPE,
            `${path}/${key}`,
            `'camera.${key}' must be a finite positive number`,
          ),
        );
      }
    }
    if (
      isFiniteNumber(camera.near) &&
      isFiniteNumber(camera.far) &&
      camera.far <= camera.near
    ) {
      errors.push(
        issue(
          codes.INVALID_FIELD_TYPE,
          `${path}/near`,
          "'camera.far' must be greater than 'near'",
        ),
      );
    }
    const eye = checkVec3(camera, 'position', `${path}/position`, errors);
    const target = checkVec3(camera, 'target', `${path}/target`, errors);
    for (const key of ['position', 'target']) {
      if (!(key in camera)) {
        errors.push(
          issue(
            codes.INVALID_FIELD_TYPE,
            `${path}/${key}`,
            `'camera.${key}' is required`,
          ),
        );
      }
    }
    if (eye && target) {
      const d2 =
        (eye[0] - target[0]) ** 2 +
        (eye[1] - target[1]) ** 2 +
        (eye[2] - target[2]) ** 2;
      if (d2 < 1e-8) {
        errors.push(
          issue(
            codes.INVALID_FIELD_TYPE,
            `${path}/position`,
            'camera position and target must differ',
          ),
        );
      }
    }
  }
}

function validateScene(
  root: JsonObject,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (!('scene' in root)) {
    errors.push(issue(codes.INVALID_ROOT, '$/scene', "missing required field 'scene'"));
    return;
  }
  const scene = root.scene;
  if (!isObject(scene)) {
    errors.push(issue(codes.INVALID_FIELD_TYPE, '$/scene', "'scene' must be an object"));
    return;
  }
  unknownKeys(
    scene,
    '$/scene',
    ['background', 'environment', 'nodes', 'lights', 'cameras'],
    warnings,
  );

  if ('background' in scene) {
    const background = scene.background;
    if (typeof background !== 'string' || parseHex(background) === null) {
      errors.push(
        issue(
          codes.INVALID_BACKGROUND,
          '$/scene/background',
          `invalid background colour '${typeof background === 'string' ? background : '?'}'; expected #rgb or #rrggbb`,
        ),
      );
    }
  }

  if ('environment' in scene) {
    const environment = scene.environment;
    if (typeof environment !== 'string') {
      errors.push(
        issue(
          codes.INVALID_FIELD_TYPE,
          '$/scene/environment',
          "'scene.environment' must be a string",
        ),
      );
    } else {
      const code = unsafeAssetUrl(environment);
      if (code) {
        errors.push(
          issue(code, '$/scene/environment', `unsafe environment url '${environment}'`),
        );
      } else {
        warnings.push(
          issue(
            codes.ENVIRONMENT_UNSUPPORTED,
            '$/scene/environment',
            `environment '${environment}' is declared but HDR environment maps are not rendered in v1`,
          ),
        );
      }
    }
  }

  validateNodes(scene, errors, warnings);
  validateLights(scene, errors, warnings);
  validateCameras(scene, errors, warnings);
}

function validateAssets(
  root: JsonObject,
  errors: Issue[],
  warnings: Issue[],
): void {
  if (!('assets' in root)) return;
  const assets = root.assets;
  if (!isObject(assets)) {
    errors.push(issue(codes.INVALID_FIELD_TYPE, '$/assets', "'assets' must be an object"));
    return;
  }
  unknownKeys(assets, '$/assets', ['baseUrl', 'files'], warnings);

  if ('baseUrl' in assets) {
    const baseUrl = assets.baseUrl;
    if (typeof baseUrl !== 'string') {
      errors.push(
        issue(
          codes.INVALID_FIELD_TYPE,
          '$/assets/baseUrl',
          "'assets.baseUrl' must be a string",
        ),
      );
    } else {
      const code = unsafeBaseUrl(baseUrl);
      if (code) {
        errors.push(issue(code, '$/assets/baseUrl', `unsafe baseUrl '${baseUrl}'`));
      }
    }
  }

  if (!('files' in assets)) return;
  const files = assets.files;
  if (!Array.isArray(files)) {
    errors.push(
      issue(codes.INVALID_FIELD_TYPE, '$/assets/files', "'assets.files' must be an array"),
    );
    return;
  }
  if (files.length > MAX_ASSETS) {
    errors.push(
      issue(
        codes.TOO_MANY_ASSETS,
        '$/assets/files',
        `scene declares ${files.length} assets, limit is ${MAX_ASSETS}`,
      ),
    );
  }

  let total = 0;
  const ids = new Set<string>();
  for (const file of files) {
    if (!isObject(file)) {
      errors.push(
        issue(codes.INVALID_FIELD_TYPE, '$/assets/files', 'each asset must be an object'),
      );
      continue;
    }
    const id = typeof file.id === 'string' ? file.id : '';
    const path = `$/assets/files/${id}`;
    unknownKeys(file, path, ['id', 'url', 'type', 'bytes', 'sha256'], warnings);

    const idCode = invalidId(id);
    if (idCode) {
      errors.push(issue(idCode, `${path}/id`, `invalid asset id '${id}'`));
    } else if (ids.has(id)) {
      errors.push(
        issue(codes.DUPLICATE_ASSET_ID, `${path}/id`, `duplicate asset id '${id}'`),
      );
    } else {
      ids.add(id);
    }

    if (!('url' in file)) {
      errors.push(issue(codes.INVALID_ASSET_URL, `${path}/url`, "asset is missing 'url'"));
    } else if (typeof file.url !== 'string') {
      errors.push(
        issue(codes.INVALID_ASSET_URL, `${path}/url`, "'asset.url' must be a string"),
      );
    } else {
      const code = unsafeAssetUrl(file.url);
      if (code) {
        errors.push(issue(code, `${path}/url`, `unsafe asset url '${file.url}'`));
      }
      if (file.url.length > MAX_ASSET_URL_LEN) {
        errors.push(
          issue(
            codes.INVALID_ASSET_URL,
            `${path}/url`,
            `asset url exceeds ${MAX_ASSET_URL_LEN} chars`,
          ),
        );
      }
    }

    if (!('type' in file)) {
      errors.push(
        issue(
          codes.UNSUPPORTED_ASSET_TYPE,
          `${path}/type`,
          "asset is missing 'type'",
        ),
      );
    } else {
      const ok =
        typeof file.type === 'string' &&
        ['glb', 'gltf', 'png', 'jpg', 'jpeg', 'ktx2', 'bin', 'hdr', 'json', 'wasm'].includes(
          file.type,
        );
      if (!ok) {
        errors.push(
          issue(
            codes.UNSUPPORTED_ASSET_TYPE,
            `${path}/type`,
            `unsupported asset type '${typeof file.type === 'string' ? file.type : '?'}'`,
          ),
        );
      }
    }

    if (!('bytes' in file)) {
      warnings.push(
        issue(
          codes.ASSET_SIZE_UNKNOWN,
          `${path}/bytes`,
          "asset does not declare 'bytes'; server-side loaders will enforce their own cap",
        ),
      );
    } else if (!Number.isInteger(file.bytes) || (file.bytes as number) < 0) {
      errors.push(
        issue(
          codes.INVALID_FIELD_TYPE,
          `${path}/bytes`,
          "'asset.bytes' must be a non-negative integer",
        ),
      );
    } else {
      const bytes = file.bytes as number;
      if (bytes > MAX_ASSET_BYTES) {
        errors.push(
          issue(
            codes.ASSET_TOO_LARGE,
            `${path}/bytes`,
            `asset declares ${bytes} bytes, per-file cap is ${MAX_ASSET_BYTES}`,
          ),
        );
      }
      total += bytes;
    }

    if ('sha256' in file) {
      const sha = file.sha256;
      const ok = typeof sha === 'string' && /^[0-9a-fA-F]{64}$/.test(sha);
      if (!ok) {
        errors.push(
          issue(
            codes.INVALID_SHA256,
            `${path}/sha256`,
            "'asset.sha256' must be a 64-char hex string",
          ),
        );
      }
    }
  }
  if (total > MAX_TOTAL_ASSET_BYTES) {
    errors.push(
      issue(
        codes.ASSETS_TOO_LARGE,
        '$/assets/files',
        `declared asset total ${total} bytes exceeds cap ${MAX_TOTAL_ASSET_BYTES}`,
      ),
    );
  }
}

function validateHierarchy(
  scene: JsonObject,
  errors: Issue[],
): void {
  const nodes = Array.isArray(scene.nodes) ? scene.nodes : [];
  const declared = new Set<string>();
  const orderedNames: string[] = [];
  const graph = new Map<string, string[]>();

  for (const node of nodes) {
    if (!isObject(node) || typeof node.id !== 'string') continue;
    declared.add(node.id);
    orderedNames.push(node.id);
    const children = Array.isArray(node.children)
      ? node.children.filter((c): c is string => typeof c === 'string')
      : [];
    graph.set(node.id, children);
  }

  for (const [parent, children] of graph) {
    for (const child of children) {
      if (!declared.has(child)) {
        errors.push(
          issue(
            codes.UNKNOWN_CHILD,
            `$/scene/nodes/${parent}/children/${child}`,
            `child '${child}' does not name any node`,
          ),
        );
      }
    }
  }

  // Three-state DFS: 0 = unvisited, 1 = on stack, 2 = done.
  const state = new Map<string, 0 | 1 | 2>();
  const visit = (name: string, stack: string[]): void => {
    const current = state.get(name) ?? 0;
    if (current === 2) return;
    if (current === 1) {
      const cycle = [...stack, name];
      const start = cycle.indexOf(name);
      errors.push(
        issue(
          codes.CYCLIC_HIERARCHY,
          `$/scene/nodes/${name}`,
          `cyclic hierarchy: ${cycle.slice(start).join(' -> ')}`,
        ),
      );
      return;
    }
    state.set(name, 1);
    stack.push(name);
    for (const child of graph.get(name) ?? []) {
      if (declared.has(child)) visit(child, stack);
    }
    stack.pop();
    state.set(name, 2);
  };
  for (const name of orderedNames) {
    if ((state.get(name) ?? 0) !== 2) visit(name, []);
  }
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/** Validate a parsed JSON value. */
export function validateBoxScene(value: unknown): Validation {
  const errors: Issue[] = [];
  const warnings: Issue[] = [];

  if (!isObject(value)) {
    errors.push(
      issue(codes.INVALID_ROOT, '$', 'scene document must be a JSON object'),
    );
    return { ok: false, errors, warnings };
  }

  unknownKeys(value, '$', ['version', 'meta', 'engine', 'scene', 'assets'], warnings);

  if (!('version' in value)) {
    errors.push(
      issue(codes.MISSING_VERSION, '$/version', "missing required field 'version'"),
    );
  } else if (typeof value.version !== 'string') {
    errors.push(issue(codes.INVALID_VERSION, '$/version', "'version' must be a string"));
  } else if (value.version !== BOXSCENE_VERSION) {
    errors.push(
      issue(
        codes.UNSUPPORTED_VERSION,
        '$/version',
        `unsupported version '${value.version}'; this build accepts '${BOXSCENE_VERSION}'`,
      ),
    );
  }

  validateMeta(value, errors, warnings);
  validateEngine(value, errors, warnings);
  validateScene(value, errors, warnings);
  validateAssets(value, errors, warnings);
  validateTextureReferences(value, errors);

  // Global id uniqueness across nodes / lights / cameras + hierarchy walk.
  if (isObject(value.scene)) {
    const scene = value.scene;
    const seen = new Set<string>();
    for (const [key, scope] of [
      ['nodes', 'nodes'],
      ['lights', 'lights'],
      ['cameras', 'cameras'],
    ] as const) {
      const list = scene[key];
      if (!Array.isArray(list)) continue;
      for (const item of list) {
        if (!isObject(item) || typeof item.id !== 'string') continue;
        if (seen.has(item.id)) {
          errors.push(
            issue(
              codes.DUPLICATE_ID,
              `$/scene/${scope}/${item.id}`,
              `duplicate id '${item.id}' across nodes, lights or cameras`,
            ),
          );
        }
        seen.add(item.id);
      }
    }
    validateHierarchy(scene, errors);
  }

  return { ok: errors.length === 0, errors, warnings };
}

/** Validate a raw `.boxscene` JSON string. */
export function validateBoxSceneJson(text: string): Validation {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch (error) {
    return {
      ok: false,
      errors: [
        issue(
          codes.INVALID_JSON,
          '$',
          error instanceof Error ? error.message : String(error),
        ),
      ],
      warnings: [],
    };
  }
  return validateBoxScene(value);
}

/** Map a `.boxscene` geometry kind onto the engine's mesh-type string. */
export function geometryMeshName(kind: string): string {
  switch (kind) {
    case 'sphere':
    case 'plane':
    case 'cylinder':
    case 'cone':
    case 'capsule':
      return kind;
    default:
      return 'box';
  }
}

/** Convert `.boxscene` geometry params into a unit-primitive scale. */
export function geometryScale(kind: string, params: number[]): [number, number, number] {
  const at = (i: number, fallback: number) => {
    const v = params[i];
    return Number.isFinite(v) && v > 0 ? Math.max(v, 1e-4) : fallback;
  };
  switch (kind) {
    case 'box':
      return [at(0, 1), at(1, 1), at(2, 1)];
    case 'sphere': {
      const r = at(0, 0.5);
      return [r * 2, r * 2, r * 2];
    }
    case 'plane':
      return [at(0, 1), 1, at(1, 1)];
    case 'cylinder':
    case 'cone': {
      const r = at(0, 0.5);
      return [r * 2, at(1, 1), r * 2];
    }
    case 'capsule': {
      const r = at(0, 0.25);
      return [r * 2, at(1, 1), r * 2];
    }
    default:
      return [1, 1, 1];
  }
}