import { getSettings, onSettingsChanged, restoreDefaults, setSettings, type Settings } from '../../lib/api';

/** The settings this window shows, shared by the title bar, Settings page and Welcome. */
export const app = $state<{ settings: Settings | null; startWithWindows: boolean; shortcutWorks: boolean; failed: boolean }>({
  settings: null,
  startWithWindows: true,
  shortcutWorks: true,
  failed: false,
});

export async function loadSettings(): Promise<void> {
  try {
    const view = await getSettings();
    app.settings = view.settings;
    app.startWithWindows = view.startWithWindows;
    app.shortcutWorks = view.shortcutWorks;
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

// Saves run one at a time, each built on the settings the one before it left, so two quick
// changes (the sounds switch, then Night in the title bar) never undo each other.
let queue: Promise<unknown> = Promise.resolve();

function enqueue<T>(job: () => Promise<T>): Promise<T> {
  const run = queue.then(job);
  queue = run.catch(() => undefined);
  return run;
}

/** Puts the reminder timings back to 20-20-20, in turn with other saves. */
export function restore(): Promise<void> {
  return enqueue(async () => {
    app.settings = await restoreDefaults();
  });
}

/** Saves a change. Resolves to an error message, or null once it is saved. */
export function save(patch: Partial<Settings>): Promise<string | null> {
  return enqueue(async () => {
    if (!app.settings) return 'Settings are still loading.';
    try {
      app.settings = await setSettings({ ...app.settings, ...patch });
      // Every save tries a shortcut Windows refused before again.
      if (!app.shortcutWorks || 'shortcut' in patch) app.shortcutWorks = (await getSettings()).shortcutWorks;
      return null;
    } catch (e) {
      return typeof e === 'string' ? e : e instanceof Error ? e.message : 'That change could not be saved.';
    }
  });
}
