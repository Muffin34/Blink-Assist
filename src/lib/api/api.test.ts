import { describe, expect, it } from 'vitest';
import { isTauri } from '../env';
import { getHistory, getSettings, getToday, setSettings } from './index';
import { DEFAULT_SETTINGS } from './types';

describe('api in web mode', () => {
  it('is not Tauri without the Tauri globals', () => {
    expect(isTauri()).toBe(false);
  });

  it('serves today from the mock backend, with a timeline that matches the totals', async () => {
    const today = await getToday();
    expect(today.breaksTaken).toBeLessThanOrEqual(today.breaksDue);
    expect(today.breaks.filter((b) => b.outcome === 'taken')).toHaveLength(today.breaksTaken);
    expect(today.spans.every(([a, b]) => a < b && b <= 1440)).toBe(true);
  });

  it('serves the asked number of days, today last', async () => {
    expect(await getHistory(35)).toHaveLength(35);
    expect(await getHistory(400).catch(() => 'refused')).toBe('refused');
  });

  it('refuses out-of-range settings like the app does', async () => {
    const { settings } = await getSettings();
    await expect(setSettings({ ...settings, intervalMin: 0 })).rejects.toThrow();
    await expect(setSettings({ ...settings, nightStart: '25:00' })).rejects.toThrow();
    const saved = await setSettings({ ...settings, intervalMin: 30 });
    expect(saved.intervalMin).toBe(30);
    await setSettings(DEFAULT_SETTINGS);
  });
});
