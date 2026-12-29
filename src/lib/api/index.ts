import { isTauri } from '../env';
import type { DaySummary, Progress, Settings, SettingsView, TodaySummary, UpdateInfo, Wrapped } from './types';

export type * from './types';

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const core = await import('@tauri-apps/api/core');
  return core.invoke<T>(command, args);
}

// The mock is loaded only in web mode and in the browser preview build (`--mode demo`),
// so the desktop app can never show made-up numbers and its build drops the mock entirely.
async function mock() {
  if (!import.meta.env.DEV && !import.meta.env.VITEST && import.meta.env.MODE !== 'demo') {
    throw new Error('Blink Assist must run inside the desktop app.');
  }
  return (await import('./mock')).mock;
}

export async function getToday(): Promise<TodaySummary> {
  return isTauri() ? invoke('get_today') : (await mock()).getToday();
}

/** The last `days` days, oldest first; the last one is today. */
export async function getHistory(days: number): Promise<DaySummary[]> {
  return isTauri() ? invoke('get_history', { days }) : (await mock()).getHistory(days);
}

export async function getSettings(): Promise<SettingsView> {
  return isTauri() ? invoke('get_settings') : (await mock()).getSettings();
}

/** Saves and applies settings; rejects with a message if a value is out of range. */
export async function setSettings(settings: Settings): Promise<Settings> {
  return isTauri() ? invoke('set_settings', { settings }) : (await mock()).setSettings(settings);
}

export async function restoreDefaults(): Promise<Settings> {
  return isTauri() ? invoke('restore_defaults') : (await mock()).restoreDefaults();
}

/** Returns whether Start with Windows is now on. */
export async function setStartWithWindows(on: boolean): Promise<boolean> {
  return isTauri() ? invoke('set_start_with_windows', { on }) : (await mock()).setStartWithWindows(on);
}

/** Opens the save dialog. Resolves to the saved file's name, or null if cancelled. */
export async function exportCsv(): Promise<string | null> {
  return isTauri() ? invoke('export_csv') : (await mock()).exportCsv();
}

export async function deleteHistory(): Promise<void> {
  return isTauri() ? invoke('delete_history') : (await mock()).deleteHistory();
}

/** Asks the project's releases for a newer version; the only time the app goes online. */
export async function checkForUpdate(): Promise<UpdateInfo | null> {
  return isTauri() ? invoke('check_for_update') : (await mock()).checkForUpdate();
}

/** Downloads, verifies and installs the newer version; the app closes and reopens. */
export async function installUpdate(): Promise<void> {
  return isTauri() ? invoke('install_update') : (await mock()).installUpdate();
}

export async function finishWelcome(): Promise<void> {
  return isTauri() ? invoke('finish_welcome') : (await mock()).finishWelcome();
}

/** Streak and badges, worked out from the history. */
export async function getProgress(): Promise<Progress> {
  return isTauri() ? invoke('get_progress') : (await mock()).getProgress();
}

/** Last week, Monday to Sunday. */
export async function getWrapped(): Promise<Wrapped> {
  return isTauri() ? invoke('get_wrapped') : (await mock()).getWrapped();
}

/** Opens the save dialog for a PNG. Resolves to the saved file's name, or null if cancelled. */
export async function saveImage(png: Uint8Array): Promise<string | null> {
  if (isTauri()) {
    const core = await import('@tauri-apps/api/core');
    // Sent as raw bytes, not a JSON array of numbers.
    return core.invoke<string | null>('save_image', png);
  }
  return (await mock()).saveImage(png);
}

/** Settings' "Play test sound" and the volume preview, at `volume` (0 to 100). False when
 *  Windows could not play it. */
export async function playTestSound(volume: number): Promise<boolean> {
  return isTauri() ? invoke('play_test_sound', { volume }) : (await mock()).playTestSound(volume);
}

export async function takeBreakNow(): Promise<void> {
  return isTauri() ? invoke('take_break_now') : (await mock()).takeBreakNow();
}

/** Calls `fn` when the settings change in another window or from the tray. */
export async function onSettingsChanged(fn: (s: Settings) => void): Promise<() => void> {
  if (isTauri()) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<Settings>('settings', (e) => fn(e.payload));
  }
  return (await mock()).onSettingsChanged(fn);
}
