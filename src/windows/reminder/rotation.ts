/**
 * What each break does, in turn. Every other break is the plain "look far away"; the ones in
 * between rotate through small eye exercises. The app numbers each card shown, which moves
 * the rotation and the eye facts along by one.
 */
export type Activity = 'look' | 'blink' | 'nearfar' | 'eight' | 'palm';

export const CYCLE: readonly Activity[] = ['look', 'blink', 'look', 'nearfar', 'look', 'eight', 'look', 'palm'];

/** The activity for the `n`th card, or always "look" when exercises are off. */
export function activityAt(n: number, exercises: boolean): Activity {
  if (!exercises) return 'look';
  const i = ((Math.floor(n) % CYCLE.length) + CYCLE.length) % CYCLE.length;
  return CYCLE[i];
}
