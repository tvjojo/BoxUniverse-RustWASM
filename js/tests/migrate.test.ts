import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import * as compat from '../src/compat';
import {
  SUPPORTED_COMPAT_SYMBOLS,
  migrateProject,
  rewriteSource,
  scanProject,
  runCli,
} from '../src/cli';
import type { CliIo } from '../src/cli';

const temps: string[] = [];
function tempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), 'boxengine-migrate-'));
  temps.push(dir);
  return dir;
}

function capture(): CliIo & { lines: string[]; errors: string[] } {
  const lines: string[] = [];
  const errors: string[] = [];
  return { lines, errors, out: (line) => lines.push(line), err: (line) => errors.push(line) };
}

afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe('migration codemod', () => {
  it('keeps the supported symbol list honest against the compat barrel', () => {
    for (const symbol of SUPPORTED_COMPAT_SYMBOLS) {
      expect(compat, `compat is missing '${symbol}'`).toHaveProperty(symbol);
    }
  });

  it('rewrites namespace, named and multiline imports without touching the clause', () => {
    const namespace = rewriteSource('a.js', "import * as THREE from 'three';\n");
    expect(namespace.after).toBe("import * as THREE from '@boxuniverse/boxengine/compat';\n");
    expect(namespace.changed).toBe(true);
    expect(namespace.importsRewritten).toBe(1);
    expect(namespace.warnings).toEqual([]);

    const multiline = rewriteSource(
      'b.js',
      "import {\n  Scene,\n  Mesh as M,\n  Vector3,\n} from 'three'\n",
    );
    expect(multiline.after).toContain("from '@boxuniverse/boxengine/compat'");
    expect(multiline.after).toContain('Mesh as M');
    expect(multiline.warnings).toEqual([]);
  });

  it('reports unknown named imports but still migrates the module', () => {
    const result = rewriteSource(
      'c.js',
      "import { Scene, ShaderMaterial } from 'three';\n",
    );
    expect(result.after).toContain('@boxuniverse/boxengine/compat');
    expect(result.warnings).toEqual([
      expect.objectContaining({
        file: 'c.js',
        code: 'unsupported_symbol',
        symbol: 'ShaderMaterial',
        line: 1,
      }),
    ]);
  });

  it('maps OrbitControls but leaves loaders untouched with a warning', () => {
    const controls = rewriteSource(
      'orbit.js',
      "import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';\n",
    );
    expect(controls.after).toContain('@boxuniverse/boxengine/compat');
    expect(controls.warnings).toEqual([]);

    const loader = rewriteSource(
      'loader.js',
      "import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';\n",
    );
    expect(loader.after).toBe(
      "import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';\n",
    );
    expect(loader.changed).toBe(false);
    expect(loader.warnings[0]).toMatchObject({ code: 'unsupported_module', line: 1 });
  });

  it('warns about default imports and type-only imports stay silent', () => {
    const def = rewriteSource('d.js', "import THREE from 'three';\n");
    expect(def.after).toContain('@boxuniverse/boxengine/compat');
    expect(def.warnings[0]).toMatchObject({ code: 'default_import' });

    const mixed = rewriteSource('m.js', "import THREE, { Scene } from 'three';\n");
    expect(mixed.warnings.map((warning) => warning.code)).toEqual(['default_import']);
    expect(mixed.after).toContain("from '@boxuniverse/boxengine/compat'");

    const typeOnly = rewriteSource(
      'e.ts',
      "import type { ColorRepresentation } from 'three';\n",
    );
    expect(typeOnly.after).toContain('@boxuniverse/boxengine/compat');
    expect(typeOnly.warnings).toEqual([]);
  });

  it('rewrites side-effect and dynamic imports of the root module', () => {
    const side = rewriteSource('f.js', "import 'three';\n");
    expect(side.after).toBe("import '@boxuniverse/boxengine/compat';\n");

    const dynamic = rewriteSource('g.js', "const THREE = await import('three');\n");
    expect(dynamic.after).toBe("const THREE = await import('@boxuniverse/boxengine/compat');\n");

    const dynamicLoader = rewriteSource(
      'h.js',
      "await import('three/addons/loaders/GLTFLoader.js');\n",
    );
    expect(dynamicLoader.changed).toBe(false);
    expect(dynamicLoader.warnings[0].code).toBe('unsupported_dynamic_import');
  });

  it('is idempotent after the first pass', () => {
    const first = rewriteSource('i.js', "import * as THREE from 'three';\n");
    const second = rewriteSource('i.js', first.after);
    expect(second.changed).toBe(false);
    expect(second.importsRewritten).toBe(0);
    expect(second.warnings).toEqual([]);
  });

  it('scans source files only, skipping build and vendor directories', () => {
    const dir = tempDir();
    mkdirSync(join(dir, 'src'));
    mkdirSync(join(dir, 'node_modules', 'pkg'), { recursive: true });
    mkdirSync(join(dir, 'dist'));
    writeFileSync(join(dir, 'src', 'main.ts'), "import * as THREE from 'three';\n");
    writeFileSync(join(dir, 'node_modules', 'pkg', 'index.js'), "import 'three';\n");
    writeFileSync(join(dir, 'dist', 'bundle.js'), "import 'three';\n");
    writeFileSync(join(dir, 'src', 'notes.md'), '# notes\n');

    const files = scanProject(dir).map((file) => file.replace(dir, '').replaceAll('\\', '/'));
    expect(files).toEqual(['/src/main.ts']);
  });

  it('migrates a project in dry-run mode and only writes with --write', async () => {
    const dir = tempDir();
    mkdirSync(join(dir, 'src'));
    const main = join(dir, 'src', 'main.js');
    const loader = join(dir, 'src', 'loader.js');
    writeFileSync(main, "import * as THREE from 'three';\nnew THREE.Scene();\n", 'utf8');
    writeFileSync(
      loader,
      "import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';\n",
      'utf8',
    );

    const dry = capture();
    expect(await runCli(['migrate', dir], dry)).toBe(0);
    expect(dry.lines[0]).toContain('Dry run on');
    expect(dry.lines.some((line) => line.includes('unsupported_module'))).toBe(true);
    expect(readFileSync(main, 'utf8')).toContain("from 'three'");

    const strict = capture();
    expect(await runCli(['migrate', dir, '--strict'], strict)).toBe(2);

    const write = capture();
    expect(await runCli(['migrate', dir, '--write'], write)).toBe(0);
    expect(write.lines[0]).toContain('Migrated');
    expect(readFileSync(main, 'utf8')).toContain('@boxuniverse/boxengine/compat');
    expect(readFileSync(loader, 'utf8')).toContain('GLTFLoader');

    const json = capture();
    expect(await runCli(['migrate', dir, '--json', '--strict'], json)).toBe(2);
    const payload = JSON.parse(json.lines.join('\n'));
    expect(payload).toMatchObject({ write: false, changedFiles: 0, importsRewritten: 0 });
    expect(payload.warnings[0].code).toBe('unsupported_module');
  });

  it('returns a structured report from migrateProject', () => {
    const dir = tempDir();
    writeFileSync(join(dir, 'index.js'), "import { Scene } from 'three';\n", 'utf8');
    const report = migrateProject(dir, { write: true });
    expect(report).toMatchObject({
      root: expect.any(String),
      write: true,
      files: 1,
      changedFiles: 1,
      importsRewritten: 1,
      warnings: [],
    });
    expect(readFileSync(join(dir, 'index.js'), 'utf8')).toContain('compat');
  });
});
