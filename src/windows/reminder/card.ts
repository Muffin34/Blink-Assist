import { DEFAULT_OUTFIT, isNightcapHour, specsSvg, type Mood, type Outfit } from '../../lib/specs';
import { cardTitle, eyePrompt, keepText, pausedText, pillText as voicedPill, type Voice } from '../../lib/voice';

/** What the card shows. Matches `CardState` in src-tauri/src/reminder.rs. */
export type Outcome = 'taken' | 'snoozed' | 'skipped';
export interface CardState {
  phase: 'run' | 'done';
  remainingMs: number;
  breakMs: number;
  paused: boolean;
  outcome: Outcome | null;
  /** Minutes until the next card after this one ends (the interval, or the snooze). */
  nextMinutes: number;
  /** The Snooze button's length, in minutes. */
  snoozeMinutes: number;
  /** Day or night from the Appearance setting; null follows Windows. */
  night: boolean | null;
  /** The words the card speaks in. */
  voice: Voice;
  /** Show the slow breathing ring. */
  breathing: boolean;
  /** What Specs wears. */
  outfit: Outfit;
}

export function themeFor(night: boolean | null, systemDark: boolean): 'day' | 'night' {
  return (night ?? systemDark) ? 'night' : 'day';
}

/** The closing pill's words; the calm voice unless another is given. */
export function pillText(outcome: Outcome, nextMinutes: number, voice: Voice = 'calm'): string {
  return voicedPill(voice, outcome, nextMinutes);
}

/** Whole seconds left, rounded up so the card never shows 0s while still running. */
export function secondsLeft(remainingMs: number): number {
  return Math.max(0, Math.ceil(remainingMs / 1000));
}

export function progress(s: Pick<CardState, 'remainingMs' | 'breakMs'>): number {
  if (s.breakMs <= 0) return 1;
  return Math.min(1, Math.max(0, 1 - s.remainingMs / s.breakMs));
}

/** Morning, day, evening or night, for the hills behind the countdown. */
export type TimeOfDay = 'morning' | 'day' | 'evening' | 'night';
export function timeOfDay(hour: number): TimeOfDay {
  if (hour >= 5 && hour < 10) return 'morning';
  if (hour >= 10 && hour < 17) return 'day';
  if (hour >= 17 && hour < 21) return 'evening';
  return 'night';
}

/** How long Specs waves when the card first appears. */
export const HELLO_MS = 1600;
/** One breath in, or out, on the breathing ring (matches reminder.css). */
export const BREATH_MS = 4000;

/** Specs' mood for a state; `shownMs` is how long the card has been up. */
export function moodFor(s: Pick<CardState, 'phase' | 'paused' | 'outcome'>, shownMs: number): Mood {
  if (s.phase === 'done') {
    return s.outcome === 'skipped' ? 'skip' : s.outcome === 'snoozed' ? 'snooze' : 'done';
  }
  if (s.paused) return 'peek';
  return shownMs < HELLO_MS ? 'hello' : 'away';
}

/** Things picked once per card, so the words don't change while it is up. */
export interface CardLook {
  /** Random numbers in [0, 1) for the title and the eye prompt. */
  r1: number;
  r2: number;
  /** The local time when the card was made. */
  hour: number;
  month: number;
  /** When the card was first shown (ms, same clock as `now`). */
  shownAt: number | null;
  /** When the breathing ring last started (it restarts after a pause), so the words match it. */
  breathFrom: number | null;
}

export function newLook(now: Date = new Date(), rand: () => number = Math.random): CardLook {
  return { r1: rand(), r2: rand(), hour: now.getHours(), month: now.getMonth(), shownAt: null, breathFrom: null };
}

// The last Specs drawn, so the drawing (and its animations) is only replaced when it changes.
const drawn = new WeakMap<Element, string>();

function drawSpecs(el: Element, mood: Mood, outfit: Outfit, nightcap: boolean, size: number): void {
  const key = `${mood}|${JSON.stringify(outfit)}|${nightcap}|${size}`;
  if (drawn.get(el) === key) return;
  drawn.set(el, key);
  el.innerHTML = specsSvg({ mood, outfit, nightcap, size });
}

export function render(s: CardState, look: CardLook, now: number, doc: Document = document): void {
  const card = doc.getElementById('card')!;
  const pill = doc.getElementById('pill')!;
  const voice = s.voice ?? 'calm';
  const outfit = s.outfit ?? DEFAULT_OUTFIT;
  const nightcap = isNightcapHour(look.hour);
  if (look.shownAt === null) look.shownAt = now;
  const shownMs = now - look.shownAt;

  if (s.phase === 'done' && s.outcome) {
    card.hidden = true;
    pill.hidden = false;
    pill.dataset.outcome = s.outcome;
    drawSpecs(doc.getElementById('pill-specs')!, moodFor(s, shownMs), outfit, nightcap, 40);
    doc.getElementById('pill-text')!.textContent = pillText(s.outcome, s.nextMinutes, voice);
    return;
  }
  card.hidden = false;
  pill.hidden = true;
  card.classList.toggle('paused', s.paused);
  const breathing = s.breathing && !s.paused;
  // The ring's animation starts over whenever the class is added, so the count does too.
  if (!breathing) look.breathFrom = null;
  else if (look.breathFrom === null) look.breathFrom = now;
  card.classList.toggle('breathing', breathing);
  card.dataset.tod = timeOfDay(look.hour);
  card.classList.toggle('snow', look.month === 11);
  drawSpecs(doc.getElementById('mascot')!, moodFor(s, shownMs), outfit, nightcap, 56);
  doc.getElementById('title')!.textContent = cardTitle(voice, look.r1);
  doc.getElementById('prompt')!.textContent = `${eyePrompt(look.r2)} Blink slowly a few times.`;
  doc.documentElement.style.setProperty('--progress', `${(progress(s) * 100).toFixed(1)}%`);
  doc.getElementById('snooze')!.textContent = `Snooze ${s.snoozeMinutes} min`;
  doc.getElementById('left')!.textContent = `${secondsLeft(s.remainingMs)}s`;
  let status = s.paused ? pausedText(voice) : keepText(voice);
  if (breathing && look.breathFrom !== null) status = Math.floor((now - look.breathFrom) / BREATH_MS) % 2 === 0 ? 'Breathe in' : 'Breathe out';
  doc.getElementById('status')!.textContent = status;
}
