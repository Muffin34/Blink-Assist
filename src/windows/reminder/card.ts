import { DEFAULT_OUTFIT, isNightcapHour, specsSvg, type Mood, type Outfit, type Prop } from '../../lib/specs';
import { caughtMood, gazeOffset, greeting, GREET_MS, propFor, type Greeting } from './alive';
import { cardTitle, eyePrompt, keepText, pausedText, pillText as voicedPill, restartText, type Outcome, type Voice } from '../../lib/voice';
import { factAt } from '../../lib/facts';
import { plural } from '../../lib/format';
import { activityAt, type Activity } from './rotation';

export type { Activity };

/** What the card shows. Matches `CardState` in src-tauri/src/reminder.rs. */
export type { Outcome };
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
  /** A plain eye break, or the longer stand-up break (every 2 hours, when it is on). */
  kind: 'eyes' | 'standup';
  /** How long reminders were held while you watched something fullscreen; 0 if not. */
  heldMinutes: number;
  /** Mix eye exercises into the breaks. */
  exercises: boolean;
  /** Show an eye fact on each card. */
  facts: boolean;
  /** This card's place in the exercise and fact rotation, counted by the app. */
  number: number;
  /** Strict breaks: how many times input started the countdown again. */
  restarts: number;
  /** The first card since you came back from being away. */
  back: boolean;
  /** Today so far: breaks taken, and breaks that came due. */
  dayTaken: number;
  dayDue: number;
  /** Which way the pointer is from Specs while you use it (a unit vector times 100). */
  gaze: [number, number] | null;
}

/** A hold this long earns a "that was a long one" card. Matches reminder.rs. */
const LONG_HOLD_MINUTES = 30;
/** How long Specs' "caught you" stays after the input stops. */
const CAUGHT_MS = 2500;
/** One slow blink in the blink-along (matches specs.css). */
const BLINK_MS = 2000;
/** Each half of "near, then far". */
const NEAR_FAR_MS = 5000;

/** "2 hours", "1 hour 15 minutes", "45 minutes". */
export function duration(minutes: number): string {
  const h = Math.floor(minutes / 60);
  const m = Math.round(minutes % 60);
  const hs = h ? plural(h, 'hour') : '';
  const ms = m ? plural(m, 'minute') : '';
  return [hs, ms].filter(Boolean).join(' ') || '0 minutes';
}

/** The words and Specs' pose for one moment of a running card. */
interface Lines {
  title: string;
  prompt: string;
  status: string;
  mood: Mood;
  /** Show the slow breathing ring. */
  breathing: boolean;
}

/**
 * What a running card says. `elapsedMs` is how much of the countdown has passed (it stands
 * still while paused), `shownMs` how long the card has been up, and `breathMs` how long the
 * breathing ring has been going, or null.
 */
export function linesFor(
  s: Pick<CardState, 'breakMs' | 'remainingMs' | 'paused' | 'voice' | 'breathing' | 'kind' | 'heldMinutes'>,
  activity: Activity,
  look: Pick<CardLook, 'r1' | 'r2'>,
  shownMs: number,
  breathMs: number | null,
): Lines {
  const voice = s.voice ?? 'calm';
  const elapsed = Math.max(0, s.breakMs - s.remainingMs);
  const hello = shownMs < HELLO_MS;
  const keep = s.paused ? pausedText(voice) : null;
  if (s.kind === 'standup') {
    return {
      title: 'Stand-up break',
      prompt: 'Stand up, stretch, walk around. Refill your water while you\u2019re up.',
      status: keep ?? 'Move a little',
      mood: s.paused ? 'peek' : 'stretch',
      breathing: false,
    };
  }
  const away: Mood = s.paused ? 'peek' : hello ? 'hello' : 'away';
  // After a long fullscreen hold, the plain look-away with a word about it.
  if (s.heldMinutes >= LONG_HOLD_MINUTES) activity = 'look';
  switch (activity) {
    case 'blink': {
      const n = Math.max(3, Math.min(10, Math.floor(s.breakMs / BLINK_MS)));
      const k = Math.min(n, Math.floor(elapsed / BLINK_MS) + 1);
      return {
        title: 'Blink with Specs',
        prompt: 'Look far away. Each time Specs blinks, close your eyes slowly.',
        status: keep ?? `Blink ${k} of ${n}`,
        mood: s.paused ? 'peek' : 'blink',
        breathing: false,
      };
    }
    case 'nearfar':
      return {
        title: 'Near, then far',
        prompt: 'Focus on your thumb up close, then on something far. Switch when I say.',
        status: keep ?? (Math.floor(elapsed / NEAR_FAR_MS) % 2 === 0 ? 'Look at your thumb' : 'Now far away'),
        mood: away,
        breathing: false,
      };
    case 'eight':
      return {
        title: 'Draw an 8 with your eyes',
        prompt: 'Trace a big sideways 8 on a far wall with your eyes. Keep your head still.',
        status: keep ?? (elapsed < s.breakMs / 2 ? 'Trace it slowly' : 'Now the other way'),
        mood: away,
        breathing: false,
      };
    case 'palm':
      return {
        title: 'Palming',
        prompt: `Rub your palms warm and cup them over closed eyes for ${Math.round(s.breakMs / 1000)} seconds.`,
        status: keep ?? 'Eyes closed, breathe',
        mood: s.paused ? 'peek' : 'palm',
        breathing: false,
      };
    case 'look': {
      const long = s.heldMinutes >= LONG_HOLD_MINUTES;
      const breathing = s.breathing && !s.paused;
      let status = keep ?? keepText(voice);
      if (breathing && breathMs !== null) status = Math.floor(breathMs / BREATH_MS) % 2 === 0 ? 'Breathe in' : 'Breathe out';
      return {
        title: long ? 'That was a long one' : cardTitle(voice, look.r1),
        prompt: long
          ? `That was ${duration(s.heldMinutes)} without a break. Look far away and blink slowly.`
          : withBlink(eyePrompt(look.r2)),
        status,
        mood: away,
        breathing,
      };
    }
  }
}

/** An eye prompt, with a word about blinking unless it already has one. */
export function withBlink(prompt: string): string {
  return /blink/i.test(prompt) ? prompt : `${prompt} Blink slowly a few times.`;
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

/** The countdown as shown: "20s", or "1:45" from a minute up (the stand-up break). */
export function timeLeft(remainingMs: number): string {
  const s = secondsLeft(remainingMs);
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

export function progress(s: Pick<CardState, 'remainingMs' | 'breakMs'>): number {
  if (s.breakMs <= 0) return 1;
  return Math.min(1, Math.max(0, 1 - s.remainingMs / s.breakMs));
}

/** Morning, day, evening or night, for the hills behind the countdown. */
type TimeOfDay = 'morning' | 'day' | 'evening' | 'night';
export function timeOfDay(hour: number): TimeOfDay {
  if (hour >= 5 && hour < 10) return 'morning';
  if (hour >= 10 && hour < 17) return 'day';
  if (hour >= 17 && hour < 21) return 'evening';
  return 'night';
}

/** How long Specs waves when the card first appears. */
export const HELLO_MS = 1600;
/** One breath in, or out, on the breathing ring (matches reminder.css). */
const BREATH_MS = 4000;

/** Specs' mood for a state; `shownMs` is how long the card has been up. */
export function moodFor(s: Pick<CardState, 'phase' | 'paused' | 'outcome'>, shownMs: number): Mood {
  if (s.phase === 'done') {
    return s.outcome === 'skipped' ? 'skip' : s.outcome === 'snoozed' ? 'snooze' : 'done';
  }
  if (s.paused) return 'peek';
  return shownMs < HELLO_MS ? 'hello' : 'away';
}

/** Things picked once per card, so the words don't change while it is up. */
interface CardLook {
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
  /** This card's place in the rotation of activities and eye facts. */
  number: number;
  /** Restarts seen so far, and when the last one was seen. */
  restarts: number;
  caughtAt: number | null;
  /** What Specs has with him today. */
  prop: Prop | null;
  /** His first words, picked when the card first shows; undefined until then. */
  greet?: Greeting | null;
}

export function newLook(now: Date = new Date(), rand: () => number = Math.random, number = 0): CardLook {
  return {
    r1: rand(), r2: rand(), hour: now.getHours(), month: now.getMonth(), shownAt: null, breathFrom: null,
    number, restarts: 0, caughtAt: null, prop: propFor(now), greet: undefined,
  };
}

// The last Specs drawn, so the drawing (and its animations) is only replaced when it changes.
const drawn = new WeakMap<Element, string>();

function drawSpecs(el: Element, mood: Mood, outfit: Outfit, nightcap: boolean, size: number, prop: Prop | null): void {
  const key = `${mood}|${JSON.stringify(outfit)}|${nightcap}|${size}|${prop}`;
  if (drawn.get(el) === key) return;
  drawn.set(el, key);
  el.innerHTML = specsSvg({ mood, outfit, nightcap, size, prop: prop ?? undefined });
}

/** The last three seconds of a running eye break: the countdown bounces each second. */
export function isFinal(s: Pick<CardState, 'phase' | 'paused' | 'kind' | 'remainingMs' | 'breakMs'>): boolean {
  return s.phase === 'run' && !s.paused && s.kind !== 'standup' && s.remainingMs < s.breakMs && secondsLeft(s.remainingMs) <= 3;
}

/** Writes text only when it changed: most of the card is the same from tick to tick. */
function setText(doc: Document, id: string, text: string): void {
  const el = doc.getElementById(id)!;
  if (el.textContent !== text) el.textContent = text;
}

export function render(s: CardState, look: CardLook, now: number, doc: Document = document): void {
  const card = doc.getElementById('card')!;
  const pill = doc.getElementById('pill')!;
  const voice = s.voice ?? 'calm';
  const outfit = s.outfit ?? DEFAULT_OUTFIT;
  const nightcap = isNightcapHour(look.hour);
  if (look.shownAt === null) look.shownAt = now;
  const shownMs = now - look.shownAt;
  if (look.greet === undefined) {
    look.greet = greeting(voice, { back: !!s.back, dayTaken: s.dayTaken ?? 0, dayDue: s.dayDue ?? 0 }, look.hour);
  }

  if (s.phase === 'done' && s.outcome) {
    card.hidden = true;
    pill.hidden = false;
    pill.dataset.outcome = s.outcome;
    drawSpecs(doc.getElementById('pill-specs')!, moodFor(s, shownMs), outfit, nightcap, 40, look.prop);
    setText(doc, 'pill-text', pillText(s.outcome, s.nextMinutes, voice));
    return;
  }
  card.hidden = false;
  pill.hidden = true;
  const restarts = s.restarts ?? 0;
  if (restarts > look.restarts) look.caughtAt = now;
  look.restarts = restarts;
  // Caught while the input goes on, and for a moment after it stops.
  const caught = s.kind !== 'standup' && look.caughtAt !== null && (s.paused || now - look.caughtAt < CAUGHT_MS);
  card.classList.toggle('paused', s.paused);
  const held = s.heldMinutes ?? 0;
  const activity = s.kind === 'standup' || held >= LONG_HOLD_MINUTES ? 'look' : activityAt(look.number, s.exercises ?? true);
  // The ring's animation starts over whenever the class is added, so the count does too.
  const wantsRing = activity === 'look' && s.kind !== 'standup' && s.breathing && !s.paused && !caught;
  if (!wantsRing) look.breathFrom = null;
  else if (look.breathFrom === null) look.breathFrom = now;
  const lines = linesFor(
    { ...s, voice, kind: s.kind ?? 'eyes', heldMinutes: s.heldMinutes ?? 0 },
    activity,
    look,
    shownMs,
    look.breathFrom === null ? null : now - look.breathFrom,
  );
  if (caught) {
    lines.status = restartText(voice, restarts, Math.round(s.breakMs / 1000));
    lines.mood = caughtMood(restarts);
    lines.breathing = false;
  } else if (look.greet && shownMs < GREET_MS && !s.paused) {
    lines.status = look.greet.text;
    if (lines.mood === 'away' && look.greet.mood !== 'hello') lines.mood = look.greet.mood;
  }
  const mascot = doc.getElementById('mascot')!;
  const [gx, gy] = gazeOffset(s.paused ? s.gaze : null);
  mascot.style.setProperty('--gx', `${gx}px`);
  mascot.style.setProperty('--gy', `${gy}px`);
  card.classList.toggle('final', isFinal({ ...s, kind: s.kind ?? 'eyes' }));
  card.classList.toggle('yawning', nightcap);
  card.classList.toggle('caught', caught);
  card.classList.toggle('breathing', lines.breathing);
  card.dataset.activity = s.kind === 'standup' ? 'standup' : activity;
  // The 8 runs back the other way for the second half.
  card.classList.toggle('reverse', activity === 'eight' && s.breakMs - s.remainingMs >= s.breakMs / 2);
  card.dataset.tod = timeOfDay(look.hour);
  card.classList.toggle('snow', look.month === 11);
  drawSpecs(mascot, lines.mood, outfit, nightcap, 56, look.prop);
  setText(doc, 'title', lines.title);
  setText(doc, 'prompt', lines.prompt);
  const fact = doc.getElementById('fact')!;
  fact.hidden = !(s.facts ?? true);
  setText(doc, 'fact-text', factAt(look.number));
  doc.documentElement.style.setProperty('--progress', `${(progress(s) * 100).toFixed(1)}%`);
  setText(doc, 'snooze', `Snooze ${s.snoozeMinutes} min`);
  setText(doc, 'left', timeLeft(s.remainingMs));
  setText(doc, 'status', lines.status);
}
