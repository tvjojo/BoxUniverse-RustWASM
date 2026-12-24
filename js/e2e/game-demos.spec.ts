import { expect, test, type Page } from '@playwright/test';

/**
 * Game-runtime + 3D showcase acceptance.
 *
 * `collect-quest.html` drives the real `@boxuniverse/boxengine/game` runtime
 * (fixed-step loop, keyboard actions, kinematic character, follow camera and
 * persisted session) through the compat facade over the Rust/WASM renderer.
 * `showcase-3d.html` exercises PBR, shadows, ACES, OrbitControls and GPU
 * instancing. Both read back real framebuffer pixels from the Rust draw path.
 */

type GameWindow = Window & {
  __boxengine?: {
    render(ts: number): void;
    scene_stats(): ArrayLike<number>;
    object_count(): number;
    light_count(): number;
    shadows_enabled(): boolean;
    tone_mapping(): string;
    output_color_space(): string;
    exposure(): number;
    instance_group_count(): number;
    instance_count(name: string): number;
    instance_capacity(name: string): number;
    last_draw_ms(): number;
  };
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      setAnimationLoop(loop: unknown): void;
      info: { render: { calls: number; frame: number } };
    };
    scene: {
      getObjectByName(name: string): { position: { x: number; y: number; z: number } } | undefined;
    };
    camera: { position: { x: number; y: number; z: number } };
    ring?: { count: number; rotation: { y: number }; visible: boolean };
    controls?: { target: { x: number; y: number; z: number } };
    frameTimes?: number[];
  };
  __game?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number; frame: number } };
    };
    loop: { running: boolean; paused: boolean; tick: number; frame: number; elapsed: number };
    session: { score: number; best: number; status: string; over: boolean; paused: boolean };
    character: { position: { x: number; y: number; z: number } };
    follow: { target: { x: number; y: number; z: number } };
    store: { read<T>(key: string, fallback: T): T };
    orbs: Array<{ collected: boolean; x: number; z: number; mesh: { visible: boolean } }>;
    player: { position: { x: number; y: number; z: number } };
    resetRun(): void;
  };
};

type PixelStats = {
  width: number;
  height: number;
  distinct: number;
  coverage: number;
  mean: number;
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

/** Render one frame through the compat renderer, then read it back. */
async function readPixels(page: Page): Promise<PixelStats> {
  return page.evaluate(() => {
    const compat = (window as GameWindow).__compat!;
    const engine = (window as GameWindow).__boxengine!;
    compat.renderer.render(compat.scene, compat.camera);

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
    return {
      width,
      height,
      distinct: counts.size,
      coverage: (width * height - background) / (width * height),
      mean: sum / (width * height * 255),
      calls: compat.renderer.info.render.calls,
      drawMs: engine.last_draw_ms(),
    };
  });
}

test('collect-quest: keyboard moves, scores, pauses, restarts and persists best', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await page.goto('/examples/games/collect-quest.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean((window as GameWindow).__game), null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const start = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    const engine = (window as GameWindow).__boxengine!;
    return {
      score: game.session.score,
      best: game.session.best,
      status: game.session.status,
      x: game.character.position.x,
      z: game.character.position.z,
      remaining: game.orbs.filter((orb) => !orb.collected).length,
      loopRunning: game.loop.running,
      objects: engine.object_count(),
      lights: engine.light_count(),
      shadows: engine.shadows_enabled(),
      calls: game.renderer.info.render.calls,
    };
  });
  const pixels = await readPixels(page);
  console.log(
    `[collect-quest] start objects=${start.objects} lights=${start.lights} drawn=${start.calls} ` +
      `distinct=${pixels.distinct} coverage=${(pixels.coverage * 100).toFixed(1)}% ` +
      `mean=${pixels.mean.toFixed(4)} draw=${pixels.drawMs.toFixed(3)}ms`,
  );

  // scene root + floor + 4 walls + 3 pillars + player + 8 orbs = 18 drawables + 2 lights.
  expect(start.objects).toBe(20);
  expect(start.lights).toBe(2);
  expect(start.shadows).toBe(true);
  expect(start.calls).toBe(17);
  expect(start.score).toBe(0);
  expect(start.best).toBe(0);
  expect(start.status).toBe('running');
  expect(start.remaining).toBe(8);
  expect(start.loopRunning).toBe(true);
  expect(start.x).toBe(0);
  expect(start.z).toBe(4);
  expect(pixels.width).toBeGreaterThanOrEqual(640);
  expect(pixels.distinct).toBeGreaterThanOrEqual(200);
  expect(pixels.coverage).toBeGreaterThan(0.25);
  expect(pixels.mean).toBeGreaterThan(0.02);
  expect(pixels.drawMs).toBeLessThan(50);

  // Real keyboard input drives the kinematic character into the orb at (3.2, 4).
  await page.keyboard.down('KeyD');
  await page.waitForFunction(() => (window as GameWindow).__game!.session.score >= 10, null, {
    timeout: 5_000,
  });
  await page.keyboard.up('KeyD');
  await page.waitForTimeout(300);

  const moved = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    return {
      x: game.character.position.x,
      z: game.character.position.z,
      playerX: game.player.position.x,
      playerZ: game.player.position.z,
      cameraX: game.follow.target.x,
      score: game.session.score,
      best: game.session.best,
      remaining: game.orbs.filter((orb) => !orb.collected).length,
      firstCollected: game.orbs[0].collected,
      firstVisible: game.orbs[0].mesh.visible,
      stored: game.store.read('best', 0),
      raw: localStorage.getItem('boxengine-collect-quest:best'),
      hud: document.getElementById('hud')?.textContent ?? '',
    };
  });
  console.log(
    `[collect-quest] moved x=${moved.x.toFixed(2)} z=${moved.z.toFixed(2)} ` +
      `score=${moved.score} best=${moved.best} camera=${moved.cameraX.toFixed(2)}`,
  );

  expect(moved.score).toBe(10);
  expect(moved.best).toBe(10);
  expect(moved.remaining).toBe(7);
  expect(moved.x).toBeGreaterThan(1.5);
  expect(moved.z).toBeCloseTo(4, 1);
  expect(moved.playerX).toBeCloseTo(moved.x, 4);
  expect(moved.playerZ).toBeCloseTo(moved.z, 4);
  expect(moved.cameraX).toBeGreaterThan(0.2);
  expect(moved.stored).toBe(10);
  expect(moved.raw).toBe('10');
  expect(moved.hud).toContain('Score 10');
  expect(moved.hud).toContain('Best 10');
  expect(moved.hud).toContain('RUNNING');
  // The collected orb was hidden in the real scene (drawn calls drop by one).
  const callsAfterCollect = await page.evaluate(() => {
    const compat = (window as GameWindow).__compat!;
    compat.renderer.render(compat.scene, compat.camera);
    return compat.renderer.info.render.calls;
  });
  expect(callsAfterCollect).toBe(16);

  // Pause freezes the simulation but keeps rendering the HUD.
  await page.keyboard.press('KeyP');
  await page.waitForFunction(
    () => (window as GameWindow).__game!.session.status === 'paused',
    null,
    { timeout: 5_000 },
  );
  await page.waitForTimeout(120);
  const paused = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    return {
      x: game.character.position.x,
      z: game.character.position.z,
      score: game.session.score,
      loopPaused: game.loop.paused,
      bannerHidden: document.getElementById('banner')?.hidden,
      banner: document.getElementById('banner')?.textContent ?? '',
      hud: document.getElementById('hud')?.textContent ?? '',
    };
  });
  expect(paused.loopPaused).toBe(true);
  expect(paused.bannerHidden).toBe(false);
  expect(paused.banner).toBe('Paused');
  expect(paused.hud).toContain('PAUSED');

  await page.keyboard.down('KeyA');
  await page.waitForTimeout(450);
  await page.keyboard.up('KeyA');
  const whilePaused = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    return { x: game.character.position.x, z: game.character.position.z, score: game.session.score };
  });
  expect(whilePaused.x).toBeCloseTo(paused.x, 5);
  expect(whilePaused.z).toBeCloseTo(paused.z, 5);
  expect(whilePaused.score).toBe(paused.score);

  // Resume and confirm input moves the character again.
  await page.keyboard.press('KeyP');
  await page.waitForFunction(
    () => (window as GameWindow).__game!.session.status === 'running',
    null,
    { timeout: 5_000 },
  );
  await page.keyboard.down('KeyA');
  await page.waitForTimeout(400);
  await page.keyboard.up('KeyA');
  await page.waitForTimeout(120);
  const resumed = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    return {
      x: game.character.position.x,
      loopPaused: game.loop.paused,
      status: game.session.status,
      bannerHidden: document.getElementById('banner')?.hidden,
    };
  });
  expect(resumed.loopPaused).toBe(false);
  expect(resumed.status).toBe('running');
  expect(resumed.bannerHidden).toBe(true);
  expect(resumed.x).toBeLessThan(paused.x - 0.5);

  // R restarts the run: score resets, orbs return, best survives.
  await page.keyboard.press('KeyR');
  await page.waitForFunction(
    () =>
      (window as GameWindow).__game!.session.score === 0 &&
      (window as GameWindow).__game!.session.status === 'running',
    null,
    { timeout: 5_000 },
  );
  await page.waitForTimeout(150);
  const restarted = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    return {
      x: game.character.position.x,
      z: game.character.position.z,
      playerX: game.player.position.x,
      playerZ: game.player.position.z,
      remaining: game.orbs.filter((orb) => !orb.collected).length,
      allVisible: game.orbs.every((orb) => !orb.collected),
      best: game.session.best,
      loopPaused: game.loop.paused,
      status: game.session.status,
      hint: document.getElementById('hint')?.textContent ?? '',
    };
  });
  expect(restarted.x).toBeCloseTo(0, 3);
  expect(restarted.z).toBeCloseTo(4, 3);
  expect(restarted.playerX).toBeCloseTo(0, 3);
  expect(restarted.playerZ).toBeCloseTo(4, 3);
  expect(restarted.remaining).toBe(8);
  expect(restarted.allVisible).toBe(true);
  expect(restarted.best).toBe(10);
  expect(restarted.loopPaused).toBe(false);
  expect(restarted.status).toBe('running');
  expect(restarted.hint).toContain('WASD');

  // Collect the remaining orbs: the last pickup finishes the run, adds the
  // clear bonus, pauses the loop and persists the new best.
  await page.evaluate(async () => {
    const game = (window as GameWindow).__game!;
    for (const orb of game.orbs) {
      game.character.teleport(orb.x, 0, orb.z);
      await new Promise((resolve) => setTimeout(resolve, 80));
    }
  });
  await page.waitForFunction(() => (window as GameWindow).__game!.session.status === 'over', null, {
    timeout: 5_000,
  });
  await page.waitForTimeout(150);
  const finished = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    return {
      score: game.session.score,
      best: game.session.best,
      status: game.session.status,
      over: game.session.over,
      loopPaused: game.loop.paused,
      stored: game.store.read('best', 0),
      raw: localStorage.getItem('boxengine-collect-quest:best'),
      banner: document.getElementById('banner')?.textContent ?? '',
      hint: document.getElementById('hint')?.textContent ?? '',
      hud: document.getElementById('hud')?.textContent ?? '',
    };
  });
  console.log(
    `[collect-quest] finished score=${finished.score} best=${finished.best} raw=${finished.raw}`,
  );
  expect(finished.score).toBe(130);
  expect(finished.best).toBe(130);
  expect(finished.status).toBe('over');
  expect(finished.over).toBe(true);
  expect(finished.loopPaused).toBe(true);
  expect(finished.stored).toBe(130);
  expect(finished.raw).toBe('130');
  expect(finished.banner).toBe('Complete');
  expect(finished.hint).toContain('All orbs collected');
  expect(finished.hud).toContain('OVER');

  // R after completion starts a fresh run with the persisted best intact.
  await page.keyboard.press('KeyR');
  await page.waitForFunction(
    () => (window as GameWindow).__game!.session.status === 'running',
    null,
    { timeout: 5_000 },
  );
  await page.waitForTimeout(150);
  const replay = await page.evaluate(() => {
    const game = (window as GameWindow).__game!;
    return {
      score: game.session.score,
      best: game.session.best,
      loopPaused: game.loop.paused,
      remaining: game.orbs.filter((orb) => !orb.collected).length,
      x: game.character.position.x,
      bannerHidden: document.getElementById('banner')?.hidden,
    };
  });
  expect(replay.score).toBe(0);
  expect(replay.best).toBe(130);
  expect(replay.loopPaused).toBe(false);
  expect(replay.remaining).toBe(8);
  expect(replay.x).toBeCloseTo(0, 3);
  expect(replay.bannerHidden).toBe(true);

  expect(errors, 'collect-quest must not log errors').toEqual([]);
});

test('showcase-3d: PBR, shadows, orbit controls and GPU instancing draw real pixels', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await page.goto('/examples/games/showcase-3d.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean((window as GameWindow).__compat), null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(500);

  const before = await page.evaluate(() => {
    const compat = (window as GameWindow).__compat!;
    const engine = (window as GameWindow).__boxengine!;
    const stats = Array.from(engine.scene_stats());
    return {
      x: compat.camera.position.x,
      y: compat.camera.position.y,
      z: compat.camera.position.z,
      objects: engine.object_count(),
      lights: engine.light_count(),
      shadows: engine.shadows_enabled(),
      tone: engine.tone_mapping(),
      space: engine.output_color_space(),
      exposure: engine.exposure(),
      stats,
      groups: engine.instance_group_count(),
      ringCount: engine.instance_count('ring'),
      ringCapacity: engine.instance_capacity('ring'),
      compatRingCount: compat.ring?.count ?? -1,
      frames: compat.frameTimes?.length ?? 0,
      calls: compat.renderer.info.render.calls,
    };
  });
  const pixels = await readPixels(page);
  console.log(
    `[showcase-3d] objects=${before.objects} lights=${before.lights} ` +
      `stats=${JSON.stringify(before.stats)} ring=${before.ringCount}/${before.ringCapacity} ` +
      `frames=${before.frames} distinct=${pixels.distinct} ` +
      `coverage=${(pixels.coverage * 100).toFixed(1)}% mean=${pixels.mean.toFixed(4)} ` +
      `draw=${pixels.drawMs.toFixed(3)}ms`,
  );

  // scene root + floor + wall + ring + 5 pedestals + 5 exhibits = 14 nodes,
  // plus 3 engine lights (the ambient light folds into ambient colour) = 17.
  expect(before.objects).toBe(17);
  expect(before.lights).toBe(3);
  expect(before.shadows).toBe(true);
  expect(before.tone).toBe('aces');
  expect(before.space).toBe('srgb');
  expect(before.exposure).toBeCloseTo(1.15, 5);

  // 11 regular mesh draws (floor, wall, 5 pedestals, 5 exhibits) + 1 instanced
  // draw for the 12-pillar ring = 13 draw calls. The engine's instance counter
  // sums instances per draw: 12 regular draws × 1 + 12 ring instances = 24.
  expect(before.stats[0]).toBe(13);
  expect(before.stats[2]).toBe(24);
  expect(before.groups).toBe(1);
  expect(before.ringCount).toBe(12);
  expect(before.ringCapacity).toBe(12);
  expect(before.compatRingCount).toBe(12);
  expect(before.calls).toBe(13);
  expect(pixels.calls).toBe(13);
  expect(before.frames).toBeGreaterThan(5);
  expect(pixels.distinct).toBeGreaterThanOrEqual(300);
  expect(pixels.coverage).toBeGreaterThan(0.3);
  expect(pixels.mean).toBeGreaterThan(0.02);
  expect(pixels.mean).toBeLessThan(0.95);
  expect(pixels.drawMs).toBeLessThan(50);

  // OrbitControls: a left-button drag rotates the camera around the target.
  await page.mouse.move(480, 270);
  await page.mouse.down();
  await page.mouse.move(620, 320, { steps: 12 });
  await page.mouse.up();
  await page.waitForTimeout(500);

  const after = await page.evaluate(() => {
    const compat = (window as GameWindow).__compat!;
    const ring = compat.scene.getObjectByName('ring');
    return {
      x: compat.camera.position.x,
      y: compat.camera.position.y,
      z: compat.camera.position.z,
      target: compat.controls!.target,
      ringRotation: ring ? (compat.ring?.rotation.y ?? 0) : 0,
    };
  });
  const moved = Math.hypot(after.x - before.x, after.y - before.y, after.z - before.z);
  console.log(
    `[showcase-3d] orbit moved=${moved.toFixed(3)} camera=${after.x.toFixed(2)},` +
      `${after.y.toFixed(2)},${after.z.toFixed(2)} ringRot=${after.ringRotation.toFixed(3)}`,
  );
  expect(moved).toBeGreaterThan(0.2);
  expect(after.target.x).toBeCloseTo(0, 5);
  expect(after.target.y).toBeCloseTo(1.6, 5);
  expect(after.target.z).toBeCloseTo(0, 5);
  expect(after.ringRotation).toBeGreaterThan(0);

  // Hiding the InstancedMesh removes its single draw call and all 12 instances
  // from the Rust scene stats, proving the ring is GPU-instanced.
  const toggled = await page.evaluate(() => {
    const compat = (window as GameWindow).__compat!;
    const engine = (window as GameWindow).__boxengine!;
    compat.renderer.setAnimationLoop(null);
    const grab = () => {
      compat.renderer.render(compat.scene, compat.camera);
      const stats = Array.from(engine.scene_stats());
      return { drawn: stats[0], instances: stats[2], calls: compat.renderer.info.render.calls };
    };
    compat.ring!.visible = false;
    const hidden = grab();
    compat.ring!.visible = true;
    const shown = grab();
    return { hidden, shown };
  });
  expect(toggled.hidden.drawn).toBe(12);
  expect(toggled.hidden.instances).toBe(12);
  expect(toggled.hidden.calls).toBe(12);
  expect(toggled.shown.drawn).toBe(13);
  expect(toggled.shown.instances).toBe(24);
  expect(toggled.shown.calls).toBe(13);

  expect(errors, 'showcase-3d must not log errors').toEqual([]);
});
