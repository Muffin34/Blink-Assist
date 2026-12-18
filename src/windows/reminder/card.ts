/** What the card shows. Matches `CardState` in src-tauri/src/reminder.rs. */
export type Outcome = 'taken' | 'snoozed' | 'skipped';
export interface CardState {
  phase: 'run' | 'done';
  remainingMs: number;
  breakMs: number;
  paused: boolean;
  outcome: Outcome | null;
  /** Minutes until the next card after this one ends (the interval, or the snooze). */
  nextMinutes: number;
  /** The Snooze button's length, in minutes. */
  snoozeMinutes: number;
  /** Day or night from the Appearance setting; null follows Windows. */
  night: boolean | null;
  /** Play the soft chime when the card appears. */
  chime: boolean;
}

export function themeFor(night: boolean | null, systemDark: boolean): 'day' | 'night' {
  return (night ?? systemDark) ? 'night' : 'day';
}

/** True when this state starts a new card, so the chime should play once. */
export function startsCard(prev: CardState | null, next: CardState): boolean {
  return next.phase === 'run' && (prev === null || prev.phase !== 'run');
}

export function pillText(outcome: Outcome, nextMinutes: number): string {
  const mins = `${nextMinutes} minute${nextMinutes === 1 ? '' : 's'}`;
  switch (outcome) {
    case 'taken':
      return `Break taken. Next one in ${mins}.`;
    case 'snoozed':
      return `Snoozed. Back in ${mins}.`;
    case 'skipped':
      return `Skipped. Next one in ${mins}.`;
  }
}

/** Whole seconds left, rounded up so the card never shows 0s while still running. */
export function secondsLeft(remainingMs: number): number {
  return Math.max(0, Math.ceil(remainingMs / 1000));
}

export function progress(s: Pick<CardState, 'remainingMs' | 'breakMs'>): number {
  if (s.breakMs <= 0) return 1;
  return Math.min(1, Math.max(0, 1 - s.remainingMs / s.breakMs));
}

export function render(s: CardState, doc: Document = document): void {
  const card = doc.getElementById('card')!;
  const pill = doc.getElementById('pill')!;
  if (s.phase === 'done' && s.outcome) {
    card.hidden = true;
    pill.hidden = false;
    doc.getElementById('pill-text')!.textContent = pillText(s.outcome, s.nextMinutes);
    return;
  }
  card.hidden = false;
  pill.hidden = true;
  card.classList.toggle('paused', s.paused);
  doc.documentElement.style.setProperty('--progress', `${(progress(s) * 100).toFixed(1)}%`);
  doc.getElementById('snooze')!.textContent = `Snooze ${s.snoozeMinutes} min`;
  doc.getElementById('left')!.textContent = `${secondsLeft(s.remainingMs)}s`;
  doc.getElementById('status')!.textContent = s.paused ? 'Paused, mouse moved' : 'Keep looking';
}
