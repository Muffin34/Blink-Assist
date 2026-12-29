<script lang="ts">
  import {
    checkForUpdate,
    deleteHistory,
    exportCsv,
    installUpdate,
    playTestSound,
    setStartWithWindows,
    type Appearance,
    type Retention,
    type Settings,
  } from '../../../lib/api';
  import { LIMITS } from '../../../lib/api/types';
  import { tick } from 'svelte';
  import { app, restore, save } from '../store.svelte';
  import { VOICES } from '../../../lib/app-voice';
  import type { Voice } from '../../../lib/voice';
  import { shortcutFrom } from '../../../lib/shortcut';

  type NumKey = keyof typeof LIMITS;
  type BoolKey =
    | 'pauseOnInput'
    | 'strictBreaks'
    | 'respectFullscreen'
    | 'sounds'
    | 'breathing'
    | 'exercises'
    | 'facts'
    | 'standup'
    | 'watching';

  let errors = $state<Partial<Record<keyof Settings | 'general', string>>>({});
  let note = $state<Partial<Record<'defaults' | 'export' | 'delete' | 'startup' | 'sound', string>>>({});
  let confirming = $state(false);
  let busy = $state(false);

  // Updates: nothing is fetched until you click.
  type UpdatePhase = 'idle' | 'checking' | 'current' | 'available' | 'installing' | 'failed';
  let update = $state<{ phase: UpdatePhase; version?: string; message?: string }>({ phase: 'idle' });

  async function check() {
    update = { phase: 'checking' };
    try {
      const found = await checkForUpdate();
      update = found ? { phase: 'available', version: found.version } : { phase: 'current' };
    } catch (e) {
      update = { phase: 'failed', message: typeof e === 'string' ? e : "Couldn't check for updates. Try again." };
    }
  }

  async function install() {
    const version = update.version;
    update = { phase: 'installing', version };
    try {
      await installUpdate();
    } catch (e) {
      update = { phase: 'failed', message: typeof e === 'string' ? e : "The update couldn't be installed. Try again." };
    }
  }

  const s = $derived(app.settings);

  // The slider's number while you drag it; saved, with a preview, when you let go.
  let dragging = $state<number | null>(null);
  const volume = $derived(dragging ?? s?.volume ?? 35);

  async function setVolume(v: number) {
    dragging = v;
    if (v > 0) void playTestSound(v).catch(() => false);
    await commit('volume', { volume: v });
    // Hand back to the saved value only if nothing newer came in meanwhile.
    if (dragging === v) dragging = null;
  }

  async function testSound() {
    let played = false;
    try {
      played = await playTestSound(volume);
    } catch {
      played = false;
    }
    note = {
      ...note,
      sound: played
        ? 'Playing. Not hearing it? In Windows, right-click the speaker icon, open Volume mixer, and check Blink Assist and your output device.'
        : "Windows couldn't play the sound. Check that speakers or headphones are connected and chosen as the output.",
    };
  }

  async function commit(key: keyof Settings, patch: Partial<Settings>) {
    const err = await save(patch);
    errors = { ...errors, [key]: err ?? undefined };
  }

  function setNumber(key: NumKey, input: HTMLInputElement) {
    const [lo, hi] = LIMITS[key];
    const v = Number(input.value);
    if (input.value.trim() === '' || !Number.isInteger(v) || v < lo || v > hi) {
      errors = { ...errors, [key]: `Choose a whole number from ${lo} to ${hi}.` };
      return;
    }
    void commit(key, { [key]: v });
  }

  /** Puts focus back on the control that opened a confirmation, once it is shown again. */
  const refocus = (id: string) => void tick().then(() => document.getElementById(id)?.focus());

  /** Both night-hours inputs share one message, kept under nightStart. */
  function setNight(key: 'nightStart' | 'nightEnd', value: string) {
    if (!s) return;
    const next = { nightStart: s.nightStart, nightEnd: s.nightEnd, [key]: value };
    if (!/^\d\d:\d\d$/.test(value)) {
      errors = { ...errors, nightStart: 'Enter a time, like 19:00.' };
    } else if (next.nightStart === next.nightEnd) {
      errors = { ...errors, nightStart: 'Night needs different start and end times.' };
    } else {
      void save({ [key]: value }).then((err) => (errors = { ...errors, nightStart: err ?? undefined }));
    }
  }

  const toggle = (key: BoolKey) => s && void commit(key, { [key]: !s[key] });

  async function defaults() {
    try {
      await restore();
      errors = {};
      note = { ...note, defaults: 'Back to 20-20-20.' };
    } catch {
      note = { ...note, defaults: 'The defaults could not be restored. Try again.' };
    }
  }

  async function startup() {
    try {
      app.startWithWindows = await setStartWithWindows(!app.startWithWindows);
      note = { ...note, startup: '' };
    } catch {
      note = { ...note, startup: 'Windows did not accept the change. Try again.' };
    }
  }

  async function exportFile() {
    busy = true;
    note = { ...note, export: '' };
    try {
      const name = await exportCsv();
      if (name) note = { ...note, export: `Saved as ${name}.` };
    } catch (e) {
      note = { ...note, export: typeof e === 'string' ? e : 'The file could not be saved. Try another folder.' };
    } finally {
      busy = false;
    }
  }

  async function erase() {
    busy = true;
    try {
      await deleteHistory();
      note = { ...note, delete: 'All history is deleted.' };
      confirming = false;
      refocus('delete-btn');
    } catch (e) {
      note = { ...note, delete: typeof e === 'string' ? e : "History couldn't be deleted. Try again." };
    } finally {
      busy = false;
    }
  }

  // The shortcut is recorded from the next key press with Ctrl or Alt held.
  let recording = $state(false);
  function startRecording() {
    recording = true;
    errors = { ...errors, shortcut: undefined };
  }
  function recordKey(e: KeyboardEvent) {
    if (!recording) return;
    if (e.key === 'Escape') {
      recording = false;
      return;
    }
    if (e.key === 'Tab') return;
    e.preventDefault();
    const sc = shortcutFrom(e);
    if (sc) {
      recording = false;
      void commit('shortcut', { shortcut: sc });
    } else if (!['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) {
      errors = { ...errors, shortcut: 'Hold Ctrl or Alt, then press a letter, a number or F1 to F12. With Ctrl and Alt together, hold Shift too.' };
    }
  }
  const voiceSample = $derived(VOICES.find((v) => v.id === s?.voice)?.sample ?? '');

  const appearances: { id: Appearance; label: string }[] = [
    { id: 'system', label: 'Match Windows' },
    { id: 'day', label: 'Day' },
    { id: 'night', label: 'Night' },
    { id: 'scheduled', label: 'Scheduled' },
  ];
  // Longest first; picking a shorter one deletes the older days, so it asks first.
  const keepRank: Record<Retention, number> = { forever: 2, '1y': 1, '90d': 0 };
  let shorter = $state<Retention | null>(null);

  function pickRetention(select: HTMLSelectElement) {
    const next = select.value as Retention;
    if (!s) return;
    if (keepRank[next] < keepRank[s.retention]) {
      shorter = next;
      select.value = s.retention; // stays as it was until confirmed
    } else {
      shorter = null;
      void commit('retention', { retention: next });
    }
  }

  async function confirmShorter() {
    if (!shorter) return;
    const next = shorter;
    shorter = null;
    await commit('retention', { retention: next });
  }

  const retentions: { id: Retention; label: string }[] = [
    { id: '1y', label: '1 year' },
    { id: '90d', label: '90 days' },
    { id: 'forever', label: 'Forever' },
  ];
</script>

{#snippet number(key: NumKey, label: string, unit: string, hint?: string)}
  {#if s}
    <div class="row">
      <label for={key}>
        {label}
        {#if hint}<small>{hint}</small>{/if}
      </label>
      <div class="field">
        <input
          id={key}
          type="number"
          inputmode="numeric"
          min={LIMITS[key][0]}
          max={LIMITS[key][1]}
          step="1"
          value={s[key]}
          aria-invalid={errors[key] ? 'true' : undefined}
          aria-describedby={errors[key] ? `${key}-err` : undefined}
          onchange={(e) => setNumber(key, e.currentTarget)}
        />
        <span class="unit">{unit}</span>
      </div>
    </div>
    {#if errors[key]}<p class="error" id="{key}-err">{errors[key]}</p>{/if}
  {/if}
{/snippet}

{#snippet toggleRow(checked: boolean, label: string, onclick: () => void, hint?: string)}
  {@const hintId = hint ? `hint-${label.replace(/\W+/g, '-')}` : undefined}
  <div class="row">
    <span class="label">
      {label}
      {#if hint}<small id={hintId}>{hint}</small>{/if}
    </span>
    <button
      type="button"
      class="switch"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      aria-describedby={hintId}
      {onclick}
    >
      <span class="knob"></span>
    </button>
  </div>
{/snippet}

<section aria-labelledby="settings-h">
  <h1 id="settings-h">Settings</h1>
  <p class="sub">Changes are saved as you make them.</p>

  {#if app.failed}
    <p class="error">Settings couldn't be loaded. Close this window and open it again from the tray.</p>
  {:else if s}
    <div class="cols">
      <div>
        <h2>Reminders</h2>
        {@render number('intervalMin', 'Remind me after', 'min')}
        {@render number('breakSec', 'Look away for', 'sec')}
        {@render number('idleResetMin', 'Count me as away after', 'min', `Starts the ${s.intervalMin} minutes over`)}
        {@render number('snoozeMin', 'Snooze for', 'min')}
        {@render toggleRow(s.pauseOnInput, 'Pause the countdown on input', () => toggle('pauseOnInput'), 'Moving the mouse or typing holds the break')}
        {@render toggleRow(s.strictBreaks, 'Strict breaks: restart on activity', () => toggle('strictBreaks'), `After 5 seconds, touching the mouse or keyboard starts the ${s.breakSec} seconds again`)}
        {@render toggleRow(s.exercises, 'Eye exercises', () => toggle('exercises'), 'Some breaks become blink-along, near and far, a figure 8 or palming')}
        {@render toggleRow(s.facts, 'Eye facts', () => toggle('facts'), 'One short fact on each card, all of them before any repeats')}
        {@render toggleRow(s.standup, 'Stand-up break', () => toggle('standup'), 'Every two hours of screen time, two minutes to stand, stretch and drink water')}
        {@render toggleRow(s.watching, 'Count videos as screen time', () => toggle('watching'), 'Watching with no input still counts while a video keeps the screen on')}

        <h2>Quiet</h2>
        {@render toggleRow(s.respectFullscreen, 'Stay quiet in fullscreen apps', () => toggle('respectFullscreen'), 'Games, videos and slideshows')}

        <div class="actions">
          <button type="button" class="btn" onclick={defaults}>Restore 20-20-20 defaults</button>
          <span class="note" role="status">{note.defaults ?? ''}</span>
        </div>
      </div>

      <div>
        <h2>Look and sound</h2>
        <div class="row">
          <label for="appearance">Appearance</label>
          <select
            id="appearance"
            value={s.appearance}
            onchange={(e) => commit('appearance', { appearance: e.currentTarget.value as Appearance })}
          >
            {#each appearances as a (a.id)}<option value={a.id}>{a.label}</option>{/each}
          </select>
        </div>
        {#if s.appearance === 'scheduled'}
          <div class="row">
            <span class="label" id="night-l">Night hours</span>
            <div class="field" role="group" aria-labelledby="night-l">
              <input
                type="time"
                aria-label="Night starts"
                value={s.nightStart}
                aria-invalid={errors.nightStart ? 'true' : undefined}
                aria-describedby={errors.nightStart ? 'night-err' : undefined}
                onchange={(e) => setNight('nightStart', e.currentTarget.value)}
              />
              <span class="unit">to</span>
              <input
                type="time"
                aria-label="Night ends"
                value={s.nightEnd}
                aria-invalid={errors.nightStart ? 'true' : undefined}
                aria-describedby={errors.nightStart ? 'night-err' : undefined}
                onchange={(e) => setNight('nightEnd', e.currentTarget.value)}
              />
            </div>
          </div>
          {#if errors.nightStart}<p class="error" id="night-err">{errors.nightStart}</p>{/if}
        {/if}
        {@render toggleRow(s.sounds, 'Sounds', () => toggle('sounds'), 'A soft cue when it is time to look away, and when to look back')}
        <div class="row volume" class:off={!s.sounds}>
          <label for="volume">
            Volume
            <small id="volume-hint">{volume === 0 ? 'Silent' : `${volume}%`} · this app only</small>
          </label>
          <div class="slider">
            <svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14"
              ><path d="M2 5h2.5L8 2v10L4.5 9H2z" fill="currentColor" /></svg
            >
            <input
              id="volume"
              type="range"
              min="0"
              max="100"
              step="5"
              value={volume}
              aria-describedby="volume-hint"
              aria-valuetext={volume === 0 ? 'Silent' : `${volume} percent`}
              oninput={(e) => (dragging = Number(e.currentTarget.value))}
              onchange={(e) => setVolume(Number(e.currentTarget.value))}
            />
            <svg aria-hidden="true" width="16" height="14" viewBox="0 0 16 14"
              ><path d="M2 5h2.5L8 2v10L4.5 9H2z" fill="currentColor" /><path
                d="M10.5 4.5a3.5 3.5 0 0 1 0 5M12.5 2.5a6.4 6.4 0 0 1 0 9"
                fill="none"
                stroke="currentColor"
                stroke-width="1.3"
                stroke-linecap="round"
              /></svg
            >
          </div>
        </div>
        <div class="sound-test">
          <div class="actions">
            <button type="button" class="btn" onclick={testSound}>Play test sound</button>
            {#if !s.sounds}<span class="note">Sounds are off, so reminders stay silent.</span>{/if}
          </div>
          {#if note.sound}<p class="note" role="status">{note.sound}</p>{/if}
        </div>
        <div class="row">
          <label for="voice">
            Voice
            <small>“{voiceSample}”</small>
          </label>
          <select id="voice" value={s.voice} onchange={(e) => commit('voice', { voice: e.currentTarget.value as Voice })}>
            {#each VOICES as v (v.id)}<option value={v.id}>{v.label}</option>{/each}
          </select>
        </div>
        {@render toggleRow(s.breathing, 'Breathing guide', () => toggle('breathing'), 'A slow ring on the card: four seconds in, four out')}

        <h2>General</h2>
        {@render toggleRow(app.startWithWindows, 'Start with Windows', startup)}
        {#if note.startup}<p class="error">{note.startup}</p>{/if}
        <div class="row">
          <span class="label" id="shortcut-l">
            Take a break now
            <small>{s.shortcut ? 'A keyboard shortcut that works in any app' : 'No shortcut. The tray menu still has it.'}</small>
          </span>
          <div class="field">
            <button
              type="button"
              class="btn keys"
              aria-labelledby="shortcut-l shortcut-v"
              aria-describedby={errors.shortcut ? 'shortcut-err' : undefined}
              onclick={startRecording}
              onkeydown={recordKey}
              onblur={() => (recording = false)}
            >
              <span id="shortcut-v">{recording ? 'Press keys…' : s.shortcut || 'Set shortcut'}</span>
            </button>
            {#if s.shortcut && !recording}
              <button type="button" class="btn quiet" onclick={() => commit('shortcut', { shortcut: '' })}>Turn off</button>
            {/if}
          </div>
        </div>
        {#if errors.shortcut}<p class="error" id="shortcut-err" role="status">{errors.shortcut}</p>
        {:else if s.shortcut && !app.shortcutWorks}<p class="error" role="status">
            Windows wouldn't take {s.shortcut}. Another app may be using it, so pick another.
          </p>{/if}
        <div class="row">
          <span class="label">
            Version {__APP_VERSION__}
            <small>
              {#if update.phase === 'current'}You have the latest version.
              {:else if update.phase === 'available'}Version {update.version} is ready to install.
              {:else if update.phase === 'installing'}Installing {update.version}. Blink Assist will reopen by itself.
              {:else}Checks only when you click. Your history and settings are kept.{/if}
            </small>
          </span>
          {#if update.phase === 'available'}
            <button type="button" class="btn primary" onclick={install}>Install update</button>
          {:else}
            <button
              type="button"
              class="btn"
              onclick={check}
              disabled={update.phase === 'checking' || update.phase === 'installing'}
            >
              {update.phase === 'checking' ? 'Checking…' : 'Check for updates'}
            </button>
          {/if}
        </div>
        {#if update.phase === 'failed'}<p class="error" role="status">{update.message}</p>{/if}

        <h2>Your data</h2>
        <div class="row">
          <label for="retention">Keep history for</label>
          <select
            id="retention"
            value={s.retention}
            onchange={(e) => pickRetention(e.currentTarget)}
          >
            {#each retentions as r (r.id)}<option value={r.id}>{r.label}</option>{/each}
          </select>
        </div>
        {#if shorter}
          <div class="confirm" role="alertdialog" aria-labelledby="shorter-t">
            <p id="shorter-t">
              History older than {shorter === '90d' ? '90 days' : 'a year'} will be deleted now. This can't be undone.
            </p>
            <div class="confirm-actions">
              <button type="button" class="btn danger solid" onclick={confirmShorter}>
                Keep {shorter === '90d' ? '90 days' : '1 year'}
              </button>
              <!-- Focus starts on the safe choice. -->
              <!-- svelte-ignore a11y_autofocus -->
              <button type="button" class="btn" autofocus onclick={() => ((shorter = null), refocus('retention'))}>
                Cancel
              </button>
            </div>
          </div>
        {/if}
        <div class="row">
          <span class="label">Save a copy as CSV</span>
          <button type="button" class="btn" onclick={exportFile} disabled={busy}>Export</button>
        </div>
        {#if note.export}<p class="note" role="status">{note.export}</p>{/if}
        <div class="row">
          <span class="label">Delete all history</span>
          {#if !confirming}
            <button
              type="button"
              id="delete-btn"
              class="btn danger"
              onclick={() => ((confirming = true), (note = { ...note, delete: '' }))}
            >
              Delete
            </button>
          {/if}
        </div>
        {#if confirming}
          <div class="confirm" role="alertdialog" aria-labelledby="confirm-t">
            <p id="confirm-t">Every break and screen-time record on this PC will be removed. This can't be undone.</p>
            <div class="confirm-actions">
              <button type="button" class="btn danger solid" onclick={erase} disabled={busy}>Delete everything</button>
              <!-- svelte-ignore a11y_autofocus -->
              <button type="button" class="btn" autofocus onclick={() => ((confirming = false), refocus('delete-btn'))}>
                Cancel
              </button>
            </div>
          </div>
        {/if}
        {#if note.delete}<p class="note" role="status">{note.delete}</p>{/if}
        <p class="privacy">
          Blink Assist goes online only when you check for updates, and only to download a new version. Your history
          stays in a single file in your Windows user folder and never leaves this PC.
        </p>
      </div>
    </div>
  {/if}
</section>

<style>
  h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .sub {
    margin: 4px 0 0;
    font-size: 14px;
    color: var(--muted);
  }
  h2 {
    margin: 28px 0 4px;
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }
  .cols {
    margin-top: 8px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 0 48px;
  }
  .row {
    min-height: 48px;
    padding: 8px 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    border-bottom: 1px solid var(--line);
    font-size: 14px;
  }
  .row label,
  .label {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  small {
    font-size: 12px;
    color: var(--muted);
  }
  .field {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .unit {
    font-size: 13px;
    color: var(--muted);
    min-width: 24px;
  }
  input,
  select {
    font: inherit;
    font-size: 14px;
    height: 32px;
    border-radius: 8px;
    border: 1px solid var(--field-border);
    background: var(--glass);
    box-shadow: inset 0 1px 0 var(--glass-edge);
    color: var(--ink);
    padding: 0 8px;
    transition:
      border-color 0.18s var(--ease-out),
      box-shadow 0.25s var(--ease-out);
  }
  input:hover,
  select:hover {
    border-color: color-mix(in srgb, var(--accent) 40%, var(--field-border));
  }
  input:focus-visible,
  select:focus-visible {
    outline: none;
    border-color: var(--accent);
    box-shadow: inset 0 1px 0 var(--glass-edge), 0 0 0 3px color-mix(in srgb, var(--accent) 22%, transparent);
  }
  input[type='number'] {
    width: 64px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  input[aria-invalid='true'] {
    border-color: var(--danger);
  }
  .switch {
    flex: none;
    width: 40px;
    height: 22px;
    padding: 2px;
    border: none;
    border-radius: 11px;
    background: var(--seg);
    cursor: pointer;
    display: flex;
    box-shadow: inset 0 1px 2px rgba(23, 35, 43, 0.15);
    transition:
      background-color 0.25s var(--ease-out),
      box-shadow 0.25s var(--ease-out);
  }
  .switch:hover {
    box-shadow: inset 0 1px 2px rgba(23, 35, 43, 0.15), 0 0 0 4px var(--glass-hover);
  }
  .switch[aria-checked='true'] {
    background: var(--accent-strong);
  }
  .knob {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.25);
    transition:
      transform 0.32s cubic-bezier(0.34, 1.4, 0.64, 1),
      width 0.15s var(--ease-out);
  }
  /* The knob stretches a little while pressed, like a real toggle. */
  .switch:active .knob {
    width: 22px;
  }
  .switch[aria-checked='true']:active .knob {
    transform: translateX(14px);
  }
  .switch[aria-checked='true'] .knob {
    transform: translateX(18px);
  }
  .btn.danger {
    color: var(--danger);
  }
  .btn.quiet {
    border-color: transparent;
    background: transparent;
    box-shadow: none;
    color: var(--muted);
  }
  .btn.quiet:hover:not(:disabled) {
    border-color: transparent;
    background: var(--glass-hover);
    box-shadow: none;
    color: var(--ink);
  }
  .btn.keys {
    min-width: 96px;
    font-variant-numeric: tabular-nums;
  }
  .btn.danger.solid {
    background: var(--danger);
    border-color: var(--danger);
    color: var(--win);
  }
  .actions {
    margin-top: 20px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .volume .slider {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
  }
  .volume.off .slider {
    opacity: 0.55;
  }
  input[type='range'] {
    width: 150px;
    height: 20px;
    padding: 0;
    border: none;
    background: transparent;
    box-shadow: none;
    accent-color: var(--accent-strong);
    cursor: pointer;
  }
  input[type='range']:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    box-shadow: none;
  }
  .sound-test {
    padding: 4px 0 14px;
    border-bottom: 1px solid var(--line);
  }
  .sound-test .actions {
    margin-top: 0;
  }
  .note {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--muted);
  }
  .error {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--danger);
  }
  .confirm {
    margin-top: 10px;
    padding: 14px;
    border-radius: 10px;
    border: 1px solid var(--danger);
    font-size: 13px;
    line-height: 1.5;
  }
  .confirm p {
    margin: 0;
  }
  .confirm-actions {
    margin-top: 12px;
    display: flex;
    gap: 8px;
  }
  .privacy {
    margin: 20px 0 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
    max-width: 44ch;
  }
</style>
