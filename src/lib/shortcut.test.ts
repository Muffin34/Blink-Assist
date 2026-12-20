import { describe, expect, it } from 'vitest';
import { isShortcut, shortcutFrom } from './shortcut';
import cases from './shortcut-cases.json';

const key = (code: string, mods: Partial<Record<'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey', boolean>> = {}) => ({
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  code,
  ...mods,
});

describe('shortcuts', () => {
  it('match the Rust rules (the same cases are checked in settings.rs)', () => {
    for (const ok of cases.good) expect(isShortcut(ok), ok).toBe(true);
    for (const bad of cases.bad) expect(isShortcut(bad), bad).toBe(false);
  });

  it('turns a key press into a shortcut', () => {
    expect(shortcutFrom(key('KeyB', { ctrlKey: true, altKey: true, shiftKey: true }))).toBe('Ctrl+Alt+Shift+B');
    // AltGr arrives as Ctrl+Alt: typing a character with it is not a shortcut.
    expect(shortcutFrom(key('KeyB', { ctrlKey: true, altKey: true }))).toBeNull();
    expect(shortcutFrom(key('Digit4', { altKey: true, shiftKey: true }))).toBe('Alt+Shift+4');
    expect(shortcutFrom(key('F5', { ctrlKey: true }))).toBe('Ctrl+F5');
    expect(shortcutFrom(key('KeyB'))).toBeNull();
    expect(shortcutFrom(key('ControlLeft', { ctrlKey: true }))).toBeNull();
    expect(shortcutFrom(key('Space', { ctrlKey: true }))).toBeNull();
  });
});
