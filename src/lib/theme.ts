export type Appearance = 'system' | 'day' | 'night' | 'scheduled';
export type Theme = 'day' | 'night';

/** Parses "HH:MM" (24-hour) into minutes since midnight, or null if malformed. */
function toMinutes(hhmm: string): number | null {
  const m = /^([01]\d|2[0-3]):([0-5]\d)$/.exec(hhmm);
  return m ? Number(m[1]) * 60 + Number(m[2]) : null;
}

/**
 * Decides which theme to show. Scheduled night runs from nightStart (inclusive)
 * to nightEnd (exclusive) and may cross midnight; equal times mean never night.
 */
export function resolveTheme(
  appearance: Appearance,
  systemDark: boolean,
  now: Date,
  nightStart: string,
  nightEnd: string,
): Theme {
  if (appearance === 'day' || appearance === 'night') return appearance;
  if (appearance === 'system') return systemDark ? 'night' : 'day';

  const start = toMinutes(nightStart);
  const end = toMinutes(nightEnd);
  if (start === null || end === null || start === end) return 'day';
  const t = now.getHours() * 60 + now.getMinutes();
  const isNight = start < end ? t >= start && t < end : t >= start || t < end;
  return isNight ? 'night' : 'day';
}

export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
}
