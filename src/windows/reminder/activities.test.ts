import { describe, expect, it } from 'vitest';
import { duration, linesFor, timeLeft, type CardState } from './card';
import { activityAt, CYCLE, takeCardNumber, COUNT_KEY } from './rotation';
import { FACTS, FACT_ORDER, factAt } from '../../lib/facts';

const base: Pick<CardState, 'breakMs' | 'remainingMs' | 'paused' | 'voice' | 'breathing' | 'kind' | 'heldMinutes'> = {
  breakMs: 20_000,
  remainingMs: 20_000,
  paused: false,
  voice: 'calm',
  breathing: false,
  kind: 'eyes',
  heldMinutes: 0,
};
const look = { r1: 0, r2: 0 };
const at = (elapsed: number) => ({ ...base, remainingMs: base.breakMs - elapsed });

describe('break activities', () => {
  it('alternate with the plain look-away, and stay plain with exercises off', () => {
    expect(CYCLE.filter((_a, i) => i % 2 === 0).every((a) => a === 'look')).toBe(true);
    expect(new Set(CYCLE)).toEqual(new Set(['look', 'blink', 'nearfar', 'eight', 'palm']));
    expect([0, 1, 3, 5, 7, 8, 9].map((n) => activityAt(n, true))).toEqual(['look', 'blink', 'nearfar', 'eight', 'palm', 'look', 'blink']);
    expect([1, 3, 5, 7].map((n) => activityAt(n, false))).toEqual(['look', 'look', 'look', 'look']);
  });

  it('counts the blinks along with Specs', () => {
    expect(linesFor(at(0), 'blink', look, 5000, null).status).toBe('Blink 1 of 10');
    expect(linesFor(at(4100), 'blink', look, 5000, null).status).toBe('Blink 3 of 10');
    expect(linesFor(at(19_999), 'blink', look, 5000, null).status).toBe('Blink 10 of 10');
    expect(linesFor(at(0), 'blink', look, 5000, null).mood).toBe('blink');
    // A short break still gets a few blinks; a paused one says so.
    expect(linesFor({ ...base, breakMs: 5000, remainingMs: 5000 }, 'blink', look, 0, null).status).toBe('Blink 1 of 3');
    expect(linesFor({ ...at(0), paused: true }, 'blink', look, 5000, null).status).toBe('Paused, mouse moved');
  });

  it('switches near and far every 5 seconds, and the 8 halfway', () => {
    expect([0, 5000, 10_000].map((e) => linesFor(at(e), 'nearfar', look, 5000, null).status)).toEqual([
      'Look at your thumb',
      'Now far away',
      'Look at your thumb',
    ]);
    expect(linesFor(at(9000), 'eight', look, 5000, null).status).toBe('Trace it slowly');
    expect(linesFor(at(10_000), 'eight', look, 5000, null).status).toBe('Now the other way');
  });

  it('has Specs cover his eyes for palming and stretch for the stand-up break', () => {
    expect(linesFor(at(0), 'palm', look, 5000, null).mood).toBe('palm');
    const up = linesFor({ ...base, kind: 'standup', breakMs: 120_000, remainingMs: 120_000 }, 'blink', look, 5000, null);
    expect(up.title).toBe('Stand-up break');
    expect(up.mood).toBe('stretch');
  });

  it('says how long you watched after a long fullscreen stretch', () => {
    const l = linesFor({ ...base, heldMinutes: 125 }, 'eight', look, 5000, null);
    expect(l.title).toBe('That was a long one');
    expect(l.prompt).toBe('That was 2 hours 5 minutes without a break. Look far away and blink slowly.');
    expect(linesFor({ ...base, heldMinutes: 29 }, 'look', look, 5000, null).title).not.toBe('That was a long one');
  });

  it('keeps every prompt to about two lines', () => {
    for (const a of ['look', 'blink', 'nearfar', 'eight', 'palm'] as const) {
      for (const r2 of [0, 0.5, 0.99]) expect(linesFor(at(0), a, { r1: 0, r2 }, 5000, null).prompt.length).toBeLessThanOrEqual(80);
    }
  });

  it('shows minutes from a minute up', () => {
    expect(timeLeft(20_000)).toBe('20s');
    expect(timeLeft(59_001)).toBe('1:00');
    expect(timeLeft(105_000)).toBe('1:45');
    expect(duration(45)).toBe('45 minutes');
    expect(duration(60)).toBe('1 hour');
    expect(duration(121)).toBe('2 hours 1 minute');
  });
});

describe('eye facts', () => {
  it('are short enough for two lines and all different', () => {
    for (const f of FACTS) expect(f.length, f).toBeLessThanOrEqual(96);
    expect(new Set(FACTS).size).toBe(FACTS.length);
  });

  it('show every fact once before any repeats', () => {
    expect([...FACT_ORDER].sort((a, b) => a - b)).toEqual(FACTS.map((_, i) => i));
    const first = Array.from({ length: FACTS.length }, (_, n) => factAt(n));
    expect(new Set(first).size).toBe(FACTS.length);
    expect(factAt(FACTS.length)).toBe(factAt(0));
  });

  it('move on by one each card, kept in the window storage', () => {
    const m = new Map<string, string>();
    const store = { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
    expect([takeCardNumber(store), takeCardNumber(store), takeCardNumber(store)]).toEqual([0, 1, 2]);
    m.set(COUNT_KEY, 'junk');
    expect(takeCardNumber(store)).toBe(0);
    expect(takeCardNumber(null, () => 0.5)).toBe(500);
  });
});
