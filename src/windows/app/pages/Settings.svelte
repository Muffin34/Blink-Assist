<script lang="ts">
  import {
    deleteHistory,
    exportCsv,
    LIMITS,
    restoreDefaults,
    setStartWithWindows,
    type Appearance,
    type Retention,
    type Settings,
  } from '../../../lib/api';
  import { app, save } from '../store.svelte';

  type NumKey = keyof typeof LIMITS;
  type BoolKey = 'pauseOnInput' | 'respectFullscreen' | 'chime';

  let errors = $state<Partial<Record<keyof Settings | 'general', string>>>({});
  let note = $state<Partial<Record<'defaults' | 'export' | 'delete' | 'startup', string>>>({});
  let confirming = $state(false);
  let busy = $state(false);

  const s = $derived(app.settings);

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

  const toggle = (key: BoolKey) => s && void commit(key, { [key]: !s[key] });

  async function defaults() {
    try {
      app.settings = await restoreDefaults();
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
    } catch (e) {
      note = { ...note, delete: typeof e === 'string' ? e : "History couldn't be deleted. Try again." };
    } finally {
      busy = false;
    }
  }

  const appearances: { id: Appearance; label: string }[] = [
    { id: 'system', label: 'Match Windows' },
    { id: 'day', label: 'Day' },
    { id: 'night', label: 'Night' },
    { id: 'scheduled', label: 'Scheduled' },
  ];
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
  <div class="row">
    <span class="label">
      {label}
      {#if hint}<small>{hint}</small>{/if}
    </span>
    <button type="button" class="switch" role="switch" aria-checked={checked} aria-label={label} {onclick}>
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
                onchange={(e) => e.currentTarget.value && commit('nightStart', { nightStart: e.currentTarget.value })}
              />
              <span class="unit">to</span>
              <input
                type="time"
                aria-label="Night ends"
                value={s.nightEnd}
                onchange={(e) => e.currentTarget.value && commit('nightEnd', { nightEnd: e.currentTarget.value })}
              />
            </div>
          </div>
          {#if errors.nightStart || errors.nightEnd}<p class="error">{errors.nightStart ?? errors.nightEnd}</p>{/if}
        {/if}
        {@render toggleRow(s.chime, 'Soft chime', () => toggle('chime'), 'Plays once when a reminder appears')}

        <h2>General</h2>
        {@render toggleRow(app.startWithWindows, 'Start with Windows', startup)}
        {#if note.startup}<p class="error">{note.startup}</p>{/if}

        <h2>Your data</h2>
        <div class="row">
          <label for="retention">Keep history for</label>
          <select
            id="retention"
            value={s.retention}
            onchange={(e) => commit('retention', { retention: e.currentTarget.value as Retention })}
          >
            {#each retentions as r (r.id)}<option value={r.id}>{r.label}</option>{/each}
          </select>
        </div>
        <div class="row">
          <span class="label">Save a copy as CSV</span>
          <button type="button" class="btn" onclick={exportFile} disabled={busy}>Export</button>
        </div>
        {#if note.export}<p class="note" role="status">{note.export}</p>{/if}
        <div class="row">
          <span class="label">Delete all history</span>
          {#if !confirming}
            <button type="button" class="btn danger" onclick={() => ((confirming = true), (note = { ...note, delete: '' }))}>
              Delete
            </button>
          {/if}
        </div>
        {#if confirming}
          <div class="confirm" role="alertdialog" aria-labelledby="confirm-t">
            <p id="confirm-t">Every break and screen-time record on this PC will be removed. This can't be undone.</p>
            <div class="confirm-actions">
              <button type="button" class="btn danger solid" onclick={erase} disabled={busy}>Delete everything</button>
              <button type="button" class="btn" onclick={() => (confirming = false)}>Cancel</button>
            </div>
          </div>
        {/if}
        {#if note.delete}<p class="note" role="status">{note.delete}</p>{/if}
        <p class="privacy">
          Blink Assist has no internet access. Your history stays in a single file in your Windows user folder.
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
    background: var(--field);
    color: var(--ink);
    padding: 0 8px;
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
    transition: background 0.15s;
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
  .btn {
    height: 32px;
    padding: 0 14px;
    border-radius: 8px;
    border: 1px solid var(--field-border);
    background: var(--field);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }
  .btn:hover {
    background: var(--hover);
  }
  .btn:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .btn.danger {
    color: var(--danger);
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
