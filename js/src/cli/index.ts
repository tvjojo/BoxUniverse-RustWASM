/**
 * `boxengine` CLI: scaffold, validate and serve `.boxscene` projects.
 *
 * The implementation is split into small pure/testable functions. The
 * executable (`bin/boxengine.mjs`) only forwards argv, so every command can be
 * exercised from Vitest without spawning a process.
 *
 * Node-only: importing this module pulls `node:fs` / `node:http`, so it is a
 * separate package subpath (`@boxuniverse/boxengine/cli`) and is **not** part
 * of the browser entry point.
 */

import { createReadStream, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import { basename, dirname, extname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  BOXSCENE_VERSION,
  validateBoxSceneJson,
  type Issue,
  type Validation,
} from '../format/boxscene.js';
import { migrateProject } from './migrate.js';
import { benchUrl, captureScreenshot } from './capture.js';
import {
  SCAFFOLD_TEMPLATES,
  gameTemplateFiles,
  isScaffoldTemplate,
  showcaseTemplateFiles,
} from './templates.js';
import type { ScaffoldTemplate } from './templates.js';

export { SCAFFOLD_TEMPLATES, isScaffoldTemplate } from './templates.js';
export type { ScaffoldTemplate } from './templates.js';

export { benchUrl, captureScreenshot, loadPlaywright, summarizeFrames } from './capture.js';
export type {
  BenchEngine,
  BenchOptions,
  BenchResult,
  FrameSummary,
  PlaywrightRuntime,
  ScreenshotOptions,
  ScreenshotResult,
} from './capture.js';

export {
  SUPPORTED_COMPAT_SYMBOLS,
  migrateProject,
  rewriteSource,
  scanProject,
} from './migrate.js';
export type {
  FileRewrite,
  MigrationReport,
  MigrationWarning,
  MigrationWarningCode,
  MigrateOptions,
} from './migrate.js';

/** Value-taking flags understood by the parser. */
const VALUE_FLAGS = new Set([
  'port',
  'host',
  'out',
  'width',
  'height',
  'wait',
  'selector',
  'channel',
  'frames',
  'warmup',
  'template',
]);
/** Boolean flags understood by the parser. */
const SWITCH_FLAGS = new Set(['help', 'version', 'json', 'force', 'quiet', 'write', 'strict']);
const KNOWN_FLAGS = new Set([...VALUE_FLAGS, ...SWITCH_FLAGS]);

export interface CliArgs {
  command: string;
  positionals: string[];
  flags: Record<string, string | boolean>;
  errors: string[];
}

/** Parse `argv` (without `node`/script) into a command, positionals and flags. */
export function parseArgs(argv: string[]): CliArgs {
  const flags: Record<string, string | boolean> = {};
  const positionals: string[] = [];
  const errors: string[] = [];
  let command = '';

  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--') {
      positionals.push(...argv.slice(index + 1));
      break;
    }
    if (arg.startsWith('--')) {
      const equals = arg.indexOf('=');
      const key = equals >= 0 ? arg.slice(2, equals) : arg.slice(2);
      if (!KNOWN_FLAGS.has(key)) {
        errors.push(`unknown option --${key}`);
        continue;
      }
      if (equals >= 0) {
        flags[key] = arg.slice(equals + 1);
        continue;
      }
      if (VALUE_FLAGS.has(key)) {
        const value = argv[index + 1];
        if (value === undefined || value.startsWith('-')) {
          errors.push(`--${key} needs a value`);
        } else {
          flags[key] = value;
          index += 1;
        }
        continue;
      }
      flags[key] = true;
      continue;
    }
    if (arg === '-h') {
      flags.help = true;
      continue;
    }
    if (arg === '-v') {
      flags.version = true;
      continue;
    }
    if (!command) command = arg;
    else positionals.push(arg);
  }

  return { command, positionals, flags, errors };
}

/** Version from the nearest package.json (`0.0.0` when unreadable). */
let cachedVersion: string | null = null;
export function cliVersion(): string {
  if (cachedVersion !== null) return cachedVersion;
  try {
    const url = new URL('../../package.json', import.meta.url);
    const pkg = JSON.parse(readFileSync(fileURLToPath(url), 'utf8')) as { version?: unknown };
    cachedVersion = typeof pkg.version === 'string' && pkg.version.length > 0 ? pkg.version : '0.0.0';
  } catch {
    cachedVersion = '0.0.0';
  }
  return cachedVersion;
}

export interface ValidateResult {
  file: string;
  /** The validator ran (false only for read errors). */
  read: boolean;
  ok: boolean;
  validation: Validation | null;
  error?: string;
}

/** Read and validate one `.boxscene` file. */
export function validateFile(file: string): ValidateResult {
  const target = resolve(file);
  let text: string;
  try {
    text = readFileSync(target, 'utf8');
  } catch (error) {
    return {
      file,
      read: false,
      ok: false,
      validation: null,
      error: error instanceof Error ? error.message : String(error),
    };
  }
  const validation = validateBoxSceneJson(text);
  return { file, read: true, ok: validation.ok, validation };
}

function issueLine(kind: 'error' | 'warning', issue: Issue): string {
  return `  ${kind} ${issue.code} at ${issue.path}: ${issue.message}`;
}

/** Human-readable lines for a validation result. */
export function formatValidation(result: ValidateResult): string[] {
  if (!result.read || !result.validation) {
    return [`FAIL ${result.file} — ${result.error ?? 'could not read file'}`];
  }
  const { errors, warnings } = result.validation;
  const head = `${result.ok ? 'OK' : 'FAIL'} ${result.file} — ${errors.length} error(s), ${warnings.length} warning(s)`;
  return [
    head,
    ...errors.map((issue) => issueLine('error', issue)),
    ...warnings.map((issue) => issueLine('warning', issue)),
  ];
}

/** JSON payload printed by `validate --json`. */
export function validationJson(result: ValidateResult): Record<string, unknown> {
  return {
    file: result.file,
    ok: result.ok,
    read: result.read,
    error: result.error ?? null,
    errors: result.validation?.errors ?? [],
    warnings: result.validation?.warnings ?? [],
  };
}

export interface ScaffoldOptions {
  /** Directory (its basename becomes the project name). */
  dir: string;
  /** Override the package name; defaults to a sanitized directory basename. */
  name?: string;
  /** Timestamp written into `meta.created` (tests pass a fixed value). */
  now?: Date;
  /** Engine version written into package.json / meta.generator. */
  version?: string;
  /** Starter flavour (default `basic`: the five-file `.boxscene` project). */
  template?: ScaffoldTemplate;
}

export interface ScaffoldFile {
  path: string;
  content: string;
}

/** npm-safe package name from a directory name. */
export function projectName(dir: string): string {
  const raw = basename(resolve(dir)).toLowerCase();
  const cleaned = raw.replace(/[^a-z0-9._-]+/g, '-').replace(/^-+|-+$/g, '');
  return cleaned.length > 0 ? cleaned : 'boxengine-app';
}

/** Build the starter `.boxscene` document (validated by the same validator). */
export function starterScene(version: string, now: Date): string {
  return `${JSON.stringify(
    {
      version: BOXSCENE_VERSION,
      meta: {
        generator: `boxengine-cli/${version}`,
        created: now.toISOString(),
      },
      scene: {
        background: '#0b1020',
        nodes: [
          {
            id: 'ground',
            type: 'Mesh',
            geometry: { kind: 'plane', params: [24, 24] },
            material: { kind: 'standard', color: '#3a465c', roughness: 0.9 },
            transform: { position: [0, 0, 0] },
          },
          {
            id: 'hero',
            type: 'Mesh',
            geometry: { kind: 'box', params: [1.4, 1.4, 1.4] },
            material: {
              kind: 'standard',
              color: '#5d8dff',
              roughness: 0.35,
              metalness: 0.2,
            },
            transform: { position: [0, 0.7, 0], rotation: [0, 0.6, 0] },
          },
        ],
        lights: [
          {
            id: 'sun',
            type: 'directional',
            color: '#fff4dd',
            intensity: 1.6,
            position: [4, 6, 3],
            direction: [-0.6, -1, -0.4],
            castShadow: true,
          },
          {
            id: 'fill',
            type: 'hemisphere',
            color: '#7d9bff',
            intensity: 0.5,
            position: [0, 4, 0],
          },
        ],
        cameras: [
          {
            id: 'main',
            type: 'perspective',
            fov: 45,
            near: 0.1,
            far: 200,
            position: [4.5, 3.2, 6.5],
            target: [0, 0.7, 0],
          },
        ],
      },
    },
    null,
    2,
  )}\n`;
}

/** Complete starter project (five files, no network assets). */
export function scaffoldProject(options: ScaffoldOptions): ScaffoldFile[] {
  const name = options.name ?? projectName(options.dir);
  const version = options.version ?? cliVersion();
  const now = options.now ?? new Date();
  if (options.template === 'game') return gameTemplateFiles(name, version);
  if (options.template === 'showcase') return showcaseTemplateFiles(name, version);
  const pkg = {
    name,
    version: '0.1.0',
    private: true,
    type: 'module',
    scripts: {
      dev: 'boxengine serve .',
      validate: 'boxengine validate scene.boxscene',
    },
    dependencies: { '@boxuniverse/boxengine': `^${version}` },
  };
  return [
    {
      path: 'package.json',
      content: `${JSON.stringify(pkg, null, 2)}\n`,
    },
    {
      path: 'scene.boxscene',
      content: starterScene(version, now),
    },
    {
      path: 'index.html',
      content: starterHtml(name),
    },
    {
      path: 'main.js',
      content: starterMain(),
    },
    {
      path: 'README.md',
      content: starterReadme(name),
    },
  ];
}

function starterHtml(name: string): string {
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${name}</title>
<style>
  html, body { margin: 0; height: 100%; background: #05070c; overflow: hidden; }
  canvas { display: block; width: 100vw; height: 100vh; }
</style>
</head>
<body>
<canvas id="stage"></canvas>
<script type="module" src="./main.js"></script>
</body>
</html>
`;
}

function starterMain(): string {
  return `import init, { BoxEngineWasm } from '@boxuniverse/boxengine/wasm';

await init();

const engine = new BoxEngineWasm('stage');
engine.initialize();

const scene = await (await fetch('./scene.boxscene')).text();
engine.boxscene_load(scene);

function frame(now) {
  engine.render(now);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
`;
}

function starterReadme(name: string): string {
  return `# ${name}

Generated by the BoxEngine CLI.

\`\`\`sh
npm install
npm run dev        # boxengine serve .
npm run validate   # validate scene.boxscene
\`\`\`

Edit \`scene.boxscene\` for geometry/lights/cameras, or use the
\`BoxEngineWasm\` API in \`main.js\` for runtime behaviour.
`;
}

export interface WriteResult {
  ok: boolean;
  files: string[];
  error?: string;
}

/** Write a scaffold, refusing to overwrite a non-empty directory by default. */
export function writeProject(dir: string, files: ScaffoldFile[], force = false): WriteResult {
  const target = resolve(dir);
  if (existsSync(target)) {
    if (!statSync(target).isDirectory()) {
      return { ok: false, files: [], error: `${dir} exists and is not a directory` };
    }
    if (readdirSync(target).length > 0 && !force) {
      return {
        ok: false,
        files: [],
        error: `${dir} is not empty (use --force to overwrite the starter files)`,
      };
    }
  }
  mkdirSync(target, { recursive: true });
  for (const file of files) {
    const destination = join(target, file.path);
    mkdirSync(dirname(destination), { recursive: true });
    writeFileSync(destination, file.content, 'utf8');
  }
  return { ok: true, files: files.map((file) => file.path) };
}

const MIME: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.boxscene': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.hdr': 'image/vnd.radiance',
  '.glb': 'model/gltf-binary',
  '.gltf': 'model/gltf+json',
  '.ktx2': 'image/ktx2',
  '.bin': 'application/octet-stream',
  '.map': 'application/json; charset=utf-8',
};

export interface StaticServerOptions {
  root: string;
  port?: number;
  host?: string;
}

export interface StaticServer {
  server: Server;
  url: string;
  port: number;
  close(): Promise<void>;
}

/**
 * Start a static file server for a demo/project directory.
 *
 * Paths resolve inside `root` only (encoded `..` and absolute paths are
 * rejected), and unknown extensions are served as `application/octet-stream`
 * instead of being sniffed.
 */
export function startStaticServer(options: StaticServerOptions): Promise<StaticServer> {
  const rootDir = resolve(options.root);
  const port = options.port ?? 4173;
  const host = options.host ?? '127.0.0.1';

  const server = createServer((request, response) => {
    const method = request.method ?? 'GET';
    if (method !== 'GET' && method !== 'HEAD') {
      response.writeHead(405, { allow: 'GET, HEAD' });
      response.end();
      return;
    }

    let pathname: string;
    try {
      pathname = decodeURIComponent(new URL(request.url ?? '/', 'http://localhost').pathname);
    } catch {
      response.writeHead(400);
      response.end();
      return;
    }
    if (pathname.endsWith('/')) pathname += 'index.html';

    const candidate = resolve(rootDir, `.${pathname}`);
    const inside = candidate === rootDir || candidate.startsWith(rootDir + sep);
    if (!inside) {
      response.writeHead(403);
      response.end();
      return;
    }

    let file = candidate;
    try {
      if (statSync(file).isDirectory()) file = join(file, 'index.html');
      const size = statSync(file).size;
      response.writeHead(200, {
        'content-type': MIME[extname(file).toLowerCase()] ?? 'application/octet-stream',
        'content-length': size,
        'cache-control': 'no-cache',
      });
      if (method === 'HEAD') {
        response.end();
        return;
      }
      createReadStream(file).pipe(response);
    } catch {
      response.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' });
      response.end(`not found: ${pathname}\n`);
    }
  });

  return new Promise<StaticServer>((resolvePromise, reject) => {
    server.once('error', reject);
    server.listen(port, host, () => {
      const address = server.address();
      const actualPort = typeof address === 'object' && address ? address.port : port;
      resolvePromise({
        server,
        port: actualPort,
        url: `http://${host}:${actualPort}`,
        close: () =>
          new Promise<void>((resolveClose, rejectClose) => {
            server.close((error) => (error ? rejectClose(error) : resolveClose()));
          }),
      });
    });
  });
}

export interface CliIo {
  out(line: string): void;
  err(line: string): void;
}

export function helpText(): string {
  return [
    `boxengine ${cliVersion()} — Rust/WASM 3D engine CLI`,
    '',
    'Usage: boxengine <command> [options]',
    '',
    'Commands:',
    '  create <dir>            Scaffold a runnable project (--template basic|game|showcase)',
    '  validate <file>         Validate a .boxscene document (exit 2 when invalid)',
    '  serve [dir]             Serve a project/demo directory (default port 4173)',
    '  migrate <dir>           Rewrite three.js imports to the compat layer (dry run)',
    '  screenshot <url|file>   Capture a PNG (requires Playwright)',
    '  bench <url|file>        Measure requestAnimationFrame cadence (requires Playwright)',
    '  version                 Print the CLI version',
    '  help                    Print this help',
    '',
    'Options:',
    '  --json                  Machine-readable validate/migrate/screenshot/bench output',
    '  --force                 Overwrite starter files in a non-empty directory',
    '  --template <name>       create: basic (.boxscene starter), game or showcase',
    '  --write                 migrate: apply rewrites (default is a dry run)',
    '  --strict                migrate: exit 2 when unsupported imports remain',
    '  --port <n>              Port for serve (0 picks a free port)',
    '  --host <addr>           Bind address for serve (default 127.0.0.1)',
    '  --out <file>            screenshot: output path (default screenshot.png)',
    '  --width/--height <n>    Viewport size (default 960x540)',
    '  --wait <ms>             Extra settle time before capture/benchmark',
    '  --selector <css>        screenshot: wait for this element first',
    '  --channel <name>        Browser channel (e.g. msedge; default PW_CHANNEL)',
    '  --frames/--warmup <n>   bench: measured / discarded frames (120 / 20)',
    '  -h, --help              Show help',
    '  -v, --version           Show version',
  ].join('\n');
}

const defaultIo: CliIo = {
  out: (line) => console.log(line),
  err: (line) => console.error(line),
};

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function positiveNumber(
  flags: Record<string, string | boolean>,
  key: string,
  fallback: number,
): number | null {
  if (flags[key] === undefined) return fallback;
  const value = Number(flags[key]);
  return Number.isFinite(value) && value > 0 ? value : null;
}

function nonNegativeNumber(
  flags: Record<string, string | boolean>,
  key: string,
  fallback: number,
): number | null {
  if (flags[key] === undefined) return fallback;
  const value = Number(flags[key]);
  return Number.isFinite(value) && value >= 0 ? value : null;
}

/** Nearest ancestor that looks like a project root (package.json/Cargo.toml/.git). */
function findServeRoot(start: string): string {
  let dir = resolve(start);
  const fallback = dir;
  for (;;) {
    if (
      existsSync(join(dir, 'package.json')) ||
      existsSync(join(dir, 'Cargo.toml')) ||
      existsSync(join(dir, '.git'))
    ) {
      return dir;
    }
    const parent = dirname(dir);
    if (parent === dir) return fallback;
    dir = parent;
  }
}

/** URL for a remote address or a locally served file/directory. */
async function resolveCaptureTarget(
  input: string,
): Promise<{ url: string; close: () => Promise<void> }> {
  if (/^https?:\/\//i.test(input)) {
    return { url: input, close: async () => undefined };
  }
  const target = resolve(input);
  const stats = statSync(target);
  // Serve from the project root so demos can reach `pkg/` / `js/dist` via
  // their normal relative imports, not only the HTML's own folder.
  const root = findServeRoot(stats.isDirectory() ? target : dirname(target));
  const suffix = relative(root, target).split(sep).map(encodeURIComponent).join('/');
  const server = await startStaticServer({ root, port: 0 });
  const path = suffix.length > 0 ? (stats.isDirectory() ? `${suffix}/` : suffix) : '';
  return { url: `${server.url}/${path}`, close: server.close };
}

/** Run one CLI invocation and return its process exit code. */
export async function runCli(argv: string[], io: CliIo = defaultIo): Promise<number> {
  const args = parseArgs(argv);
  if (args.flags.version) {
    io.out(`boxengine ${cliVersion()}`);
    return 0;
  }
  if (args.flags.help || args.command === '' || args.command === 'help') {
    io.out(helpText());
    return 0;
  }
  if (args.errors.length > 0) {
    for (const error of args.errors) io.err(`error: ${error}`);
    io.err('run `boxengine --help` for usage');
    return 1;
  }

  switch (args.command) {
    case 'migrate': {
      const dir = args.positionals[0] ?? '.';
      let isDirectory = false;
      try {
        isDirectory = statSync(resolve(dir)).isDirectory();
      } catch {
        isDirectory = false;
      }
      if (!isDirectory) {
        io.err(`error: ${dir} is not a directory`);
        return 1;
      }
      const write = args.flags.write === true;
      const strict = args.flags.strict === true;
      const report = migrateProject(dir, { write });
      if (args.flags.json) {
        io.out(
          JSON.stringify(
            {
              root: report.root,
              write: report.write,
              files: report.files,
              changedFiles: report.changedFiles,
              importsRewritten: report.importsRewritten,
              warnings: report.warnings,
              changed: report.results.filter((result) => result.changed).map((result) => result.file),
            },
            null,
            2,
          ),
        );
      } else {
        const verb = write ? 'Migrated' : 'Dry run on';
        io.out(
          `${verb} ${report.root}: ${report.changedFiles}/${report.files} file(s), ` +
            `${report.importsRewritten} import(s), ${report.warnings.length} warning(s)`,
        );
        for (const result of report.results) {
          if (result.changed) io.out(`  ${result.file} (${result.importsRewritten} import(s))`);
        }
        for (const warning of report.warnings) {
          const symbol = warning.symbol ? ` ${warning.symbol}:` : '';
          io.out(`  warning ${warning.file}:${warning.line} ${warning.code}${symbol} ${warning.message}`);
        }
        if (!write && report.changedFiles > 0) io.out('Re-run with --write to apply these rewrites.');
      }
      return strict && report.warnings.length > 0 ? 2 : 0;
    }

    case 'screenshot': {
      const input = args.positionals[0];
      if (!input) {
        io.err('error: screenshot needs a URL or a local HTML file');
        return 1;
      }
      const width = positiveNumber(args.flags, 'width', 960);
      const height = positiveNumber(args.flags, 'height', 540);
      const wait = nonNegativeNumber(args.flags, 'wait', 250);
      if (width === null || height === null || wait === null) {
        io.err('error: --width/--height must be positive and --wait non-negative');
        return 1;
      }
      const out = typeof args.flags.out === 'string' ? args.flags.out : 'screenshot.png';
      let target: { url: string; close: () => Promise<void> } | null = null;
      try {
        target = await resolveCaptureTarget(input);
        const result = await captureScreenshot({
          url: target.url,
          out,
          width,
          height,
          waitMs: wait,
          selector: typeof args.flags.selector === 'string' ? args.flags.selector : undefined,
          channel: typeof args.flags.channel === 'string' ? args.flags.channel : process.env.PW_CHANNEL,
        });
        if (args.flags.json) {
          io.out(JSON.stringify({ url: target.url, ...result }, null, 2));
        } else {
          io.out(
            `Screenshot ${target.url} -> ${result.path} ` +
              `(${result.width}x${result.height}, ${(result.bytes / 1024).toFixed(1)} KB)`,
          );
        }
        return 0;
      } catch (error) {
        io.err(`error: ${errorMessage(error)}`);
        return 1;
      } finally {
        if (target) await target.close();
      }
    }

    case 'bench': {
      const input = args.positionals[0];
      if (!input) {
        io.err('error: bench needs a URL or a local HTML file');
        return 1;
      }
      const width = positiveNumber(args.flags, 'width', 960);
      const height = positiveNumber(args.flags, 'height', 540);
      const wait = nonNegativeNumber(args.flags, 'wait', 100);
      const frames = positiveNumber(args.flags, 'frames', 120);
      const warmup = nonNegativeNumber(args.flags, 'warmup', 20);
      if (
        width === null ||
        height === null ||
        wait === null ||
        frames === null ||
        warmup === null
      ) {
        io.err('error: --width/--height/--frames must be positive and --wait/--warmup non-negative');
        return 1;
      }
      let target: { url: string; close: () => Promise<void> } | null = null;
      try {
        target = await resolveCaptureTarget(input);
        const result = await benchUrl({
          url: target.url,
          width,
          height,
          waitMs: wait,
          frames: Math.round(frames),
          warmup: Math.round(warmup),
          channel: typeof args.flags.channel === 'string' ? args.flags.channel : process.env.PW_CHANNEL,
        });
        if (args.flags.json) {
          io.out(JSON.stringify(result, null, 2));
        } else {
          const { summary, engine } = result;
          io.out(
            `${result.url}: ${summary.frames} frames, median ${summary.medianMs.toFixed(2)} ms ` +
              `(p95 ${summary.p95Ms.toFixed(2)} ms, min ${summary.minMs.toFixed(2)} ms, ` +
              `max ${summary.maxMs.toFixed(2)} ms) = ${summary.fps.toFixed(1)} fps`,
          );
          if (engine) {
            io.out(
              `engine ${engine.renderer ?? 'unknown'}: draws ${engine.draws ?? 0}, ` +
                `culled ${engine.culled ?? 0}, instances ${engine.instances ?? 0}, ` +
                `objects ${engine.objects ?? 0}, programs ${engine.programs ?? 0}, ` +
                `textures ${engine.textures ?? 0}, draw ${(engine.drawMs ?? 0).toFixed(3)} ms`,
            );
          }
        }
        return 0;
      } catch (error) {
        io.err(`error: ${errorMessage(error)}`);
        return 1;
      } finally {
        if (target) await target.close();
      }
    }

    case 'version':
      io.out(`boxengine ${cliVersion()}`);
      return 0;

    case 'validate': {
      const file = args.positionals[0];
      if (!file) {
        io.err('error: validate needs a .boxscene file');
        return 1;
      }
      const result = validateFile(file);
      if (args.flags.json) {
        io.out(JSON.stringify(validationJson(result), null, 2));
      } else {
        for (const line of formatValidation(result)) io.out(line);
      }
      return result.read ? (result.ok ? 0 : 2) : 1;
    }

    case 'create': {
      const dir = args.positionals[0];
      if (!dir) {
        io.err('error: create needs a target directory');
        return 1;
      }
      const rawTemplate = args.flags.template;
      const template = rawTemplate === undefined ? 'basic' : String(rawTemplate);
      if (!isScaffoldTemplate(template)) {
        io.err(
          `error: unknown template '${template}' (expected ${SCAFFOLD_TEMPLATES.join(', ')})`,
        );
        return 1;
      }
      const files = scaffoldProject({ dir, template });
      const written = writeProject(dir, files, args.flags.force === true);
      if (!written.ok) {
        io.err(`error: ${written.error}`);
        return 1;
      }
      io.out(`Created ${dir} (${template} template)`);
      for (const file of written.files) io.out(`  ${file}`);
      io.out(`Next: cd ${dir} && npm install && npm run dev`);
      return 0;
    }

    case 'serve': {
      const dir = args.positionals[0] ?? '.';
      const port = args.flags.port === undefined ? 4173 : Number(args.flags.port);
      if (!Number.isInteger(port) || port < 0 || port > 65535) {
        io.err(`error: invalid port '${String(args.flags.port)}'`);
        return 1;
      }
      try {
        statSync(resolve(dir));
      } catch {
        io.err(`error: ${dir} does not exist`);
        return 1;
      }
      const host = typeof args.flags.host === 'string' ? args.flags.host : '127.0.0.1';
      const serving = await startStaticServer({ root: dir, port, host });
      io.out(`Serving ${resolve(dir)} on ${serving.url}`);
      io.out('Press Ctrl+C to stop.');
      return await new Promise<number>((resolveStop) => {
        const stop = () => {
          process.removeListener('SIGINT', stop);
          process.removeListener('SIGTERM', stop);
          void serving.close().finally(() => resolveStop(0));
        };
        process.once('SIGINT', stop);
        process.once('SIGTERM', stop);
        serving.server.once('close', () => {
          process.removeListener('SIGINT', stop);
          process.removeListener('SIGTERM', stop);
          resolveStop(0);
        });
      });
    }

    default:
      io.err(`error: unknown command '${args.command}'`);
      io.err('run `boxengine --help` for usage');
      return 1;
  }
}
