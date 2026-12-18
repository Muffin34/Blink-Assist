import './reminder.css';

// M1: a static preview of the card that follows the Windows light/dark setting.
// The countdown, pause-on-input, Snooze and Skip are wired to the scheduler in M4.
const media = window.matchMedia('(prefers-color-scheme: dark)');
const apply = () => (document.documentElement.dataset.theme = media.matches ? 'night' : 'day');
apply();
media.addEventListener('change', apply);
