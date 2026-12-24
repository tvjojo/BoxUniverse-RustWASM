import { defineConfig } from '@playwright/test';

/**
 * Browser selection:
 *  - default `msedge` uses the system Edge already present on Windows dev
 *    machines, so no ~150MB browser download is needed to run e2e locally.
 *  - CI sets `PW_CHANNEL=chromium` after `npx playwright install chromium`.
 *  - `PW_BROWSER=chromium|firefox|webkit` selects a bundled Playwright
 *    browser instead (used by the release browser-matrix smoke).
 */
const requestedBrowser = process.env.PW_BROWSER;
const browserName =
  requestedBrowser === 'chromium' || requestedBrowser === 'firefox' || requestedBrowser === 'webkit'
    ? requestedBrowser
    : undefined;
const channel = browserName ? undefined : process.env.PW_CHANNEL || 'msedge';

export default defineConfig({
  testDir: './e2e',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [['list']],
  use: {
    baseURL: 'http://localhost:4173',
    viewport: { width: 960, height: 540 },
    trace: 'retain-on-failure',
    ...(browserName ? { browserName } : { channel }),
  },
  webServer: {
    command: 'node ../tools/build-docs-site.mjs && node ../tools/serve.mjs',
    url: 'http://localhost:4173/',
    reuseExistingServer: true,
    timeout: 30_000,
    env: { PORT: '4173' },
  },
});
