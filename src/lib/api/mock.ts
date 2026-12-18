import type { TodaySummary } from './types';

/** In-browser stand-in for the Rust backend, used by `npm run dev:web` and tests. */
export const mock = {
  async getToday(): Promise<TodaySummary> {
    return {
      breaksTaken: 13,
      breaksDue: 16,
      screenMinutes: 370,
      longestStretchMinutes: 40,
      nextBreakInMinutes: 8,
    };
  },
};
