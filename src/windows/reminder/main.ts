import './reminder.css';
import { render, type CardState } from './card';
import { isTauri } from '../../lib/platform';

// Follows the Windows light/dark setting (the shared Day/Night choice arrives in M6).
const media = window.matchMedia('(prefers-color-scheme: dark)');
const applyTheme = () =>
  (document.documentElement.dataset.theme = media.matches ? 'night' : 'day');
applyTheme();
media.addEventListener('change', applyTheme);

const show = (s: CardState | null) => {
  if (s) render(s);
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
