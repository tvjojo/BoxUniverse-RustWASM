import { expect, test, type Page } from '@playwright/test';

/**
 * New compat capabilities end-to-end:
 *
 *  - examples/compat/controls.html switches between MapControls,
 *    PointerLockControls and FlyControls while the Rust/WASM renderer keeps
 *    drawing the scene.
 *  - examples/compat/animation.html drives the scene with the JS
 *    AnimationMixer (position / quaternion / colour / opacity / light
 *    intensity tracks, LoopRepeat + LoopPingPong, loop events).
 *
 * All pixels come from the Rust WebGL2 frame buffer read back in the same task
 * as `renderer.render(...)`.
 */

type Vec = { x: number; y: number; z: number };
type Quat = { x: number; y: number; z: number; w: number };

type PixelStats = {
  width: number;
  height: number;
  distinct: number;
  coverage: number;
  mean: number;
  calls: number;
  drawMs: number;
};

type ControlsWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number } };
    };
    scene: unknown;
    camera: {
      position: Vec;
      quaternion: Quat;
      getWorldDirection(): Vec;
    };
    controls: any;
    mode: string;
    MODES: string[];
    setMode(mode: string): void;
  };
  __boxengine?: {
    object_count(): number;
    light_count(): number;
    last_draw_ms(): number;
    scene_stats(): Uint32Array;
  };
};

type AnimationWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number } };
    };
    scene: unknown;
    camera: {
      position: Vec;
      quaternion: Quat;
    };
    mixer: {
      time: number;
      update(dt: number): unknown;
    };
    hero: {
      position: Vec;
      quaternion: Quat;
      material: { color: { r: number; g: number; b: number }; opacity: number };
    };
    beacon: {
      scale: Vec;
      material: { color: { r: number; g: number; b: number } };
    };
    sun: { intensity: number };
    heroAction: { time: number };
    pulseAction: { time: number };
    stats: { loops: number; heroLoops: number; pulseLoops: number; finished: number };
    setPaused(value: boolean): void;
    isPaused(): boolean;
  };
  __boxengine?: {
    object_count(): number;
    light_count(): number;
    last_draw_ms(): number;
    get_color(name: string): ArrayLike<number> | undefined;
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

async function readPixels(page: Page): Promise<PixelStats> {
  return page.evaluate(() => {
    const compat = (window as ControlsWindow).__compat!;
    const engine = (window as ControlsWindow).__boxengine!;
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

test('compat controls: MapControls pan/orbit, FlyControls keyboard flight, PointerLockControls look', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/controls.html');

  const initial = await page.evaluate(() => {
    const c = (window as ControlsWindow).__compat!;
    const e = (window as ControlsWindow).__boxengine!;
    return {
      mode: c.mode,
      modeCount: c.MODES.length,
      controlsName: c.controls.constructor.name,
      objects: e.object_count(),
      lights: e.light_count(),
      pos: [c.camera.position.x, c.camera.position.y, c.camera.position.z],
      target: [c.controls.target.x, c.controls.target.y, c.controls.target.z],
    };
  });

  expect(initial.mode).toBe('map');
  expect(initial.modeCount).toBe(3);
  expect(initial.controlsName).toBe('MapControls');
  expect(initial.objects).toBeGreaterThanOrEqual(25);
  expect(initial.lights).toBeGreaterThanOrEqual(2);
  expect(initial.target[1]).toBeCloseTo(0.8, 5);

  // MapControls: left drag pans the target along the ground plane.
  await page.mouse.move(620, 360);
  await page.mouse.down();
  await page.mouse.move(760, 430, { steps: 10 });
  await page.mouse.up();
  await page.waitForTimeout(300);

  const pan = await page.evaluate(() => {
    const c = (window as ControlsWindow).__compat!;
    return {
      pos: [c.camera.position.x, c.camera.position.y, c.camera.position.z],
      target: [c.controls.target.x, c.controls.target.y, c.controls.target.z],
    };
  });
  const panDx = pan.target[0] - initial.target[0];
  const panDz = pan.target[2] - initial.target[2];
  const panMoved = Math.hypot(panDx, panDz);
  const camPanDx = pan.pos[0] - initial.pos[0];
  const camPanDz = pan.pos[2] - initial.pos[2];
  const camPanMoved = Math.hypot(camPanDx, camPanDz);
  console.log(
    `[compat-controls] map pan target=${panMoved.toFixed(3)} camera=${camPanMoved.toFixed(3)} ` +
      `targetY=${pan.target[1].toFixed(3)}`,
  );
  expect(panMoved).toBeGreaterThan(0.1);
  expect(camPanMoved).toBeGreaterThan(0.1);
  // Ground-plane panning must keep the orbit height unchanged.
  expect(pan.target[1]).toBeCloseTo(initial.target[1], 3);
  expect(pan.pos[1]).toBeCloseTo(initial.pos[1], 3);

  // MapControls: right drag orbits the camera while the target stays fixed.
  await page.mouse.move(640, 360);
  await page.mouse.down({ button: 'right' });
  await page.mouse.move(760, 400, { steps: 10 });
  await page.mouse.up({ button: 'right' });
  await page.waitForTimeout(300);

  const orbit = await page.evaluate(() => {
    const c = (window as ControlsWindow).__compat!;
    return {
      pos: [c.camera.position.x, c.camera.position.y, c.camera.position.z],
      target: [c.controls.target.x, c.controls.target.y, c.controls.target.z],
    };
  });
  const orbitMoved = Math.hypot(
    orbit.pos[0] - pan.pos[0],
    orbit.pos[1] - pan.pos[1],
    orbit.pos[2] - pan.pos[2],
  );
  const targetDrift = Math.hypot(
    orbit.target[0] - pan.target[0],
    orbit.target[1] - pan.target[1],
    orbit.target[2] - pan.target[2],
  );
  expect(orbitMoved).toBeGreaterThan(0.1);
  expect(targetDrift).toBeLessThan(1e-4);

  // FlyControls: real keyboard input flies the camera forward.
  await page.evaluate(() => (window as ControlsWindow).__compat!.setMode('fly'));
  await page.waitForTimeout(150);
  const flyBefore = await page.evaluate(() => {
    const c = (window as ControlsWindow).__compat!;
    return {
      mode: c.mode,
      controlsName: c.controls.constructor.name,
      pos: [c.camera.position.x, c.camera.position.y, c.camera.position.z],
      quat: [c.camera.quaternion.x, c.camera.quaternion.y, c.camera.quaternion.z, c.camera.quaternion.w],
    };
  });
  expect(flyBefore.mode).toBe('fly');
  expect(flyBefore.controlsName).toBe('FlyControls');

  await page.keyboard.down('w');
  await page.waitForTimeout(380);
  await page.keyboard.up('w');
  await page.waitForTimeout(100);

  const flyAfter = await page.evaluate(() => {
    const c = (window as ControlsWindow).__compat!;
    return {
      pos: [c.camera.position.x, c.camera.position.y, c.camera.position.z],
      quat: [c.camera.quaternion.x, c.camera.quaternion.y, c.camera.quaternion.z, c.camera.quaternion.w],
    };
  });
  const flyMoved = Math.hypot(
    flyAfter.pos[0] - flyBefore.pos[0],
    flyAfter.pos[1] - flyBefore.pos[1],
    flyAfter.pos[2] - flyBefore.pos[2],
  );
  console.log(`[compat-controls] fly W moved=${flyMoved.toFixed(3)}`);
  expect(flyMoved).toBeGreaterThan(0.4);
  // Forward is roughly (-x, -y, -z) from (11, 6.5, 13) toward the origin.
  expect(flyAfter.pos[0]).toBeLessThan(flyBefore.pos[0] - 0.1);
  expect(flyAfter.pos[2]).toBeLessThan(flyBefore.pos[2] - 0.1);

  // FlyControls: dragging on the canvas rotates the view.
  await page.mouse.move(640, 360);
  await page.mouse.down();
  await page.mouse.move(720, 390, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(150);
  const flyTurned = await page.evaluate(() => {
    const c = (window as ControlsWindow).__compat!;
    return {
      quat: [c.camera.quaternion.x, c.camera.quaternion.y, c.camera.quaternion.z, c.camera.quaternion.w],
    };
  });
  const flyQuatDelta = Math.hypot(
    flyTurned.quat[0] - flyAfter.quat[0],
    flyTurned.quat[1] - flyAfter.quat[1],
    flyTurned.quat[2] - flyAfter.quat[2],
  );
  expect(flyQuatDelta).toBeGreaterThan(0.01);

  // PointerLockControls: mouse-look via document mousemove + movement helpers.
  await page.evaluate(() => (window as ControlsWindow).__compat!.setMode('pointerlock'));
  await page.waitForTimeout(150);
  const look = await page.evaluate(() => {
    const c = (window as ControlsWindow).__compat!;
    const controls = c.controls;
    const before = {
      pos: [c.camera.position.x, c.camera.position.y, c.camera.position.z],
      quat: [c.camera.quaternion.x, c.camera.quaternion.y, c.camera.quaternion.z, c.camera.quaternion.w],
      name: controls.constructor.name,
    };

    // Simulate pointer lock and a real document mousemove.
    controls.isLocked = true;
    const move = new MouseEvent('mousemove', { bubbles: true });
    Object.defineProperty(move, 'movementX', { value: 90 });
    Object.defineProperty(move, 'movementY', { value: 30 });
    document.dispatchEvent(move);
    const lookedQuat = [
      c.camera.quaternion.x,
      c.camera.quaternion.y,
      c.camera.quaternion.z,
      c.camera.quaternion.w,
    ];

    const forward = controls.getDirection();
    controls.moveForward(1.5);
    const afterForward = [c.camera.position.x, c.camera.position.y, c.camera.position.z];
    controls.moveRight(0.75);
    const afterRight = [c.camera.position.x, c.camera.position.y, c.camera.position.z];
    controls.isLocked = false;

    return {
      name: before.name,
      before,
      lookedQuat,
      forward: [forward.x, forward.y, forward.z],
      afterForward,
      afterRight,
    };
  });

  expect(look.name).toBe('PointerLockControls');
  const lookQuatDelta = Math.hypot(
    look.lookedQuat[0] - look.before.quat[0],
    look.lookedQuat[1] - look.before.quat[1],
    look.lookedQuat[2] - look.before.quat[2],
  );
  expect(lookQuatDelta).toBeGreaterThan(0.02);
  const forwardLength = Math.hypot(look.forward[0], look.forward[1], look.forward[2]);
  expect(forwardLength).toBeCloseTo(1, 4);
  const forwardDistance = Math.hypot(
    look.afterForward[0] - look.before.pos[0],
    look.afterForward[1] - look.before.pos[1],
    look.afterForward[2] - look.before.pos[2],
  );
  const rightDistance = Math.hypot(
    look.afterRight[0] - look.afterForward[0],
    look.afterRight[1] - look.afterForward[1],
    look.afterRight[2] - look.afterForward[2],
  );
  expect(forwardDistance).toBeCloseTo(1.5, 3);
  expect(rightDistance).toBeCloseTo(0.75, 3);

  const pixels = await readPixels(page);
  console.log(
    `[compat-controls] objects=${initial.objects} lights=${initial.lights} ` +
      `distinct=${pixels.distinct} coverage=${(pixels.coverage * 100).toFixed(1)}% ` +
      `mean=${pixels.mean.toFixed(4)} calls=${pixels.calls} draw=${pixels.drawMs.toFixed(3)}ms`,
  );
  expect(pixels.distinct).toBeGreaterThanOrEqual(200);
  expect(pixels.coverage).toBeGreaterThan(0.2);
  expect(pixels.mean).toBeGreaterThan(0.03);
  expect(pixels.mean).toBeLessThan(0.95);
  expect(pixels.calls).toBeGreaterThanOrEqual(25);
  expect(pixels.drawMs).toBeLessThan(50);
  expect(errors, 'controls page must not log errors').toEqual([]);
});

test('compat animation: AnimationMixer drives transforms, material, lights and loop events', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await gotoCompat(page, '/examples/compat/animation.html');

  const first = await page.evaluate(() => {
    const c = (window as AnimationWindow).__compat!;
    const e = (window as AnimationWindow).__boxengine!;
    return {
      time: c.mixer.time,
      pos: [c.hero.position.x, c.hero.position.y, c.hero.position.z],
      scale: [c.beacon.scale.x, c.beacon.scale.y, c.beacon.scale.z],
      sunIntensity: c.sun.intensity,
      loops: c.stats.loops,
      objects: e.object_count(),
      lights: e.light_count(),
      calls: c.renderer.info.render.calls,
    };
  });

  await page.waitForTimeout(700);
  const second = await page.evaluate(() => {
    const c = (window as AnimationWindow).__compat!;
    return {
      time: c.mixer.time,
      pos: [c.hero.position.x, c.hero.position.y, c.hero.position.z],
      scale: [c.beacon.scale.x, c.beacon.scale.y, c.beacon.scale.z],
      sunIntensity: c.sun.intensity,
      loops: c.stats.loops,
    };
  });

  const LIVE_POS_DELTA = Math.hypot(
    second.pos[0] - first.pos[0],
    second.pos[1] - first.pos[1],
    second.pos[2] - first.pos[2],
  );
  const LIVE_PULSE_DELTA = Math.max(
    Math.abs(second.sunIntensity - first.sunIntensity),
    Math.abs(second.scale[0] - first.scale[0]) * 2,
  );
  console.log(
    `[compat-animation] live t=${first.time.toFixed(2)}->${second.time.toFixed(2)} ` +
      `posDelta=${LIVE_POS_DELTA.toFixed(3)} pulseDelta=${LIVE_PULSE_DELTA.toFixed(3)} ` +
      `intensity=${first.sunIntensity.toFixed(2)}->${second.sunIntensity.toFixed(2)}`,
  );

  expect(second.time).toBeGreaterThan(first.time + 0.25);
  expect(LIVE_POS_DELTA).toBeGreaterThan(0.05);
  expect(LIVE_PULSE_DELTA).toBeGreaterThan(0.02);
  // root proxy + floor + 4 pillars + hero + beacon + sun = 9 engine objects.
  expect(first.objects).toBe(9);
  expect(first.lights).toBe(1);

  const livePixels = await readPixels(page);
  console.log(
    `[compat-animation] live pixels distinct=${livePixels.distinct} ` +
      `coverage=${(livePixels.coverage * 100).toFixed(1)}% mean=${livePixels.mean.toFixed(4)} ` +
      `calls=${livePixels.calls} draw=${livePixels.drawMs.toFixed(3)}ms`,
  );
  expect(livePixels.distinct).toBeGreaterThanOrEqual(200);
  expect(livePixels.coverage).toBeGreaterThan(0.15);
  expect(livePixels.mean).toBeGreaterThan(0.03);
  expect(livePixels.mean).toBeLessThan(0.95);
  expect(livePixels.calls).toBeGreaterThanOrEqual(7);
  expect(livePixels.drawMs).toBeLessThan(50);

  // Freeze the loop and seek to exact clip times: every track must land on
  // its keyframe and the bridge must forward the material colour/opacity to
  // the Rust engine.
  const poses = await page.evaluate(() => {
    const c = (window as AnimationWindow).__compat!;
    const e = (window as AnimationWindow).__boxengine!;
    c.setPaused(true);

    const applyHero = (t: number) => {
      c.heroAction.time = t;
      c.mixer.update(0);
      c.renderer.render(c.scene, c.camera);
      return {
        pos: [c.hero.position.x, c.hero.position.y, c.hero.position.z],
        quat: [
          c.hero.quaternion.x,
          c.hero.quaternion.y,
          c.hero.quaternion.z,
          c.hero.quaternion.w,
        ],
        color: [c.hero.material.color.r, c.hero.material.color.g, c.hero.material.color.b],
        opacity: c.hero.material.opacity,
        engineColor: Array.from(e.get_color('hero') ?? []),
      };
    };

    return {
      t0: applyHero(0),
      t05: applyHero(0.5),
      t1: applyHero(1),
    };
  });

  expect(poses.t0.pos[0]).toBeCloseTo(0, 4);
  expect(poses.t0.pos[1]).toBeCloseTo(1.2, 4);
  expect(poses.t0.pos[2]).toBeCloseTo(0, 4);
  expect(poses.t0.color[0]).toBeCloseTo(0.25, 4);
  expect(poses.t0.color[1]).toBeCloseTo(0.55, 4);
  expect(poses.t0.color[2]).toBeCloseTo(1.0, 4);
  expect(poses.t0.opacity).toBeCloseTo(1, 4);

  expect(poses.t05.pos[0]).toBeCloseTo(2, 4);
  expect(poses.t05.pos[1]).toBeCloseTo(3, 4);
  expect(poses.t05.opacity).toBeCloseTo(0.6, 4);
  expect(poses.t05.quat[1]).toBeCloseTo(Math.sin(Math.PI / 8), 4);
  expect(poses.t05.quat[3]).toBeCloseTo(Math.cos(Math.PI / 8), 4);

  expect(poses.t1.pos[0]).toBeCloseTo(0, 4);
  expect(poses.t1.pos[1]).toBeCloseTo(1.2, 4);
  expect(poses.t1.pos[2]).toBeCloseTo(-1.2, 4);
  expect(poses.t1.color[0]).toBeCloseTo(1.0, 4);
  expect(poses.t1.color[1]).toBeCloseTo(0.45, 4);
  expect(poses.t1.color[2]).toBeCloseTo(0.3, 4);
  expect(poses.t1.quat[1]).toBeCloseTo(Math.SQRT1_2, 4);
  expect(poses.t1.quat[3]).toBeCloseTo(Math.SQRT1_2, 4);
  // Engine material colour + opacity follow the animated values.
  expect(poses.t1.engineColor.length).toBe(4);
  expect(poses.t1.engineColor[0]).toBeCloseTo(1.0, 3);
  expect(poses.t1.engineColor[1]).toBeCloseTo(0.45, 3);
  expect(poses.t1.engineColor[2]).toBeCloseTo(0.3, 3);
  expect(poses.t1.engineColor[3]).toBeCloseTo(1.0, 3);

  // Ping-pong light/beacon track changes the rendered frame while paused.
  const pulsePixels = await page.evaluate(() => {
    const c = (window as AnimationWindow).__compat!;
    c.heroAction.time = 1;

    const renderAt = (t: number) => {
      c.pulseAction.time = t;
      c.mixer.update(0);
      c.renderer.render(c.scene, c.camera);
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
      return {
        mean: sum / (width * height * 255),
        intensity: c.sun.intensity,
        beaconScale: c.beacon.scale.x,
      };
    };

    return { dark: renderAt(0), bright: renderAt(1.5) };
  });
  console.log(
    `[compat-animation] pulse t=0 mean=${pulsePixels.dark.mean.toFixed(4)} ` +
      `intensity=${pulsePixels.dark.intensity.toFixed(2)} scale=${pulsePixels.dark.beaconScale.toFixed(2)} -> ` +
      `t=1.5 mean=${pulsePixels.bright.mean.toFixed(4)} ` +
      `intensity=${pulsePixels.bright.intensity.toFixed(2)} scale=${pulsePixels.bright.beaconScale.toFixed(2)}`,
  );
  expect(pulsePixels.dark.intensity).toBeCloseTo(1.4, 4);
  expect(pulsePixels.bright.intensity).toBeCloseTo(3.6, 4);
  expect(pulsePixels.dark.beaconScale).toBeCloseTo(1, 4);
  expect(pulsePixels.bright.beaconScale).toBeCloseTo(1.45, 4);
  expect(pulsePixels.bright.mean).toBeGreaterThan(pulsePixels.dark.mean + 0.01);

  // Loop events fire for both LoopRepeat (hero) and LoopPingPong (pulse)
  // when the mixer crosses clip boundaries.
  const loops = await page.evaluate(() => {
    const c = (window as AnimationWindow).__compat!;
    const before = { ...c.stats };
    c.mixer.update(2.1);
    const after = { ...c.stats };
    c.setPaused(false);
    return { before, after, paused: c.isPaused() };
  });
  expect(loops.after.heroLoops).toBeGreaterThan(loops.before.heroLoops);
  expect(loops.after.pulseLoops).toBeGreaterThan(loops.before.pulseLoops);
  expect(loops.after.finished).toBe(0);
  expect(loops.paused).toBe(false);

  expect(errors, 'animation page must not log errors').toEqual([]);
});
