import { describe, expect, it } from 'vitest';
import { isShortcut, shortcutFrom } from './shortcut';

const key = (code: string, mods: Partial<Record<'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey', boolean>> = {}) => ({
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  code,
  ...mods,
});

describe('shortcuts', () => {
  it('match the Rust rules', () => {
    for (const ok of ['', 'Ctrl+Alt+B', 'Alt+Shift+F9', 'Ctrl+1', 'Win+Ctrl+K', 'Ctrl+F12']) expect(isShortcut(ok)).toBe(true);
    for (const bad of ['B', 'Shift+B', 'Win+B', 'Ctrl+Ctrl+B', 'Ctrl+Alt+b', 'Ctrl+Alt+Esc', 'Ctrl+F13', 'Ctrl+Alt+', '+B'])
      expect(isShortcut(bad)).toBe(false);
  });

  it('turns a key press into a shortcut', () => {
    expect(shortcutFrom(key('KeyB', { ctrlKey: true, altKey: true }))).toBe('Ctrl+Alt+B');
    expect(shortcutFrom(key('Digit4', { altKey: true, shiftKey: true }))).toBe('Alt+Shift+4');
    expect(shortcutFrom(key('F5', { ctrlKey: true }))).toBe('Ctrl+F5');
    expect(shortcutFrom(key('KeyB'))).toBeNull();
    expect(shortcutFrom(key('ControlLeft', { ctrlKey: true }))).toBeNull();
    expect(shortcutFrom(key('Space', { ctrlKey: true }))).toBeNull();
  });
});
