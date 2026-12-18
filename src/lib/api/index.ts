import { isTauri } from '../platform';
import { mock } from './mock';
import type { TodaySummary } from './types';

export { isTauri };
export type { TodaySummary };

async function invoke<T>(command: string): Promise<T> {
  const core = await import('@tauri-apps/api/core');
  return core.invoke<T>(command);
}

export function getToday(): Promise<TodaySummary> {
  return isTauri() ? invoke<TodaySummary>('get_today') : mock.getToday();
}
