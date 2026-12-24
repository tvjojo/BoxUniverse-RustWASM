import { expect, test, type Page } from '@playwright/test';

/**
 * Compat dynamic textures + loaders end-to-end:
 *
 *  - examples/compat/texture-loader.html draws a CanvasTexture (pattern A/B),
 *    loads a checker PNG data URL via TextureLoader and ImageLoader, and loads
 *    ./assets/loader-sample.json via FileLoader through one LoadingManager.
 *  - CanvasTexture redraws bump `needsUpdate` and re-upload pixels into the
 *    Rust engine; all three textures are bound and drawn on real meshes.
 */

type CompatWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number }; memory: { textures: number } };
    };
    scene: unknown;
    camera: unknown;
    meshes: Record<'canvas' | 'loaded' | 'image', { name: string; visible: boolean }>;
    textures: Record<
      'canvas' | 'loaded' | 'image',
      { id: number; type: string; version: number }
    >;
    canvas: HTMLCanvasElement;
    manager: { itemsTotal: number; itemsLoaded: number; isLoading: boolean };
    stats: {
      pattern: string;
      manager: {
        starts: Array<[string, number, number]>;
        progresses: Array<[string, number, number]>;
        loads: number;
        errors: string[];
        startCalls: number;
      };
      loadedJson: { name: string; size: number; tags: string[] } | null;
      textureLoaded: boolean;
      imageLoaded: boolean;
      image: { width: number; height: number } | null;
    };
    state: { paused: boolean; elapsed: number };
    setPaused(value: boolean): void;
    renderFrame(): void;
    setPattern(pattern: 'A' | 'B'): void;
  };
  __boxengine?: {
    object_count(): number;
    light_count(): number;
    last_draw_ms(): number;
    texture_count(): number;
    textures_revision(): number;
    texture_slot(name: string): number | undefined;
  };
};

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
  });
  return errors;
}

async function gotoLoaded(page: Page): Promise<void> {
  await page.goto('/examples/compat/texture-loader.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => {
      const c = (window as CompatWindow).__compat;
      return Boolean(
        c &&
          c.stats.loadedJson &&
          c.stats.textureLoaded &&
          c.stats.imageLoaded &&
          c.stats.manager.loads >= 1,
      );
    },
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(200);
}

type FrameInfo = {
  hash: number;
  distinct: number;
  red: number;
  blue: number;
  coverage: number;
  mean: number;
};

async function readFrame(
  page: Page,
  options: { setPattern?: 'A' | 'B' } = {},
): Promise<{
  frame: FrameInfo;
  stats: {
    textureCount: number;
    revision: number;
    canvasVersion: number;
    canvasId: number;
    slots: Array<number | null>;
    pattern: string;
  };
}> {
  return page.evaluate((pattern) => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    if (pattern) c.setPattern(pattern);
    c.renderFrame();
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let hash = 2166136261;
    const counts = new Set<number>();
    const byColor = new Map<number, number>();
    let sum = 0;
    let red = 0;
    let blue = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      const key = (r << 16) | (g << 8) | b;
      counts.add(key);
      byColor.set(key, (byColor.get(key) ?? 0) + 1);
      hash = Math.imul(hash ^ r, 16777619);
      hash = Math.imul(hash ^ g, 16777619);
      hash = Math.imul(hash ^ b, 16777619);
      sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
      // Compat textures are sampled as linear data and encoded to sRGB at
      // output, so #ff5b6e appears as ~(255,161,178) and #58a6ff as ~(158,211,255).
      if (r > 220 && g > 110 && g < 205 && b > 110 && b < 215) red += 1;
      if (b > 230 && r > 110 && r < 195 && g > 175 && g < 245) blue += 1;
    }
    let background = 0;
    for (const count of byColor.values()) {
      if (count > background) background = count;
    }
    const slots = Object.values(c.textures).map((texture) => {
      const slot = e.texture_slot(`compat_tex_${texture.id}`);
      return slot ?? null;
    });
    return {
      frame: {
        hash: hash >>> 0,
        distinct: counts.size,
        red,
        blue,
        coverage: (width * height - background) / (width * height),
        mean: sum / (width * height * 255),
      },
      stats: {
        textureCount: e.texture_count(),
        revision: e.textures_revision(),
        canvasVersion: c.textures.canvas.version,
        canvasId: c.textures.canvas.id,
        slots,
        pattern: c.stats.pattern,
      },
    };
  }, options.setPattern);
}

test('compat CanvasTexture: redraw bumps needsUpdate and re-uploads real pixels', async ({ page }) => {
  const errors = collectErrors(page);
  await gotoLoaded(page);

  await page.evaluate(() => (window as CompatWindow).__compat!.setPaused(true));
  const a = await readFrame(page, { setPattern: 'A' });
  const b = await readFrame(page, { setPattern: 'B' });
  const a2 = await readFrame(page, { setPattern: 'A' });

  console.log(
    `[compat-textures] canvas version ${a.stats.canvasVersion}->${b.stats.canvasVersion} ` +
      `revision ${a.stats.revision}->${b.stats.revision}->${a2.stats.revision} ` +
      `hash ${a.frame.hash}/${b.frame.hash}/${a2.frame.hash} ` +
      `red/blue A=${a.frame.red}/${a.frame.blue} B=${b.frame.red}/${b.frame.blue} ` +
      `distinct=${a.frame.distinct} coverage=${(a.frame.coverage * 100).toFixed(1)}% mean=${a.frame.mean.toFixed(4)}`,
  );

  expect(a.stats.pattern).toBe('A');
  expect(b.stats.pattern).toBe('B');
  expect(a.stats.textureCount).toBe(3);
  expect(b.stats.textureCount).toBe(3);
  expect(a.stats.slots.every((slot) => slot !== null)).toBe(true);
  expect(new Set(a.stats.slots).size).toBe(3);

  // Each redraw increments the CanvasTexture version and re-uploads into the
  // same texture slot (engine count stays 3, revision advances).
  expect(b.stats.canvasVersion).toBe(a.stats.canvasVersion + 1);
  expect(a2.stats.canvasVersion).toBe(b.stats.canvasVersion + 1);
  expect(b.stats.revision).toBeGreaterThan(a.stats.revision);
  expect(a2.stats.revision).toBeGreaterThan(b.stats.revision);
  expect(b.frame.hash).not.toBe(a.frame.hash);
  expect(a2.frame.hash).toBe(a.frame.hash);

  // Pattern A is red/yellow/teal; pattern B is blue/yellow/magenta.
  expect(a.frame.red).toBeGreaterThan(400);
  expect(a.frame.blue).toBeLessThan(50);
  expect(b.frame.blue).toBeGreaterThan(400);
  expect(b.frame.red).toBeLessThan(50);

  expect(a.frame.distinct).toBeGreaterThanOrEqual(100);
  expect(a.frame.coverage).toBeGreaterThan(0.1);
  expect(a.frame.mean).toBeGreaterThan(0.03);
  expect(a.frame.mean).toBeLessThan(0.9);

  expect(errors, 'texture loader page must not log errors').toEqual([]);
});

test('compat LoadingManager + FileLoader/ImageLoader/TextureLoader feed meshes and engine', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoLoaded(page);

  const info = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    c.setPattern('A');
    c.renderFrame();
    const textures = c.textures;
    const slots = Object.fromEntries(
      Object.entries(textures).map(([key, texture]) => [
        key,
        e.texture_slot(`compat_tex_${texture.id}`) ?? null,
      ]),
    );
    return {
      manager: {
        itemsTotal: c.manager.itemsTotal,
        itemsLoaded: c.manager.itemsLoaded,
        isLoading: c.manager.isLoading,
      },
      stats: {
        starts: c.stats.manager.starts,
        progresses: c.stats.manager.progresses.map((entry) => [entry[0].slice(0, 60), entry[1], entry[2]]),
        loads: c.stats.manager.loads,
        errors: c.stats.manager.errors,
        startCalls: c.stats.manager.startCalls,
        loadedJson: c.stats.loadedJson,
        textureLoaded: c.stats.textureLoaded,
        imageLoaded: c.stats.imageLoaded,
        image: c.stats.image,
      },
      textureCount: e.texture_count(),
      reportedTextures: c.renderer.info.memory.textures,
      slots,
      uniqueSlots: new Set(Object.values(slots)).size,
      textureTypes: Object.fromEntries(
        Object.entries(textures).map(([key, texture]) => [key, texture.type]),
      ),
      textureVersions: Object.fromEntries(
        Object.entries(textures).map(([key, texture]) => [key, texture.version]),
      ),
      objects: e.object_count(),
      lights: e.light_count(),
      calls: c.renderer.info.render.calls,
      drawMs: e.last_draw_ms(),
      hud: document.getElementById('hud')?.textContent ?? '',
    };
  });

  console.log(
    `[compat-textures] manager ${info.manager.itemsLoaded}/${info.manager.itemsTotal} ` +
      `loads=${info.stats.loads} startCalls=${info.stats.startCalls} ` +
      `progresses=${info.stats.progresses.length} errors=${info.stats.errors.length} ` +
      `json=${JSON.stringify(info.stats.loadedJson)} image=${JSON.stringify(info.stats.image)} ` +
      `textures=${info.textureCount}/${info.reportedTextures} slots=${JSON.stringify(info.slots)}`,
  );

  // LoadingManager completed all three items and called onLoad once.
  expect(info.manager.itemsTotal).toBe(3);
  expect(info.manager.itemsLoaded).toBe(3);
  expect(info.manager.isLoading).toBe(false);
  expect(info.stats.startCalls).toBe(1);
  expect(info.stats.loads).toBe(1);
  expect(info.stats.errors).toEqual([]);
  expect(info.stats.progresses.length).toBe(3);
  expect(info.stats.starts.length).toBe(1);
  expect(info.stats.loadedJson).toEqual({
    name: 'compat-loader',
    size: 3,
    tags: ['file', 'json'],
  });
  expect(info.stats.textureLoaded).toBe(true);
  expect(info.stats.imageLoaded).toBe(true);
  expect(info.stats.image).toEqual({ width: 64, height: 64 });

  // Three textures are uploaded, bound to distinct engine slots and drawn.
  expect(info.textureCount).toBe(3);
  expect(info.reportedTextures).toBe(3);
  expect(info.uniqueSlots).toBe(3);
  expect(Object.values(info.slots).every((slot) => slot !== null)).toBe(true);
  expect(info.textureTypes).toEqual({
    canvas: 'CanvasTexture',
    loaded: 'Texture',
    image: 'Texture',
  });
  expect(info.textureVersions.canvas).toBeGreaterThanOrEqual(1);
  expect(info.textureVersions.loaded).toBeGreaterThanOrEqual(1);
  expect(info.textureVersions.image).toBeGreaterThanOrEqual(1);
  expect(info.hud).toContain('compat textures & loaders');
  expect(info.hud).toContain('json=ok');
  expect(info.hud).toContain('texture=ok');
  expect(info.hud).toContain('image=64×64');
  // root + floor + 3 textured meshes + sun.
  expect(info.objects).toBeGreaterThanOrEqual(6);
  expect(info.lights).toBeGreaterThanOrEqual(1);
  expect(info.calls).toBeGreaterThanOrEqual(4);
  expect(info.drawMs).toBeLessThan(50);

  // Hiding each textured mesh changes real pixels -> all three draws happen.
  const contributions = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const hash = (): number => {
      c.renderFrame();
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const buffer = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, buffer);
      let h = 2166136261;
      for (let i = 0; i < buffer.length; i += 4) {
        h = Math.imul(h ^ buffer[i], 16777619);
        h = Math.imul(h ^ buffer[i + 1], 16777619);
        h = Math.imul(h ^ buffer[i + 2], 16777619);
      }
      return h >>> 0;
    };
    const full = hash();
    const perMesh: Record<string, { changed: boolean; hiddenHash: number }> = {};
    for (const [key, mesh] of Object.entries(c.meshes)) {
      mesh.visible = false;
      const hiddenHash = hash();
      mesh.visible = true;
      perMesh[key] = { changed: hiddenHash !== full, hiddenHash };
    }
    const restored = hash();
    return { full, restored, perMesh };
  });
  console.log(
    `[compat-textures] mesh hashes full=${contributions.full} restored=${contributions.restored} ` +
      Object.entries(contributions.perMesh)
        .map(([key, value]) => `${key}:${value.changed ? 'drawn' : 'MISSING'}`)
        .join(' '),
  );
  expect(contributions.restored).toBe(contributions.full);
  for (const key of ['canvas', 'loaded', 'image']) {
    expect(contributions.perMesh[key].changed, `${key} mesh must draw`).toBe(true);
  }

  expect(errors, 'texture loader page must not log errors').toEqual([]);
});
