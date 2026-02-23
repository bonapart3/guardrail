import { test, expect } from '@playwright/test';

test('homepage has title', async ({ page }) => {
  await page.goto('/');

  // Expect a title "to contain" a substring.
  // Update this substring to match the actual title of your Next.js app
  await expect(page).toHaveTitle(/GuardRail/i);
});
