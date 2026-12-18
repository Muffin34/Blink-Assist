import { describe, expect, it } from 'vitest';
import { averages, calendar, share, thisWeek, tier, weekday } from './days';

const day = (taken: number, due: number, screenMinutes = 60) => ({ taken, due, screenMinutes });
const none = { taken: 0, due: 0, screenMinutes: 0 };

describe('days', () => {
  it('rounds the share and bands it like the legend', () => {
    expect(share(day(3, 4))).toBe(75);
    expect(share(none)).toBe(null);
    expect([tier(null), tier(49), tier(50), tier(74), tier(75)]).toEqual([0, 1, 2, 2, 3]);
  });

  it('lays out five Monday-first weeks ending this week', () => {
    // Friday 18 December 2026.
    const today = new Date(2026, 11, 18);
    expect(weekday(today)).toBe(4);
    const days = Array.from({ length: 35 }, (_, i) => (i === 34 ? day(1, 2) : day(4, 4)));
    const cells = calendar(days, today);
    expect(cells).toHaveLength(35);
    expect(cells[0].date.getDay()).toBe(1); // a Monday
    const t = cells.findIndex((c) => c.today);
    expect(cells[t].date.getDate()).toBe(18);
    expect(cells[t].share).toBe(50);
    // Saturday and Sunday are still to come.
    expect(cells.slice(t + 1).every((c) => c.day === null)).toBe(true);
    expect(cells.length - 1 - t).toBe(2);
  });

  it('gives this week with days to come as null', () => {
    const today = new Date(2026, 11, 16); // Wednesday
    const days = [day(1, 4), day(2, 4), day(4, 4)];
    expect(thisWeek(days, today)).toEqual([25, 50, 100, null, null, null, null]);
  });

  it('averages only days that happened, and picks the latest best day', () => {
    const today = new Date(2026, 11, 18);
    const days = Array.from({ length: 35 }, () => none);
    days[33] = day(4, 4, 100);
    days[34] = day(4, 4, 200);
    days[20] = day(1, 2, 0);
    const a = averages(calendar(days, today));
    expect(a.share).toBe(83);
    expect(a.screenMinutes).toBe(150);
    expect(a.best?.date.getDate()).toBe(18);
    expect(averages(calendar(Array(35).fill(none), today))).toEqual({ share: null, screenMinutes: null, best: null });
  });
});
