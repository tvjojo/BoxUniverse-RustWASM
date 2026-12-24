import { expect, test, type Page } from '@playwright/test';

/**
 * P1-E acceptance: the three.js-compatible facade drives the Rust WebGL2
 * renderer without the page touching a GL context.
 *
 * Every check renders through `window.__compat.renderer.render(scene, camera)`
 * and reads the default framebuffer in the same synchronous task, so the
 * numbers come from the Rust draw path, not from a browser-side copy.
 */

type CompatWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      setAnimationLoop(loop: unknown): void;
      info: {
        render: { calls: number; frame: number };
        memory: { geometries: number; textures: number };
      };
      shadowMap: { enabled: boolean };
      toneMapping: number;
      toneMappingExposure: number;
      outputColorSpace: string;
    };
    scene: {
      getObjectByName(name: string):
        | { material: { color: { getHex(): number } } }
        | undefined;
    };
    /** P1-E5: compat texture demo hooks. */
    textures?: Record<
      string,
      {
        id: number;
        needsUpdate: boolean;
        repeat: { x: number; y: number };
        offset: { x: number; y: number };
      }
    >;
    meshes?: Record<
      string,
      { material: { map: unknown; opacity: number; alphaTest: number } }
    >;
    camera: {
      position: { x: number; y: number; z: number };
      quaternion: { x: number; y: number; z: number; w: number };
      getWorldDirection(target?: unknown): { x: number; y: number; z: number };
    };
    frameTimes?: number[];
    lights?: Record<string, { intensity: number }>;
    controls?: { target: { x: number; y: number; z: number } };
    /** P1-E4: NDC pick helper exposed by `pick.html`. */
    pick?(x: number, y: number): { name: string; distance: number; faceIndex: number } | null;
    lastPick?: { name: string; distance: number; faceIndex: number } | null;
  };
  __boxengine?: {
    render(ts: number): void;
    scene_stats(): Uint32Array;
    last_draw_ms(): number;
    object_count(): number;
    light_count(): number;
    material(name: string): string | undefined;
    is_light(name: string): boolean;
    shadows_enabled(): boolean;
    tone_mapping(): string;
    output_color_space(): string;
    exposure(): number;
    get_color(name: string): ArrayLike<number> | undefined;
    alpha_cutoff(name: string): number;
    transparent_draws(): number;
    texture_count(): number;
    texture_slot(name: string): number | undefined;
    textures_revision(): number;
    uv_transform(name: string): ArrayLike<number> | undefined;
    material_maps(name: string): ArrayLike<number> | undefined;
    material_double_sided(name: string): boolean | undefined;
    set_material_map(name: string, map: string, texture: string): boolean;
    clear_material_map(name: string, map: string): boolean;
    set_material_map_transform(
      name: string,
      map: string,
      scaleX: number,
      scaleY: number,
      offsetX: number,
      offsetY: number,
      rotation: number,
    ): boolean;
    set_material_normal_scale(name: string, x: number, y: number): boolean;
    set_material_occlusion_strength(name: string, strength: number): boolean;
    set_material_double_sided(name: string, enabled: boolean): boolean;
  };
};

type PixelStats = {
  width: number;
  height: number;
  distinct: number;
  coverage: number;
  mean: number;
  clipped: number;
  calls: number;
  drawMs: number;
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
  await page.waitForFunction(() => Boolean((window as CompatWindow).__compat), null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(350);
}

/** Render one frame through the compat facade, then read it back. */
async function readPixels(page: Page): Promise<PixelStats> {
  return page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    compat.renderer.render(compat.scene, compat.camera);

    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const counts = new Map<number, number>();
    let sum = 0;
    let clipped = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      const key = (r << 16) | (g << 8) | b;
      counts.set(key, (counts.get(key) ?? 0) + 1);
      const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      sum += lum;
      if (lum >= 254) clipped += 1;
    }

    let background = 0;
    for (const n of counts.values()) if (n > background) background = n;

    return {
      width,
      height,
      distinct: counts.size,
      coverage: (width * height - background) / (width * height),
      mean: sum / (width * height * 255),
      clipped: clipped / (width * height),
      calls: compat.renderer.info.render.calls,
      drawMs: engine.last_draw_ms(),
    };
  });
}

test('compat orbit: drag orbits the camera and the Rust engine keeps drawing', async ({ page }) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/orbit.html');

  const before = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    return {
      x: compat.camera.position.x,
      y: compat.camera.position.y,
      z: compat.camera.position.z,
      q: [compat.camera.quaternion.x, compat.camera.quaternion.y, compat.camera.quaternion.z, compat.camera.quaternion.w],
      objects: engine.object_count(),
      lights: engine.light_count(),
    };
  });

  // A left-button drag is the canonical OrbitControls gesture.
  await page.mouse.move(480, 270);
  await page.mouse.down();
  await page.mouse.move(620, 320, { steps: 12 });
  await page.mouse.up();
  await page.waitForTimeout(500);

  const after = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    return {
      x: compat.camera.position.x,
      y: compat.camera.position.y,
      z: compat.camera.position.z,
      q: [compat.camera.quaternion.x, compat.camera.quaternion.y, compat.camera.quaternion.z, compat.camera.quaternion.w],
      direction: (() => {
        const d = compat.camera.getWorldDirection();
        return [d.x, d.y, d.z];
      })(),
    };
  });
  const pixels = await readPixels(page);

  const moved = Math.hypot(after.x - before.x, after.y - before.y, after.z - before.z);
  const turned = Math.hypot(
    after.q[0] - before.q[0],
    after.q[1] - before.q[1],
    after.q[2] - before.q[2],
  );

  console.log(
    `[compat-orbit] objects=${before.objects} moved=${moved.toFixed(3)} ` +
      `turned=${turned.toFixed(3)} direction=${after.direction.map((v) => v.toFixed(2)).join(',')} ` +
      `distinct=${pixels.distinct} coverage=${(pixels.coverage * 100).toFixed(1)}% ` +
      `draw=${pixels.drawMs.toFixed(3)}ms`,
  );

  // root proxy + rig + 6 cubes + floor + sun = 10 engine objects, 1 light.
  expect(before.objects).toBe(10);
  expect(before.lights).toBe(1);
  // The drag must reach the camera, and the camera must look at the target.
  expect(moved).toBeGreaterThan(0.2);
  expect(turned).toBeGreaterThan(0.005);
  expect(after.y).toBeGreaterThan(0);
  expect(after.direction[1]).toBeLessThan(0);

  expect(pixels.distinct).toBeGreaterThanOrEqual(30);
  expect(pixels.coverage).toBeGreaterThan(0.03);
  expect(pixels.mean).toBeGreaterThan(0.02);
  expect(pixels.calls).toBeGreaterThanOrEqual(7);
  expect(pixels.drawMs).toBeLessThan(50);
  expect(errors, 'orbit page must not log errors').toEqual([]);
});

test('compat lights: five light types drive the engine and can be turned off live', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/lights.html');

  const lit = await readPixels(page);
  const info = await page.evaluate(() => {
    const engine = (window as CompatWindow).__boxengine!;
    return {
      objects: engine.object_count(),
      lights: engine.light_count(),
      isSun: engine.is_light('sun'),
      isProp: engine.is_light('prop_box'),
      calls: (window as CompatWindow).__compat!.renderer.info.render.calls,
    };
  });

  // Turn every light off through the compat objects (not the raw engine API),
  // proving the bridge notices plain field mutations.
  const dark = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    for (const light of Object.values(compat.lights!)) light.intensity = 0;
    compat.renderer.render(compat.scene, compat.camera);
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
    }
    return sum / (width * height * 255);
  });

  console.log(
    `[compat-lights] objects=${info.objects} lights=${info.lights} drawn=${lit.calls} ` +
      `lit=${lit.mean.toFixed(4)} dark=${dark.toFixed(4)}`,
  );

  // root + ground + 6 props + 5 lights + scene = 13; lights never draw.
  expect(info.objects).toBe(13);
  expect(info.lights).toBe(5);
  expect(info.isSun).toBe(true);
  expect(info.isProp).toBe(false);
  expect(info.calls).toBe(7);

  expect(lit.mean).toBeGreaterThan(0.03);
  expect(dark).toBeLessThan(lit.mean - 0.02);
  expect(dark).toBeGreaterThanOrEqual(0);
  expect(lit.distinct).toBeGreaterThanOrEqual(100);
  expect(lit.coverage).toBeGreaterThan(0.2);
  expect(errors, 'lights page must not log errors').toEqual([]);
});

test('compat shadows: renderer.shadowMap.enabled toggles the Rust shadow pass', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/shadows.html');

  const lit = await readPixels(page);
  const info = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    return {
      shadows: engine.shadows_enabled(),
      flag: compat.renderer.shadowMap.enabled,
      objects: engine.object_count(),
      calls: compat.renderer.info.render.calls,
    };
  });

  // Freeze the animation so the only difference between the two frames below
  // is the shadow pass itself.
  const comparison = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    const scene = compat.scene as {
      getObjectByName(name: string): { position: { y: number } } | undefined;
    };
    compat.renderer.setAnimationLoop(null);
    const ball = scene.getObjectByName('ball');
    if (ball) ball.position.y = 1.2;

    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;

    const grab = (): Uint8Array => {
      compat.renderer.render(compat.scene, compat.camera);
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      return pixels;
    };

    compat.renderer.shadowMap.enabled = true;
    const on = grab();
    const onEnabled = engine.shadows_enabled();
    compat.renderer.shadowMap.enabled = false;
    const off = grab();
    const offEnabled = engine.shadows_enabled();

    let darker = 0;
    let brighter = 0;
    let delta = 0;
    for (let i = 0; i < on.length; i += 4) {
      const lon = 0.2126 * on[i] + 0.7152 * on[i + 1] + 0.0722 * on[i + 2];
      const loff = 0.2126 * off[i] + 0.7152 * off[i + 1] + 0.0722 * off[i + 2];
      if (lon < loff - 8) darker += 1;
      if (lon > loff + 8) brighter += 1;
      delta += lon - loff;
    }

    // Re-enable for the displayed frame and prove the flag comes back.
    compat.renderer.shadowMap.enabled = true;
    compat.renderer.render(compat.scene, compat.camera);
    return {
      darker,
      brighter,
      meanDelta: delta / (width * height) / 255,
      onEnabled,
      offEnabled,
      onAgain: engine.shadows_enabled(),
      restored: compat.renderer.shadowMap.enabled,
    };
  });

  console.log(
    `[compat-shadows] objects=${info.objects} drawn=${info.calls} flag=${info.flag} ` +
      `darker=${comparison.darker}px brighter=${comparison.brighter}px ` +
      `meanDelta=${comparison.meanDelta.toFixed(4)} ` +
      `lit=${lit.mean.toFixed(4)}`,
  );

  // root + ground + 4 casters + sun = 7; the sun is not a draw call.
  expect(info.objects).toBe(7);
  expect(info.calls).toBe(5);
  expect(info.flag).toBe(true);
  expect(info.shadows).toBe(true);

  // A real shadow pass makes a large region of the ground darker, never
  // brighter (which would indicate inverted depth comparison).
  expect(comparison.darker, 'shadowed pixels').toBeGreaterThan(1500);
  expect(comparison.brighter, 'no brightened pixels').toBeLessThan(comparison.darker / 10);
  expect(comparison.meanDelta).toBeLessThan(-0.0005);

  // Toggling reaches the Rust renderer in both directions.
  expect(comparison.onEnabled).toBe(true);
  expect(comparison.offEnabled).toBe(false);
  expect(comparison.onAgain).toBe(true);
  expect(comparison.restored).toBe(true);

  expect(lit.distinct).toBeGreaterThanOrEqual(100);
  expect(errors, 'shadows page must not log errors').toEqual([]);
});

test('compat materials: four shade models and live PBR/Phong parameters', async ({ page }) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/materials.html');

  const info = await page.evaluate(() => {
    const engine = (window as CompatWindow).__boxengine!;
    const compat = (window as CompatWindow).__compat!;
    return {
      shades: ['basic', 'lambert', 'phong', 'standard'].map((shade) => [
        shade,
        engine.material(`m_${shade}_0`),
      ]),
      objects: engine.object_count(),
      calls: compat.renderer.info.render.calls,
    };
  });

  const pixels = await readPixels(page);

  // Mutating material fields must reach the engine on the next render.
  const mutated = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const scene = compat.scene as {
      getObjectByName(name: string):
        | { material: { roughness: number; metalness: number; color: { set(value: number): void } } }
        | undefined;
    };
    const standard = scene.getObjectByName('m_standard_0')!;
    standard.material.roughness = 0.65;
    standard.material.metalness = 0.05;
    standard.material.color.set(0x00ff66);
    const phong = scene.getObjectByName('m_phong_1') as unknown as {
      material: { shininess: number };
    };
    phong.material.shininess = 220;
    compat.renderer.render(compat.scene, compat.camera);
    return {
      rough: standard.material.roughness,
      metal: standard.material.metalness,
      shininess: phong.material.shininess,
    };
  });
  const after = await readPixels(page);

  console.log(
    `[compat-materials] objects=${info.objects} drawn=${info.calls} ` +
      `shades=${JSON.stringify(info.shades)} distinct=${pixels.distinct} ` +
      `mean=${pixels.mean.toFixed(4)}->${after.mean.toFixed(4)}`,
  );

  // root + ground + 12 spheres + 2 lights = 16; 13 meshes are drawn.
  expect(info.objects).toBe(16);
  expect(info.calls).toBe(13);
  for (const [shade, applied] of info.shades) {
    expect(applied, `engine shade for ${shade}`).toBe(shade);
  }

  expect(mutated.rough).toBeCloseTo(0.65, 6);
  expect(mutated.metal).toBeCloseTo(0.05, 6);
  expect(mutated.shininess).toBe(220);

  expect(pixels.distinct).toBeGreaterThanOrEqual(200);
  expect(pixels.coverage).toBeGreaterThan(0.2);
  expect(pixels.mean).toBeGreaterThan(0.02);
  // The colour swap on a metallic sphere must visibly change the frame.
  expect(Math.abs(after.mean - pixels.mean)).toBeGreaterThan(0.0001);
  expect(errors, 'materials page must not log errors').toEqual([]);
});

test('compat textures: shared map uploads, alpha cutoff and opacity reach Rust', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/texture.html');
  // Freeze the scrolling gradient so the UV sample below is deterministic.
  await page.evaluate(() => (window as CompatWindow).__compat!.renderer.setAnimationLoop(null));

  const before = await readPixels(page);
  const info = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    const names = Object.fromEntries(
      Object.entries(compat.textures!).map(([key, texture]) => [key, `compat_tex_${texture.id}`]),
    );
    const slots = Object.fromEntries(
      Object.entries(names).map(([key, name]) => [key, engine.texture_slot(name) ?? null]),
    );
    return {
      objects: engine.object_count(),
      lights: engine.light_count(),
      calls: compat.renderer.info.render.calls,
      textures: engine.texture_count(),
      reported: compat.renderer.info.memory.textures,
      revision: engine.textures_revision(),
      transparent: engine.transparent_draws(),
      slots,
      cutoff: engine.alpha_cutoff('cutout'),
      opacity: engine.get_color('glass')?.[3] ?? 0,
      sphereUv: Array.from(engine.uv_transform('checker_sphere') ?? []),
      boxUv: Array.from(engine.uv_transform('gradient_box') ?? []),
      cutoutUv: Array.from(engine.uv_transform('cutout') ?? []),
      gradientOffset: compat.textures!.gradient.offset.x,
    };
  });

  // Three DataTextures share one upload each; checker is bound to two meshes.
  expect(info.objects).toBe(7);
  expect(info.lights).toBe(1);
  expect(info.calls).toBe(5);
  expect(info.textures).toBe(3);
  expect(info.reported).toBe(3);
  expect(info.revision).toBe(3);
  for (const key of ['checker', 'gradient', 'holes']) {
    expect(info.slots[key], `slot for ${key}`).not.toBeNull();
  }
  // Distinct slots, because each texture is a separate engine upload.
  expect(new Set(Object.values(info.slots)).size).toBe(3);
  expect(info.cutoff).toBeCloseTo(0.5, 5);
  expect(info.opacity).toBeCloseTo(0.35, 5);
  // Only the glass sphere blends; the cutout uses the opaque cutout path even
  // though its texture has transparent texels.
  expect(info.transparent).toBe(1);
  // `texture.repeat` reaches the Rust material; the demo tiles the checker 2×2.
  expect(info.sphereUv).toEqual([2, 2, 0, 0]);
  // The gradient keeps repeat 1 and forwards the live `offset.x` unchanged.
  expect(info.boxUv[0]).toBe(1);
  expect(info.boxUv[1]).toBe(1);
  expect(info.boxUv[2]).toBeCloseTo(info.gradientOffset, 6);
  expect(info.boxUv[3]).toBe(0);
  expect(info.cutoutUv).toEqual([1, 1, 0, 0]);

  // needsUpdate re-uploads once, removing every map frees all uploads, and the
  // material mutations land on the Rust side in the same frame.
  const mutated = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    compat.textures!.checker.needsUpdate = true;
    compat.renderer.render(compat.scene, compat.camera);
    const afterUpload = engine.textures_revision();
    const countAfterUpload = engine.texture_count();

    // Live UV mutation: repeat/offset must reach the Rust material without a
    // texture re-upload (the revision stays untouched).
    compat.textures!.checker.repeat.set(3, 1);
    compat.textures!.checker.offset.set(0.25, 0.5);
    compat.renderer.render(compat.scene, compat.camera);
    const uvAfterRepeat = Array.from(engine.uv_transform('checker_sphere') ?? []);
    const revisionAfterRepeat = engine.textures_revision();

    for (const name of ['sphere', 'box', 'cutout']) {
      compat.meshes![name].material.map = null;
    }
    compat.renderer.render(compat.scene, compat.camera);
    const afterRemoval = engine.texture_count();

    compat.meshes!.glass.material.opacity = 0.2;
    compat.meshes!.cutout.material.alphaTest = 0.8;
    compat.renderer.render(compat.scene, compat.camera);
    return {
      afterUpload,
      countAfterUpload,
      uvAfterRepeat,
      revisionAfterRepeat,
      afterRemoval,
      revisionEnd: engine.textures_revision(),
      cutoff: engine.alpha_cutoff('cutout'),
      opacity: engine.get_color('glass')?.[3] ?? 0,
      reported: compat.renderer.info.memory.textures,
    };
  });
  const after = await readPixels(page);

  console.log(
    `[compat-textures] objects=${info.objects} drawn=${info.calls} ` +
      `textures=${info.textures} slots=${JSON.stringify(info.slots)} ` +
      `transparent=${info.transparent} revision=${info.revision}->${mutated.afterUpload}->${mutated.revisionEnd} ` +
      `uv=${JSON.stringify(mutated.uvAfterRepeat)} afterRemoval=${mutated.afterRemoval} cutoff=${mutated.cutoff.toFixed(2)} ` +
      `opacity=${mutated.opacity.toFixed(2)} distinct=${before.distinct}->${after.distinct} ` +
      `mean=${before.mean.toFixed(4)}->${after.mean.toFixed(4)}`,
  );

  // One re-upload bumped the revision; three removals followed.
  expect(mutated.afterUpload).toBe(info.revision + 1);
  expect(mutated.countAfterUpload).toBe(3);
  expect(mutated.uvAfterRepeat).toEqual([3, 1, 0.25, 0.5]);
  expect(mutated.revisionAfterRepeat).toBe(info.revision + 1);
  expect(mutated.afterRemoval).toBe(0);
  expect(mutated.revisionEnd).toBe(info.revision + 4);
  expect(mutated.reported).toBe(0);
  expect(mutated.cutoff).toBeCloseTo(0.8, 5);
  expect(mutated.opacity).toBeCloseTo(0.2, 5);

  // Losing the checker/gradient maps must flatten a large part of the frame.
  expect(after.distinct).toBeLessThan(before.distinct - 2000);
  expect(Math.abs(after.mean - before.mean)).toBeGreaterThan(0.005);
  expect(before.coverage).toBeGreaterThan(0.3);
  expect(before.distinct).toBeGreaterThanOrEqual(2000);
  expect(errors, 'texture page must not log errors').toEqual([]);
});

test('compat PBR maps: five map slots, alpha cutout, emissive and DoubleSide', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/pbr-maps.html');
  await page.evaluate(() => (window as CompatWindow).__compat!.renderer.setAnimationLoop(null));

  const info = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    const textures = compat.textures ?? {};
    const slots = Object.fromEntries(
      Object.entries(textures).map(([key, texture]) => [
        key,
        engine.texture_slot(`compat_tex_${texture.id}`) ?? -1,
      ]),
    );
    return {
      textures: Object.keys(textures).length,
      slots,
      uploaded: engine.texture_count(),
      reported: compat.renderer.info.memory.textures,
      ballMaps: Array.from(engine.material_maps('pbr_ball') ?? []),
      alphaMaps: Array.from(engine.material_maps('alpha_card') ?? []),
      ballDouble: engine.material_double_sided('pbr_ball'),
      sideDouble: engine.material_double_sided('side_plane'),
      alphaDouble: engine.material_double_sided('alpha_card'),
      cutoff: engine.alpha_cutoff('alpha_card'),
      calls: compat.renderer.info.render.calls,
    };
  });

  const before = await readPixels(page);

  const mutations = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    const meshes = compat.meshes as unknown as Record<string, { material: Record<string, any> }>;
    const textures = compat.textures as unknown as Record<string, any>;
    const ball = meshes.ball.material;
    const side = meshes.sidePlane.material;
    const alphaCard = meshes.alphaCard.material;

    const snap = () => {
      compat.renderer.render(compat.scene, compat.camera);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261 >>> 0;
      let pink = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const r = pixels[i];
        const g = pixels[i + 1];
        const b = pixels[i + 2];
        hash ^= r;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= g;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= b;
        hash = Math.imul(hash, 16777619) >>> 0;
        if (r > 170 && g < 150 && b > 90 && r - g > 80) pink += 1;
      }
      return { hash, pink };
    };

    const base = snap();

    // Removing every secondary map changes the shaded result.
    const fields = ['normalMap', 'roughnessMap', 'metalnessMap', 'aoMap', 'emissiveMap'];
    for (const field of fields) ball[field] = null;
    const noMaps = snap();
    for (const field of fields) {
      const key = field.replace('Map', '').replace('ao', 'a');
      ball[field] = textures[field === 'aoMap' ? 'ao' : key];
    }
    const restoredMaps = snap();

    // Facing-away plane: FrontSide culls it, DoubleSide restores it.
    side.side = 0;
    const frontSide = snap();
    const sideFlagFront = engine.material_double_sided('side_plane');
    side.side = 2;
    const restoredSide = snap();
    const sideFlagBack = engine.material_double_sided('side_plane');

    // Alpha cutout: alphaTest=0 fills the card's holes; restoring cuts them.
    alphaCard.alphaTest = 0;
    const noCutout = snap();
    alphaCard.alphaTest = 0.5;
    const restoredAlpha = snap();

    return {
      base,
      noMaps,
      restoredMaps,
      frontSide,
      sideFlagFront,
      restoredSide,
      sideFlagBack,
      noCutout,
      restoredAlpha,
    };
  });

  console.log(
    `[compat-pbr-maps] textures=${info.uploaded} slots=${JSON.stringify(info.slots)} ` +
      `calls=${info.calls} ball=[${info.ballMaps.join(',')}] alpha=[${info.alphaMaps.join(',')}] ` +
      `double=${info.ballDouble}/${info.sideDouble}/${info.alphaDouble} cutoff=${info.cutoff} ` +
      `pink=${mutations.base.pink}->${mutations.frontSide.pink} ` +
      `hash=${mutations.base.hash} maps=${mutations.noMaps.hash} ` +
      `front=${mutations.frontSide.hash} cutout=${mutations.noCutout.hash} ` +
      `distinct=${before.distinct} coverage=${before.coverage.toFixed(2)}`,
  );

  // All seven textures upload once; slots follow material-map order
  // [base, MR, normal, occlusion, emissive, roughness, metalness, alpha].
  expect(info.textures).toBe(7);
  expect(info.uploaded).toBe(7);
  expect(info.reported).toBe(7);
  expect(new Set(Object.values(info.slots)).size).toBe(7);
  expect(info.ballMaps).toEqual([
    info.slots.base,
    -1,
    info.slots.normal,
    info.slots.ao,
    info.slots.emissive,
    info.slots.roughness,
    info.slots.metalness,
    -1,
  ]);
  expect(info.alphaMaps).toEqual([
    -1, -1, -1, -1, -1, -1, -1, info.slots.alpha,
  ]);
  expect(info.ballDouble).toBe(true);
  expect(info.sideDouble).toBe(true);
  expect(info.alphaDouble).toBe(true);
  expect(info.cutoff).toBeCloseTo(0.5, 5);

  // Every map/mode reaches the rendered pixels, and resetting is exact.
  expect(mutations.noMaps.hash).not.toBe(mutations.base.hash);
  expect(mutations.restoredMaps.hash).toBe(mutations.base.hash);
  expect(mutations.sideFlagFront).toBe(false);
  expect(mutations.sideFlagBack).toBe(true);
  expect(mutations.frontSide.pink).toBeLessThan(mutations.base.pink - 200);
  expect(mutations.frontSide.hash).not.toBe(mutations.base.hash);
  expect(mutations.restoredSide.hash).toBe(mutations.base.hash);
  expect(mutations.restoredSide.pink).toBe(mutations.base.pink);
  expect(mutations.noCutout.hash).not.toBe(mutations.base.hash);
  expect(mutations.restoredAlpha.hash).toBe(mutations.base.hash);

  expect(before.coverage).toBeGreaterThan(0.1);
  expect(before.distinct).toBeGreaterThanOrEqual(200);
  expect(errors, 'pbr-maps page must not log errors').toEqual([]);
});

test('compat post: ACES tone mapping compresses HDR highlights and rarely clips', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/post.html');

  const aces = await readPixels(page);
  const state = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    return {
      tone: engine.tone_mapping(),
      space: engine.output_color_space(),
      exposure: engine.exposure(),
      jsTone: compat.renderer.toneMapping,
      calls: compat.renderer.info.render.calls,
    };
  });

  const none = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    compat.renderer.toneMapping = 0; // THREE.NoToneMapping
    compat.renderer.render(compat.scene, compat.camera);
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    let clipped = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      sum += lum;
      if (lum >= 254) clipped += 1;
    }
    return {
      mean: sum / (width * height * 255),
      clipped: clipped / (width * height),
      tone: engine.tone_mapping(),
    };
  });

  const dim = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    compat.renderer.toneMapping = 4; // ACESFilmicToneMapping
    compat.renderer.toneMappingExposure = 0.35;
    compat.renderer.render(compat.scene, compat.camera);
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
    }
    return sum / (width * height * 255);
  });

  console.log(
    `[compat-post] tone=${state.tone} space=${state.space} exposure=${state.exposure} ` +
      `aces=${aces.mean.toFixed(4)} clip=${(aces.clipped * 100).toFixed(2)}% ` +
      `none=${none.mean.toFixed(4)} clip=${(none.clipped * 100).toFixed(2)}% ` +
      `exposure0.35=${dim.toFixed(4)}`,
  );

  expect(state.tone).toBe('aces');
  expect(state.space).toBe('srgb');
  expect(state.exposure).toBe(1);
  expect(state.jsTone).toBe(4);
  expect(state.calls).toBe(4); // ground + 3 spheres

  // The HDR spheres really are over-bright before tone mapping.
  expect(none.tone).toBe('none');
  expect(none.clipped).toBeGreaterThan(aces.clipped);
  expect(none.clipped).toBeGreaterThan(0.02);
  expect(aces.clipped).toBeLessThan(0.02);

  // Lower exposure must darken the frame.
  expect(dim).toBeLessThan(aces.mean - 0.01);

  expect(aces.distinct).toBeGreaterThanOrEqual(10);
  expect(aces.coverage).toBeGreaterThan(0.2);
  expect(errors, 'post page must not log errors').toEqual([]);
});

test('G1 m1-pbr-room: PBR room renders at 60 fps with shadows and ACES', async ({ page }) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/pbr-room.html');
  // Let the frame-time ring buffer fill up.
  await page.waitForTimeout(1500);

  const info = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    const engine = (window as CompatWindow).__boxengine!;
    const frames = [...(compat.frameTimes ?? [])].sort((a, b) => a - b);
    const median = frames.length ? frames[Math.floor(frames.length / 2)] : 0;
    const p95 = frames.length ? frames[Math.floor(frames.length * 0.95)] : 0;
    return {
      objects: engine.object_count(),
      lights: engine.light_count(),
      calls: compat.renderer.info.render.calls,
      frames: frames.length,
      median,
      p95,
      shadows: engine.shadows_enabled(),
      tone: engine.tone_mapping(),
      space: engine.output_color_space(),
      exposure: engine.exposure(),
    };
  });
  const pixels = await readPixels(page);

  console.log(
    `[m1-pbr-room] objects=${info.objects} lights=${info.lights} drawn=${info.calls} ` +
      `frames=${info.frames} median=${info.median.toFixed(2)}ms p95=${info.p95.toFixed(2)}ms ` +
      `(${(1000 / info.median).toFixed(1)} fps) draw=${pixels.drawMs.toFixed(3)}ms ` +
      `distinct=${pixels.distinct} coverage=${(pixels.coverage * 100).toFixed(1)}% ` +
      `shadows=${info.shadows} tone=${info.tone} space=${info.space} exposure=${info.exposure}`,
  );

  // root + room walls/floor + 5 pedestals + 5 exhibits + art + 2 monoliths
  // + 4 lights = 23 engine objects; 17 of them are drawable.
  expect(info.objects).toBe(23);
  expect(info.lights).toBe(4);
  expect(info.calls).toBe(17);
  expect(info.shadows).toBe(true);
  expect(info.tone).toBe('aces');
  expect(info.space).toBe('srgb');
  expect(info.exposure).toBeCloseTo(1.15, 5);

  // G1 target: 60 fps. A 16.7ms vsync gives a ~16.7ms median; allow some
  // scheduling noise while still failing a 30fps (33ms) regression.
  expect(info.frames).toBeGreaterThan(30);
  expect(info.median).toBeLessThan(20);
  expect(info.p95).toBeLessThan(35);
  expect(pixels.drawMs).toBeLessThan(8);

  // The room fills the frame and is richly shaded (PBR + soft shadows).
  expect(pixels.distinct).toBeGreaterThanOrEqual(500);
  expect(pixels.coverage).toBeGreaterThan(0.3);
  expect(pixels.mean).toBeGreaterThan(0.03);
  expect(pixels.mean).toBeLessThan(0.95);
  expect(errors, 'pbr-room must not log errors').toEqual([]);
});

test('compat raycaster: NDC and pointer picks hit the right mesh (P1-E4)', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/pick.html');

  // Three cubes at x = -3 / 0 / 3, camera at (0, 1.2, 7) looking down -Z, so
  // NDC (0, 0) must land on the centre cube about 6.5 units away.
  const picks = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    return {
      sky: compat.pick!(0, 0.95),
      left: compat.pick!(-0.5, 0),
      right: compat.pick!(0.5, 0),
      // Picked last so the centre cube stays highlighted for the assertions.
      center: compat.pick!(0, 0),
    };
  });

  expect(picks.center?.name).toBe('cube_mid');
  expect(picks.center!.distance).toBeGreaterThan(6);
  expect(picks.center!.distance).toBeLessThan(7);
  expect(picks.center!.faceIndex).toBeGreaterThanOrEqual(0);
  expect(picks.left?.name).toBe('cube_left');
  expect(picks.right?.name).toBe('cube_right');
  expect(picks.sky, 'empty sky must not pick').toBeNull();

  // The picked mesh is highlighted (colour swap) and the previous one restored.
  const highlighted = await page.evaluate(() => {
    const compat = (window as CompatWindow).__compat!;
    return {
      mid: compat.scene.getObjectByName('cube_mid')!.material.color.getHex(),
      left: compat.scene.getObjectByName('cube_left')!.material.color.getHex(),
    };
  });
  expect(highlighted.mid).toBe(0xffd93d);
  expect(highlighted.left).not.toBe(0xffd93d);

  // A real pointer click on the canvas centre must take the same path.
  await page.mouse.click(480, 270);
  await page.waitForTimeout(100);
  const clicked = await page.evaluate(
    () => (window as CompatWindow).__compat!.lastPick ?? null,
  );
  expect(clicked?.name).toBe('cube_mid');

  // The colour mutation must reach the Rust engine on the next frame.
  const engineStats = await page.evaluate(() => {
    const engine = (window as CompatWindow).__boxengine!;
    engine.render(performance.now());
    return Array.from(engine.scene_stats());
  });
  expect(engineStats[0], 'floor + three cubes are drawn').toBeGreaterThanOrEqual(4);

  console.log(
    `[compat-pick] center=${picks.center?.name}@${picks.center!.distance.toFixed(2)} ` +
      `left=${picks.left?.name} right=${picks.right?.name} sky=${picks.sky} ` +
      `clicked=${clicked?.name} face=${picks.center!.faceIndex}`,
  );
  expect(errors, 'pick page must not log errors').toEqual([]);
});
