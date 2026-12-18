import { isTauri } from '../platform';
import type { TodaySummary } from './types';

export { isTauri };
export type { TodaySummary };

async function invoke<T>(command: string): Promise<T> {
  const core = await import('@tauri-apps/api/core');
  return core.invoke<T>(command);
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
  return isTauri() ? invoke<TodaySummary>('get_today') : (await mock()).getToday();
}
