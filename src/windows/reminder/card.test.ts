import { describe, expect, it } from 'vitest';
import { pillText, progress, secondsLeft, startsCard, themeFor, type CardState } from './card';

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

  it('follows the Appearance setting, or Windows when it says nothing', () => {
    expect(themeFor(true, false)).toBe('night');
    expect(themeFor(false, true)).toBe('day');
    expect(themeFor(null, true)).toBe('night');
    expect(themeFor(null, false)).toBe('day');
  });

  it('chimes once per card, not on every tick', () => {
    const run: CardState = {
      phase: 'run', remainingMs: 20_000, breakMs: 20_000, paused: false, outcome: null,
      nextMinutes: 20, snoozeMinutes: 5, night: null, chime: true,
    };
    const done: CardState = { ...run, phase: 'done', outcome: 'taken' };
    expect(startsCard(null, run)).toBe(true);
    expect(startsCard(run, { ...run, remainingMs: 19_000 })).toBe(false);
    expect(startsCard(done, run)).toBe(true);
    expect(startsCard(run, done)).toBe(false);
  });
});
