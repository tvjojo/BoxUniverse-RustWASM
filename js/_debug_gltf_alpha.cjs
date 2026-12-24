const { chromium } = require('playwright');
(async () => {
  const browser = await chromium.launch({ channel: 'msedge' });
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
  page.on('console', (m) => console.log('CONSOLE', m.type(), m.text()));
  page.on('pageerror', (e) => console.log('PAGEERROR', e.message, e.stack));
  await page.goto('http://localhost:4173/examples/rust/gltf-alpha.html', { waitUntil: 'load' });
  await page.waitForTimeout(1500);
  console.log('STATE', await page.evaluate(() => ({ frames: window.__gltfAlpha?.report().frames, hud: document.getElementById('hud')?.textContent })));
  await browser.close();
})();
