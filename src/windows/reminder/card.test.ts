import { restartText } from '../../lib/voice';
import { propFor } from './alive';
import { describe, expect, it } from 'vitest';
import { HELLO_MS, withBlink, moodFor, newLook, pillText, progress, secondsLeft, themeFor, timeOfDay } from './card';

describe('reminder card', () => {
  it('rounds seconds up', () => {
    expect(secondsLeft(20_000)).toBe(20);
    expect(secondsLeft(19_001)).toBe(20);
    expect(secondsLeft(1)).toBe(1);
    expect(secondsLeft(0)).toBe(0);
  });

  it('fills from 0 to 1 as the countdown runs', () => {
    expect(progress({ remainingMs: 20_000, breakMs: 20_000 })).toBe(0);
    expect(progress({ remainingMs: 5_000, breakMs: 20_000 })).toBe(0.75);
    expect(progress({ remainingMs: 0, breakMs: 20_000 })).toBe(1);
    expect(progress({ remainingMs: 0, breakMs: 0 })).toBe(1);
  });

  it('says what happens next', () => {
    expect(pillText('taken', 20)).toBe('Break taken. Next one in 20 minutes.');
    expect(pillText('snoozed', 5)).toBe('Snoozed. Back in 5 minutes.');
    expect(pillText('skipped', 1)).toBe('Skipped. Next one in 1 minute.');
  });

  it('says it in the chosen voice', () => {
    expect(pillText('taken', 20, 'bestie')).toBe('Ate that. Next one in 20 minutes.');
  });

  it('has Specs wave, look away, peek and react', () => {
    const run = { phase: 'run' as const, paused: false, outcome: null };
    expect(moodFor(run, 0)).toBe('hello');
    expect(moodFor(run, HELLO_MS)).toBe('away');
    expect(moodFor({ ...run, paused: true }, 5000)).toBe('peek');
    expect(moodFor({ phase: 'done', paused: false, outcome: 'taken' }, 0)).toBe('done');
    expect(moodFor({ phase: 'done', paused: false, outcome: 'skipped' }, 0)).toBe('skip');
    expect(moodFor({ phase: 'done', paused: false, outcome: 'snoozed' }, 0)).toBe('snooze');
  });

  it('follows the time of day', () => {
    expect([4, 5, 9, 10, 16, 17, 20, 21, 0].map(timeOfDay)).toEqual([
      'night', 'morning', 'morning', 'day', 'day', 'evening', 'evening', 'night', 'night',
    ]);
    const look = newLook(new Date(2026, 11, 24, 22, 5), () => 0.5);
    expect(look).toEqual({ r1: 0.5, r2: 0.5, hour: 22, month: 11, shownAt: null, breathFrom: null, number: 0, restarts: 0, caughtAt: null, prop: propFor(new Date(2026, 11, 24)), greet: undefined });
  });

  it('follows the Appearance setting, or Windows when it says nothing', () => {
    expect(themeFor(true, false)).toBe('night');
    expect(themeFor(false, true)).toBe('day');
    expect(themeFor(null, true)).toBe('night');
    expect(themeFor(null, false)).toBe('day');
  });

  it('says the countdown started again, short enough to share a line with the buttons', () => {
    expect(restartText('calm', 1, 20)).toBe('Moved. Back to 20s');
    expect(restartText('bestie', 1, 20)).toBe('Caught you. Back to 20');
    expect(restartText('unhinged', 2, 30)).toBe('Again?? 30 more');
    expect(restartText('unhinged', 3, 20)).toBe('UNBELIEVABLE. 20');
    expect(restartText('calm', 9, 20)).toBe('Sigh. 20s again');
    for (const v of ['calm', 'bestie', 'unhinged'] as const) {
      for (const n of [1, 2, 3]) expect(restartText(v, n, 120).length).toBeLessThanOrEqual(24);
    }
  });

  it('asks for blinks once', () => {
    expect(withBlink('Look at the far wall and blink slowly five times.')).toBe('Look at the far wall and blink slowly five times.');
    expect(withBlink('Find the farthest thing.')).toBe('Find the farthest thing. Blink slowly a few times.');
  });
});
