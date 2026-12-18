import { isTauri } from './env';

export { isTauri };

/** Window controls for the custom title bar. No-ops in web mode. */
export async function windowAction(action: 'minimize' | 'close'): Promise<void> {
  if (!isTauri()) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  const w = getCurrentWindow();
  await (action === 'minimize' ? w.minimize() : w.close());
}
