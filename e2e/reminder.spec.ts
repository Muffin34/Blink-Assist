import { expect, test } from '@playwright/test';

const CARD = '/src/windows/reminder/index.html';
// The calm voice keeps the plain words these tests read.
const CALM = `${CARD}?voice=calm`;

test.beforeEach(async ({ page }) => {
  await page.clock.install();
  await page.goto(CALM);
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

  await page.goto(CALM);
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

test('Specs waves, looks away, and cheers in the Bestie voice by default', async ({ page }) => {
  await page.goto(CARD);
  await expect(page.locator('#mascot svg.specs--hello')).toBeVisible();
  await page.clock.runFor(2_000);
  await expect(page.locator('#mascot svg.specs--away')).toBeVisible();
  await expect(page.locator('#prompt')).toContainText('Blink slowly');
  await page.clock.runFor(20_000);
  await expect(page.locator('#pill-specs svg.specs--done')).toBeVisible();
  await expect(page.locator('#pill-text')).toHaveText('Ate that. Next one in 20 minutes.');
});

test('late at night the hills go dark and Specs wears his nightcap; the ring breathes', async ({ page }) => {
  await page.goto(`${CARD}?hour=23&month=11&breathing`);
  await expect(page.locator('#card')).toHaveAttribute('data-tod', 'night');
  await expect(page.locator('#card')).toHaveClass(/snow/);
  await expect(page.locator('#card')).toHaveClass(/breathing/);
  await expect(page.locator('#status')).toHaveText('Breathe in');
  await page.clock.runFor(4_500);
  await expect(page.locator('#status')).toHaveText('Breathe out');
});
