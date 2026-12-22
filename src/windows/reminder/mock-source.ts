import type { CardState, Outcome } from './card';
import { DEFAULT_OUTFIT } from '../../lib/specs';
import { isVoice } from '../../lib/voice';

/**
 * Browser stand-in for the scheduler (web mode and the preview build): a 20 s countdown that
 * pauses while you move the mouse or type over the page, like the real card does system-wide.
 */
export function startMock(onState: (s: CardState) => void) {
  const params = new URLSearchParams(location.search);
  // ?standup tries the stand-up break, ?held=120 the card after a long fullscreen movie,
  // and ?exercises=0 and ?facts=0 those settings turned off.
  const standup = params.has('standup');
  const breakMs = standup ? 120_000 : 20_000;
  let remaining = breakMs;
  let lastInput = -Infinity;
  let done: Outcome | null = null;
  let last = performance.now();
  // ?theme=night or ?theme=day stands in for the Appearance setting.
  const theme = new URLSearchParams(location.search).get('theme');
  const night = theme === 'night' ? true : theme === 'day' ? false : null;
  // ?voice=calm and ?breathing stand in for those settings.
  const v = params.get('voice');
  const voice = isVoice(v) ? v : 'bestie';
  const breathing = params.has('breathing');
  // Strict breaks, as in the app: after the grace, input starts the countdown again, and
  // the card is missed 2 minutes after it appeared. ?strict=0 turns them off; ?grace=0
  // skips the grace (for tests).
  const strict = params.get('strict') !== '0' && !standup;
  const grace = Number(params.get('grace') ?? 5000);
  const shownAt = performance.now();
  let restarts = 0;
  let restarting = false;
  // ?back tries the hello after time away; ?taken=6&due=7 a day so far (taken, due).
  const back = params.has('back');
  const dayTaken = Math.max(0, Number(params.get('taken') ?? 2) || 0);
  const dayDue = Math.max(dayTaken, Number(params.get('due') ?? 2) || 0);
  // Where the pointer is, for Specs' eyes; the app reads it system-wide.
  let pointer: [number, number] | null = null;
  const gaze = (): [number, number] | null => {
    const m = document.getElementById('mascot')?.getBoundingClientRect();
    if (!pointer || !m) return null;
    const dx = pointer[0] - (m.left + m.width / 2);
    const dy = pointer[1] - (m.top + m.height / 2);
    const len = Math.hypot(dx, dy);
    return len < 1 ? null : [Math.round((dx / len) * 100), Math.round((dy / len) * 100)];
  };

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
      kind: standup ? 'standup' : 'eyes',
      heldMinutes: Number(params.get('held') ?? 0) || 0,
      exercises: params.get('exercises') !== '0',
      facts: params.get('facts') !== '0',
      // ?card=1 tries a card number (the app counts them).
      number: Math.max(0, Math.floor(Number(params.get('card')) || 0)),
      restarts,
      back,
      dayTaken,
      dayDue,
      gaze: paused ? gaze() : null,
    });

  const onInput = () => (lastInput = performance.now());
  window.addEventListener('mousemove', (e) => {
    pointer = [e.clientX, e.clientY];
    onInput();
  });
  window.addEventListener('keydown', onInput);

  const timer = setInterval(() => {
    const now = performance.now();
    const dt = now - last;
    last = now;
    if (done) return;
    const paused = now - lastInput < 1000;
    const restart = strict && paused && lastInput > shownAt + grace;
    if (restart && !restarting) restarts++;
    restarting = restart;
    if (restart) remaining = breakMs;
    else if (!paused) remaining = Math.max(0, remaining - dt);
    if (remaining === 0) done = 'taken';
    if (strict && !done && now - shownAt >= 120_000) {
      // Missed: the real card just closes, with no pill.
      clearInterval(timer);
      document.getElementById('card')!.hidden = true;
      return;
    }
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
