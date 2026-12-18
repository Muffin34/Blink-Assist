/** Today's totals, as shown on the Today page. Field names match the Rust command's camelCase JSON. */
export interface TodaySummary {
  breaksTaken: number;
  breaksDue: number;
  screenMinutes: number;
  longestStretchMinutes: number;
  /** null when reminders are paused or no break is scheduled. */
  nextBreakInMinutes: number | null;
}
