const { chromium } = require('playwright');
(async () => {
  const browser = await chromium.launch({ channel: 'msedge' });
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
  page.on('console', (m) => console.log('CONSOLE', m.type(), m.text()));
  page.on('pageerror', (e) => console.log('PAGEERROR', e.message));
  await page.goto('http://localhost:4173/examples/rust/gltf-box.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.gltf_load_count() > 0);
  const result = await page.evaluate(async () => {
    const engine = window.__boxengine;
    try {
      const bytes = await (await fetch('/crates/boxengine-loader/tests/fixtures/gltf/alpha-modes.gltf')).arrayBuffer();
      const created = engine.load_gltf(new Uint8Array(bytes));
      const count = engine.object_count();
      engine.set_light_intensity('sun', 1.0);
      return { created, count, ok: true };
    } catch (e) {
      return { error: String(e && e.stack || e) };
    }
  });
  console.log('RESULT', result);
  await browser.close();
})();
