import { expect, test, type Page } from '@playwright/test';

/**
 * P5-1 acceptance: the generated static docs site navigates between rendered
 * Markdown, data-driven matrix/demo tables and the API surface, with working
 * client-side filters. Built by `tools/build-docs-site.mjs`.
 */

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  return errors;
}

test('docs site renders Markdown and filters the capability matrix', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/dist-docs/index.html', { waitUntil: 'load' });

  await expect(page.locator('.brand')).toContainText('BoxEngine');
  await expect(page.locator('article h1')).toContainText('BoxUniverse-RustWASM');
  await expect(page.locator('#nav a')).toHaveCount(11);
  await expect(page.locator(`link[href="assets/docs.css"]`)).toHaveCount(1);

  await page.locator('#nav a', { hasText: 'Capability matrix' }).click();
  await expect(page).toHaveURL(/matrix\.html$/);
  await expect(page.locator('article h1')).toHaveText('Capability matrix');
  expect(await page.locator('tbody tr').count()).toBeGreaterThan(100);

  const allVisible = await page.locator('tbody tr:visible').count();
  await page.fill('#filter', 'gameplay');
  const filtered = await page.locator('tbody tr:visible').count();
  expect(filtered).toBeGreaterThan(0);
  expect(filtered).toBeLessThan(allVisible);
  expect(await page.locator('tbody tr:visible').first().textContent()).toContain('gameplay.');

  await page.fill('#filter', '');
  const realInDom = await page.locator('tbody tr[data-status="real"]').count();
  await page.selectOption('#status', 'real');
  const realRows = await page.locator('tbody tr:visible').count();
  expect(realRows).toBe(realInDom);
  expect(realInDom).toBeGreaterThan(0);

  console.log(`[docs-site] matrix rows=${allVisible} gameplay=${filtered} real=${realRows}`);
  expect(errors, 'docs site must not log errors').toEqual([]);
});

test('docs site filters the API surface and demo manifest', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/dist-docs/api-surface.html', { waitUntil: 'load' });

  await expect(page.locator('article h1')).toHaveText('API surface');
  await expect(page.locator('article')).toContainText('instance_upload_bytes');
  await page.fill('#filter', 'instance_upload_bytes');
  const apiRows = page.locator('tbody tr:visible');
  await expect(apiRows).toHaveCount(1);
  await expect(apiRows.first()).toContainText('instance_upload_bytes');

  await page.goto('/dist-docs/demos.html', { waitUntil: 'load' });
  await expect(page.locator('article h1')).toHaveText('Demos');
  expect(await page.locator('tbody tr').count()).toBeGreaterThan(100);
  const allVisible = await page.locator('tbody tr:visible').count();
  await page.fill('#filter', 'flagship');
  const filtered = await page.locator('tbody tr:visible').count();
  expect(filtered).toBeGreaterThan(0);
  expect(filtered).toBeLessThan(allVisible);

  const href = await page.locator('tbody tr:visible a').first().getAttribute('href');
  expect(href).toContain('../examples/');

  // Open one linked demo through the docs-site server (badge-injected page).
  const target = await page.locator('tbody tr:visible a').first().getAttribute('href');
  await page.goto(`/dist-docs/${target}`, { waitUntil: 'load' });
  expect(await page.title()).not.toBe('');
  expect(await page.locator('canvas').count()).toBeGreaterThan(0);

  console.log(`[docs-site] demo rows=${allVisible} flagship=${filtered} href=${href}`);
  expect(errors, 'docs site must not log errors').toEqual([]);
});
