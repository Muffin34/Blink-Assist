import { describe, expect, it } from 'vitest';
import { hourLabel, timelineRange } from './timeline';

describe('timeline', () => {
  it('shows 8 am to 6 pm on an ordinary day', () => {
    expect(timelineRange([[520, 970]], [], 700)).toEqual({ from: 480, to: 1080, step: 60 });
  });

  it('widens to whole hours for early, late and now', () => {
    expect(timelineRange([[410, 500]], [], 1000)).toEqual({ from: 360, to: 1080, step: 60 });
    expect(timelineRange([[410, 500]], [], 1210)).toEqual({ from: 360, to: 1320, step: 120 });
    // Past twelve hours: labels every two hours, ending on a label.
    const r = timelineRange([[300, 1300]], [{ minute: 1310, outcome: 'taken' }], 600);
    expect(r).toEqual({ from: 300, to: 1380, step: 120 });
    expect((r.to - r.from) % r.step).toBe(0);
  });

  it('never runs past midnight', () => {
    const r = timelineRange([[0, 1439]], [], 1439);
    expect(r.from).toBe(0);
    expect(r.to).toBe(1440);
    expect(r.step).toBe(120);
  });

  it('labels hours the way people say them', () => {
    expect([0, 480, 720, 780, 1440].map(hourLabel)).toEqual(['12 am', '8 am', '12 pm', '1 pm', '12 am']);
  });
});
