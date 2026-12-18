import { describe, expect, it } from 'vitest';
import { app, loadSettings, save } from './store.svelte';

describe('settings store', () => {
  it('keeps both of two quick changes', async () => {
    await loadSettings();
    const a = save({ sounds: false });
    const b = save({ appearance: 'night' });
    expect(await Promise.all([a, b])).toEqual([null, null]);
    expect(app.settings?.sounds).toBe(false);
    expect(app.settings?.appearance).toBe('night');
  });

  it('reports a refused value and keeps going', async () => {
    await loadSettings();
    const bad = save({ intervalMin: 500 });
    const good = save({ snoozeMin: 7 });
    expect(await bad).toMatch(/between 5 and 120/);
    expect(await good).toBe(null);
    expect(app.settings?.intervalMin).toBe(20);
    expect(app.settings?.snoozeMin).toBe(7);
  });
});
