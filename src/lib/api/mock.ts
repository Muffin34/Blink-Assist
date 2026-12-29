import { DEFAULT_SETTINGS, LIMITS } from './types';
import { isShortcut } from '../shortcut';
import { weekday } from '../days';
import type { BreakOutcome, DaySummary, Progress, Settings, SettingsView, TimelineBreak, TodaySummary, UpdateInfo, Wrapped } from './types';

/**
 * In-browser stand-in for the Rust backend, used by `npm run dev:web`, the browser preview
 * and tests. Add `?fresh` to the address to see a first run with no history.
 */

const fresh = typeof location !== 'undefined' && new URLSearchParams(location.search).has('fresh');

// Shares of breaks taken over the last 35 days (null: no screen time, -1: a short session
// with no break due), today last.
const SHARES: (number | null)[] = [
  82, 76, 91, 68, 85, null, -1, 79, 88, 72, 94, 81, 55, null, 77, 46, 83, 90, 74, null, null, 86, 80, 69, 92, 78,
  60, 35, 84, 85, 90, 81, 79, 88, 81,
];

let empty = fresh;
let settings: Settings = { ...DEFAULT_SETTINGS, welcomed: !fresh };
let startWithWindows = true;
const listeners = new Set<(s: Settings) => void>();

function todayData(): TodaySummary {
  if (empty) {
    return {
      breaksTaken: 0,
      breaksDue: 0,
      screenMinutes: 0,
      longestStretchMinutes: 0,
      nextBreakInMinutes: 20,
      spans: [],
      breaks: [],
    };
  }
  const spans: [number, number][] = [
    [520, 630],
    [650, 750],
    [810, 970],
  ];
  const odd: Record<number, BreakOutcome> = { 3: 'skipped', 7: 'snoozed', 11: 'missed' };
  const breaks: TimelineBreak[] = [];
  let i = 0;
  for (const [a, b] of spans) {
    for (let t = a + 20; t < b; t += 20) breaks.push({ minute: t, outcome: odd[i++] ?? 'taken' });
  }
  const taken = breaks.filter((b) => b.outcome === 'taken').length;
  const due = breaks.filter((b) => b.outcome !== 'snoozed').length;
  return {
    breaksTaken: taken,
    breaksDue: due,
    screenMinutes: 370,
    longestStretchMinutes: 40,
    nextBreakInMinutes: 8,
    spans,
    breaks,
  };
}

function historyData(days: number): DaySummary[] {
  const shares = Array<number | null>(Math.max(0, days - SHARES.length))
    .fill(null)
    .concat(SHARES.slice(-days));
  return shares.map((v) =>
    empty || v == null
      ? { taken: 0, due: 0, screenMinutes: 0 }
      : v < 0
      ? { taken: 0, due: 0, screenMinutes: 12 }
      : { taken: Math.round((v / 100) * 16), due: 16, screenMinutes: 300 + ((v * 7) % 90) },
  );
}

function validate(s: Settings): void {
  for (const [key, [lo, hi]] of Object.entries(LIMITS)) {
    const v = s[key as keyof typeof LIMITS];
    if (!Number.isInteger(v) || v < lo || v > hi) throw new Error(`Must be between ${lo} and ${hi}`);
  }
  const hhmm = /^([01]\d|2[0-3]):[0-5]\d$/;
  if (!hhmm.test(s.nightStart) || !hhmm.test(s.nightEnd)) throw new Error('Night hours must be times like 19:00');
  if (!isShortcut(s.shortcut)) throw new Error("That shortcut can't be used. Try Ctrl+Alt and a letter.");
}

function apply(s: Settings): Settings {
  settings = { ...s };
  for (const fn of listeners) fn({ ...settings });
  return { ...settings };
}

export const mock = {
  async getToday(): Promise<TodaySummary> {
    return todayData();
  },
  async getHistory(days: number): Promise<DaySummary[]> {
    if (!Number.isInteger(days) || days < 1 || days > 366) throw new Error('days must be between 1 and 366');
    return historyData(days);
  },
  async getSettings(): Promise<SettingsView> {
    return { settings: { ...settings }, startWithWindows, shortcutWorks: true };
  },
  async setSettings(s: Settings): Promise<Settings> {
    validate(s);
    return apply({ ...s, welcomed: settings.welcomed });
  },
  async restoreDefaults(): Promise<Settings> {
    const d = DEFAULT_SETTINGS;
    return apply({
      ...settings,
      intervalMin: d.intervalMin,
      breakSec: d.breakSec,
      idleResetMin: d.idleResetMin,
      snoozeMin: d.snoozeMin,
      pauseOnInput: d.pauseOnInput,
      strictBreaks: d.strictBreaks,
      respectFullscreen: d.respectFullscreen,
    });
  },
  async setStartWithWindows(on: boolean): Promise<boolean> {
    startWithWindows = on;
    return on;
  },
  async exportCsv(): Promise<string | null> {
    return 'blink-assist-history.csv';
  },
  async deleteHistory(): Promise<void> {
    empty = true;
    apply({ ...settings, outfit: DEFAULT_SETTINGS.outfit });
  },
  async finishWelcome(): Promise<void> {
    apply({ ...settings, welcomed: true });
  },
  async takeBreakNow(): Promise<void> {},
  async playTestSound(_volume: number): Promise<boolean> {
    return true;
  },
  async getProgress(): Promise<Progress> {
    if (empty) return { streak: { current: 0, best: 0, bandaged: false }, badges: [], totalTaken: 0, records: { bestDay: 0, bestWeek: 0, bestStreak: 0 } };
    return {
      streak: { current: 4, best: 9, bandaged: true },
      badges: ['first-blink', 'warming-up', 'week-one', 'night-owl', 'comeback', 'weekend-warrior', 'hundred-club'],
      // ?taken=1200 fills Specs' room.
      totalTaken: Number(new URLSearchParams(location.search).get('taken')) || 412,
      // ?record=1 makes this week's numbers a new record, for the celebration.
      records: { bestDay: 14, bestWeek: new URLSearchParams(location.search).has('record') ? 75 : 71, bestStreak: 9 },
    };
  },
  async getWrapped(): Promise<Wrapped> {
    // On a Sunday, this week so far; otherwise the last full week.
    const day = new Date().getDay();
    const startsDaysAgo = day === 0 ? 6 : weekday(new Date()) + 7;
    if (empty) {
      return { startsDaysAgo, taken: 0, due: 0, goodDays: 0, restMinutes: 0, screenMinutes: 0, bestStreak: 0, bestDay: null, bestDayTaken: 0, longestStretchMinutes: 0, bestWeekEver: false };
    }
    return { startsDaysAgo, taken: 71, due: 84, goodDays: 5, restMinutes: 24, screenMinutes: 2210, bestStreak: 9, bestDay: 2, bestDayTaken: 14, longestStretchMinutes: 104, bestWeekEver: true };
  },
  async saveImage(png: Uint8Array): Promise<string | null> {
    if (png.length < 8) throw new Error("That image couldn't be saved.");
    return 'blink-assist-wrapped.png';
  },
  async checkForUpdate(): Promise<UpdateInfo | null> {
    return null;
  },
  async installUpdate(): Promise<void> {},
  async onSettingsChanged(fn: (s: Settings) => void): Promise<() => void> {
    listeners.add(fn);
    return () => listeners.delete(fn);
  },
};
