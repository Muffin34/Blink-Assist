import { describe, expect, it } from 'vitest';
import { beaten, cheer, periodKey, readSeen, recordLine, recordRows, SEEN_KEY, settle, writeSeen, type Seen } from './records';

const r = (bestDay: number, bestWeek: number, bestStreak: number) => ({ bestDay, bestWeek, bestStreak });
const seen = (bestDay: number, bestWeek: number, bestStreak: number): Seen => ({ ...r(bestDay, bestWeek, bestStreak), quiet: {} });
// Wednesday 16 December 2026, and the days after.
const wed = new Date(2026, 11, 16, 15);
const thu = new Date(2026, 11, 17, 9);
const nextMon = new Date(2026, 11, 21, 9);

function memory() {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), m };
}

describe('personal records', () => {
  it('cheer only records that grew past one already seen', () => {
    expect(beaten(null, r(9, 40, 5), wed)).toEqual([]);
    expect(beaten(seen(9, 40, 5), r(9, 40, 5), wed)).toEqual([]);
    expect(beaten(seen(9, 40, 5), r(10, 41, 5), wed)).toEqual(['bestWeek', 'bestDay']);
    // Nothing beats zero.
    expect(beaten(seen(0, 0, 0), r(3, 3, 1), wed)).toEqual([]);
  });

  it('cheer a record once a day or week, however often it grows meanwhile', () => {
    expect(periodKey('bestDay', wed)).toBe('2026-12-16');
    expect(periodKey('bestWeek', wed)).toBe('2026-12-14');
    expect(periodKey('bestWeek', new Date(2026, 11, 20, 23))).toBe('2026-12-14');
    let s = cheer(r(10, 41, 5), wed);
    // Two more breaks the same afternoon: quiet, and taken in.
    expect(beaten(s, r(12, 43, 5), wed)).toEqual([]);
    s = settle(s, r(12, 43, 5), wed);
    expect(s.bestDay).toBe(12);
    expect(settle(s, r(12, 43, 5), wed)).toBe(s);
    // Thursday beats Wednesday's 12: a new best day, but the week stays quiet till Monday.
    expect(beaten(s, r(13, 50, 6), thu)).toEqual(['bestDay']);
    // Thursday without a new best day: nothing.
    expect(beaten(s, r(12, 50, 6), thu)).toEqual([]);
    s = settle(s, r(12, 50, 6), thu);
    expect(s.bestWeek).toBe(50);
    // Next week: only beating 50 counts.
    expect(beaten(s, r(12, 50, 7), nextMon)).toEqual(['bestStreak']);
  });

  it('remember what was cheered, and shrug off junk', () => {
    const s = memory();
    expect(readSeen(s)).toBeNull();
    writeSeen(s, cheer(r(9, 40, 5), wed));
    expect(readSeen(s)).toEqual(cheer(r(9, 40, 5), wed));
    s.m.set(SEEN_KEY, '{oops');
    expect(readSeen(s)).toBeNull();
    s.m.set(SEEN_KEY, '{"bestDay":-3,"bestWeek":"x","bestStreak":2.7}');
    expect(readSeen(s)).toEqual(seen(0, 0, 2));
    expect(readSeen(null)).toBeNull();
  });

  it('say the record in each voice, and list them', () => {
    expect(recordLine('calm', 'bestWeek', r(9, 64, 5))).toBe('New record! Best week ever: 64 breaks taken. Well done.');
    expect(recordLine('bestie', 'bestStreak', r(9, 64, 1))).toContain('1 day.');
    for (const v of ['calm', 'bestie', 'unhinged'] as const) expect(recordLine(v, 'bestDay', r(12, 0, 0)).length).toBeLessThanOrEqual(90);
    expect(recordRows(r(1, 30, 2)).map((x) => x.value)).toEqual(['1 break', '30 breaks', '2 days']);
  });
});
