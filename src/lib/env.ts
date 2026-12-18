/** True when running inside the Tauri app, false in a plain browser (web mode). Kept on its
 * own so the reminder card can use it without loading the window controls. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}
