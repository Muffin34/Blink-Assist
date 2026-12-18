/** True when running inside the Tauri app, false in a plain browser (web mode). */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** Window controls for the custom title bar. No-ops in web mode. */
export async function windowAction(action: 'minimize' | 'close'): Promise<void> {
  if (!isTauri()) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  const w = getCurrentWindow();
  await (action === 'minimize' ? w.minimize() : w.close());
}
