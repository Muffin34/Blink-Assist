import type { CardState, Outcome } from './card';
import { DEFAULT_OUTFIT } from '../../lib/specs';
import { isVoice } from '../../lib/voice';

/**
 * Browser stand-in for the scheduler (web mode and the preview build): a 20 s countdown that
 * pauses while you move the mouse or type over the page, like the real card does system-wide.
 */
export function startMock(onState: (s: CardState) => void) {
  const breakMs = 20_000;
  let remaining = breakMs;
  let lastInput = -Infinity;
  let done: Outcome | null = null;
  let last = performance.now();
  // ?theme=night or ?theme=day stands in for the Appearance setting.
  const theme = new URLSearchParams(location.search).get('theme');
  const night = theme === 'night' ? true : theme === 'day' ? false : null;
  // ?voice=calm and ?breathing stand in for those settings.
  const params = new URLSearchParams(location.search);
  const v = params.get('voice');
  const voice = isVoice(v) ? v : 'bestie';
  const breathing = params.has('breathing');

  const emit = (paused = false) =>
    onState({
      phase: done ? 'done' : 'run',
      remainingMs: remaining,
      breakMs,
      paused,
      outcome: done,
      nextMinutes: done === 'snoozed' ? 5 : 20,
      snoozeMinutes: 5,
      night,
      voice,
      breathing,
      outfit: DEFAULT_OUTFIT,
    });

  const onInput = () => (lastInput = performance.now());
  window.addEventListener('mousemove', onInput);
  window.addEventListener('keydown', onInput);

  const timer = setInterval(() => {
    const now = performance.now();
    const dt = now - last;
    last = now;
    if (done) return;
    const paused = now - lastInput < 1000;
    if (!paused) remaining = Math.max(0, remaining - dt);
    if (remaining === 0) done = 'taken';
    emit(paused);
  }, 250);
  emit();

  const finish = (o: Outcome) => {
    done = o;
    emit();
  };
  return {
    snooze: () => finish('snoozed'),
    skip: () => finish('skipped'),
    stop: () => clearInterval(timer),
  };
}
