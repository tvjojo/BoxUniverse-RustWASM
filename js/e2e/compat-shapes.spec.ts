import { expect, test, type Page } from '@playwright/test';

/**
 * Compat generated geometry end-to-end:
 *
 *  - examples/compat/shapes.html builds five uploaded geometries:
 *    ExtrudeGeometry (star), BufferGeometry (raw octahedron), ShapeGeometry
 *    (plate with a circular hole), LatheGeometry (vase) and TubeGeometry
 *    (closed twisted loop).
 *  - Pixels come from the Rust WebGL2 frame buffer; hiding each mesh proves
 *    all five generated geometries are uploaded and drawn.
 *  - Attribute edits re-upload into the same slot; geometry.dispose() releases
 *    the engine mesh; replacing with a primitive recreates the engine object.
 */

type CompatWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number } };
    };
    scene: unknown;
    camera: unknown;
    meshes: Record<
      'star' | 'raw' | 'plate' | 'lathe' | 'tube',
      {
        name: string;
        visible: boolean;
        geometry: any;
      }
    >;
    geometries: Record<
      'star' | 'raw' | 'plate' | 'lathe' | 'tube',
      {
        id: number;
        type: string;
        disposed: boolean;
        getAttribute(name: string): { count: number; getY(index: number): number; setY(index: number, value: number): void; needsUpdate: boolean } | undefined;
        getIndex(): { count: number } | null;
      }
    >;
    state: { paused: boolean; elapsed: number };
    setPaused(value: boolean): void;
    renderFrame(): void;
  };
  __boxengine?: {
    object_count(): number;
    light_count(): number;
    last_draw_ms(): number;
    mesh_count(): number;
    object_mesh(name: string): number | undefined;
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

async function gotoCompat(page: Page): Promise<void> {
  await page.goto('/examples/compat/shapes.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean((window as { __compat?: unknown }).__compat), null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(350);
}

test('compat generated geometry: five BufferGeometry families upload and draw real pixels', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page);

  const info = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    c.renderFrame();
    const meshes: Record<string, unknown> = {};
    for (const [key, mesh] of Object.entries(c.meshes)) {
      const geometry = mesh.geometry;
      const position = geometry.getAttribute('position');
      const index = geometry.getIndex();
      meshes[key] = {
        name: mesh.name,
        geometryType: geometry.type,
        positions: position ? position.count : 0,
        indices: index ? index.count : 0,
        slot: e.object_mesh(mesh.name) ?? null,
      };
    }
    return {
      meshes,
      meshCount: e.mesh_count(),
      objects: e.object_count(),
      lights: e.light_count(),
      calls: c.renderer.info.render.calls,
      paused: c.state.paused,
      hud: document.getElementById('hud')?.textContent ?? '',
    };
  });

  console.log(
    `[compat-shapes] meshes=${info.meshCount} objects=${info.objects} lights=${info.lights} ` +
      `calls=${info.calls} ` +
      Object.entries(info.meshes)
        .map(([key, value]: [string, any]) => `${key}:${value.geometryType}(${value.positions}v/${value.indices}i)`)
        .join(' '),
  );

  expect(info.paused).toBe(true);
  expect(info.meshCount).toBe(5);
  expect(info.objects).toBeGreaterThanOrEqual(9);
  expect(info.lights).toBeGreaterThanOrEqual(2);
  expect(info.calls).toBeGreaterThanOrEqual(6);
  expect(info.hud).toContain('compat shapes');

  const expectedTypes: Record<string, string> = {
    star: 'ExtrudeGeometry',
    raw: 'BufferGeometry',
    plate: 'ShapeGeometry',
    lathe: 'LatheGeometry',
    tube: 'TubeGeometry',
  };
  for (const [key, expectedType] of Object.entries(expectedTypes)) {
    const mesh = info.meshes[key] as {
      name: string;
      geometryType: string;
      positions: number;
      indices: number;
      slot: number | null;
    };
    expect(mesh.name).toBe(`shape_${key}`);
    expect(mesh.geometryType).toBe(expectedType);
    expect(mesh.positions).toBeGreaterThan(0);
    expect(mesh.indices).toBeGreaterThan(0);
    expect(mesh.indices % 3).toBe(0);
    expect(mesh.slot).not.toBeNull();
  }

  // Real Rust WebGL2 pixels: PBR shading on custom uploaded meshes.
  const pixels = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.renderFrame();
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const buffer = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, buffer);
    const counts = new Set<number>();
    let sum = 0;
    for (let i = 0; i < buffer.length; i += 4) {
      const r = buffer[i];
      const g = buffer[i + 1];
      const b = buffer[i + 2];
      counts.add((r << 16) | (g << 8) | b);
      sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }
    let background = 0;
    const map = new Map<number, number>();
    for (let i = 0; i < buffer.length; i += 4) {
      const key = (buffer[i] << 16) | (buffer[i + 1] << 8) | buffer[i + 2];
      const next = (map.get(key) ?? 0) + 1;
      map.set(key, next);
      if (next > background) background = next;
    }
    return {
      width,
      height,
      distinct: counts.size,
      coverage: (width * height - background) / (width * height),
      mean: sum / (width * height * 255),
      calls: c.renderer.info.render.calls,
      drawMs: e.last_draw_ms(),
    };
  });
  console.log(
    `[compat-shapes] pixels distinct=${pixels.distinct} coverage=${(pixels.coverage * 100).toFixed(1)}% ` +
      `mean=${pixels.mean.toFixed(4)} calls=${pixels.calls} draw=${pixels.drawMs.toFixed(3)}ms`,
  );
  expect(pixels.distinct).toBeGreaterThanOrEqual(200);
  expect(pixels.coverage).toBeGreaterThan(0.1);
  expect(pixels.mean).toBeGreaterThan(0.03);
  expect(pixels.mean).toBeLessThan(0.9);
  expect(pixels.drawMs).toBeLessThan(50);

  // Hiding each mesh must change the rendered pixels: all five generated
  // geometries are actually drawn, not just uploaded.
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
    const perMesh: Record<string, { hiddenHash: number; changed: boolean }> = {};
    for (const [key, mesh] of Object.entries(c.meshes)) {
      mesh.visible = false;
      const hiddenHash = hash();
      mesh.visible = true;
      perMesh[key] = { hiddenHash, changed: hiddenHash !== full };
    }
    const restored = hash();
    return { full, restored, perMesh };
  });
  console.log(
    `[compat-shapes] pixel hashes full=${contributions.full} restored=${contributions.restored} ` +
      Object.entries(contributions.perMesh)
        .map(([key, value]) => `${key}:${value.changed ? 'drawn' : 'MISSING'}`)
        .join(' '),
  );
  expect(contributions.restored).toBe(contributions.full);
  for (const key of ['star', 'raw', 'plate', 'lathe', 'tube']) {
    expect(contributions.perMesh[key].changed, `${key} must contribute pixels`).toBe(true);
  }

  expect(errors, 'shapes page must not log errors').toEqual([]);
});

test('compat generated geometry: attribute re-upload, dispose and primitive switch stay in sync', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page);

  const result = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);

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

    const beforeHash = hash();
    const before = {
      meshCount: e.mesh_count(),
      rawSlot: e.object_mesh('shape_raw') ?? null,
      plateSlot: e.object_mesh('shape_plate') ?? null,
      objects: e.object_count(),
    };

    // Mutate a vertex + needsUpdate -> re-upload into the same mesh slot.
    const rawGeometry = c.geometries.raw;
    const position = rawGeometry.getAttribute('position')!;
    position.setY(0, position.getY(0) + 0.18);
    position.needsUpdate = true;
    const editedHash = hash();
    const afterEdit = {
      meshCount: e.mesh_count(),
      rawSlot: e.object_mesh('shape_raw') ?? null,
      objects: e.object_count(),
    };

    // Dispose the plate geometry -> engine upload released, mesh hidden.
    c.geometries.plate.dispose();
    const disposedHash = hash();
    const afterDispose = {
      meshCount: e.mesh_count(),
      plateSlot: e.object_mesh('shape_plate') ?? null,
      objects: e.object_count(),
      disposed: c.geometries.plate.disposed,
    };

    // Switching to a primitive recreates the engine object and draws again.
    c.meshes.plate.geometry = 'box';
    const primitiveHash = hash();
    const afterPrimitive = {
      meshCount: e.mesh_count(),
      plateSlot: e.object_mesh('shape_plate') ?? null,
      objects: e.object_count(),
      calls: c.renderer.info.render.calls,
    };

    return {
      beforeHash,
      editedHash,
      disposedHash,
      primitiveHash,
      before,
      afterEdit,
      afterDispose,
      afterPrimitive,
    };
  });

  console.log(
    `[compat-shapes] lifecycle before=${result.before.meshCount} edit=${result.afterEdit.meshCount} ` +
      `dispose=${result.afterDispose.meshCount} primitive=${result.afterPrimitive.meshCount} ` +
      `slots raw=${result.before.rawSlot}->${result.afterEdit.rawSlot} ` +
      `plate=${result.before.plateSlot}->${result.afterDispose.plateSlot} ` +
      `hashes=${result.beforeHash}/${result.editedHash}/${result.disposedHash}/${result.primitiveHash}`,
  );

  // Attribute edit: same upload slot and object count, new pixels.
  expect(result.before.meshCount).toBe(5);
  expect(result.afterEdit.meshCount).toBe(5);
  expect(result.afterEdit.rawSlot).toBe(result.before.rawSlot);
  expect(result.afterEdit.objects).toBe(result.before.objects);
  expect(result.editedHash).not.toBe(result.beforeHash);

  // Geometry dispose: uploaded mesh freed, binding cleared, pixels change.
  expect(result.before.plateSlot).not.toBeNull();
  expect(result.afterDispose.disposed).toBe(true);
  expect(result.afterDispose.meshCount).toBe(4);
  expect(result.afterDispose.plateSlot).toBeNull();
  expect(result.afterDispose.objects).toBe(result.before.objects);
  expect(result.disposedHash).not.toBe(result.editedHash);

  // Primitive switch: the disposed upload stays gone and the box redraws.
  expect(result.afterPrimitive.meshCount).toBe(4);
  expect(result.afterPrimitive.plateSlot).toBeNull();
  expect(result.afterPrimitive.objects).toBe(result.before.objects);
  expect(result.afterPrimitive.calls).toBeGreaterThanOrEqual(6);
  expect(result.primitiveHash).not.toBe(result.disposedHash);

  expect(errors, 'shapes page must not log errors').toEqual([]);
});
