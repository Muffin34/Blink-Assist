import { describe, expect, it } from 'vitest';
import { nextRoomItem, ROOM_ITEMS, roomItems } from './room';

describe("Specs' room", () => {
  it('fills up as breaks add up, in order', () => {
    expect(roomItems(0).size).toBe(0);
    expect([...roomItems(10)]).toEqual(['rug']);
    expect([...roomItems(412)]).toEqual(['rug', 'poster', 'lamp', 'window']);
    expect(roomItems(5000).size).toBe(ROOM_ITEMS.length);
    const at = ROOM_ITEMS.map((i) => i.at);
    expect(at).toEqual([...at].sort((a, b) => a - b));
  });

  it('says what comes next', () => {
    expect(nextRoomItem(0)).toEqual({ item: ROOM_ITEMS[0], left: 10 });
    expect(nextRoomItem(412)?.item.id).toBe('shelf');
    expect(nextRoomItem(412)?.left).toBe(188);
    expect(nextRoomItem(1000)).toBeNull();
  });
});
