/**
 * What each break does, in turn. Every other break is the plain "look far away"; the ones in
 * between rotate through small eye exercises. A count kept in the card window's own storage
 * (on this PC only) moves the rotation and the eye facts along by one each card.
 */
export type Activity = 'look' | 'blink' | 'nearfar' | 'eight' | 'palm';

export const CYCLE: readonly Activity[] = ['look', 'blink', 'look', 'nearfar', 'look', 'eight', 'look', 'palm'];

/** The activity for the `n`th card, or always "look" when exercises are off. */
export function activityAt(n: number, exercises: boolean): Activity {
  if (!exercises) return 'look';
  const i = ((Math.floor(n) % CYCLE.length) + CYCLE.length) % CYCLE.length;
  return CYCLE[i];
}

export const COUNT_KEY = 'blink-assist.cards';

/** Reads this card's number and moves the count on. Without storage it picks at random. */
export function takeCardNumber(store: Pick<Storage, 'getItem' | 'setItem'> | null, rand: () => number = Math.random): number {
  try {
    if (!store) throw new Error('no storage');
    const n = Number(store.getItem(COUNT_KEY) ?? '0');
    const here = Number.isSafeInteger(n) && n >= 0 ? n : 0;
    store.setItem(COUNT_KEY, String(here + 1));
    return here;
  } catch {
    return Math.floor(rand() * 1000);
  }
}
