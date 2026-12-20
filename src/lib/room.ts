/**
 * Specs' room: decor that arrives as breaks add up. It follows the total breaks taken,
 * which never goes down, so nothing once in the room ever leaves.
 */
export type RoomItemId = 'rug' | 'poster' | 'lamp' | 'window' | 'shelf' | 'monstera';

export interface RoomItem {
  id: RoomItemId;
  label: string;
  /** Total breaks taken that bring it in. */
  at: number;
}

export const ROOM_ITEMS: RoomItem[] = [
  { id: 'rug', label: 'a rug', at: 10 },
  { id: 'poster', label: 'an eye chart poster', at: 50 },
  { id: 'lamp', label: 'a floor lamp', at: 150 },
  { id: 'window', label: 'a window with a far view', at: 300 },
  { id: 'shelf', label: 'a bookshelf', at: 600 },
  { id: 'monstera', label: 'a big leafy plant', at: 1000 },
];

/** The decor in the room after `taken` breaks. */
export function roomItems(taken: number): Set<RoomItemId> {
  return new Set(ROOM_ITEMS.filter((i) => taken >= i.at).map((i) => i.id));
}

/** The next piece of decor and how many breaks until it arrives; null once the room is done. */
export function nextRoomItem(taken: number): { item: RoomItem; left: number } | null {
  const item = ROOM_ITEMS.find((i) => taken < i.at);
  return item ? { item, left: item.at - taken } : null;
}
