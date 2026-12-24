const { chromium } = require('playwright');
(async () => {
  const browser = await chromium.launch({ channel: 'msedge' });
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
  page.on('pageerror', (e) => console.log('PAGEERROR', e.message));
  await page.goto('http://localhost:4173/examples/rust/gltf-box.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.gltf_load_count() > 0);
  const result = await page.evaluate(async () => {
    const engine = window.__boxengine;
    try {
      const bytes = await (await fetch('/crates/boxengine-loader/tests/fixtures/gltf/alpha-modes.gltf')).arrayBuffer();
      const created = engine.load_gltf(new Uint8Array(bytes));
      engine.set_camera(0, 0.6, 4.2, 0, 0.35, 0);
      engine.set_camera_fov(45);
      engine.set_clear_color(0.012, 0.016, 0.024, 1);
      engine.create_light('sunX', 'directional');
      engine.set_rotation('sunX', -0.7, 0.6, 0);
      engine.set_color('sunX', 1, 0.97, 0.92, 1);
      engine.set_light_intensity('sunX', 0.9);
      return { created, ok: true };
    } catch (e) {
      return { error: String(e && e.stack || e) };
    }
  });
  console.log('RESULT', result);
  await browser.close();
})();
