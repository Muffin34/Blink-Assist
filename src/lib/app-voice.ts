/**
 * The app window's words from Specs, in the voice chosen in Settings. Kept apart from voice.ts,
 * which the reminder card loads, so the card stays small.
 */

import type { Voice } from './voice';

export const VOICES: { id: Voice; label: string; sample: string }[] = [
  { id: 'calm', label: 'Calm', sample: 'Look at something far away.' },
  { id: 'bestie', label: 'Bestie', sample: 'Eyes off the screen, bestie.' },
  { id: 'unhinged', label: 'Unhinged', sample: 'Screen jail break. Go go go.' },
];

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

/** Specs when you poke him in his room. After a run of pokes he's had enough. */
export function pokeText(voice: Voice, n: number): string {
  const t = {
    calm: { lines: ['Hello.', 'That tickles.', 'Hm?', 'Yes?'], done: 'Okay, okay.' },
    bestie: { lines: ['Hehe, stop!', 'Boop!', 'That tickles!', 'Hi hi hi'], done: 'Okay that\u2019s enough, bestie' },
    unhinged: { lines: ['DON\u2019T POKE ME', 'BOOP. HAPPY?', 'I BITE (I don\u2019t)', 'WHAT'], done: 'I\u2019M CALLING HR' },
  }[voice];
  return n >= 5 ? t.done : t.lines[(Math.max(1, n) - 1) % t.lines.length];
}

/** What Specs says about the things in his room when you click them. */
export const ROOM_LINES = {
  lampOff: 'Lights off. Cozy.',
  lampOn: 'Ah, much better.',
  plant: 'Thanks for the water!',
  poster: 'E. F P. T O Z. Perfect score.',
  window: 'See that far hill? Look at it for me.',
} as const;
