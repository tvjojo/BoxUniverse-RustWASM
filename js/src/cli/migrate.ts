/**
 * three.js → BoxEngine compat migration (`boxengine migrate`).
 *
 * The codemod is deliberately conservative: it rewrites the *module specifier*
 * for APIs the compat layer implements and reports everything it cannot map,
 * leaving the import untouched. `--dry-run` is the default; `--write` applies.
 */

import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { extname, join, relative, resolve, sep } from 'node:path';

/** Runtime exports of `@boxuniverse/boxengine/compat` (type-only exports excluded). */
export const SUPPORTED_COMPAT_SYMBOLS: readonly string[] = [
  'ACESFilmicToneMapping',
  'AmbientLight',
  'Camera',
  'CineonToneMapping',
  'ClampToEdgeWrapping',
  'Color',
  'CompatBridge',
  'DataTexture',
  'DirectionalLight',
  'Euler',
  'Group',
  'HemisphereLight',
  'Light',
  'LinearFilter',
  'LinearMipmapLinearFilter',
  'LinearMipmapNearestFilter',
  'LinearToneMapping',
  'Matrix4',
  'Material',
  'Mesh',
  'MeshBasicMaterial',
  'MeshLambertMaterial',
  'MeshPhongMaterial',
  'MeshStandardMaterial',
  'MirroredRepeatWrapping',
  'NearestFilter',
  'NearestMipmapLinearFilter',
  'NearestMipmapNearestFilter',
  'NoToneMapping',
  'Object3D',
  'OrbitControls',
  'OrthographicCamera',
  'PerspectiveCamera',
  'PointLight',
  'Quaternion',
  'Raycaster',
  'ReinhardToneMapping',
  'RepeatWrapping',
  'Scene',
  'SpotLight',
  'Texture',
  'TextureLoader',
  'Vector2',
  'Vector3',
  'WebGLRenderer',
  'engineName',
  'filterModeName',
  'flipRows',
  'parseColor',
  'setEngineFactory',
  'setRaycastEngine',
  'texturePixels',
  'toLinearRGB',
  'uploadPixels',
  'wrapModeName',
];

const SUPPORTED = new Set(SUPPORTED_COMPAT_SYMBOLS);
const COMPAT_SPECIFIER = '@boxuniverse/boxengine/compat';
const CONTROLS_SPECIFIER = /^three\/(?:examples\/jsm|addons)\/controls\/OrbitControls(?:\.js)?$/;

export type MigrationWarningCode =
  | 'unsupported_module'
  | 'unsupported_symbol'
  | 'default_import'
  | 'unsupported_dynamic_import';

export interface MigrationWarning {
  file: string;
  line: number;
  code: MigrationWarningCode;
  message: string;
  symbol?: string;
}

export interface FileRewrite {
  file: string;
  before: string;
  after: string;
  changed: boolean;
  importsRewritten: number;
  warnings: MigrationWarning[];
}

function lineAt(source: string, index: number): number {
  let line = 1;
  for (let i = 0; i < index && i < source.length; i += 1) {
    if (source.charCodeAt(i) === 10) line += 1;
  }
  return line;
}

/** Named bindings from an import clause (`{ A, B as C }`); `null` for default imports. */
function namedBindings(clause: string): string[] | null {
  const trimmed = clause.trim();
  const open = trimmed.indexOf('{');
  if (open < 0) return null;
  const close = trimmed.indexOf('}', open);
  if (close < 0) return null;
  return trimmed
    .slice(open + 1, close)
    .split(',')
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => part.replace(/^type\s+/, '').split(/\s+as\s+/)[0].trim())
    .filter(Boolean);
}

/**
 * Rewrite one source string.
 *
 * - root `'three'` → `'@boxuniverse/boxengine/compat'`
 * - OrbitControls example/addon path → the compat barrel
 * - other `three/...` modules stay untouched and are reported
 *
 * Every named import from the compat barrel is checked against the supported
 * runtime exports; unknown names are reported but the specifier is still
 * rewritten (the developer decides whether to drop/stub them).
 */
export function rewriteSource(file: string, source: string): FileRewrite {
  const warnings: MigrationWarning[] = [];
  const edits: Array<{ start: number; end: number; text: string }> = [];
  let importsRewritten = 0;

  const normalImport =
    /import\s+([\s\S]*?)\s+from\s+(['"])(three(?:\/[^'"]*)?)\2\s*;?/g;
  for (const match of source.matchAll(normalImport)) {
    const index = match.index ?? 0;
    const line = lineAt(source, index);
    const clause = match[1].trim();
    const specifier = match[3];
    const isTypeOnly = /^type\s/.test(clause);

    let target: string | null = null;
    if (specifier === 'three') target = COMPAT_SPECIFIER;
    else if (CONTROLS_SPECIFIER.test(specifier)) target = COMPAT_SPECIFIER;

    if (!target) {
      warnings.push({
        file,
        line,
        code: 'unsupported_module',
        message: `'${specifier}' has no compat equivalent; import left unchanged`,
      });
      continue;
    }

    if (!clause.startsWith('*') && !isTypeOnly) {
      const names = namedBindings(clause);
      const hasDefault = !clause.startsWith('{');
      if (hasDefault) {
        warnings.push({
          file,
          line,
          code: 'default_import',
          message:
            "the compat barrel has no default export; use `import * as THREE from '@boxuniverse/boxengine/compat'`",
        });
      }
      if (names !== null) {
        for (const name of names) {
          if (!SUPPORTED.has(name)) {
            warnings.push({
              file,
              line,
              code: 'unsupported_symbol',
              symbol: name,
              message: `'${name}' is not exported by the compat layer`,
            });
          }
        }
      }
    }

    const quote = match[2];
    const specifierStart = index + match[0].lastIndexOf(`${quote}${specifier}${quote}`) + 1;
    edits.push({
      start: specifierStart,
      end: specifierStart + specifier.length,
      text: target,
    });
    importsRewritten += 1;
  }

  const sideEffectImport = /import\s+(['"])(three(?:\/[^'"]*)?)\1/g;
  for (const match of source.matchAll(sideEffectImport)) {
    const index = match.index ?? 0;
    const specifier = match[2];
    if (specifier !== 'three' && !CONTROLS_SPECIFIER.test(specifier)) {
      warnings.push({
        file,
        line: lineAt(source, index),
        code: 'unsupported_module',
        message: `side-effect import '${specifier}' has no compat equivalent`,
      });
      continue;
    }
    const quote = match[1];
    const start = index + match[0].lastIndexOf(`${quote}${specifier}${quote}`) + 1;
    edits.push({ start, end: start + specifier.length, text: COMPAT_SPECIFIER });
    importsRewritten += 1;
  }

  const dynamicImport = /import\s*\(\s*(['"])(three(?:\/[^'"]*)?)\1\s*\)/g;
  for (const match of source.matchAll(dynamicImport)) {
    const index = match.index ?? 0;
    const specifier = match[2];
    if (specifier !== 'three' && !CONTROLS_SPECIFIER.test(specifier)) {
      warnings.push({
        file,
        line: lineAt(source, index),
        code: 'unsupported_dynamic_import',
        message: `dynamic import('${specifier}') has no compat equivalent`,
      });
      continue;
    }
    const quote = match[1];
    const start = index + match[0].lastIndexOf(`${quote}${specifier}${quote}`) + 1;
    edits.push({ start, end: start + specifier.length, text: COMPAT_SPECIFIER });
    importsRewritten += 1;
  }

  edits.sort((a, b) => a.start - b.start);
  let after = source;
  for (let i = edits.length - 1; i >= 0; i -= 1) {
    const edit = edits[i];
    after = after.slice(0, edit.start) + edit.text + after.slice(edit.end);
  }
  return { file, before: source, after, changed: after !== source, importsRewritten, warnings };
}

const SKIP_DIRS = new Set([
  '.git',
  '.vite',
  'build',
  'coverage',
  'dist',
  'node_modules',
  'target',
  'test-results',
]);
const SOURCE_EXTENSIONS = new Set(['.js', '.jsx', '.mjs', '.cjs', '.ts', '.tsx']);

/** Source files under `root`, sorted, skipping build/vendor directories. */
export function scanProject(
  root: string,
  extensions: ReadonlySet<string> = SOURCE_EXTENSIONS,
): string[] {
  const base = resolve(root);
  const files: string[] = [];
  const walk = (dir: string): void => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.isDirectory()) {
        if (!SKIP_DIRS.has(entry.name)) walk(join(dir, entry.name));
        continue;
      }
      if (entry.isFile() && extensions.has(extname(entry.name).toLowerCase())) {
        files.push(join(dir, entry.name));
      }
    }
  };
  walk(base);
  return files.sort();
}

export interface MigrateOptions {
  /** Apply the rewrites (default `false` = dry run). */
  write?: boolean;
  /** Extra file extensions (with dot). */
  extensions?: string[];
}

export interface MigrationReport {
  root: string;
  write: boolean;
  files: number;
  changedFiles: number;
  importsRewritten: number;
  warnings: MigrationWarning[];
  results: FileRewrite[];
}

/** Migrate every source file under `root`. */
export function migrateProject(root: string, options: MigrateOptions = {}): MigrationReport {
  const base = resolve(root);
  const write = options.write === true;
  const extensions = options.extensions?.map((ext) => (ext.startsWith('.') ? ext : `.${ext}`));
  const extensionSet = extensions ? new Set(extensions.map((ext) => ext.toLowerCase())) : undefined;
  const files = scanProject(base, extensionSet);
  const results: FileRewrite[] = [];
  for (const file of files) {
    let source: string;
    try {
      source = readFileSync(file, 'utf8');
    } catch {
      continue;
    }
    if (source.includes('\0')) continue;
    const result = rewriteSource(relative(base, file).split(sep).join('/'), source);
    if (write && result.changed) writeFileSync(file, result.after, 'utf8');
    results.push(result);
  }
  return {
    root: base,
    write,
    files: results.length,
    changedFiles: results.filter((result) => result.changed).length,
    importsRewritten: results.reduce((sum, result) => sum + result.importsRewritten, 0),
    warnings: results.flatMap((result) => result.warnings),
    results,
  };
}
