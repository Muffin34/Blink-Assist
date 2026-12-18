import type { TimelineBreak } from './api/types';

/**
 * The hours the Today timeline covers: 8 am to 6 pm, widened to whole hours to fit the
 * day's screen time, breaks and the current time. Labels every hour, or every two hours
 * when the day runs past twelve hours.
 */
export function timelineRange(
  spans: [number, number][],
  breaks: TimelineBreak[],
  nowMin: number,
): { from: number; to: number; step: number } {
  let lo = Math.min(480, nowMin);
  let hi = Math.max(1080, nowMin);
  for (const [a, b] of spans) {
    lo = Math.min(lo, a);
    hi = Math.max(hi, b);
  }
  for (const b of breaks) {
    lo = Math.min(lo, b.minute);
    hi = Math.max(hi, b.minute);
  }
  const from = Math.max(0, Math.floor(lo / 60) * 60);
  let to = Math.min(1440, Math.ceil(hi / 60) * 60);
  if (to <= from) to = from + 60;
  const step = to - from > 720 ? 120 : 60;
  // Keep the last label on the grid.
  if ((to - from) % step) to = Math.min(1440, to + 60);
  return { from, to, step };
}

/** 480 → "8 am", 720 → "12 pm", 0 or 1440 → "12 am". */
export function hourLabel(min: number): string {
  const h = Math.floor(min / 60) % 24;
  const h12 = h % 12 === 0 ? 12 : h % 12;
  return `${h12} ${h < 12 ? 'am' : 'pm'}`;
}
