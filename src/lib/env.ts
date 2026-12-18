/** True when running inside the Tauri app, false in a plain browser (web mode). Kept on its
 * own so the reminder card can use it without loading the window controls. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** Hides WebView2's browser menu (Back, Reload, Save as, Print) in the app's windows. Text
 * fields keep theirs, for cut, copy and paste. */
export function blockBrowserMenu(): void {
  if (!isTauri()) return;
  document.addEventListener('contextmenu', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement)) e.preventDefault();
  });
}
