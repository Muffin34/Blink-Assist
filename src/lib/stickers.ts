/**
 * Badges as stickers on the corkboard in Specs' room. A sticker earned since you last looked
 * lands on the board with a cheer; the first look ever only notes what is already there.
 * What has been seen is kept in this window's local storage, on this PC only.
 */
const KEY = 'blink.stickers.v1';

type Store = Pick<Storage, 'getItem' | 'setItem'> | null;

/** The stickers already seen, or null before the first look. */
export function readStickers(store: Store): Set<string> | null {
  try {
    const raw = store?.getItem(KEY);
    if (raw == null) return null;
    const list: unknown = JSON.parse(raw);
    return new Set(Array.isArray(list) ? list.filter((x): x is string => typeof x === 'string') : []);
  } catch {
    return null;
  }
}

export function writeStickers(store: Store, seen: Iterable<string>): void {
  try {
    store?.setItem(KEY, JSON.stringify([...seen]));
  } catch {
    // Storage full or blocked: the next look cheers again, which is harmless.
  }
}

/** The stickers earned since the last look, in the order given. None on the first look. */
export function newStickers(earned: readonly string[], seen: Set<string> | null): string[] {
  if (!seen) return [];
  return earned.filter((id) => !seen.has(id));
}
