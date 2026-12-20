import './reminder.css';
import { newLook, render, themeFor, type CardState } from './card';
import { takeCardNumber } from './rotation';
import { blockBrowserMenu, isTauri } from '../../lib/env';

blockBrowserMenu();

// Day or Night comes with each state from the Appearance setting; "Match Windows" sends null.
const media = window.matchMedia('(prefers-color-scheme: dark)');
let last: CardState | null = null;
// The title, eye prompt and time of day are picked once: each break gets a fresh window.
const look = newLook(new Date(), Math.random);
// Each card shown moves the activity and eye-fact rotation on by one (kept on this PC
// only). A window made ahead of time gets no state until its card shows, and one closed
// before then never moves it.
let numbered = false;
function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}
if (!isTauri()) {
  // Web mode: ?hour=22 and ?month=11 try the night and December looks, ?card=1 a card number.
  const q = new URLSearchParams(location.search);
  const n = Number(q.get('card') ?? NaN);
  if (Number.isInteger(n) && n >= 0) {
    look.number = n;
    numbered = true;
  }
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
  if (!numbered) {
    look.number = takeCardNumber(storage());
    numbered = true;
  }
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
