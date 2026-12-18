<script lang="ts">
  import { finishWelcome, setStartWithWindows, takeBreakNow } from '../../../lib/api';
  import { windowAction } from '../../../lib/platform';
  import { app } from '../store.svelte';

  let note = $state('');
  const interval = $derived(app.settings?.intervalMin ?? 20);
  const away = $derived(app.settings?.breakSec ?? 20);

  async function startup() {
    try {
      app.startWithWindows = await setStartWithWindows(!app.startWithWindows);
    } catch {
      note = 'Windows did not accept the change. You can set it later in Settings.';
    }
  }

  async function done() {
    try {
      await finishWelcome();
    } finally {
      void windowAction('close');
    }
  }

  async function demo() {
    try {
      await takeBreakNow();
      note = 'A reminder is on its way to the top-right corner.';
    } catch {
      note = "The reminder couldn't be shown just now.";
    }
  }
</script>

<div class="welcome" data-tauri-drag-region>
  <svg class="eye" aria-hidden="true" width="44" height="44" viewBox="0 0 30 30">
    <path
      d="M3 15c3.5-5.5 7.5-8 12-8s8.5 2.5 12 8c-3.5 5.5-7.5 8-12 8s-8.5-2.5-12-8z"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linejoin="round"
    />
    <circle class="pupil" cx="15" cy="15" r="3.6" />
  </svg>
  <h1 data-tauri-drag-region>Blink Assist is running</h1>
  <p class="lead" data-tauri-drag-region>
    It lives in the tray next to the clock. You can close this window; reminders keep working.
  </p>

  <ul>
    <li>After every {interval} minutes at the screen, a small card appears at the top-right.</li>
    <li>Look at something 20 feet away for {away} seconds, and blink slowly.</li>
    <li>Away from your desk, or in a fullscreen game, video or slideshow? It stays quiet.</li>
  </ul>

  <div class="row">
    <span>Start with Windows</span>
    <button
      type="button"
      class="switch"
      role="switch"
      aria-checked={app.startWithWindows}
      aria-label="Start with Windows"
      onclick={startup}><span class="knob"></span></button
    >
  </div>

  <p class="note" role="status">{note}</p>

  <div class="buttons">
    <button type="button" class="btn" onclick={demo}>Show me a reminder</button>
    <button type="button" class="btn primary" onclick={done}>Got it</button>
  </div>
</div>

<style>
  .welcome {
    height: 100vh;
    padding: 36px 40px 28px;
    display: flex;
    flex-direction: column;
    background: var(--win);
    user-select: none;
  }
  .eye {
    color: var(--ink);
  }
  .pupil {
    fill: var(--accent);
  }
  h1 {
    margin: 16px 0 0;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .lead {
    margin: 6px 0 0;
    font-size: 14px;
    line-height: 1.5;
    color: var(--muted);
  }
  ul {
    margin: 24px 0 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 12px;
    font-size: 14px;
    line-height: 1.45;
  }
  li {
    padding-left: 18px;
    position: relative;
  }
  li::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0.5em;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--sun);
  }
  .row {
    margin-top: auto;
    padding: 14px 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-top: 1px solid var(--line);
    font-size: 14px;
  }
  .switch {
    width: 40px;
    height: 22px;
    padding: 2px;
    border: none;
    border-radius: 11px;
    background: var(--seg);
    cursor: pointer;
    display: flex;
  }
  .switch[aria-checked='true'] {
    background: var(--accent-strong);
  }
  .knob {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
    transition: transform 0.15s;
  }
  .switch[aria-checked='true'] .knob {
    transform: translateX(18px);
  }
  .note {
    margin: 0;
    min-height: 1.4em;
    font-size: 12px;
    color: var(--muted);
  }
  .buttons {
    margin-top: 8px;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .btn {
    height: 36px;
    padding: 0 16px;
    border-radius: 8px;
    border: 1px solid var(--field-border);
    background: var(--field);
    font-size: 14px;
    font-weight: 500;
    cursor: pointer;
  }
  .btn:hover {
    background: var(--hover);
  }
  .btn.primary {
    background: var(--accent-strong);
    border-color: var(--accent-strong);
    color: #fff;
  }
</style>
