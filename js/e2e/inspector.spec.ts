import { expect, test, type Page } from '@playwright/test';

/**
 * P5-6 acceptance: the zero-dependency inspector overlay reads the Rust
 * diagnostics, toggles from the keyboard, and releases its DOM/timer on
 * `dispose()`. Nothing here touches WebGL.
 */

type InspectorSnapshot = {
  renderer: string;
  fps: number;
  frameMs: number;
  drawCalls: number;
  culled: number;
  instances: number;
  objects: number;
  groups: number;
  transparent: number;
  programs: number;
  textures: number;
  triangleSorts: number;
  triangleSortSkips: number;
  heapBytes: number;
  instanceCapacity: number;
  gpuSupported: boolean;
  gpuMs: number;
  quality: string;
};

type InspectorWindow = Window & {
  __inspector?: {
    report(): InspectorSnapshot;
    text(): string;
    visible(): boolean;
    setVisible(value: boolean): boolean;
    dispose(): void;
  };
};

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  return errors;
}

async function boot(page: Page): Promise<void> {
  await page.goto('/examples/rust/inspector.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (((window as InspectorWindow).__inspector?.report().drawCalls) ?? 0) > 0,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);
}

test('inspector overlay reports live Rust diagnostics', async ({ page }) => {
  const errors = collectErrors(page);
  await boot(page);

  const info = await page.evaluate(() => {
    const api = (window as InspectorWindow).__inspector!;
    const element = document.querySelector('[data-boxengine-inspector]') as HTMLElement | null;
    const report = api.report();
    return {
      report,
      text: api.text(),
      hidden: element?.hidden ?? true,
      visible: api.visible(),
      width: element?.getBoundingClientRect().width ?? 0,
      hasElement: Boolean(element),
    };
  });

  expect(info.hasElement).toBe(true);
  expect(info.hidden).toBe(false);
  expect(info.visible).toBe(true);
  expect(info.width).toBeGreaterThanOrEqual(300);

  // The demo draws the ground, three cubes, a transparent sphere and one
  // instanced pebble group.
  expect(info.report.drawCalls).toBeGreaterThanOrEqual(6);
  expect(info.report.objects).toBeGreaterThanOrEqual(6);
  expect(info.report.groups).toBe(1);
  expect(info.report.instances).toBeGreaterThanOrEqual(16);
  expect(info.report.transparent).toBe(1);
  expect(info.report.programs).toBeGreaterThanOrEqual(1);
  expect(info.report.renderer.length).toBeGreaterThan(0);

  for (const needle of [
    'BoxEngine',
    'renderer',
    'fps',
    'draws',
    'scene',
    'shaders',
    'state',
    'memory',
    'gpu',
  ]) {
    expect(info.text.toLowerCase()).toContain(needle.toLowerCase());
  }
  expect(info.text).toContain(String(info.report.drawCalls));
  expect(info.text).toContain(String(info.report.objects));

  expect(errors, 'inspector demo must not log errors').toEqual([]);
});

test('F2 toggles the overlay and the close button hides it', async ({ page }) => {
  await boot(page);

  const state = () =>
    page.evaluate(() => {
      const element = document.querySelector('[data-boxengine-inspector]') as HTMLElement | null;
      return {
        hidden: element?.hidden ?? true,
        visible: (window as InspectorWindow).__inspector!.visible(),
      };
    });

  expect(await state()).toEqual({ hidden: false, visible: true });

  await page.keyboard.press('F2');
  expect(await state()).toEqual({ hidden: true, visible: false });

  await page.keyboard.press('F2');
  expect(await state()).toEqual({ hidden: false, visible: true });

  // The panel's own close button hides without removing it (F2 still works).
  await page.locator('[data-boxengine-inspector] button').click();
  expect(await state()).toEqual({ hidden: true, visible: false });

  await page.keyboard.press('F2');
  expect(await state()).toEqual({ hidden: false, visible: true });
});

test('dispose removes the overlay, its timer and the hotkey', async ({ page }) => {
  const errors = collectErrors(page);
  await boot(page);

  const before = await page.evaluate(() => {
    (window as InspectorWindow).__inspector!.dispose();
    return {
      exists: Boolean(document.querySelector('[data-boxengine-inspector]')),
    };
  });
  expect(before.exists).toBe(false);

  // The keydown listener went with it: F2 must not resurrect the panel.
  await page.keyboard.press('F2');
  await page.waitForTimeout(200);
  expect(
    await page.evaluate(() => Boolean(document.querySelector('[data-boxengine-inspector]'))),
  ).toBe(false);

  // Rendering continues after disposal.
  const frames = await page.evaluate(async () => {
    const engine = (window as Window & { __boxengine?: { fps(): number } }).__boxengine!;
    return engine.fps();
  });
  expect(frames).toBeGreaterThan(0);

  expect(errors, 'disposing the inspector must not log errors').toEqual([]);
});
