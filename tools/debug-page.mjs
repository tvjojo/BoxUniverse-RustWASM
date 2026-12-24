import { chromium } from '@playwright/test';

const channel = process.env.PW_CHANNEL || 'msedge';
const browser = await chromium.launch({ channel });
const page = await browser.newPage();

page.on('console', (m) => console.log(`[${m.type()}] ${m.text()}`));
page.on('pageerror', (e) => console.log(`[pageerror] ${e.message}`));
page.on('requestfailed', (r) => console.log(`[requestfailed] ${r.url()} ${r.failure()?.errorText}`));
page.on('response', (r) => {
  if (r.status() >= 400) console.log(`[http ${r.status()}] ${r.url()}`);
});

const url = `http://localhost:4173${process.argv[2] ?? '/examples/rust/triangle.html'}`;
console.log(`loading ${url}`);
await page.goto(url, { waitUntil: 'load' });
await page.waitForTimeout(4000);
const state = await page.evaluate(() => ({
  hasEngine: Boolean(window.__boxengine),
  html: document.body.innerHTML.slice(0, 400),
}));
console.log(JSON.stringify(state, null, 2));
await browser.close();
