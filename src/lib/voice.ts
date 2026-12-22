/**
 * The words, in the voice chosen in Settings. Only words change with the voice; what the app
 * does and counts never does.
 */

import { plural } from './format';

export type Voice = 'calm' | 'bestie' | 'unhinged';

export const VOICES: { id: Voice; label: string; sample: string }[] = [
  { id: 'calm', label: 'Calm', sample: 'Look at something far away.' },
  { id: 'bestie', label: 'Bestie', sample: 'Eyes off the screen, bestie.' },
  { id: 'unhinged', label: 'Unhinged', sample: 'Screen jail break. Go go go.' },
];

export function isVoice(v: unknown): v is Voice {
  return v === 'calm' || v === 'bestie' || v === 'unhinged';
}

const TITLES: Record<Voice, string[]> = {
  calm: ['Look at something far away', 'Time to rest your eyes', 'Look into the distance'],
  bestie: ['Eyes off the screen, bestie', 'Quick eye break, you got this', 'Look away, I\u2019ll wait'],
  unhinged: ['Screen jail break. Go go go', 'Your eyes are filing a complaint', 'Touch grass (with your eyes)'],
};

/** Something specific to look at, so a break is a small game instead of a chore. */
export const EYE_PROMPTS = [
  'Find something green far away.',
  'Spot the farthest light you can see.',
  'Count three things outside a window.',
  'Find something blue across the room.',
  'Trace the edge of a far rooftop or wall.',
  'Pick a cloud, or a far corner, and watch it.',
  'Find the farthest thing with writing on it.',
  'Look at the far wall and blink slowly five times.',
  'Find something round, as far off as you can.',
  'Spot something that is moving, far away.',
];

/** Picks an item using a number in [0, 1), so tests can choose. */
export function pick<T>(items: readonly T[], r: number): T {
  const i = Math.min(items.length - 1, Math.max(0, Math.floor(r * items.length)));
  return items[i];
}

export function cardTitle(voice: Voice, r: number): string {
  return pick(TITLES[voice], r);
}

export function eyePrompt(r: number): string {
  return pick(EYE_PROMPTS, r);
}

export type Outcome = 'taken' | 'snoozed' | 'skipped';

export function pillText(voice: Voice, outcome: Outcome, nextMinutes: number): string {
  const mins = plural(nextMinutes, 'minute');
  switch (voice) {
    case 'calm':
      return {
        taken: `Break taken. Next one in ${mins}.`,
        snoozed: `Snoozed. Back in ${mins}.`,
        skipped: `Skipped. Next one in ${mins}.`,
      }[outcome];
    case 'bestie':
      return {
        taken: `Ate that. Next one in ${mins}.`,
        snoozed: `Okay, ${mins}. I\u2019m holding you to it.`,
        skipped: `Skipped. Specs is fine. Totally fine. Next in ${mins}.`,
      }[outcome];
    case 'unhinged':
      return {
        taken: `Eyes: healed (kinda). See you in ${mins}.`,
        snoozed: `Snoozed. I will be back in ${mins}. I always come back.`,
        skipped: `Skipped?? Bold. Next one in ${mins}.`,
      }[outcome];
  }
}

export function pausedText(voice: Voice): string {
  return { calm: 'Paused, mouse moved', bestie: 'Caught you. Hands off', unhinged: 'I SAW THAT. Hands off' }[voice];
}

/** Strict breaks: input started the countdown again. `n` is the restart count, `secs` the
 * break's length. Short: it shares a line with the buttons. */
export function restartText(voice: Voice, n: number, secs: number): string {
  const lines = {
    calm: [`Moved. Back to ${secs}s`, `Starting over: ${secs}s`, `Sigh. ${secs}s again`],
    bestie: [`Caught you. Back to ${secs}`, `Bestie. Back to ${secs}s`, `I'm not mad. ${secs}s`],
    unhinged: [`I SAW THAT. ${secs} more`, `Again?? ${secs} more`, `UNBELIEVABLE. ${secs}`],
  }[voice];
  return lines[Math.min(Math.max(1, n), lines.length) - 1];
}

export type DayFeel = 'good' | 'rough';

/** Specs' first words on a card. Short: they show in the status line, beside the buttons. */
export function greetText(voice: Voice, why: 'back' | 'morning' | 'first' | DayFeel, taken: number): string {
  const t = {
    calm: { back: 'Welcome back', morning: 'Good morning', first: 'First one today', good: `${taken} today. Nice`, rough: 'This one counts' },
    bestie: { back: 'Oh hey, you\u2019re back!', morning: 'Morning, bestie!', first: 'First one today!', good: `${taken} today, look at you`, rough: 'We skipped a few, huh?' },
    unhinged: { back: 'YOU\u2019RE BACK', morning: 'RISE AND BLINK', first: 'ROUND ONE. FIGHT', good: `${taken} TODAY. UNSTOPPABLE`, rough: 'SKIPPED A LOT. NOT THIS' },
  }[voice];
  return t[why];
}

export function keepText(voice: Voice): string {
  return { calm: 'Keep looking', bestie: 'Keep looking', unhinged: 'Stay out there' }[voice];
}

interface GreetingFacts {
  hour: number;
  taken: number;
  due: number;
  streak: number;
  /** No history at all yet. */
  fresh: boolean;
}

/** The Today page's one line from Specs. */
export function greeting(voice: Voice, f: GreetingFacts): string {
  const part = f.hour < 5 ? 'night' : f.hour < 12 ? 'morning' : f.hour < 18 ? 'afternoon' : f.hour < 22 ? 'evening' : 'night';
  const allTaken = f.due > 0 && f.taken === f.due;
  if (f.fresh) {
    return {
      calm: 'Hello. I\u2019ll remind you to rest your eyes every 20 minutes.',
      bestie: 'Hi, I\u2019m Specs. I\u2019ll nudge you to look away every 20 minutes. Deal?',
      unhinged: 'Hi. I\u2019m Specs. I live in your tray now. Every 20 minutes, we look away.',
    }[voice];
  }
  if (part === 'night') {
    return {
      calm: 'It\u2019s late. Your eyes would like some sleep soon.',
      bestie: 'It\u2019s giving late night. Maybe wrap up soon?',
      unhinged: 'Why are we awake. Genuinely asking.',
    }[voice];
  }
  if (allTaken && f.due >= 3) {
    return {
      calm: `Every break taken today. Nicely done.`,
      bestie: `${f.taken} for ${f.due} today. You\u2019re literally glowing.`,
      unhinged: `${f.taken}/${f.due}. Perfect. Suspiciously perfect. I\u2019m proud.`,
    }[voice];
  }
  if (f.streak >= 3) {
    return {
      calm: `${f.streak} good days in a row. Keep it going.`,
      bestie: `${f.streak}-day streak. We\u2019re so back.`,
      unhinged: `${f.streak} days. Do NOT break the streak. I\u2019m begging.`,
    }[voice];
  }
  return {
    calm: { morning: 'Good morning. Let\u2019s keep your eyes rested today.', afternoon: 'Good afternoon. Remember to look up now and then.', evening: 'Good evening. A few more breaks and you\u2019re done.' },
    bestie: { morning: 'Morning! Hydrate, blink, slay.', afternoon: 'Afternoon check-in: blink, bestie.', evening: 'Evening! Eyes are tired, I can tell.' },
    unhinged: { morning: 'Good morning. The screen is already winning. Fight back.', afternoon: 'Afternoon. Your eyes have been grinding. Respect them.', evening: 'Evening. The pixels are not your friends.' },
  }[voice][part];
}
