import { expect, test } from '@playwright/test';

const CARD = '/src/windows/reminder/index.html';

test.beforeEach(async ({ page }) => {
  await page.clock.install();
  await page.goto(CARD);
});

test('counts down and ends with "Break taken"', async ({ page }) => {
  await expect(page.locator('#left')).toHaveText('20s');
  await page.clock.runFor(5_000);
  await expect(page.locator('#left')).toHaveText('15s');
  await expect(page.locator('#status')).toHaveText('Keep looking');
  await page.clock.runFor(16_000);
  await expect(page.locator('#pill')).toBeVisible();
  await expect(page.locator('#pill-text')).toHaveText('Break taken. Next one in 20 minutes.');
  await expect(page.locator('#card')).toBeHidden();
});

test('moving the mouse pauses the countdown', async ({ page }) => {
  await page.clock.runFor(2_000);
  await expect(page.locator('#left')).toHaveText('18s');
  for (let i = 0; i < 12; i++) {
    await page.mouse.move(20 + i * 10, 40);
    await page.clock.runFor(500);
  }
  await expect(page.locator('#status')).toHaveText('Paused, mouse moved');
  await expect(page.locator('#left')).toHaveText('18s');
  await page.clock.runFor(2_000);
  await expect(page.locator('#status')).toHaveText('Keep looking');
});

test('snooze and skip say when the next card comes', async ({ page }) => {
  await page.getByRole('button', { name: 'Snooze 5 min' }).click();
  await expect(page.locator('#pill-text')).toHaveText('Snoozed. Back in 5 minutes.');

  await page.goto(CARD);
  await page.getByRole('button', { name: 'Skip' }).click();
  await expect(page.locator('#pill-text')).toHaveText('Skipped. Next one in 20 minutes.');
});

test('follows the Windows dark setting', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto(CARD);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'night');
});

test('the Appearance setting overrides Windows, and Snooze shows its length', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto(`${CARD}?theme=day`);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'day');
  await expect(page.getByRole('button', { name: 'Snooze 5 min' })).toBeVisible();
});
