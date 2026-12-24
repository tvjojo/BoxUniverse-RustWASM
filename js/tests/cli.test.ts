import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  cliVersion,
  formatValidation,
  parseArgs,
  projectName,
  runCli,
  scaffoldProject,
  startStaticServer,
  validateFile,
  validationJson,
  writeProject,
} from '../src/cli';
import type { CliIo } from '../src/cli';
import { validateBoxSceneJson } from '../src/format/boxscene';

const temps: string[] = [];

function tempDir(prefix = 'boxengine-cli-'): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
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

describe('CLI argument parsing', () => {
  it('splits the command, positionals and boolean flags', () => {
    expect(parseArgs(['validate', 'scene.boxscene', '--json'])).toMatchObject({
      command: 'validate',
      positionals: ['scene.boxscene'],
      flags: { json: true },
      errors: [],
    });
  });

  it('consumes values for --port/--host and supports --key=value', () => {
    const args = parseArgs(['serve', '.', '--port', '0', '--host=0.0.0.0']);
    expect(args.command).toBe('serve');
    expect(args.positionals).toEqual(['.']);
    expect(args.flags).toEqual({ port: '0', host: '0.0.0.0' });
  });

  it('supports --force, short aliases and -- terminator', () => {
    expect(parseArgs(['create', 'app', '--force']).flags).toEqual({ force: true });
    expect(parseArgs(['create', 'app', '--template', 'game']).flags).toEqual({ template: 'game' });
    expect(parseArgs(['create', 'app', '--template=showcase']).flags).toEqual({
      template: 'showcase',
    });
    expect(parseArgs(['-h']).flags).toEqual({ help: true });
    expect(parseArgs(['-v']).flags).toEqual({ version: true });
    expect(parseArgs(['--', '--not-a-flag']).positionals).toEqual(['--not-a-flag']);
  });

  it('reports unknown flags and missing values', () => {
    expect(parseArgs(['--nope']).errors).toEqual(['unknown option --nope']);
    expect(parseArgs(['serve', '--port']).errors).toEqual(['--port needs a value']);
  });
});

describe('CLI scaffold', () => {
  it('generates five files whose scene validates with the runtime validator', () => {
    const files = scaffoldProject({
      dir: join('tmp', 'My Game'),
      now: new Date('2026-12-14T00:00:00Z'),
      version: '0.4.0-p2',
    });
    expect(files.map((file) => file.path)).toEqual([
      'package.json',
      'scene.boxscene',
      'index.html',
      'main.js',
      'README.md',
    ]);

    const scene = files.find((file) => file.path === 'scene.boxscene')!;
    const validation = validateBoxSceneJson(scene.content);
    expect(validation.errors).toEqual([]);
    expect(validation.ok).toBe(true);

    const pkg = JSON.parse(files.find((file) => file.path === 'package.json')!.content);
    expect(pkg).toMatchObject({
      name: 'my-game',
      private: true,
      type: 'module',
      dependencies: { '@boxuniverse/boxengine': '^0.4.0-p2' },
    });
    expect(pkg.scripts.validate).toBe('boxengine validate scene.boxscene');

    const main = files.find((file) => file.path === 'main.js')!.content;
    expect(main).toContain("from '@boxuniverse/boxengine/wasm'");
    expect(main).toContain('boxscene_load(scene)');
    expect(main).toContain('requestAnimationFrame(frame)');

    const readme = files.find((file) => file.path === 'README.md')!.content;
    expect(readme).toContain('# my-game');
  });

  it('writes a project and refuses to clobber a non-empty directory without force', () => {
    const dir = join(tempDir(), 'demo');
    const files = scaffoldProject({ dir, now: new Date('2026-12-14T00:00:00Z') });
    expect(writeProject(dir, files)).toMatchObject({ ok: true, files: files.map((f) => f.path) });
    expect(readFileSync(join(dir, 'scene.boxscene'), 'utf8')).toContain('"version": "1.0"');

    writeFileSync(join(dir, 'keep.txt'), 'keep', 'utf8');
    expect(writeProject(dir, files).ok).toBe(false);
    expect(writeProject(dir, files, true).ok).toBe(true);
    expect(readFileSync(join(dir, 'keep.txt'), 'utf8')).toBe('keep');
  });

  it('sanitizes directory names into npm-safe package names', () => {
    expect(projectName(join('x', 'My Game!'))).toBe('my-game');
    expect(projectName(join('x', '---'))).toBe('boxengine-app');
  });

  it('scaffolds the game template with the runtime entry points', () => {
    const files = scaffoldProject({
      dir: join('tmp', 'Orb Quest'),
      template: 'game',
      version: '0.4.0-p2',
    });
    expect(files.map((file) => file.path)).toEqual([
      'package.json',
      'index.html',
      'main.js',
      'README.md',
    ]);

    const pkg = JSON.parse(files.find((file) => file.path === 'package.json')!.content);
    expect(pkg).toMatchObject({
      name: 'orb-quest',
      private: true,
      type: 'module',
      scripts: { dev: 'boxengine serve .' },
      dependencies: { '@boxuniverse/boxengine': '^0.4.0-p2' },
    });

    const main = files.find((file) => file.path === 'main.js')!.content;
    expect(main).toContain("from '@boxuniverse/boxengine/wasm'");
    expect(main).toContain("from '@boxuniverse/boxengine/compat'");
    expect(main).toContain("from '@boxuniverse/boxengine/game'");
    expect(main).toContain('setEngineFactory(');
    expect(main).toContain('new WebGLRenderer(');
    expect(main).toContain('new ActionInput(');
    expect(main).toContain('new KinematicCharacter(');
    expect(main).toContain('new FollowCamera(');
    expect(main).toContain('new GameSession(');
    expect(main).toContain('new SaveStore(');
    expect(main).toContain('new GameLoop(');
    expect(main).toContain('window.__game =');
    expect(main).not.toMatch(/\bgl\./);

    const html = files.find((file) => file.path === 'index.html')!.content;
    expect(html).toContain('<canvas id="stage"></canvas>');
    expect(html).toContain('src="./main.js"');
    expect(html).toContain('<title>orb-quest</title>');

    const readme = files.find((file) => file.path === 'README.md')!.content;
    expect(readme).toContain('# orb-quest');
    expect(readme).toContain('npm run dev');
    expect(readme).toContain('`P` / `Escape`');
  });

  it('scaffolds the showcase template with PBR, shadows, orbit and instancing', () => {
    const files = scaffoldProject({
      dir: join('tmp', 'Galaxy Stand'),
      template: 'showcase',
      version: '0.4.0-p2',
    });
    expect(files.map((file) => file.path)).toEqual([
      'package.json',
      'index.html',
      'main.js',
      'README.md',
    ]);
    const pkg = JSON.parse(files.find((file) => file.path === 'package.json')!.content);
    expect(pkg.name).toBe('galaxy-stand');
    expect(pkg.scripts).toEqual({ dev: 'boxengine serve .' });

    const main = files.find((file) => file.path === 'main.js')!.content;
    expect(main).toContain("from '@boxuniverse/boxengine/wasm'");
    expect(main).toContain("from '@boxuniverse/boxengine/compat'");
    expect(main).toContain('ACESFilmicToneMapping');
    expect(main).toContain('renderer.shadowMap.enabled = true');
    expect(main).toContain('new OrbitControls(');
    expect(main).toContain('new InstancedMesh(');
    expect(main).toContain('MeshStandardMaterial');
    expect(main).toContain('renderer.setAnimationLoop(');
    expect(main).toContain('window.__compat =');
    expect(main).not.toMatch(/\bgl\./);

    const html = files.find((file) => file.path === 'index.html')!.content;
    expect(html).toContain('<title>galaxy-stand</title>');
    expect(html).toContain('PBR');
    const readme = files.find((file) => file.path === 'README.md')!.content;
    expect(readme).toContain('# galaxy-stand');
    expect(readme).toContain('OrbitControls');
  });

  it('runs create --template through the CLI and rejects unknown templates', async () => {
    const dir = tempDir();

    const basic = capture();
    expect(await runCli(['create', join(dir, 'base')], basic)).toBe(0);
    expect(basic.lines[0]).toContain('Created');
    expect(basic.lines[0]).toContain('(basic template)');
    expect(basic.lines).toContain('  scene.boxscene');

    const game = capture();
    expect(await runCli(['create', join(dir, 'orb-quest'), '--template', 'game'], game)).toBe(0);
    expect(game.lines[0]).toContain('(game template)');
    expect(game.lines).toContain('  main.js');
    expect(game.lines).not.toContain('  scene.boxscene');
    expect(readFileSync(join(dir, 'orb-quest', 'main.js'), 'utf8')).toContain(
      '@boxuniverse/boxengine/game',
    );

    const showcase = capture();
    expect(
      await runCli(['create', join(dir, 'showcase-3d'), '--template=showcase'], showcase),
    ).toBe(0);
    expect(showcase.lines[0]).toContain('(showcase template)');
    expect(readFileSync(join(dir, 'showcase-3d', 'main.js'), 'utf8')).toContain('OrbitControls');

    const bad = capture();
    expect(await runCli(['create', join(dir, 'nope'), '--template', 'racing'], bad)).toBe(1);
    expect(bad.errors[0]).toContain("unknown template 'racing'");
    expect(bad.errors[0]).toContain('basic, game, showcase');
  });
});

describe('CLI validation', () => {
  it('validates a valid scene and formats warnings/errors', () => {
    const dir = tempDir();
    const file = join(dir, 'scene.boxscene');
    writeFileSync(
      file,
      JSON.stringify({
        version: '1.0',
        scene: { nodes: [], lights: [], cameras: [] },
      }),
      'utf8',
    );
    const result = validateFile(file);
    expect(result).toMatchObject({ read: true, ok: true });
    expect(result.validation?.errors).toEqual([]);
    expect(formatValidation(result)[0]).toContain('OK');

    const invalid = join(dir, 'bad.boxscene');
    writeFileSync(invalid, JSON.stringify({ version: '2.0', scene: {} }), 'utf8');
    const bad = validateFile(invalid);
    expect(bad.read).toBe(true);
    expect(bad.ok).toBe(false);
    const lines = formatValidation(bad);
    expect(lines[0]).toContain('FAIL');
    expect(lines.some((line) => line.includes('unsupported_version'))).toBe(true);
    expect(JSON.stringify(validationJson(bad))).toContain('unsupported_version');

    const missing = validateFile(join(dir, 'missing.boxscene'));
    expect(missing.read).toBe(false);
    expect(formatValidation(missing)[0]).toContain('FAIL');
  });

  it('runs validate/create/version through the shared command layer', async () => {
    const dir = tempDir();
    const created = capture();
    expect(await runCli(['create', join(dir, 'app'), '--force'], created)).toBe(0);
    expect(created.lines[0]).toContain('Created');
    expect(created.lines).toContain('  scene.boxscene');

    const valid = capture();
    expect(await runCli(['validate', join(dir, 'app', 'scene.boxscene')], valid)).toBe(0);
    expect(valid.lines[0]).toContain('OK');

    const json = capture();
    expect(
      await runCli(['validate', join(dir, 'app', 'scene.boxscene'), '--json'], json),
    ).toBe(0);
    expect(JSON.parse(json.lines.join('\n'))).toMatchObject({ ok: true, read: true });

    const missingArg = capture();
    expect(await runCli(['validate'], missingArg)).toBe(1);
    expect(missingArg.errors[0]).toContain('needs a .boxscene file');

    const version = capture();
    expect(await runCli(['version'], version)).toBe(0);
    expect(version.lines[0]).toBe(`boxengine ${cliVersion()}`);

    const help = capture();
    expect(await runCli(['--help'], help)).toBe(0);
    expect(help.lines.join('\n')).toContain('boxengine <command>');
  });
});

describe('CLI static server', () => {
  it('serves files with MIME types, blocks traversal and supports HEAD', async () => {
    const dir = tempDir();
    writeFileSync(join(dir, 'index.html'), '<!doctype html><title>cli</title>', 'utf8');
    mkdirSync(join(dir, 'sub'));
    writeFileSync(join(dir, 'sub', 'app.js'), 'export const ok = true;', 'utf8');

    const serving = await startStaticServer({ root: dir, port: 0 });
    try {
      const index = await fetch(`${serving.url}/`);
      expect(index.status).toBe(200);
      expect(index.headers.get('content-type')).toContain('text/html');
      expect(await index.text()).toContain('<title>cli</title>');

      const script = await fetch(`${serving.url}/sub/app.js`);
      expect(script.status).toBe(200);
      expect(script.headers.get('content-type')).toContain('text/javascript');

      const missing = await fetch(`${serving.url}/nope.txt`);
      expect(missing.status).toBe(404);

      const traversal = await fetch(`${serving.url}/%2e%2e%2fpackage.json`);
      expect(traversal.status).toBe(403);

      const head = await fetch(`${serving.url}/sub/app.js`, { method: 'HEAD' });
      expect(head.status).toBe(200);
      expect(await head.text()).toBe('');

      const post = await fetch(`${serving.url}/`, { method: 'POST' });
      expect(post.status).toBe(405);
    } finally {
      await serving.close();
    }
  });
});
