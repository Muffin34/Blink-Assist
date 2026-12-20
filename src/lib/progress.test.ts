import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { BADGES, ITEMS, nextUnlock, onlyUnlocked, toggleItem, wearing } from './progress';
import { DEFAULT_OUTFIT } from './specs';

describe('Specs grows with you', () => {
  it('has a text for every badge Rust can give', () => {
    // The same ids, in the same order, as BADGES in src-tauri/src/progress.rs.
    const rs = readFileSync(new URL('../../src-tauri/src/progress.rs', import.meta.url), 'utf8');
    const list = /pub const BADGES: \[&str; \d+\] = \[([^\]]*)\]/.exec(rs)?.[1] ?? '';
    const rustIds = [...list.matchAll(/"([a-z-]+)"/g)].map((m) => m[1]);
    expect(rustIds.length).toBe(14);
    expect(BADGES.map((b) => b.id)).toEqual(rustIds);
  });

  it('unlocks items with the best streak and with badges', () => {
    const none = new Set<string>();
    const unlocked = (best: number, b = none) => ITEMS.filter((i) => i.unlocked(best, b)).map((i) => i.id);
    expect(unlocked(0)).toEqual(['frame:classic', 'cap:navy']);
    expect(unlocked(7)).toContain('beanie');
    expect(unlocked(7)).not.toContain('scarf');
    expect(unlocked(100)).toContain('frame:gold');
    expect(unlocked(0, new Set(['night-owl', 'zero-skips-monday']))).toEqual(
      expect.arrayContaining(['cap:plum', 'cap:sunset', 'shades']),
    );
  });

  it('puts items on and takes them off', () => {
    let o = toggleItem(DEFAULT_OUTFIT, 'beanie');
    expect(wearing(o, 'beanie')).toBe(true);
    o = toggleItem(o, 'frame:mint');
    expect(o.frame).toBe('mint');
    expect(wearing(o, 'frame:classic')).toBe(false);
    o = toggleItem(o, 'beanie');
    expect(o.beanie).toBe(false);
  });

  it('takes off what is no longer unlocked', () => {
    const dressed = { ...DEFAULT_OUTFIT, frame: 'gold' as const, scarf: true, shades: true, cap: 'plum' as const };
    expect(onlyUnlocked(dressed, 0, new Set())).toEqual(DEFAULT_OUTFIT);
    expect(onlyUnlocked(dressed, 100, new Set(['night-owl', 'zero-skips-monday']))).toEqual(dressed);
  });

  it('says what the next streak unlock is', () => {
    expect(nextUnlock(0)).toEqual({ days: 3, label: 'new frame colours' });
    expect(nextUnlock(29)?.days).toBe(30);
    expect(nextUnlock(100)).toBeNull();
  });
});
