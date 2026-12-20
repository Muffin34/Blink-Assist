/**
 * Personal records and the "new record" moment on the Today page. The records themselves
 * come from the app (kept so pruned history never lowers them); which ones you have already
 * cheered is remembered in this window's storage, on this PC only.
 */
import type { Records } from './api/types';
import type { Voice } from './voice';

export const SEEN_KEY = 'blink-assist.records';

export type RecordKind = keyof Records;

const ORDER: RecordKind[] = ['bestWeek', 'bestStreak', 'bestDay'];

/** The records that grew past one already seen. Nothing on the first look, and no record
 * beats zero: the first break of all time isn't a record. */
export function beaten(seen: Records | null, now: Records): RecordKind[] {
  if (!seen) return [];
  return ORDER.filter((k) => seen[k] > 0 && now[k] > seen[k]);
}

/** What was last cheered, or null when nothing was saved or it is unreadable. */
export function readSeen(store: Pick<Storage, 'getItem'> | null): Records | null {
  try {
    const v = JSON.parse(store?.getItem(SEEN_KEY) ?? 'null') as Partial<Records> | null;
    if (!v || typeof v !== 'object') return null;
    const n = (x: unknown) => (typeof x === 'number' && Number.isFinite(x) && x >= 0 ? Math.floor(x) : 0);
    return { bestDay: n(v.bestDay), bestWeek: n(v.bestWeek), bestStreak: n(v.bestStreak) };
  } catch {
    return null;
  }
}

export function writeSeen(store: Pick<Storage, 'setItem'> | null, r: Records): void {
  try {
    store?.setItem(SEEN_KEY, JSON.stringify(r));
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
