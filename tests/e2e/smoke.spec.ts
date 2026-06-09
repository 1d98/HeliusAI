import { test } from '@playwright/test';

test('app loads', async ({ page }) => {
  // TODO: M0.T5 — wire to Tauri webdriver and assert document.title === 'HeliusAI'.
  await page.goto('/');
});
