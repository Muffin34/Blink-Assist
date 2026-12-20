/**
 * Global shortcuts as the Settings page writes them ("Ctrl+Alt+B"). The same rules as
 * `is_shortcut` in src-tauri/src/settings.rs: Ctrl or Alt, optional Shift and Win, then one
 * letter, digit or F1 to F12. Empty means no shortcut.
 */
const MODS = ['Ctrl', 'Alt', 'Shift', 'Win'] as const;

export function isShortcut(s: string): boolean {
  if (s === '') return true;
  if (s.length > 40) return false;
  const parts = s.split('+');
  const key = parts.pop() ?? '';
  const keyOk = /^[A-Z0-9]$/.test(key) || /^F([1-9]|1[0-2])$/.test(key);
  const modsOk =
    parts.length > 0 &&
    parts.every((m) => (MODS as readonly string[]).includes(m)) &&
    new Set(parts).size === parts.length &&
    (parts.includes('Ctrl') || parts.includes('Alt'));
  return keyOk && modsOk;
}

/** The shortcut a key press makes, or null while only modifiers are held or the key can't be used. */
export function shortcutFrom(e: Pick<KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey' | 'code'>): string | null {
  let key: string | null = null;
  const m = /^(?:Key([A-Z])|Digit([0-9])|(F(?:[1-9]|1[0-2])))$/.exec(e.code);
  if (m) key = m[1] ?? m[2] ?? m[3];
  if (!key) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push('Ctrl');
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  if (e.metaKey) mods.push('Win');
  const s = [...mods, key].join('+');
  return isShortcut(s) ? s : null;
}
