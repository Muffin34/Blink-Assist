import { expect, test, type Page } from '@playwright/test';

const APP = '/src/windows/app/index.html';

// The app's Content-Security-Policy blocks style attributes, so none may appear.
async function noStyleAttributes(page: Page) {
  expect(await page.evaluate(() => document.querySelectorAll('[style]').length)).toBe(0);
}

test('Today shows the timeline, totals and this week', async ({ page }) => {
  await page.goto(APP);
  await expect(page.getByRole('heading', { name: 'Today' })).toBeVisible();
  await expect(page.getByText('Next break in')).toContainText('8 min');
  await expect(page.getByRole('img', { name: /breaks taken/ })).toBeVisible();
  await expect(page.getByText('breaks taken', { exact: true })).toBeVisible();
  await expect(page.getByText('streak of good days')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'This week' })).toBeVisible();
  await noStyleAttributes(page);
});

test('History shows five weeks and saves a CSV', async ({ page }) => {
  await page.goto(`${APP}#history`);
  await expect(page.getByRole('heading', { name: 'History' })).toBeVisible();
  await expect(page.getByRole('listitem').filter({ hasText: /%/ }).first()).toBeVisible();
  expect(await page.locator('.cell').count()).toBe(35);
  await expect(page.locator('.cell.today')).toHaveCount(1);
  await expect(page.getByText('breaks taken, on average')).toBeVisible();
  await page.getByRole('button', { name: 'Save as CSV' }).click();
  await expect(page.getByText('Saved as blink-assist-history.csv.')).toBeVisible();
  await noStyleAttributes(page);
});

test('the side bar switches pages', async ({ page }) => {
  await page.goto(APP);
  await page.getByRole('button', { name: 'History' }).click();
  await expect(page.getByRole('heading', { name: 'History' })).toBeVisible();
  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible();
});

test('Settings refuses out-of-range numbers and saves good ones', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  const interval = page.getByLabel('Remind me after');
  await interval.fill('200');
  await interval.press('Tab');
  await expect(page.getByText('Choose a whole number from 5 to 120.')).toBeVisible();
  await expect(interval).toHaveAttribute('aria-invalid', 'true');

  await interval.fill('25');
  await interval.press('Tab');
  await expect(page.getByText('Choose a whole number from 5 to 120.')).toBeHidden();
  await expect(page.getByText('Starts the 25 minutes over')).toBeVisible();

  await page.getByRole('button', { name: 'Restore 20-20-20 defaults' }).click();
  await expect(page.getByText('Back to 20-20-20.')).toBeVisible();
  await expect(interval).toHaveValue('20');
  await noStyleAttributes(page);
});

test('switches flip and the Appearance choice drives Day and Night', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  const sounds = page.getByRole('switch', { name: 'Sounds' });
  await expect(sounds).toHaveAttribute('aria-checked', 'true');
  await sounds.click();
  await expect(sounds).toHaveAttribute('aria-checked', 'false');

  await page.getByLabel('Appearance').selectOption('night');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'night');
  // The title-bar switch is the same setting.
  await page.getByRole('button', { name: 'Day', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'day');
  await expect(page.getByLabel('Appearance')).toHaveValue('day');

  await page.getByLabel('Appearance').selectOption('scheduled');
  await expect(page.getByLabel('Night starts')).toHaveValue('19:00');
  await expect(page.getByLabel('Night ends')).toHaveValue('07:00');
});

test('Play test sound plays at once and says where to look if it is not heard', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  const play = page.getByRole('button', { name: 'Play test sound' });
  await play.click();
  await expect(page.getByRole('status').filter({ hasText: 'Volume mixer' })).toBeVisible();
  // With Sounds off the button still plays, and says reminders stay silent.
  await page.getByRole('switch', { name: 'Sounds' }).click();
  await expect(page.getByText('Sounds are off, so reminders stay silent.')).toBeVisible();
});

test('The volume starts quiet and is kept when changed', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  const slider = page.getByRole('slider', { name: 'Volume' });
  await expect(slider).toHaveValue('35');
  await expect(page.getByText('35% · this app only')).toBeVisible();
  await slider.focus();
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowRight');
  await expect(slider).toHaveValue('50');
  await expect(page.getByText('50% · this app only')).toBeVisible();
  // Away to Today and back: the saved volume is still there.
  await page.getByRole('button', { name: 'Today' }).click();
  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(page.getByRole('slider', { name: 'Volume' })).toHaveValue('50');
  await page.getByRole('slider', { name: 'Volume' }).fill('0');
  await expect(page.getByText('Silent · this app only')).toBeVisible();
});

test('Match Windows follows the system setting', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto(APP);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'night');
});

test('deleting history asks first, then empties every page', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  const confirm = page.getByRole('alertdialog');
  await expect(confirm).toContainText("This can't be undone.");
  await confirm.getByRole('button', { name: 'Cancel' }).click();
  await expect(confirm).toBeHidden();

  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('button', { name: 'Delete everything' }).click();
  await expect(page.getByText('All history is deleted.')).toBeVisible();

  await page.getByRole('button', { name: 'Today' }).click();
  await expect(page.getByText(/No breaks yet today/)).toBeVisible();
  await page.getByRole('button', { name: 'History' }).click();
  await expect(page.getByText(/Nothing here yet/)).toBeVisible();
});

test('a first run shows empty states, not made-up numbers', async ({ page }) => {
  await page.goto(`${APP}?fresh`);
  await expect(page.getByText(/No breaks yet today/)).toBeVisible();
  await expect(page.getByText('breaks taken', { exact: true })).toBeHidden();
});

test('the Welcome window explains the app and can show a reminder', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 500 });
  await page.goto(`${APP}?fresh#welcome`);
  await expect(page.getByRole('heading', { name: 'Blink Assist is running' })).toBeVisible();
  await expect(page.getByText('After every 20 minutes at the screen')).toBeVisible();
  const startup = page.getByRole('switch', { name: 'Start with Windows' });
  await expect(startup).toHaveAttribute('aria-checked', 'true');
  await startup.click();
  await expect(startup).toHaveAttribute('aria-checked', 'false');
  await page.getByRole('button', { name: 'Show me a reminder' }).click();
  await expect(page.getByText('A reminder is on its way')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Got it' })).toBeEnabled();
  // Only the Welcome is shown: no side bar.
  await expect(page.getByRole('navigation')).toHaveCount(0);
  await noStyleAttributes(page);
});

test('a shorter history asks before deleting old days', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  const keep = page.getByLabel('Keep history for');
  await keep.selectOption('90d');
  const ask = page.getByRole('alertdialog');
  await expect(ask).toContainText('older than 90 days will be deleted now');
  await expect(keep).toHaveValue('1y');
  // Focus starts on the safe choice, and Cancel returns it to the list.
  await expect(ask.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(ask).toBeHidden();
  await expect(keep).toBeFocused();
  await expect(keep).toHaveValue('1y');

  await keep.selectOption('90d');
  await page.getByRole('button', { name: 'Keep 90 days' }).click();
  await expect(keep).toHaveValue('90d');
  // Longer needs no question.
  await keep.selectOption('forever');
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  await expect(keep).toHaveValue('forever');
});

test('the delete confirmation takes focus and gives it back', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Delete', exact: true })).toBeFocused();
});

test('night hours need different start and end times', async ({ page }) => {
  await page.goto(`${APP}#settings`);
  await page.getByLabel('Appearance').selectOption('scheduled');
  await page.getByLabel('Night ends').fill('19:00');
  await page.getByLabel('Night ends').blur();
  await expect(page.getByText('Night needs different start and end times.')).toBeVisible();
  await expect(page.getByLabel('Night ends')).toHaveAttribute('aria-invalid', 'true');
});

test('missed breaks and days without breaks have their own legend entries', async ({ page }) => {
  await page.goto(APP);
  await expect(page.getByText('Missed, card ignored')).toBeVisible();
  await page.goto(`${APP}?p=h#history`);
  await expect(page.getByText('No breaks due')).toBeVisible();
  await expect(page.locator('.cell.quiet')).toHaveCount(1);
});

test('checking for updates happens only on click and says what it found', async ({ page }) => {
  await page.goto('/src/windows/app/index.html#settings');
  await expect(page.getByText(/^Version \d+\.\d+\.\d+/)).toBeVisible();
  await expect(page.getByText('Checks only when you click.', { exact: false })).toBeVisible();
  await page.getByRole('button', { name: 'Check for updates' }).click();
  await expect(page.getByText('You have the latest version.')).toBeVisible();
});

test('Specs greets you on Today with a streak flame', async ({ page }) => {
  await page.goto(APP);
  await expect(page.locator('.hello svg.specs')).toBeVisible();
  await expect(page.locator('.bubble')).toContainText('4-day streak');
  await expect(page.getByRole('img', { name: 'Streak, kept by this week\u2019s free miss' })).toBeVisible();
});

test('the Specs page dresses him up with what is unlocked, and shows badges', async ({ page }) => {
  await page.goto(APP);
  await page.getByRole('button', { name: 'Specs', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Specs', level: 1 })).toBeVisible();
  // A 9-day best streak: the beanie is unlocked, the scarf is not.
  const beanie = page.getByRole('button', { name: /^Beanie/ });
  await expect(beanie).toHaveAttribute('aria-pressed', 'false');
  await beanie.click();
  await expect(beanie).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('button', { name: /^Scarf/ })).toBeDisabled();
  await expect(page.getByRole('img', { name: 'Specs in his room, wearing your picks' })).toBeVisible();
  await expect(page.getByRole('heading', { name: /Badges 7 of 14/ })).toBeVisible();
  await noStyleAttributes(page);
  // The beanie is saved, so the card would show it too.
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Specs', exact: true }).click();
  await expect(page.getByRole('button', { name: /^Beanie/ })).toHaveAttribute('aria-pressed', 'true');
});

test('your week, wrapped, can be saved as an image', async ({ page }) => {
  await page.goto(APP);
  await page.getByRole('button', { name: 'Specs', exact: true }).click();
  await page.getByRole('button', { name: 'Your week, wrapped' }).click();
  const dialog = page.getByRole('dialog', { name: 'Your week, wrapped' });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('24 min spent looking away');
  await expect(dialog).toContainText('Wednesday best day, 14 breaks taken');
  await expect(dialog).toContainText('1 h 44 min longest stretch without a break');
  await noStyleAttributes(page);
  await dialog.getByRole('button', { name: 'Save image' }).click();
  await expect(dialog.getByRole('status')).toHaveText('Saved as blink-assist-wrapped.png.');
  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect(dialog).toBeHidden();
});

test('voice, breathing guide and the break shortcut are settings', async ({ page }) => {
  await page.goto(APP);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByLabel('Voice')).toHaveValue('bestie');
  await page.getByLabel('Voice').selectOption('unhinged');
  await expect(page.getByText('\u201cScreen jail break. Go go go.\u201d')).toBeVisible();
  const breathing = page.getByRole('switch', { name: 'Breathing guide' });
  await breathing.click();
  await expect(breathing).toHaveAttribute('aria-checked', 'true');

  const keys = page.getByRole('button', { name: /Take a break now/ });
  await expect(keys).toContainText('Ctrl+Alt+Shift+B');
  await keys.click();
  await expect(keys).toContainText('Press keys');
  await page.keyboard.press('Shift+K');
  await expect(page.getByText('Hold Ctrl or Alt')).toBeVisible();
  // Ctrl+Alt is AltGr on many keyboards, so with a letter it needs Shift.
  await page.keyboard.press('Control+Alt+K');
  await expect(page.getByText('hold Shift too')).toBeVisible();
  await page.keyboard.press('Control+Alt+Shift+K');
  await expect(keys).toContainText('Ctrl+Alt+Shift+K');
  await page.getByRole('button', { name: 'Turn off' }).click();
  await expect(keys).toContainText('Set shortcut');
});

test('a beaten record gets a cheer once, and Specs lists the records', async ({ page }) => {
  await page.addInitScript(() => {
    if (!sessionStorage.getItem('seeded')) {
      sessionStorage.setItem('seeded', '1');
      localStorage.setItem('blink-assist.records', JSON.stringify({ bestDay: 14, bestWeek: 71, bestStreak: 9 }));
    }
  });
  await page.goto(`${APP}?record`);
  const cheer = page.getByRole('status').filter({ hasText: 'New record!' });
  await expect(cheer).toContainText('Best week ever: 75 breaks taken.');
  await page.getByRole('button', { name: 'Nice!' }).click();
  await expect(cheer).toBeHidden();
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Today' })).toBeVisible();
  await expect(page.getByText('New record!')).toBeHidden();
  await page.getByRole('button', { name: 'Specs', exact: true }).click();
  const records = page.getByRole('definition');
  await expect(records.filter({ hasText: '75 breaks' })).toBeVisible();
  await expect(records.filter({ hasText: '14 breaks' })).toBeVisible();
});

test('the first look at records cheers nothing', async ({ page }) => {
  await page.goto(`${APP}?record`);
  await expect(page.getByRole('heading', { name: 'Today' })).toBeVisible();
  await expect(page.locator('.bubble')).toBeVisible();
  await expect(page.getByText('New record!')).toBeHidden();
});

test("Specs' room fills up as breaks add up", async ({ page }) => {
  await page.goto(`${APP}#specs`);
  await expect(page.getByText('188 more breaks')).toBeVisible();
  await expect(page.locator('.room .lamp')).toHaveCount(1);
  await expect(page.locator('.room .shelf')).toHaveCount(0);
  await page.goto(`${APP}?taken=1200#specs`);
  await expect(page.getByText('His room is all done. Cozy.')).toBeVisible();
  await expect(page.locator('.room .monstera')).toHaveCount(1);
  await noStyleAttributes(page);
});

test('Specs answers a poke, and the things in his room can be used', async ({ page }) => {
  await page.goto(`${APP}#specs`);
  await page.getByRole('button', { name: 'Poke Specs' }).click();
  await expect(page.locator('.said')).toHaveText('Hehe, stop!');
  const lamp = page.getByRole('button', { name: 'Turn the lamp off' });
  await lamp.click();
  await expect(page.locator('.said')).toHaveText('Lights off. Cozy.');
  await expect(page.locator('.room .dim')).toHaveCount(1);
  await page.getByRole('button', { name: 'Turn the lamp on' }).press('Enter');
  await expect(page.locator('.room .dim')).toHaveCount(0);
  await page.getByRole('button', { name: 'Read the eye chart' }).click();
  await expect(page.locator('.said')).toHaveText('E. F P. T O Z. Perfect score.');
  await noStyleAttributes(page);
});

test('badges are stickers on his board, and a new one lands with a cheer once', async ({ page }) => {
  await page.goto(`${APP}#specs`);
  const stickers = page.locator('.board .sticker');
  await expect(stickers.first()).toBeVisible();
  const count = await stickers.count();
  // The first look notes what is there and cheers nothing.
  await expect(page.locator('.said')).toBeHidden();
  // Forget the last one, as if it was just earned.
  await page.evaluate(() => {
    const seen: string[] = JSON.parse(localStorage.getItem('blink.stickers.v1')!);
    localStorage.setItem('blink.stickers.v1', JSON.stringify(seen.slice(0, -1)));
  });
  await page.reload();
  await expect(page.locator('.said')).toContainText('New sticker:');
  await expect(page.locator('.board .sticker.fresh')).toHaveCount(1);
  await expect(stickers).toHaveCount(count);
  await page.reload();
  await expect(page.locator('.board .sticker').first()).toBeVisible();
  await expect(page.locator('.said')).toBeHidden();
});

test('Specs stands on the Today timeline at now', async ({ page }) => {
  await page.goto(APP);
  await expect(page.locator('.timeline .now-specs svg')).toHaveCount(1);
  await noStyleAttributes(page);
});

