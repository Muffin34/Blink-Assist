import { describe, expect, it } from 'vitest';
import { caughtMood, dayFeel, gazeOffset, greeting, propFor } from './alive';
import { greetText } from '../../lib/voice';
import { VOICES } from '../../lib/app-voice';
import { isFinal } from './card';

describe('Specs on the card', () => {
  it('gets crosser with each restart', () => {
    expect([1, 2, 3, 7].map(caughtMood)).toEqual(['caught', 'cross', 'sulk', 'sulk']);
  });

  it('says nothing about the day before the third break', () => {
    expect(dayFeel(0, 2)).toBeNull();
    expect(dayFeel(1, 3)).toBe('rough');
    expect(dayFeel(4, 5)).toBe('good');
    expect(dayFeel(4, 6)).toBeNull();
    expect(dayFeel(3, 3)).toBeNull();
  });

  it('greets the first card of the day, then you coming back, then the day', () => {
    expect(greeting('calm', { back: true, dayTaken: 3, dayDue: 4 }, 9)?.text).toBe('Welcome back');
    expect(greeting('calm', { back: true, dayTaken: 0, dayDue: 0 }, 9)?.text).toBe('Good morning');
    expect(greeting('calm', { back: false, dayTaken: 0, dayDue: 0 }, 9)?.text).toBe('Good morning');
    expect(greeting('calm', { back: false, dayTaken: 0, dayDue: 0 }, 14)?.text).toBe('First one today');
    expect(greeting('bestie', { back: false, dayTaken: 1, dayDue: 4 }, 14)).toEqual({ text: 'We skipped a few, huh?', mood: 'sulk' });
    expect(greeting('calm', { back: false, dayTaken: 6, dayDue: 6 }, 14)).toEqual({ text: '6 today. Nice', mood: 'done' });
    expect(greeting('calm', { back: false, dayTaken: 2, dayDue: 3 }, 14)).toBeNull();
  });

  it('keeps every greeting short enough for the status line', () => {
    for (const { id: v } of VOICES) {
      for (const why of ['back', 'morning', 'first', 'good', 'rough'] as const) {
        expect(greetText(v, why, 120).length, `${v} ${why}`).toBeLessThanOrEqual(24);
      }
    }
  });

  it('has the same prop all day and changes it from day to day', () => {
    expect(propFor(new Date(2026, 4, 3, 8))).toBe(propFor(new Date(2026, 4, 3, 23)));
    const week = Array.from({ length: 14 }, (_, i) => propFor(new Date(2026, 4, 3 + i)));
    expect(new Set(week).size).toBeGreaterThan(2);
  });

  it('moves the eyes a little toward the pointer, and back without one', () => {
    expect(gazeOffset(null)).toEqual([0, 0]);
    expect(gazeOffset([100, 0])).toEqual([3, 0]);
    expect(gazeOffset([-60, 80])).toEqual([-1.8, 2.4]);
    expect(gazeOffset([500, -500])).toEqual([3, -3]);
  });

  it('bounces the countdown only in the last three seconds of a running eye break', () => {
    const s = { phase: 'run' as const, paused: false, kind: 'eyes' as const, breakMs: 20_000 };
    expect(isFinal({ ...s, remainingMs: 3000 })).toBe(true);
    expect(isFinal({ ...s, remainingMs: 3001 })).toBe(false);
    expect(isFinal({ ...s, remainingMs: 2000, paused: true })).toBe(false);
    expect(isFinal({ ...s, remainingMs: 2000, kind: 'standup' })).toBe(false);
    expect(isFinal({ ...s, breakMs: 3000, remainingMs: 3000 })).toBe(false);
  });
});
