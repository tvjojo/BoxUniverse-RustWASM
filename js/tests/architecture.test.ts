/**
 * Architecture test (P1-D11 / G1): the Rust WebGL2 path must not touch GL
 * from JavaScript.
 *
 * Two separate claims are checked here:
 *
 *  1. **WASM demo pages** under `examples/rust/` contain no WebGL calls at
 *     all. They hand a canvas id to `BoxEngineWasm` and call `render()`; every
 *     `gl.*` lives in Rust. This is the claim the P0 spike was built to prove.
 *
 *  2. **`js/src`** may not grow new WebGL usage. The legacy TypeScript
 *     renderer is a finite, explicitly listed island — anything outside that
 *     list that starts calling GL fails the build. The list is also checked
 *     in reverse: an entry that no longer uses GL (because the file was
 *     migrated or deleted) must be removed, so the island shrinks over time.
 */

import { readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..', '..');
const jsSrc = path.join(repoRoot, 'js', 'src');
const rustDemos = path.join(repoRoot, 'examples', 'rust');

/**
 * Patterns that mean "this file is talking to WebGL".
 *
 * Deliberately broad: a type annotation (`WebGL2RenderingContext`), a context
 * acquisition (`getContext('webgl2')`) or an actual call (`gl.drawArrays`,
 * `this.gl.bindBuffer`) all count. Comments are not stripped, because a file
 * that only mentions GL in prose still belongs with the renderer.
 */
const GL_PATTERNS: RegExp[] = [
  /WebGL2RenderingContext/,
  /WebGLRenderingContext/,
  /\.getContext\(\s*['"]webgl/,
  // `gl.foo(...)`, `this.gl.foo(...)` — the receiver must be exactly `gl`.
  /(?<![\w$])gl\.(?=[a-zA-Z])/,
];

function usesWebGl(source: string): boolean {
  return GL_PATTERNS.some((pattern) => pattern.test(source));
}

function walk(dir: string, extension: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir)) {
    const full = path.join(dir, entry);
    if (statSync(full).isDirectory()) {
      out.push(...walk(full, extension));
    } else if (full.endsWith(extension)) {
      out.push(full);
    }
  }
  return out.sort();
}

function relative(full: string): string {
  return path.relative(repoRoot, full).replaceAll('\\', '/');
}

/**
 * The legacy TypeScript renderer and its direct GL dependencies.
 *
 * These are the P0-era files the reset deliberately kept so the 99 `partial`
 * demos still run. They are **not** part of the Rust path; the goal is that
 * this list only ever shrinks.
 */
const LEGACY_GL_ISLAND = new Set([
  'js/src/Renderer.ts',
  'js/src/WebGLRenderer.ts',
  'js/src/Shader.ts',
  'js/src/ShaderCache.ts',
  'js/src/Texture.ts',
  'js/src/TextureLoader.ts',
  'js/src/postprocessing/BloomPass.ts',
  'js/src/postprocessing/EffectComposer.ts',
  'js/src/postprocessing/FXAAPass.ts',
  'js/src/postprocessing/OutlinePass.ts',
  'js/src/postprocessing/VignettePass.ts',
]);

describe('Rust WebGL2 path has no JS GL calls', () => {
  const demos = walk(rustDemos, '.html');

  it('finds the WASM demo pages to check', () => {
    expect(demos.length).toBeGreaterThanOrEqual(8);
  });

  it.each(demos.map((d) => [relative(d), d] as const))(
    '%s never touches WebGL',
    (_name, full) => {
      const source = readFileSync(full, 'utf8');
      expect(
        usesWebGl(source),
        `${relative(full)} must not call WebGL — the Rust renderer owns the GL context`,
      ).toBe(false);
    },
  );

  it.each(demos.map((d) => [relative(d), d] as const))(
    '%s drives the engine through BoxEngineWasm or the gameplay package',
    (_name, full) => {
      const source = readFileSync(full, 'utf8');
      // Two legitimate drivers live under examples/rust:
      //  - the core engine (pkg/ → BoxEngineWasm, rendered by Rust WebGL2), and
      //  - the gameplay package (gameplay-pkg/ → ported crates). Its pages only produce
      //    data and paint it themselves (Canvas2D), so they must NOT claim a GL path.
      if (source.includes('gameplay-pkg/boxengine_gameplay_wasm.js')) {
        expect(source, `${relative(full)} uses the gameplay package`).toContain('await init()');
        expect(source).not.toContain('BoxEngineWasm');
        return;
      }
      expect(source).toContain('BoxEngineWasm');
      expect(source).toContain('.render(');
    },
  );
});

describe('three.js compat demos stay on the façade', () => {
  const compatDemos = path.join(repoRoot, 'examples', 'compat');
  const demos = walk(compatDemos, '.html');

  it('finds the compat demo pages to check', () => {
    expect(demos.length).toBeGreaterThanOrEqual(6);
  });

  it.each(demos.map((d) => [relative(d), d] as const))(
    '%s never touches WebGL',
    (_name, full) => {
      const source = readFileSync(full, 'utf8');
      expect(
        usesWebGl(source),
        `${relative(full)} must not call WebGL — the Rust renderer owns the GL context`,
      ).toBe(false);
    },
  );

  it.each(demos.map((d) => [relative(d), d] as const))(
    '%s draws through the compat façade',
    (_name, full) => {
      const source = readFileSync(full, 'utf8');
      expect(source).toContain('js/dist/compat/index.js');
      expect(source).toContain('WebGLRenderer');
      expect(source).toContain('renderer.render(');
      // The page must not bypass the façade and talk to the WASM engine.
      expect(source).not.toContain('BoxEngineWasm');
    },
  );
});

describe('game and 3D showcase examples stay on the façade', () => {
  const gamesDir = path.join(repoRoot, 'examples', 'games');
  const demos = walk(gamesDir, '.html');

  it('finds the game/3D example pages to check', () => {
    expect(demos.length).toBeGreaterThanOrEqual(2);
  });

  it.each(demos.map((d) => [relative(d), d] as const))(
    '%s never touches WebGL',
    (_name, full) => {
      const source = readFileSync(full, 'utf8');
      expect(
        usesWebGl(source),
        `${relative(full)} must not call WebGL — the Rust renderer owns the GL context`,
      ).toBe(false);
    },
  );

  it.each(demos.map((d) => [relative(d), d] as const))(
    '%s draws through the compat façade',
    (_name, full) => {
      const source = readFileSync(full, 'utf8');
      expect(source).toContain('js/dist/compat/index.js');
      expect(source).toContain('WebGLRenderer');
      expect(source).toContain('renderer.render(');
      // The page must not bypass the façade and talk to the WASM engine.
      expect(source).not.toContain('BoxEngineWasm');
    },
  );

  it('the collect-quest page drives the game runtime package', () => {
    const source = readFileSync(path.join(gamesDir, 'collect-quest.html'), 'utf8');
    expect(source).toContain('js/dist/game/index.js');
    expect(source).toContain('GameLoop');
    expect(source).toContain('ActionInput');
    expect(source).toContain('KinematicCharacter');
    expect(source).toContain('FollowCamera');
    expect(source).toContain('GameSession');
    expect(source).toContain('SaveStore');
    expect(source).toContain('window.__game');
  });

  it('the showcase page uses instancing, shadows, ACES and orbit controls', () => {
    const source = readFileSync(path.join(gamesDir, 'showcase-3d.html'), 'utf8');
    expect(source).toContain('InstancedMesh');
    expect(source).toContain('OrbitControls');
    expect(source).toContain('ACESFilmicToneMapping');
    expect(source).toContain('renderer.shadowMap.enabled = true');
  });

  it('the shared boot helper never touches WebGL', () => {
    const source = readFileSync(path.join(gamesDir, 'common.js'), 'utf8');
    expect(usesWebGl(source)).toBe(false);
    expect(source).toContain('pkg/boxengine_wasm.js');
  });
});

describe('package entry points stay loadable by plain Node ESM', () => {
  const sources = walk(jsSrc, '.ts');

  it('relative imports carry an explicit extension', () => {
    const offenders: string[] = [];
    for (const full of sources) {
      const source = readFileSync(full, 'utf8');
      for (const match of source.matchAll(/(?:from\s*|import\s*\(\s*|import\s+)['"](\.[^'"]*)['"]/g)) {
        const spec = match[1];
        if (!/\.(js|json|wasm|css)$/.test(spec)) {
          offenders.push(`${relative(full)}: ${spec}`);
        }
      }
    }
    expect(
      offenders,
      `extensionless relative imports cannot be resolved by Node ESM in the published package: ${offenders.join(', ')}`,
    ).toEqual([]);
  });

  it('the npm package publishes a README and a loadable CLI bin', () => {
    const manifest = JSON.parse(readFileSync(path.join(repoRoot, 'js', 'package.json'), 'utf8'));
    expect(manifest.bin?.boxengine).toBe('bin/boxengine.mjs');
    expect(readFileSync(path.join(repoRoot, 'js', 'README.md'), 'utf8')).toContain(
      '@boxuniverse/boxengine',
    );
  });

  it('every demo page is valid UTF-8', () => {
    const pages = walk(path.join(repoRoot, 'examples'), '.html');
    const decoder = new TextDecoder('utf-8', { fatal: true });
    const offenders: string[] = [];
    for (const full of pages) {
      try {
        decoder.decode(readFileSync(full));
      } catch {
        offenders.push(relative(full));
      }
    }
    expect(
      offenders,
      `invalid UTF-8 makes Firefox refuse the page or log an encoding error: ${offenders.join(', ')}`,
    ).toEqual([]);
  });
});

describe('js/src does not grow new WebGL usage', () => {
  const sources = walk(jsSrc, '.ts');

  it('finds the TypeScript sources to check', () => {
    expect(sources.length).toBeGreaterThanOrEqual(20);
  });

  it('keeps every GL-using file inside the legacy island', () => {
    const offenders = sources
      .filter((full) => usesWebGl(readFileSync(full, 'utf8')))
      .map(relative)
      .filter((rel) => !LEGACY_GL_ISLAND.has(rel));

    expect(
      offenders,
      `these files call WebGL but are not on the legacy allowlist: ${offenders.join(', ')}. ` +
        `Route them through BoxEngineWasm instead, or — if they really are the ` +
        `deprecated renderer — add them to LEGACY_GL_ISLAND deliberately.`,
    ).toEqual([]);
  });

  it('has no stale allowlist entries', () => {
    const stale = [...LEGACY_GL_ISLAND].filter((rel) => {
      const full = path.join(repoRoot, rel);
      let source: string;
      try {
        source = readFileSync(full, 'utf8');
      } catch {
        return true; // file no longer exists
      }
      return !usesWebGl(source);
    });

    expect(
      stale,
      `these allowlist entries no longer use WebGL (migrated or deleted) — remove them: ${stale.join(', ')}`,
    ).toEqual([]);
  });

  it('never hands a raw WebGL context to the demo layer', () => {
    // The WASM entry point only ever receives a canvas *id*; if someone adds
    // an accessor that leaks the context, the architecture has regressed.
    const wasmFacade = sources.filter((full) =>
      /BoxEngineWasm/.test(readFileSync(full, 'utf8')),
    );
    for (const full of wasmFacade) {
      const source = readFileSync(full, 'utf8');
      expect(
        usesWebGl(source),
        `${relative(full)} wraps BoxEngineWasm but also touches WebGL`,
      ).toBe(false);
    }
  });
});
