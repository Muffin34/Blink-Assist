import { DEFAULT_OUTFIT, type Outfit } from '../specs';
import type { Voice } from '../voice';

export type { Outfit, Voice };

/** Field names match the Rust commands' camelCase JSON (src-tauri/src/commands.rs, settings.rs). */

export type BreakOutcome = 'taken' | 'snoozed' | 'skipped' | 'missed';

export interface TimelineBreak {
  /** Minutes since local midnight. */
  minute: number;
  outcome: BreakOutcome;
}

/** Today's totals and timeline, as shown on the Today page. */
export interface TodaySummary {
  breaksTaken: number;
  breaksDue: number;
  screenMinutes: number;
  longestStretchMinutes: number;
  /** null when reminders are paused or no break is scheduled. */
  nextBreakInMinutes: number | null;
  /** Stretches of screen time, [start, end] in minutes since local midnight. */
  spans: [number, number][];
  breaks: TimelineBreak[];
}

/** Streaks for the Today flame and the Specs page. */
export interface Streak {
  current: number;
  best: number;
  /** This week's free miss kept the current streak going. */
  bandaged: boolean;
}

/** Personal records, kept so pruned history never lowers them. */
export interface Records {
  /** Most breaks taken in one day. */
  bestDay: number;
  /** Most breaks taken in one week, Monday to Sunday. */
  bestWeek: number;
  bestStreak: number;
}

export interface Progress {
  streak: Streak;
  /** Earned badge ids, in the order the Specs page shows them. */
  badges: string[];
  totalTaken: number;
  records: Records;
}

/** A week, Monday to Sunday, for the Wrapped card: the week still going on a Sunday, else the last one. */
export interface Wrapped {
  startsDaysAgo: number;
  taken: number;
  due: number;
  goodDays: number;
  restMinutes: number;
  screenMinutes: number;
  bestStreak: number;
  /** Weekday (Monday 0) with the most breaks taken; null without any. */
  bestDay: number | null;
  bestDayTaken: number;
  /** The longest stretch of screen time without a break. */
  longestStretchMinutes: number;
  /** More breaks taken than in any other week this PC remembers. */
  bestWeekEver: boolean;
}

/** One day on the History page. */
export interface DaySummary {
  taken: number;
  due: number;
  screenMinutes: number;
}

export type Appearance = 'system' | 'day' | 'night' | 'scheduled';
export type Retention = '90d' | '1y' | 'forever';

export interface Settings {
  intervalMin: number;
  breakSec: number;
  idleResetMin: number;
  snoozeMin: number;
  pauseOnInput: boolean;
  /** Strict breaks: after a 5 s grace, input starts an eye break's countdown again. */
  strictBreaks: boolean;
  respectFullscreen: boolean;
  appearance: Appearance;
  /** "HH:MM", 24-hour. */
  nightStart: string;
  nightEnd: string;
  sounds: boolean;
  /** How loud the cues are, 0 to 100. */
  volume: number;
  retention: Retention;
  welcomed: boolean;
  voice: Voice;
  breathing: boolean;
  outfit: Outfit;
  /** Global shortcut for "Take a break now", like "Ctrl+Alt+Shift+B"; empty for none. */
  shortcut: string;
  /** Mix small eye exercises (blink-along, near and far, a figure 8, palming) into breaks. */
  exercises: boolean;
  /** One short eye fact on each card. */
  facts: boolean;
  /** A two-minute stand-up break after every two hours of screen time. */
  standup: boolean;
  /** Count watching videos (no input, the screen kept awake) as screen time. */
  watching: boolean;
}

export interface SettingsView {
  settings: Settings;
  startWithWindows: boolean;
  /** False when Windows wouldn't take the saved shortcut (another app has it). */
  shortcutWorks: boolean;
}

/** Allowed ranges; the same as src-tauri/src/settings.rs. */
export const LIMITS = {
  intervalMin: [5, 120],
  breakSec: [5, 120],
  idleResetMin: [1, 60],
  snoozeMin: [1, 60],
} as const;

/** A newer version on the project's releases. */
export interface UpdateInfo {
  version: string;
  notes: string | null;
}

export const DEFAULT_SETTINGS: Settings = {
  intervalMin: 20,
  breakSec: 20,
  idleResetMin: 5,
  snoozeMin: 5,
  pauseOnInput: true,
  strictBreaks: true,
  respectFullscreen: true,
  appearance: 'system',
  nightStart: '19:00',
  nightEnd: '07:00',
  sounds: true,
  volume: 35,
  retention: '1y',
  welcomed: false,
  voice: 'bestie',
  breathing: false,
  outfit: { ...DEFAULT_OUTFIT },
  shortcut: 'Ctrl+Alt+Shift+B',
  exercises: true,
  facts: true,
  standup: false,
  watching: true,
};
