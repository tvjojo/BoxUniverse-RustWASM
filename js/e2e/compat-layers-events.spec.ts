import { expect, test, type Page } from '@playwright/test';

/**
 * Compat scene-graph parity end-to-end:
 *
 *  - examples/compat/layers-events.html: Layers + camera active layers filter
 *    meshes in the Rust renderer; renderOrder swaps coplanar draw winners;
 *    EventDispatcher + onBeforeRender/onAfterRender hooks + Object3D transform
 *    helpers work against real WebGL2 pixels and engine state.
 */

type ColorCounts = {
  red: number;
  green: number;
  blue: number;
  yellow: number;
  magenta: number;
  active: number;
};

type CompatWindow = Window & {
  __compat?: {
    renderer: {
      render(scene: unknown, camera: unknown): void;
      info: { render: { calls: number } };
    };
    scene: unknown;
    camera: { layers: { set(channel: number): void; enable(channel: number): void; mask: number } };
    meshes: Record<
      'layer0' | 'layer1' | 'layer2' | 'orderUnder' | 'orderOver' | 'hookSphere',
      {
        name: string;
        layers: { set(channel: number): void; mask: number };
        renderOrder: number;
        visible: boolean;
        scale: { x: number; y: number; z: number; set(x: number, y: number, z: number): void };
        position: {
          x: number;
          y: number;
          z: number;
          toArray(): number[];
          set(x: number, y: number, z: number): void;
        };
        quaternion: { toArray(): number[] };
        geometry: unknown;
        material: {
          addEventListener(type: string, listener: () => void): void;
          removeEventListener(type: string, listener: () => void): void;
          dispatchEvent(event: { type: string }): void;
        };
        addEventListener(type: string, listener: (event: any) => void): void;
        removeEventListener(type: string, listener: (event: any) => void): void;
        hasEventListener(type: string, listener?: (event: any) => void): boolean;
        dispatchEvent(event: { type: string; [key: string]: unknown }): void;
      }
    >;
    stats: {
      before: number;
      after: number;
      pulseCount: number;
      lastArgs: Record<string, unknown> | null;
      lastAfter: Record<string, unknown> | null;
      lastPulseTarget: boolean;
      lastPulseScale: number;
    };
    state: { paused: boolean };
    setPaused(value: boolean): void;
    renderFrame(): void;
    emitPulse(scale: number): void;
    swapRenderOrder(): void;
    setCameraMask(mask: number): void;
    applyHelperStep(): {
      position: number[];
      quaternion: number[];
      direction: number[];
      scale: number[];
    };
  };
  __boxengine?: {
    object_count(): number;
    light_count(): number;
    last_draw_ms(): number;
    active_layers(): number;
    layers(name: string): number | undefined;
    render_order(name: string): number | undefined;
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

async function gotoCompat(page: Page): Promise<void> {
  await page.goto('/examples/compat/layers-events.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean((window as { __compat?: unknown }).__compat), null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(350);
}

test('compat layers and renderOrder control real Rust draw masking and order', async ({ page }) => {
  const errors = collectErrors(page);
  await gotoCompat(page);

  const result = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);

    const countColors = (): ColorCounts & { calls: number } => {
      c.renderFrame();
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let red = 0;
      let green = 0;
      let blue = 0;
      let yellow = 0;
      let magenta = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const r = pixels[i];
        const g = pixels[i + 1];
        const b = pixels[i + 2];
        if (r > 210 && g > 190 && b < 110) yellow += 1;
        else if (r > 210 && g < 110 && b > 170) magenta += 1;
        else if (r > 210 && g > 50 && g < 150 && b > 50 && b < 165) red += 1;
        else if (g > 200 && r < 150 && b > 90 && b < 190) green += 1;
        else if (b > 220 && r < 150 && g > 120 && g < 210) blue += 1;
      }
      return {
        red,
        green,
        blue,
        yellow,
        magenta,
        active: e.active_layers(),
        calls: c.renderer.info.render.calls,
      };
    };

    const masks = {
      layer0: c.meshes.layer0.layers.mask,
      layer1: c.meshes.layer1.layers.mask,
      layer2: c.meshes.layer2.layers.mask,
    };
    const engineLayers = {
      layer0: e.layers('layer0_mesh') ?? null,
      layer1: e.layers('layer1_mesh') ?? null,
      layer2: e.layers('layer2_mesh') ?? null,
    };
    const engineOrders = {
      under: e.render_order('order_under') ?? null,
      over: e.render_order('order_over') ?? null,
    };

    c.camera.layers.set(0);
    const layer0View = countColors();
    c.camera.layers.set(1);
    const layer1View = countColors();
    c.camera.layers.enable(2);
    const layer12View = countColors();
    c.camera.layers.set(2);
    const layer2View = countColors();

    // Reassign a mesh to another layer at runtime -> engine set_layers.
    c.meshes.layer0.layers.set(2);
    const layer2WithMoved = countColors();
    const layer0MovedEngine = e.layers('layer0_mesh') ?? null;

    // Restore defaults and test renderOrder swapping on coplanar boxes.
    c.meshes.layer0.layers.set(0);
    c.camera.layers.set(0);
    const restored = countColors();
    c.swapRenderOrder();
    const swapped = countColors();
    const engineOrdersSwapped = {
      under: e.render_order('order_under') ?? null,
      over: e.render_order('order_over') ?? null,
    };
    c.swapRenderOrder();

    return {
      masks,
      engineLayers,
      engineOrders,
      layer0View,
      layer1View,
      layer12View,
      layer2View,
      layer0MovedEngine,
      layer2WithMoved,
      restored,
      swapped,
      engineOrdersSwapped,
      objects: e.object_count(),
      lights: e.light_count(),
      drawMs: e.last_draw_ms(),
    };
  });

  console.log(
    `[compat-layers] masks=${JSON.stringify(result.masks)} engine=${JSON.stringify(result.engineLayers)} ` +
      `active=${result.layer0View.active}/${result.layer1View.active}/${result.layer12View.active}/${result.layer2View.active} ` +
      `orders=${JSON.stringify(result.engineOrders)}->${JSON.stringify(result.engineOrdersSwapped)}`,
  );
  console.log(
    `[compat-layers] colors L0(r=${result.layer0View.red},g=${result.layer0View.green},b=${result.layer0View.blue},` +
      `y=${result.layer0View.yellow},m=${result.layer0View.magenta}) ` +
      `L1(g=${result.layer1View.green},r=${result.layer1View.red}) ` +
      `L12(g=${result.layer12View.green},b=${result.layer12View.blue}) ` +
      `L2(b=${result.layer2View.blue},r=${result.layer2View.red}) ` +
      `swap(y=${result.restored.yellow},m=${result.restored.magenta} -> y=${result.swapped.yellow},m=${result.swapped.magenta})`,
  );

  expect(result.masks).toEqual({ layer0: 1, layer1: 2, layer2: 4 });
  expect(result.engineLayers).toEqual({ layer0: 1, layer1: 2, layer2: 4 });
  expect(result.engineOrders).toEqual({ under: 0, over: 1 });
  expect(result.engineOrdersSwapped).toEqual({ under: 1, over: 0 });

  // Camera layer 0: red box + one renderOrder winner (yellow/magenta).
  expect(result.layer0View.active).toBe(1);
  expect(result.layer0View.red).toBeGreaterThan(100);
  expect(result.layer0View.green).toBe(0);
  expect(result.layer0View.blue).toBe(0);
  const initialYellowWins = result.layer0View.yellow > 0;
  expect(initialYellowWins !== result.layer0View.magenta > 0).toBe(true);
  expect(result.layer0View.calls).toBeGreaterThanOrEqual(5);

  // Camera layer 1 only: green box.
  expect(result.layer1View.active).toBe(2);
  expect(result.layer1View.green).toBeGreaterThan(100);
  expect(result.layer1View.red).toBe(0);
  expect(result.layer1View.blue).toBe(0);
  expect(result.layer1View.yellow).toBe(0);
  expect(result.layer1View.magenta).toBe(0);

  // Layers 1 + 2: green and blue, no layer-0 objects.
  expect(result.layer12View.active).toBe(6);
  expect(result.layer12View.green).toBeGreaterThan(100);
  expect(result.layer12View.blue).toBeGreaterThan(100);
  expect(result.layer12View.red).toBe(0);
  expect(result.layer12View.yellow).toBe(0);

  // Camera layer 2 only: blue box.
  expect(result.layer2View.active).toBe(4);
  expect(result.layer2View.blue).toBeGreaterThan(100);
  expect(result.layer2View.red).toBe(0);
  expect(result.layer2View.green).toBe(0);

  // Runtime layer reassignment reaches the engine and changes rendering.
  expect(result.layer0MovedEngine).toBe(4);
  expect(result.layer2WithMoved.red).toBeGreaterThan(100);
  expect(result.layer2WithMoved.blue).toBeGreaterThan(100);
  expect(result.layer2WithMoved.green).toBe(0);

  // Swapping renderOrder flips which coplanar box wins the depth test.
  expect(result.restored.active).toBe(1);
  expect(result.swapped.active).toBe(1);
  if (initialYellowWins) {
    expect(result.restored.yellow).toBeGreaterThan(0);
    expect(result.restored.magenta).toBe(0);
    expect(result.swapped.magenta).toBeGreaterThan(0);
    expect(result.swapped.yellow).toBe(0);
  } else {
    expect(result.restored.magenta).toBeGreaterThan(0);
    expect(result.restored.yellow).toBe(0);
    expect(result.swapped.yellow).toBeGreaterThan(0);
    expect(result.swapped.magenta).toBe(0);
  }

  // root + floor + 3 layer boxes + 2 order boxes + hook sphere + sun.
  expect(result.objects).toBeGreaterThanOrEqual(9);
  expect(result.lights).toBeGreaterThanOrEqual(1);
  expect(result.drawMs).toBeLessThan(50);
  expect(errors, 'layers/events page must not log errors').toEqual([]);
});

test('compat EventDispatcher, render hooks and Object3D transform helpers', async ({ page }) => {
  const errors = collectErrors(page);
  await gotoCompat(page);

  const result = await page.evaluate(() => {
    const c = (window as CompatWindow).__compat!;
    const e = (window as CompatWindow).__boxengine!;
    c.setPaused(true);
    const hook = c.meshes.hookSphere;
    const stats = c.stats;

    const baseBefore = stats.before;
    const baseAfter = stats.after;
    c.renderFrame();
    const one = {
      before: stats.before - baseBefore,
      after: stats.after - baseAfter,
      jsY: hook.position.y,
      engineY: Array.from(e.get_position('hook_sphere') ?? [])[1],
      args: stats.lastArgs,
      afterArgs: stats.lastAfter,
    };
    c.renderFrame();
    const two = {
      before: stats.before - baseBefore,
      after: stats.after - baseAfter,
    };

    // EventDispatcher on a scene node.
    const log: Array<{ type: string; value: unknown; targetOk: boolean }> = [];
    const listener = (event: { type: string; value: unknown; target?: unknown }) => {
      log.push({ type: event.type, value: event.value, targetOk: event.target === hook });
    };
    hook.addEventListener('ping', listener);
    hook.addEventListener('ping', listener);
    hook.dispatchEvent({ type: 'ping', value: 3 });
    const hasAfterAdd = hook.hasEventListener('ping', listener);
    hook.removeEventListener('ping', listener);
    hook.dispatchEvent({ type: 'ping', value: 4 });
    const hasAfterRemove = hook.hasEventListener('ping', listener);

    // Page-installed listener on layer1 via custom event.
    const pulseBefore = stats.pulseCount;
    c.emitPulse(1.35);
    const pulse = {
      delta: stats.pulseCount - pulseBefore,
      targetOk: stats.lastPulseTarget,
      scale: stats.lastPulseScale,
      layer1Scale: [c.meshes.layer1.scale.x, c.meshes.layer1.scale.y, c.meshes.layer1.scale.z],
    };

    // Materials inherit EventDispatcher too.
    let materialEvents = 0;
    const materialListener = () => {
      materialEvents += 1;
    };
    c.meshes.layer1.material.addEventListener('compile', materialListener);
    c.meshes.layer1.material.dispatchEvent({ type: 'compile' });
    c.meshes.layer1.material.removeEventListener('compile', materialListener);
    c.meshes.layer1.material.dispatchEvent({ type: 'compile' });

    // Object3D helpers: rotateOnWorldAxis + translateX + direction/scale.
    const beforePos = hook.position.toArray();
    const beforeQuat = hook.quaternion.toArray();
    const helper = c.applyHelperStep();
    const moved = Math.hypot(
      helper.position[0] - beforePos[0],
      helper.position[1] - beforePos[1],
      helper.position[2] - beforePos[2],
    );
    const quatDelta =
      Math.abs(helper.quaternion[0] - beforeQuat[0]) +
      Math.abs(helper.quaternion[1] - beforeQuat[1]) +
      Math.abs(helper.quaternion[2] - beforeQuat[2]) +
      Math.abs(helper.quaternion[3] - beforeQuat[3]);
    const directionLength = Math.hypot(
      helper.direction[0],
      helper.direction[1],
      helper.direction[2],
    );
    c.renderFrame();
    const engineAfterHelper = Array.from(e.get_position('hook_sphere') ?? []);
    const jsAfterHelper = [hook.position.x, hook.position.y, hook.position.z];

    return {
      one,
      two,
      log,
      hasAfterAdd,
      hasAfterRemove,
      pulse,
      materialEvents,
      helper,
      moved,
      quatDelta,
      directionLength,
      engineAfterHelper,
      jsAfterHelper,
    };
  });

  console.log(
    `[compat-hooks] before=${result.one.before}->${result.two.before} after=${result.one.after}->${result.two.after} ` +
      `hookY=${result.one.jsY.toFixed(3)} engineY=${(result.one.engineY ?? NaN).toFixed(3)} ` +
      `pulse=${result.pulse.delta} scale=${result.pulse.layer1Scale.map((n) => n.toFixed(2)).join(',')} ` +
      `helperMoved=${result.moved.toFixed(3)} dirLen=${result.directionLength.toFixed(4)}`,
  );

  // Hooks fire once per render, receive the expected args, mutate before sync.
  expect(result.one.before).toBe(1);
  expect(result.one.after).toBe(1);
  expect(result.two.before).toBe(2);
  expect(result.two.after).toBe(2);
  const args = result.one.args!;
  expect(args.renderer).toBe(true);
  expect(args.scene).toBe(true);
  expect(args.camera).toBe(true);
  expect(args.geometry).toBe(true);
  expect(args.material).toBe(true);
  expect(args.groupNull).toBe(true);
  expect(args.geometryType).toBe('sphere');
  const afterArgs = result.one.afterArgs!;
  expect(afterArgs.renderer).toBe(true);
  expect(afterArgs.scene).toBe(true);
  expect(afterArgs.camera).toBe(true);
  expect(afterArgs.geometry).toBe(true);
  expect(afterArgs.material).toBe(true);
  expect(afterArgs.groupNull).toBe(true);
  expect(result.one.engineY).toBeCloseTo(result.one.jsY, 3);

  // EventDispatcher semantics.
  expect(result.log).toEqual([{ type: 'ping', value: 3, targetOk: true }]);
  expect(result.hasAfterAdd).toBe(true);
  expect(result.hasAfterRemove).toBe(false);

  // Page listener + material listener.
  expect(result.pulse.delta).toBe(1);
  expect(result.pulse.targetOk).toBe(true);
  expect(result.pulse.scale).toBe(1.35);
  expect(result.pulse.layer1Scale[0]).toBeCloseTo(2.16, 5);
  expect(result.pulse.layer1Scale[1]).toBeCloseTo(3.51, 5);
  expect(result.pulse.layer1Scale[2]).toBeCloseTo(2.16, 5);
  expect(result.materialEvents).toBe(1);

  // Object3D helpers changed the node and the change synced to Rust.
  expect(result.moved).toBeGreaterThan(0.1);
  expect(result.quatDelta).toBeGreaterThan(0.05);
  expect(result.directionLength).toBeCloseTo(1, 4);
  expect(result.helper.scale[0]).toBeCloseTo(1.1, 5);
  expect(result.helper.scale[1]).toBeCloseTo(1.1, 5);
  expect(result.helper.scale[2]).toBeCloseTo(1.1, 5);
  expect(result.engineAfterHelper[0]).toBeCloseTo(result.jsAfterHelper[0], 3);
  expect(result.engineAfterHelper[1]).toBeCloseTo(result.jsAfterHelper[1], 3);
  expect(result.engineAfterHelper[2]).toBeCloseTo(result.jsAfterHelper[2], 3);

  expect(errors, 'layers/events page must not log errors').toEqual([]);
});
