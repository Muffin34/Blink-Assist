import './reminder.css';
import { newLook, render, themeFor, type CardState } from './card';
import { blockBrowserMenu, isTauri } from '../../lib/env';

blockBrowserMenu();

// Day or Night comes with each state from the Appearance setting; "Match Windows" sends null.
const media = window.matchMedia('(prefers-color-scheme: dark)');
let last: CardState | null = null;
// The title, eye prompt and time of day are picked once: each break gets a fresh window.
const look = newLook(new Date(), Math.random);
if (!isTauri()) {
  // Web mode: ?hour=22 and ?month=11 try the night and December looks.
  const q = new URLSearchParams(location.search);
  const hour = Number(q.get('hour') ?? NaN);
  const month = Number(q.get('month') ?? NaN);
  if (Number.isInteger(hour) && hour >= 0 && hour < 24) look.hour = hour;
  if (Number.isInteger(month) && month >= 0 && month < 12) look.month = month;
}
const applyTheme = () =>
  (document.documentElement.dataset.theme = themeFor(last?.night ?? null, media.matches));
applyTheme();
media.addEventListener('change', applyTheme);

const show = (s: CardState | null) => {
  if (!s) return;
  // A new break can arrive in the window still showing the last one's pill: start its look
  // afresh, so it doesn't inherit the last card's words, hello or "caught you".
  if (last && s.phase === 'run' && (last.phase === 'done' || s.number !== last.number)) {
    Object.assign(look, { ...newLook(new Date(), Math.random), hour: look.hour, month: look.month });
  }
  // The app numbers each card shown, for the exercise and fact rotation.
  look.number = s.number;
  last = s;
  applyTheme();
  render(s, look, performance.now());
};

async function connect(): Promise<{ snooze(): void; skip(): void }> {
  if (!isTauri()) {
    // Browser stand-in for web mode and the preview build only; the app build drops it.
    if (!import.meta.env.DEV && import.meta.env.MODE !== 'demo') {
      throw new Error('Blink Assist must run inside the desktop app.');
    }
    const { startMock } = await import('./mock-source');
    return startMock(show);
  }
  const [{ listen }, { invoke }] = await Promise.all([
    import('@tauri-apps/api/event'),
    import('@tauri-apps/api/core'),
  ]);
  // Listen first, then ask for the current state, so no update is missed in between. Once an
  // event has arrived it is newer than the pulled state, so the pull is then ignored.
  let heard = false;
  await listen<CardState>('reminder', (e) => {
    heard = true;
    show(e.payload);
  });
  const pulled = await invoke<CardState | null>('reminder_state');
  if (!heard) show(pulled);
  return {
    snooze: () => void invoke('reminder_snooze'),
    skip: () => void invoke('reminder_skip'),
  };
}

const actions = connect();
document.getElementById('snooze')!.addEventListener('click', () => void actions.then((a) => a.snooze()));
document.getElementById('skip')!.addEventListener('click', () => void actions.then((a) => a.skip()));
