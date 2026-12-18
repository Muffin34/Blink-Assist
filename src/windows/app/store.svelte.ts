import { getSettings, onSettingsChanged, setSettings, type Settings } from '../../lib/api';

/** The settings this window shows, shared by the title bar, Settings page and Welcome. */
export const app = $state<{ settings: Settings | null; startWithWindows: boolean; failed: boolean }>({
  settings: null,
  startWithWindows: true,
  failed: false,
});

export async function loadSettings(): Promise<void> {
  try {
    const view = await getSettings();
    app.settings = view.settings;
    app.startWithWindows = view.startWithWindows;
  } catch {
    app.failed = true;
  }
}

/** Follows changes made in the other window or the tray. Returns the stop function. */
export function followSettings(): () => void {
  let stop: (() => void) | undefined;
  let cancelled = false;
  void onSettingsChanged((s) => (app.settings = s)).then((un) => (cancelled ? un() : (stop = un)));
  return () => {
    cancelled = true;
    stop?.();
  };
}

/** Saves a change. Resolves to an error message, or null once it is saved. */
export async function save(patch: Partial<Settings>): Promise<string | null> {
  if (!app.settings) return 'Settings are still loading.';
  try {
    app.settings = await setSettings({ ...app.settings, ...patch });
    return null;
  } catch (e) {
    return typeof e === 'string' ? e : e instanceof Error ? e.message : 'That change could not be saved.';
  }
}
