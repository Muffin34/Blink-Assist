import type { Mood, Prop } from '../../lib/specs';
import { greetText, type DayFeel, type Voice } from '../../lib/voice';

/** Specs on a strict restart: caught, then arms folded, then he gives up and sulks. */
export function caughtMood(restarts: number): Mood {
  if (restarts >= 3) return 'sulk';
  return restarts === 2 ? 'cross' : 'caught';
}

/**
 * How today has gone, from the breaks so far. Nothing to say before the third break, so one
 * skip in the morning doesn't make Specs sad.
 */
export function dayFeel(taken: number, due: number): DayFeel | null {
  if (due >= 3 && taken * 2 < due) return 'rough';
  if (taken >= 4 && taken * 5 >= due * 4) return 'good';
  return null;
}

export interface Greeting {
  text: string;
  /** Specs' pose while the greeting shows, instead of the plain wave. */
  mood: Mood;
}

/** What Specs says first: the first card of the day, hello again after time away, or how
 * the day is going. Null when there's nothing to add. */
export function greeting(
  voice: Voice,
  s: { back: boolean; dayTaken: number; dayDue: number },
  hour: number,
): Greeting | null {
  // The first card of the day wins over "welcome back": overnight is time away too.
  if (s.dayDue === 0 && s.dayTaken === 0) {
    return { text: greetText(voice, hour < 12 ? 'morning' : 'first', 0), mood: 'hello' };
  }
  if (s.back) return { text: greetText(voice, 'back', s.dayTaken), mood: 'hello' };
  const feel = dayFeel(s.dayTaken, s.dayDue);
  if (feel === 'good') return { text: greetText(voice, 'good', s.dayTaken), mood: 'done' };
  if (feel === 'rough') return { text: greetText(voice, 'rough', s.dayTaken), mood: 'sulk' };
  return null;
}

/** How long the greeting replaces the status line. */
export const GREET_MS = 4000;

const PROPS: (Prop | null)[] = [null, 'mug', 'flower', null, 'balloon', 'mug', 'flower'];

/** Something Specs has with him today: the same all day, a different one tomorrow. */
export function propFor(date: Date): Prop | null {
  const day = Math.floor(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000);
  // A day number that doesn't line up with the weekday, so Mondays differ week to week.
  return PROPS[(day * 5 + Math.floor(day / 7)) % PROPS.length];
}

/** How far Specs' eyes move toward the pointer, in drawing units (the lens is 13 across). */
const GAZE_REACH = 3;

/** The eyes' offset for a pointer direction sent as a unit vector times 100. */
export function gazeOffset(gaze: [number, number] | null | undefined): [number, number] {
  if (!gaze) return [0, 0];
  const f = (v: number) => Math.round(Math.max(-100, Math.min(100, v)) * GAZE_REACH) / 100;
  return [f(gaze[0]), f(gaze[1])];
}
