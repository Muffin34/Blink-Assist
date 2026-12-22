import { describe, expect, it } from 'vitest';
import { newStickers, readStickers, writeStickers } from './stickers';

function memory() {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
}

describe('stickers', () => {
  it('cheers nothing on the first look', () => {
    expect(newStickers(['first-blink', 'warming-up'], null)).toEqual([]);
  });

  it('finds the stickers earned since the last look', () => {
    const store = memory();
    expect(readStickers(store)).toBeNull();
    writeStickers(store, ['first-blink']);
    expect(newStickers(['first-blink', 'warming-up', 'hundred-club'], readStickers(store))).toEqual(['warming-up', 'hundred-club']);
  });

  it('survives storage that is broken or blocked', () => {
    const bad = { getItem: () => '{not json', setItem: () => { throw new Error('full'); } };
    expect(readStickers(bad)).toBeNull();
    expect(() => writeStickers(bad, ['x'])).not.toThrow();
    expect(readStickers({ getItem: () => '"text"', setItem: () => {} })).toEqual(new Set());
    expect(readStickers(null)).toBeNull();
  });
});
