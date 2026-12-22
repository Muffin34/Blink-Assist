import { expect, test } from '@playwright/test';

// Card 0 is the plain look-away; later cards rotate through the exercises.
const CARD = '/src/windows/reminder/index.html?card=0';
// The calm voice keeps the plain words these tests read.
const CALM = `${CARD}&voice=calm`;
const cardNo = (n: number, q = '') => `/src/windows/reminder/index.html?card=${n}&voice=calm${q}`;

test.beforeEach(async ({ page }) => {
  await page.clock.install();
  await page.goto(CALM);
  // The first render, not the static "20s" in the page.
  await expect(page.locator('#card')).toHaveAttribute('data-activity', 'look');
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

test('with strict breaks off, moving the mouse pauses the countdown', async ({ page }) => {
  await page.goto(`${CALM}&strict=0`);
  await expect(page.locator('#card')).toHaveAttribute('data-activity', 'look');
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

const wiggle = async (page: import('@playwright/test').Page, ms: number) => {
  for (let t = 0; t < ms; t += 250) {
    await page.mouse.move(20 + (t % 2000) / 10, 40);
    await page.clock.runFor(250);
  }
};

test('strict: input in the first 5 seconds only pauses', async ({ page }) => {
  await wiggle(page, 4_000);
  await expect(page.locator('#status')).toHaveText('Paused, mouse moved');
  await expect(page.locator('#left')).toHaveText('20s');
  await page.clock.runFor(3_000);
  await expect(page.locator('#status')).toHaveText('Keep looking');
  await expect(page.locator('#card')).not.toHaveClass(/caught/);
});

test('strict: touching the mouse later starts the 20 seconds again, and Specs catches you', async ({ page }) => {
  await page.clock.runFor(8_000);
  await expect(page.locator('#left')).toHaveText('12s');
  await wiggle(page, 3_000);
  await expect(page.locator('#left')).toHaveText('20s');
  await expect(page.locator('#status')).toHaveText('Moved. Back to 20s');
  await expect(page.locator('#card')).toHaveClass(/caught/);
  await expect(page.locator('#mascot svg')).toHaveClass(/specs--caught/);
  // Hands off: the countdown runs from 20, and Specs goes back to looking away.
  await page.clock.runFor(4_000);
  await expect(page.locator('#card')).not.toHaveClass(/caught/);
  await expect(page.locator('#status')).toHaveText('Keep looking');
  await page.clock.runFor(18_000);
  await expect(page.locator('#pill-text')).toHaveText('Break taken. Next one in 20 minutes.');
});

test('strict: the card gives up two minutes after it appeared', async ({ page }) => {
  for (let i = 0; i < 25; i++) {
    await wiggle(page, 1_000);
    await page.clock.runFor(4_000);
  }
  await expect(page.locator('#card')).toBeHidden();
  await expect(page.locator('#pill')).toBeHidden();
});

test('strict breaks leave the stand-up break alone', async ({ page }) => {
  await page.goto('/src/windows/reminder/index.html?standup&voice=calm');
  await page.clock.runFor(10_000);
  await wiggle(page, 2_000);
  await expect(page.locator('#left')).not.toHaveText('2:00');
  await expect(page.locator('#card')).not.toHaveClass(/caught/);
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
  await page.goto(`${CARD}&theme=day`);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'day');
  await expect(page.getByRole('button', { name: 'Snooze 5 min' })).toBeVisible();
});

test('Specs waves, looks away, and cheers in the Bestie voice by default', async ({ page }) => {
  await page.goto(CARD);
  await expect(page.locator('#mascot svg.specs--hello')).toBeVisible();
  await page.clock.runFor(2_000);
  await expect(page.locator('#mascot svg.specs--away')).toBeVisible();
  await expect(page.locator('#prompt')).toContainText(/blink slowly/i);
  await page.clock.runFor(20_000);
  await expect(page.locator('#pill-specs svg.specs--done')).toBeVisible();
  await expect(page.locator('#pill-text')).toHaveText('Ate that. Next one in 20 minutes.');
});

test('late at night the hills go dark and Specs wears his nightcap; the ring breathes', async ({ page }) => {
  await page.goto(`${CARD}&hour=23&month=11&breathing`);
  await expect(page.locator('#card')).toHaveAttribute('data-tod', 'night');
  await expect(page.locator('#card')).toHaveClass(/snow/);
  await expect(page.locator('#card')).toHaveClass(/breathing/);
  await expect(page.locator('#status')).toHaveText('Breathe in');
  await page.clock.runFor(4_500);
  await expect(page.locator('#status')).toHaveText('Breathe out');
});

test('card 1 is blink-along: Specs blinks and counts with you', async ({ page }) => {
  await page.goto(cardNo(1));
  await expect(page.locator('#title')).toHaveText('Blink with Specs');
  await expect(page.locator('#card')).toHaveAttribute('data-activity', 'blink');
  await page.clock.runFor(1_500);
  await expect(page.locator('#mascot svg.specs--blink')).toBeVisible();
  await expect(page.locator('#status')).toHaveText(/^Blink \d+ of \d+$/);
});

test('palming covers Specs’ eyes, and the eye fact shows unless turned off', async ({ page }) => {
  await page.goto(cardNo(7));
  await expect(page.locator('#title')).toHaveText('Palming');
  await page.clock.runFor(2_500);
  await expect(page.locator('#mascot svg .sp-hands')).toBeVisible();
  await expect(page.locator('#fact')).toBeVisible();
  await expect(page.locator('#fact-text')).not.toBeEmpty();
  await page.goto(`${CALM}&facts=0`);
  await expect(page.locator('#fact')).toBeHidden();
});

test('with exercises off every card is the plain look-away', async ({ page }) => {
  await page.goto(cardNo(3, '&exercises=0'));
  await expect(page.locator('#card')).toHaveAttribute('data-activity', 'look');
});

test('the stand-up break and the card after a long movie', async ({ page }) => {
  await page.goto(`${CALM}&standup`);
  await expect(page.locator('#title')).toHaveText('Stand-up break');
  await expect(page.locator('#left')).toHaveText('2:00');
  await page.goto(`${CALM}&held=125`);
  await expect(page.locator('#title')).toHaveText('That was a long one');
  await expect(page.locator('#prompt')).toContainText('2 hours 5 minutes');
});

test('Specs gets crosser with each restart, and his eyes follow the mouse', async ({ page }) => {
  await page.clock.runFor(6_000);
  const caught = async (n: number, mood: string, words: string) => {
    await wiggle(page, 1_500);
    await expect(page.locator('#status')).toHaveText(words);
    await expect(page.locator('#mascot svg')).toHaveClass(new RegExp(`specs--${mood}`));
    // The mouse is to the right of Specs: his eyes look that way.
    const gx = await page.locator('#mascot').evaluate((el) => parseFloat(getComputedStyle(el).getPropertyValue('--gx')));
    expect(gx, `restart ${n}`).toBeGreaterThan(0);
    await page.clock.runFor(3_000);
  };
  await caught(1, 'caught', 'Moved. Back to 20s');
  await caught(2, 'cross', 'Starting over: 20s');
  await caught(3, 'sulk', 'Sigh. 20s again');
  // Hands off: the eyes come back.
  await expect(page.locator('#mascot')).toHaveCSS('--gx', '0px');
});

test('Specs says hello after time away, then gets on with the break', async ({ page }) => {
  await page.goto(`${CALM}&back`);
  await expect(page.locator('#status')).toHaveText('Welcome back');
  await page.clock.runFor(5_000);
  await expect(page.locator('#status')).toHaveText('Keep looking');
});

test('a rough day: Specs arrives a bit sad', async ({ page }) => {
  await page.goto(`${CARD}&voice=bestie&taken=1&due=5`);
  await expect(page.locator('#status')).toHaveText('We skipped a few, huh?');
  await page.clock.runFor(2_000);
  await expect(page.locator('#mascot svg')).toHaveClass(/specs--sulk/);
});

test('the last three seconds bounce, and a taken break ends in confetti', async ({ page }) => {
  await page.clock.runFor(16_000);
  await expect(page.locator('#card')).not.toHaveClass(/final/);
  await page.clock.runFor(1_500);
  await expect(page.locator('#card')).toHaveClass(/final/);
  await page.clock.runFor(4_000);
  await expect(page.locator('#pill')).toHaveAttribute('data-outcome', 'taken');
  await expect(page.locator('#pill .confetti i')).toHaveCount(8);
});
