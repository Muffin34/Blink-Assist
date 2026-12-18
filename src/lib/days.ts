import type { DaySummary } from './api/types';

/** Share of breaks taken, 0–100, or null when no break came due that day. */
export function share(d: DaySummary): number | null {
  return d.due > 0 ? Math.round((d.taken / d.due) * 100) : null;
}

/** Colour band on the calendar: 0 no breaks, 1 under 50%, 2 50–74%, 3 75% and up. */
export function tier(s: number | null): 0 | 1 | 2 | 3 {
  if (s == null) return 0;
  return s < 50 ? 1 : s < 75 ? 2 : 3;
}

/** Monday = 0 … Sunday = 6. */
export function weekday(date: Date): number {
  return (date.getDay() + 6) % 7;
}

export function addDays(date: Date, n: number): Date {
  const d = new Date(date);
  d.setDate(d.getDate() + n);
  return d;
}

export interface Cell {
  date: Date;
  /** null for days still to come this week. */
  day: DaySummary | null;
  share: number | null;
  tier: 0 | 1 | 2 | 3;
  today: boolean;
}

/**
 * Five weeks, Monday first, ending with this week. `days` is oldest first with today last
 * (as `getHistory` returns it) and must hold at least 35 entries.
 */
export function calendar(days: DaySummary[], today: Date, weeks = 5): Cell[] {
  const dow = weekday(today);
  const start = addDays(today, -(7 * (weeks - 1) + dow));
  const cells: Cell[] = [];
  for (let i = 0; i < weeks * 7; i++) {
    const date = addDays(start, i);
    const ago = 7 * (weeks - 1) + dow - i;
    const day = ago >= 0 ? (days[days.length - 1 - ago] ?? { taken: 0, due: 0, screenMinutes: 0 }) : null;
    const s = day ? share(day) : null;
    cells.push({ date, day, share: s, tier: tier(s), today: ago === 0 });
  }
  return cells;
}

/** This week, Monday to Sunday, from the same list. Days still to come are null. */
export function thisWeek(days: DaySummary[], today: Date): (number | null)[] {
  const dow = weekday(today);
  return Array.from({ length: 7 }, (_, i) => {
    const ago = dow - i;
    if (ago < 0) return null;
    const d = days[days.length - 1 - ago];
    return d ? share(d) : null;
  });
}

export interface Averages {
  /** Average share of breaks taken over days with breaks, or null. */
  share: number | null;
  /** Average screen minutes over days with screen time, or null. */
  screenMinutes: number | null;
  /** The best day (latest if tied), or null. */
  best: { share: number; date: Date } | null;
}

/** Averages over the cells that have happened. */
export function averages(cells: Cell[]): Averages {
  const past = cells.filter((c) => c.day);
  const withBreaks = past.filter((c) => c.share != null);
  const withScreen = past.filter((c) => c.day!.screenMinutes > 0);
  let best: Averages['best'] = null;
  for (const c of withBreaks) {
    if (!best || c.share! >= best.share) best = { share: c.share!, date: c.date };
  }
  const mean = (xs: number[]) => (xs.length ? Math.round(xs.reduce((a, b) => a + b, 0) / xs.length) : null);
  return {
    share: mean(withBreaks.map((c) => c.share!)),
    screenMinutes: mean(withScreen.map((c) => c.day!.screenMinutes)),
    best,
  };
}
