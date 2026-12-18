import { describe, expect, it } from 'vitest';
import { getToday, isTauri } from './index';

describe('api in web mode', () => {
  it('is not Tauri without the Tauri globals', () => {
    expect(isTauri()).toBe(false);
  });

  it('serves today from the mock backend', async () => {
    const today = await getToday();
    expect(today).toEqual({
      breaksTaken: 13,
      breaksDue: 16,
      screenMinutes: 370,
      longestStretchMinutes: 40,
      nextBreakInMinutes: 8,
    });
  });
});
