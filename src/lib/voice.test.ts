import { describe, expect, it } from 'vitest';
import { EYE_PROMPTS, cardTitle, eyePrompt, pick, pillText } from './voice';
import { VOICES, greeting } from './app-voice';

describe('voices', () => {
  it('picks from the whole list and never runs off its ends', () => {
    expect(pick([1, 2, 3], 0)).toBe(1);
    expect(pick([1, 2, 3], 0.999)).toBe(3);
    expect(pick([1, 2, 3], 1)).toBe(3);
    expect(pick([1, 2, 3], -1)).toBe(1);
    expect(eyePrompt(0)).toBe(EYE_PROMPTS[0]);
  });

  it('gives every voice a title, pill and greeting', () => {
    for (const { id } of VOICES) {
      expect(cardTitle(id, 0.5).length).toBeGreaterThan(5);
      for (const o of ['taken', 'snoozed', 'skipped'] as const) expect(pillText(id, o, 20)).toContain('20 minutes');
      for (const hour of [2, 8, 14, 19, 23]) {
        const line = greeting(id, { hour, taken: 1, due: 4, streak: 0, fresh: false });
        expect(line.length).toBeGreaterThan(10);
      }
    }
  });

  it('keeps the calm words the app always had', () => {
    expect(pillText('calm', 'taken', 1)).toBe('Break taken. Next one in 1 minute.');
    expect(cardTitle('calm', 0)).toBe('Look at something far away');
  });

  it('cheers a perfect day and a streak, and says hello on a fresh start', () => {
    expect(greeting('bestie', { hour: 14, taken: 6, due: 6, streak: 0, fresh: false })).toContain('6 for 6');
    expect(greeting('unhinged', { hour: 14, taken: 2, due: 5, streak: 4, fresh: false })).toContain('4 days');
    expect(greeting('calm', { hour: 9, taken: 0, due: 0, streak: 0, fresh: true })).toContain('every 20 minutes');
  });
});
