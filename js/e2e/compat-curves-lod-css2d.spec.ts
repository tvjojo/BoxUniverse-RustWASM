import { expect, test, type Page } from '@playwright/test';

/**
 * Compat curves / LOD / CSS2D end-to-end:
 *
 *  - examples/compat/curves-lod-labels.html moves an orb along a closed
 *    CatmullRomCurve3 with `getPointAt(u)` while the camera orbits on an
 *    EllipseCurve. `window.__compat.sampleCurve()` exposes arc-length output.
 *  - The same page switches a 3-level `LOD` from camera distance (with
 *    hysteresis) before the Rust renderer draws the selected level, and
 *    projects `CSS2DObject` labels into a DOM overlay.
 *
 * All pixels come from the Rust WebGL2 frame buffer read back in the same task
 * as `renderer.render(...)`.
 */

type Vec3 = [number, number, number];

type FrameStats = {
  level: number;
  nearLabel: string;
  midLabel: string;
  farLabel: string;
  orbLabel: string;
  behindLabel: string;
  behindAttached: boolean;
  activeLabelAttached: boolean;
  center: [number, number, number];
  distinct: number;
  coverage: number;
  mean: number;
  calls: number;
  drawMs: number;
  objects: number;
  lights: number;
};

type CompatWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number } };
    };
    css2d: { isDisposed: boolean };
    scene: unknown;
    camera: { position: { x: number; y: number; z: number } };
    lod: {
      getCurrentLevel(): number;
      levels: Array<{ object: { visible: boolean } }>;
    };
    orb: { position: { x: number; y: number; z: number } };
    orbCurve: {
      getPointAt(u: number): { x: number; y: number; z: number };
    };
    labels: Record<
      'near' | 'mid' | 'far' | 'orb' | 'behind',
      { element: HTMLElement }
    >;
    state: { paused: boolean; u: number; elapsed: number };
    setPaused(value: boolean): void;
    applyOrb(u: number): void;
    setCameraAt(distance: number, height?: number): void;
    renderFrame(): void;
    disposeOverlay(): void;
    sampleCurve(): {
      type: string;
      closed: boolean;
      curveType: string;
      length: number;
      arcLengthDivisions: number;
      p25: Vec3;
      p50: Vec3;
      t25: Vec3;
      spaced: Vec3[];
    };
  };
  __boxengine?: {
    object_count(): number;
    light_count(): number;
    last_draw_ms(): number;
    get_position(name: string): ArrayLike<number> | undefined;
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

async function gotoCompat(page: Page, path: string): Promise<void> {
  await page.goto(path, { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean((window as { __compat?: unknown }).__compat), null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(350);
}

/**
 * Render one deterministic frame at a camera distance, read back pixels and
 * collect the LOD / CSS2D state of that same frame.
 */
async function renderView(page: Page, distance: number): Promise<FrameStats> {
  return page.evaluate((d) => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    c.setCameraAt(d);
    // Pin the orb inside the camera frustum (behind the LOD object so it does
    // not affect the center pixel). Otherwise its visibility depends on how
    // far the un-paused animation loop happened to advance before this call.
    c.orb.position.set(0.6, 2.0, -1.0);
    c.renderFrame();

    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const counts = new Map<number, number>();
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      const key = (r << 16) | (g << 8) | b;
      counts.set(key, (counts.get(key) ?? 0) + 1);
      sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }
    let background = 0;
    for (const n of counts.values()) if (n > background) background = n;

    const centerIndex =
      (Math.floor(height / 2) * width + Math.floor(width / 2)) * 4;
    const layer = document.getElementById('labels')!;
    const label = (name: keyof typeof c.labels) => c.labels[name].element;
    const level = c.lod.getCurrentLevel();
    const activeName = (['near', 'mid', 'far'] as const)[level];

    return {
      level,
      nearLabel: label('near').style.display,
      midLabel: label('mid').style.display,
      farLabel: label('far').style.display,
      orbLabel: label('orb').style.display,
      behindLabel: label('behind').style.display,
      behindAttached: label('behind').parentNode !== null,
      activeLabelAttached: activeName ? label(activeName).parentNode === layer : false,
      center: [pixels[centerIndex], pixels[centerIndex + 1], pixels[centerIndex + 2]],
      distinct: counts.size,
      coverage: (width * height - background) / (width * height),
      mean: sum / (width * height * 255),
      calls: c.renderer.info.render.calls,
      drawMs: e.last_draw_ms(),
      objects: e.object_count(),
      lights: e.light_count(),
    };
  }, distance);
}

test('compat curves: CatmullRomCurve3 arc-length sampling drives the orb and engine', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/curves-lod-labels.html');

  const live = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    return {
      type: c.orbCurve.constructor.name,
      orb: [c.orb.position.x, c.orb.position.y, c.orb.position.z],
      u: c.state.u,
      elapsed: c.state.elapsed,
      hud: document.getElementById('hud')?.textContent ?? '',
      paused: c.state.paused,
    };
  });
  await page.waitForTimeout(650);
  const liveLater = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    return {
      orb: [c.orb.position.x, c.orb.position.y, c.orb.position.z],
      u: c.state.u,
      elapsed: c.state.elapsed,
    };
  });
  const liveMove = Math.hypot(
    liveLater.orb[0] - live.orb[0],
    liveLater.orb[1] - live.orb[1],
    liveLater.orb[2] - live.orb[2],
  );
  console.log(
    `[compat-curves] live u=${live.u.toFixed(3)}->${liveLater.u.toFixed(3)} ` +
      `orbMove=${liveMove.toFixed(3)} elapsed=${live.elapsed.toFixed(2)}->${liveLater.elapsed.toFixed(2)}`,
  );
  expect(live.type).toBe('CatmullRomCurve3');
  expect(live.paused).toBe(false);
  expect(live.hud).toContain('compat curves');
  expect(liveLater.elapsed).toBeGreaterThan(live.elapsed + 0.3);
  expect(liveLater.u).not.toBeCloseTo(live.u, 4);
  expect(liveMove).toBeGreaterThan(0.2);

  // Live pixels before freezing the loop.
  const livePixels = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.renderFrame();
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    const counts = new Set<number>();
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      counts.add((r << 16) | (g << 8) | b);
      sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }
    return {
      distinct: counts.size,
      mean: sum / (width * height * 255),
      calls: c.renderer.info.render.calls,
      drawMs: e.last_draw_ms(),
    };
  });
  console.log(
    `[compat-curves] live pixels distinct=${livePixels.distinct} ` +
      `mean=${livePixels.mean.toFixed(4)} calls=${livePixels.calls} ` +
      `draw=${livePixels.drawMs.toFixed(3)}ms`,
  );
  expect(livePixels.distinct).toBeGreaterThanOrEqual(15);
  expect(livePixels.mean).toBeGreaterThan(0.02);
  expect(livePixels.mean).toBeLessThan(0.9);
  expect(livePixels.calls).toBeGreaterThanOrEqual(10);
  expect(livePixels.drawMs).toBeLessThan(50);

  // Deterministic curve sampling: closed centripetal Catmull-Rom, evenly
  // spaced arc-length samples and unit-length tangents.
  const sample = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    c.setPaused(true);
    return c.sampleCurve();
  });
  const segments: number[] = [];
  for (let i = 1; i < sample.spaced.length; i += 1) {
    const a = sample.spaced[i - 1];
    const b = sample.spaced[i];
    segments.push(Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]));
  }
  const segMin = Math.min(...segments);
  const segMax = Math.max(...segments);
  const tangentLength = Math.hypot(sample.t25[0], sample.t25[1], sample.t25[2]);
  console.log(
    `[compat-curves] length=${sample.length.toFixed(3)} ` +
      `spaced=${sample.spaced.length} seg=${segMin.toFixed(3)}..${segMax.toFixed(3)} ` +
      `ratio=${(segMax / segMin).toFixed(3)} tangent=${tangentLength.toFixed(4)}`,
  );
  expect(sample.type).toBe('CatmullRomCurve3');
  expect(sample.closed).toBe(true);
  expect(sample.curveType).toBe('centripetal');
  expect(sample.length).toBeGreaterThan(30);
  expect(sample.arcLengthDivisions).toBe(200);
  expect(sample.spaced).toHaveLength(9);
  expect(sample.p25.every((n) => Number.isFinite(n))).toBe(true);
  expect(sample.p50.every((n) => Number.isFinite(n))).toBe(true);
  expect(sample.spaced.every((p) => p.every((n) => Number.isFinite(n)))).toBe(true);
  expect(segMin).toBeGreaterThan(0.5);
  expect(segMax / segMin).toBeLessThan(1.15);
  expect(tangentLength).toBeCloseTo(1, 4);
  // Closed curve endpoints meet: getPointAt(0) and getPointAt(1) coincide.
  const closed = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const start = c.orbCurve.getPointAt(0);
    const end = c.orbCurve.getPointAt(1);
    return Math.hypot(end.x - start.x, end.y - start.y, end.z - start.z);
  });
  expect(closed).toBeLessThan(0.05);

  // Deterministic orb placement feeds the JS scene and the Rust engine.
  const placed = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    c.setCameraAt(18);
    c.applyOrb(0.25);
    c.renderFrame();
    const expected = c.orbCurve.getPointAt(0.25);
    const js = [c.orb.position.x, c.orb.position.y, c.orb.position.z];
    const engine = Array.from(e.get_position('curve_orb') ?? []);
    const orbLabelDisplay = c.labels.orb.element.style.display;
    const transform25 = c.labels.orb.element.style.transform;
    const attached25 = c.labels.orb.element.parentNode === document.getElementById('labels');
    c.applyOrb(0.75);
    c.renderFrame();
    const transform75 = c.labels.orb.element.style.transform;
    return {
      expected: [expected.x, expected.y, expected.z],
      js,
      engine,
      orbLabelDisplay,
      attached25,
      transform25,
      transform75,
      level: c.lod.getCurrentLevel(),
      nearLabel: c.labels.near.element.style.display,
      midLabel: c.labels.mid.element.style.display,
      farLabel: c.labels.far.element.style.display,
    };
  });
  console.log(
    `[compat-curves] orb u=0.25 js=(${placed.js.map((n) => n.toFixed(2)).join(',')}) ` +
      `engine=(${placed.engine.map((n) => n.toFixed(2)).join(',')}) label=${placed.orbLabelDisplay || 'visible'}`,
  );
  for (let i = 0; i < 3; i += 1) {
    expect(placed.js[i]).toBeCloseTo(placed.expected[i], 5);
    expect(placed.engine[i]).toBeCloseTo(placed.js[i], 3);
  }
  expect(placed.orbLabelDisplay).toBe('');
  expect(placed.attached25).toBe(true);
  expect(placed.transform25).toContain('translate(');
  expect(placed.transform75).not.toBe(placed.transform25);
  // At distance 18 the mid LOD is active and only its label is visible.
  expect(placed.level).toBe(1);
  expect(placed.nearLabel).toBe('none');
  expect(placed.midLabel).toBe('');
  expect(placed.farLabel).toBe('none');

  expect(errors, 'curves page must not log errors').toEqual([]);
});

test('compat LOD + CSS2D: distance levels change rendered pixels, labels project/hide and dispose', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/curves-lod-labels.html');

  const near = await renderView(page, 2);
  const mid = await renderView(page, 18);
  const far = await renderView(page, 34);

  console.log(
    `[compat-lod] near level=${near.level} center=${near.center.join(',')} ` +
      `labels=(${near.nearLabel || 'on'},${near.midLabel || 'on'},${near.farLabel || 'on'}) ` +
      `distinct=${near.distinct} coverage=${(near.coverage * 100).toFixed(1)}% ` +
      `mean=${near.mean.toFixed(4)} calls=${near.calls}`,
  );
  console.log(
    `[compat-lod] mid level=${mid.level} center=${mid.center.join(',')} ` +
      `labels=(${mid.nearLabel || 'on'},${mid.midLabel || 'on'},${mid.farLabel || 'on'}) ` +
      `distinct=${mid.distinct} coverage=${(mid.coverage * 100).toFixed(1)}% ` +
      `mean=${mid.mean.toFixed(4)} calls=${mid.calls}`,
  );
  console.log(
    `[compat-lod] far level=${far.level} center=${far.center.join(',')} ` +
      `labels=(${far.nearLabel || 'on'},${far.midLabel || 'on'},${far.farLabel || 'on'}) ` +
      `distinct=${far.distinct} coverage=${(far.coverage * 100).toFixed(1)}% ` +
      `mean=${far.mean.toFixed(4)} calls=${far.calls}`,
  );

  // Level selection follows camera distance and swaps the rendered primitive.
  expect(near.level).toBe(0);
  expect(mid.level).toBe(1);
  expect(far.level).toBe(2);

  // Only the active level's CSS2D label is visible; hidden levels and the
  // behind-camera anchor stay hidden. The orb label stays visible.
  expect([near.nearLabel, near.midLabel, near.farLabel]).toEqual(['', 'none', 'none']);
  expect([mid.nearLabel, mid.midLabel, mid.farLabel]).toEqual(['none', '', 'none']);
  expect([far.nearLabel, far.midLabel, far.farLabel]).toEqual(['none', 'none', '']);
  expect(near.activeLabelAttached && mid.activeLabelAttached && far.activeLabelAttached).toBe(
    true,
  );
  expect(near.behindLabel).toBe('none');
  expect(far.behindLabel).toBe('none');
  expect(near.orbLabel).toBe('');
  expect(far.orbLabel).toBe('');

  // Center pixel carries the active level colour: near amber, mid blue,
  // far green. This is real Rust WebGL2 output.
  expect(near.center[0]).toBeGreaterThan(near.center[2] + 40);
  expect(near.center[0]).toBeGreaterThan(140);
  expect(mid.center[2]).toBeGreaterThan(mid.center[0] + 30);
  expect(mid.center[2]).toBeGreaterThan(140);
  expect(far.center[1]).toBeGreaterThan(far.center[0] + 30);
  expect(far.center[1]).toBeGreaterThan(140);

  for (const view of [near, mid, far]) {
    expect(view.distinct).toBeGreaterThanOrEqual(8);
    expect(view.coverage).toBeGreaterThan(0.1);
    expect(view.mean).toBeGreaterThan(0.02);
    expect(view.mean).toBeLessThan(0.9);
    // The near camera only frames floor + near sphere + ring; the far camera
    // also sees the orb and curve markers.
    expect(view.calls).toBeGreaterThanOrEqual(3);
    expect(view.drawMs).toBeLessThan(50);
    expect(view.objects).toBeGreaterThanOrEqual(20);
    expect(view.lights).toBeGreaterThanOrEqual(1);
  }

  // Hysteresis: enter far at 26 + 2 = 28 from level 1, stay while distance
  // is still >= 26 - 2 = 24, leave below 24; return to near below 12 - 1 = 11.
  const hysteresis = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    c.setPaused(true);
    const step = (distance: number) => {
      c.setCameraAt(distance);
      c.renderFrame();
      return {
        distance,
        level: c.lod.getCurrentLevel(),
        visible: (['near', 'mid', 'far'] as const).filter(
          (name) => c.labels[name].element.style.display !== 'none',
        ),
      };
    };
    c.setCameraAt(18);
    c.renderFrame();
    const entry = c.lod.getCurrentLevel();
    return {
      entry,
      steps: [step(26), step(29), step(24.5), step(22.5), step(10)],
    };
  });
  console.log(
    `[compat-lod] hysteresis entry=${hysteresis.entry} ` +
      hysteresis.steps
        .map((s) => `${s.distance}:${s.level}(${s.visible.join('|') || 'none'})`)
        .join(' '),
  );
  expect(hysteresis.entry).toBe(1);
  expect(hysteresis.steps.map((s) => s.level)).toEqual([1, 2, 2, 1, 0]);
  expect(hysteresis.steps.map((s) => s.visible)).toEqual([
    ['mid'],
    ['far'],
    ['far'],
    ['mid'],
    ['near'],
  ]);

  // CSS2D dispose(): tracked labels leave the overlay, the external container
  // stays in the document, repeated dispose is safe, and later renders do not
  // re-add labels.
  const disposed = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const layer = document.getElementById('labels')!;
    const orbElement = c.labels.orb.element;
    const before = layer.children.length;
    c.disposeOverlay();
    const afterFirst = layer.children.length;
    const orbParent = orbElement.parentNode;
    const orbDisplay = orbElement.style.display;
    const isDisposed = c.css2d.isDisposed;
    c.disposeOverlay();
    c.renderFrame();
    return {
      before,
      afterFirst,
      afterRender: layer.children.length,
      orbParent: orbParent !== null,
      orbDisplay,
      isDisposed,
      layerInDocument: document.body.contains(layer),
      layers: document.querySelectorAll('#labels').length,
    };
  });
  console.log(
    `[compat-lod] css2d dispose before=${disposed.before} after=${disposed.afterFirst} ` +
      `afterRender=${disposed.afterRender} orbParent=${disposed.orbParent} ` +
      `isDisposed=${disposed.isDisposed}`,
  );
  expect(disposed.before).toBeGreaterThanOrEqual(2);
  expect(disposed.afterFirst).toBe(0);
  expect(disposed.afterRender).toBe(0);
  expect(disposed.orbParent).toBe(false);
  expect(disposed.orbDisplay).toBe('none');
  expect(disposed.isDisposed).toBe(true);
  expect(disposed.layerInDocument).toBe(true);
  expect(disposed.layers).toBe(1);

  expect(errors, 'LOD/CSS2D page must not log errors').toEqual([]);
});
