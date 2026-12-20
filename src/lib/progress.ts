/**
 * "Specs grows with you": what each badge means and what each one, or a streak, unlocks.
 * The badges themselves are worked out in Rust (src-tauri/src/progress.rs) from the history.
 */
import type { CapColor, FrameColor, Outfit } from './specs';

export interface Badge {
  id: string;
  title: string;
  /** How it is earned, shown on the badge. */
  how: string;
  /** A short mark drawn on the badge. */
  mark: string;
}

/** In the order the Specs page shows them; the same ids as `BADGES` in progress.rs. */
export const BADGES: Badge[] = [
  { id: 'first-blink', title: 'First blink', how: 'Took your very first break.', mark: '1' },
  { id: 'warming-up', title: 'Warming up', how: 'A 3-day streak.', mark: '3' },
  { id: 'week-one', title: 'Soft eyes week', how: 'A 7-day streak.', mark: '7' },
  { id: 'two-weeks', title: 'Two weeks strong', how: 'A 14-day streak.', mark: '14' },
  { id: 'eye-monk', title: 'Eye monk', how: 'A 30-day streak.', mark: '30' },
  { id: 'golden-gaze', title: 'Golden gaze', how: 'A 100-day streak.', mark: '100' },
  { id: 'night-owl', title: 'Night owl, but responsible', how: '5 breaks taken after 10 pm.', mark: 'zz' },
  { id: 'zero-skips-monday', title: 'Zero skips Monday', how: 'Every break taken on a Monday.', mark: 'M' },
  { id: 'early-bird', title: 'Early bird', how: '5 breaks taken before 8 am.', mark: 'am' },
  { id: 'flawless', title: 'Flawless', how: '10 or more breaks in a day, all taken.', mark: '10' },
  { id: 'comeback', title: 'Comeback era', how: 'A good day right after a rough one.', mark: '+' },
  { id: 'weekend-warrior', title: 'Weekend warrior', how: 'A good day on a Saturday or Sunday.', mark: 'S' },
  { id: 'hundred-club', title: 'Hundred club', how: '100 breaks taken.', mark: 'C' },
  { id: 'blink-lord', title: 'Blink lord', how: '1,000 breaks taken. Unreal.', mark: 'K' },
];

/** Something Specs can wear, and what unlocks it. */
export type ItemId =
  | `frame:${FrameColor}`
  | 'beanie'
  | 'scarf'
  | 'plant'
  | 'shades'
  | `cap:${CapColor}`;

export interface Item {
  id: ItemId;
  label: string;
  /** What unlocks it, shown while it is locked. */
  needs: string;
  unlocked: (best: number, badges: ReadonlySet<string>) => boolean;
}

const streakAtLeast = (n: number) => (best: number) => best >= n;

export const ITEMS: Item[] = [
  { id: 'frame:classic', label: 'Classic frames', needs: '', unlocked: () => true },
  { id: 'frame:coral', label: 'Coral frames', needs: 'A 3-day streak', unlocked: streakAtLeast(3) },
  { id: 'frame:mint', label: 'Mint frames', needs: 'A 3-day streak', unlocked: streakAtLeast(3) },
  { id: 'beanie', label: 'Beanie', needs: 'A 7-day streak', unlocked: streakAtLeast(7) },
  { id: 'scarf', label: 'Scarf', needs: 'A 14-day streak', unlocked: streakAtLeast(14) },
  { id: 'plant', label: 'Desk plant', needs: 'A 30-day streak', unlocked: streakAtLeast(30) },
  { id: 'frame:gold', label: 'Golden frames', needs: 'A 100-day streak', unlocked: streakAtLeast(100) },
  { id: 'cap:navy', label: 'Navy nightcap', needs: '', unlocked: () => true },
  { id: 'cap:plum', label: 'Plum nightcap', needs: 'Night owl, but responsible', unlocked: (_, b) => b.has('night-owl') },
  { id: 'cap:sunset', label: 'Sunset nightcap', needs: 'Night owl, but responsible', unlocked: (_, b) => b.has('night-owl') },
  { id: 'shades', label: 'Sunglasses', needs: 'Zero skips Monday', unlocked: (_, b) => b.has('zero-skips-monday') },
];

/** Whether the outfit is wearing an item. */
export function wearing(o: Outfit, id: ItemId): boolean {
  if (id.startsWith('frame:')) return o.frame === id.slice(6);
  if (id.startsWith('cap:')) return o.cap === id.slice(4);
  return o[id as 'beanie' | 'scarf' | 'plant' | 'shades'];
}

/** The outfit with an item put on, or taken off. Frames and caps swap; the rest toggle. */
export function toggleItem(o: Outfit, id: ItemId): Outfit {
  if (id.startsWith('frame:')) return { ...o, frame: id.slice(6) as FrameColor };
  if (id.startsWith('cap:')) return { ...o, cap: id.slice(4) as CapColor };
  const k = id as 'beanie' | 'scarf' | 'plant' | 'shades';
  return { ...o, [k]: !o[k] };
}

/** The outfit with anything no longer unlocked taken off (after deleting history, say). */
export function onlyUnlocked(o: Outfit, best: number, badges: ReadonlySet<string>): Outfit {
  let out = { ...o };
  for (const item of ITEMS) {
    if (item.unlocked(best, badges) || !wearing(out, item.id)) continue;
    if (item.id.startsWith('frame:')) out = { ...out, frame: 'classic' };
    else if (item.id.startsWith('cap:')) out = { ...out, cap: 'navy' };
    else out = toggleItem(out, item.id);
  }
  return out;
}

/** The next streak unlock to aim for, if any is left. */
export function nextUnlock(best: number): { days: number; label: string } | null {
  const steps: [number, string][] = [
    [3, 'new frame colours'],
    [7, 'a beanie'],
    [14, 'a scarf'],
    [30, 'a desk plant'],
    [100, 'golden frames'],
  ];
  const next = steps.find(([d]) => best < d);
  return next ? { days: next[0], label: next[1] } : null;
}
