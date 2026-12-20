import { describe, expect, it } from 'vitest';
import { beaten, readSeen, recordLine, recordRows, SEEN_KEY, writeSeen } from './records';

const r = (bestDay: number, bestWeek: number, bestStreak: number) => ({ bestDay, bestWeek, bestStreak });

function memory() {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), m };
}

describe('personal records', () => {
  it('cheer only records that grew past one already seen', () => {
    expect(beaten(null, r(9, 40, 5))).toEqual([]);
    expect(beaten(r(9, 40, 5), r(9, 40, 5))).toEqual([]);
    expect(beaten(r(9, 40, 5), r(10, 41, 5))).toEqual(['bestWeek', 'bestDay']);
    // Nothing beats zero.
    expect(beaten(r(0, 0, 0), r(3, 3, 1))).toEqual([]);
  });

  it('remember what was cheered, and shrug off junk', () => {
    const s = memory();
    expect(readSeen(s)).toBeNull();
    writeSeen(s, r(9, 40, 5));
    expect(readSeen(s)).toEqual(r(9, 40, 5));
    s.m.set(SEEN_KEY, '{oops');
    expect(readSeen(s)).toBeNull();
    s.m.set(SEEN_KEY, '{"bestDay":-3,"bestWeek":"x","bestStreak":2.7}');
    expect(readSeen(s)).toEqual(r(0, 0, 2));
    expect(readSeen(null)).toBeNull();
  });

  it('say the record in each voice, and list them', () => {
    expect(recordLine('calm', 'bestWeek', r(9, 64, 5))).toBe('New record! Best week ever: 64 breaks taken. Well done.');
    expect(recordLine('bestie', 'bestStreak', r(9, 64, 1))).toContain('1 day.');
    for (const v of ['calm', 'bestie', 'unhinged'] as const) expect(recordLine(v, 'bestDay', r(12, 0, 0)).length).toBeLessThanOrEqual(90);
    expect(recordRows(r(1, 30, 2)).map((x) => x.value)).toEqual(['1 break', '30 breaks', '2 days']);
  });
});
