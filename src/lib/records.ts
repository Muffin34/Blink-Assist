/**
 * Personal records and the "new record" moment on the Today page. The records themselves
 * come from the app (kept so pruned history never lowers them); which ones you have already
 * cheered is remembered in this window's storage, on this PC only.
 */
import type { Records } from './api/types';
import type { Voice } from './voice';

export const SEEN_KEY = 'blink-assist.records';

export type RecordKind = keyof Records;

/** The records last cheered, and the day or week each stays quiet through after a cheer. */
export interface Seen extends Records {
  quiet: Partial<Record<RecordKind, string>>;
}

const ORDER: RecordKind[] = ['bestWeek', 'bestStreak', 'bestDay'];

const ymd = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

/** The period a record grows within: the day for the best day, else the week (from Monday). */
export function periodKey(kind: RecordKind, now: Date): string {
  if (kind === 'bestDay') return ymd(now);
  return ymd(new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7)));
}

/** The records that grew past one already seen, and not yet cheered in this day or week. No
 * record beats zero: the first break of all time isn't a record. */
export function beaten(seen: Seen | null, now: Records, date: Date): RecordKind[] {
  if (!seen) return [];
  return ORDER.filter((k) => seen[k] > 0 && now[k] > seen[k] && seen.quiet[k] !== periodKey(k, date));
}

/** After a cheer: everything as it stands is seen, and stays quiet until its period ends. */
export function cheer(now: Records, date: Date): Seen {
  return { ...now, quiet: Object.fromEntries(ORDER.map((k) => [k, periodKey(k, date)])) };
}

/** Growth within a quiet period is taken in silently, so the next period compares with it.
 * Returns the same object when nothing changed. */
export function settle(seen: Seen, now: Records, date: Date): Seen {
  const grew = ORDER.filter((k) => now[k] > seen[k] && seen.quiet[k] === periodKey(k, date));
  if (!grew.length) return seen;
  const next: Seen = { ...seen, quiet: { ...seen.quiet } };
  for (const k of grew) next[k] = now[k];
  return next;
}

/** What was last cheered, or null when nothing was saved or it is unreadable. */
export function readSeen(store: Pick<Storage, 'getItem'> | null): Seen | null {
  try {
    const v = JSON.parse(store?.getItem(SEEN_KEY) ?? 'null') as Partial<Seen> | null;
    if (!v || typeof v !== 'object') return null;
    const n = (x: unknown) => (typeof x === 'number' && Number.isFinite(x) && x >= 0 ? Math.floor(x) : 0);
    const quiet: Seen['quiet'] = {};
    if (v.quiet && typeof v.quiet === 'object') {
      for (const k of ORDER) if (typeof v.quiet[k] === 'string') quiet[k] = v.quiet[k];
    }
    return { bestDay: n(v.bestDay), bestWeek: n(v.bestWeek), bestStreak: n(v.bestStreak), quiet };
  } catch {
    return null;
  }
}

export function writeSeen(store: Pick<Storage, 'setItem'> | null, s: Seen): void {
  try {
    store?.setItem(SEEN_KEY, JSON.stringify(s));
  } catch {
    // Storage full or off: the cheer may come again, nothing worse.
  }
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** One line for the record just beaten, in Specs' voice. */
export function recordLine(voice: Voice, kind: RecordKind, r: Records): string {
  const what = {
    bestWeek: `Best week ever: ${plural(r.bestWeek, 'break', 'breaks')} taken.`,
    bestStreak: `Longest streak ever: ${plural(r.bestStreak, 'day', 'days')}.`,
    bestDay: `Best day ever: ${plural(r.bestDay, 'break', 'breaks')} taken.`,
  }[kind];
  const tail = { calm: 'Well done.', bestie: 'We love to see it.', unhinged: 'Record shattered. Glass everywhere.' }[voice];
  return `New record! ${what} ${tail}`;
}

/** The records as the Specs page lists them. */
export function recordRows(r: Records): { label: string; value: string }[] {
  return [
    { label: 'best day', value: plural(r.bestDay, 'break', 'breaks') },
    { label: 'best week', value: plural(r.bestWeek, 'break', 'breaks') },
    { label: 'longest streak', value: plural(r.bestStreak, 'day', 'days') },
  ];
}
