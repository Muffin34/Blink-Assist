<script lang="ts">
  import { getWrapped, saveImage, type Wrapped } from '../../../lib/api';
  import { DEFAULT_OUTFIT } from '../../../lib/specs';
  import { canvasPng, drawWrapped, minutesText, weekLabel, wrappedStats } from '../../../lib/wrapped';
  import { app } from '../store.svelte';

  let { onclose }: { onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  let canvas = $state<HTMLCanvasElement>();
  let data = $state<Wrapped | null>(null);
  let note = $state('');
  let failed = $state(false);

  $effect(() => {
    dialog.showModal();
    getWrapped().then(
      (w) => (data = w),
      () => (failed = true),
    );
  });

  // Copy and Save wait for the picture. It is drawn off screen and shown only if no newer
  // draw has started, so two draws (the outfit changed meanwhile) never mix.
  let ready = $state(false);
  let drawn = 0;
  $effect(() => {
    if (!data || !canvas) return;
    const target = canvas;
    const token = ++drawn;
    ready = false;
    const off = document.createElement('canvas');
    off.width = target.width;
    off.height = target.height;
    void drawWrapped(off, data, {
      outfit: app.settings?.outfit ?? DEFAULT_OUTFIT,
      voice: app.settings?.voice ?? 'bestie',
    }).then(() => {
      if (token !== drawn) return;
      const ctx = target.getContext('2d');
      if (!ctx) return;
      ctx.clearRect(0, 0, target.width, target.height);
      ctx.drawImage(off, 0, 0);
      ready = true;
    }, () => {
      if (token === drawn) note = "The picture couldn't be drawn. Close this and try again.";
    });
  });

  const summary = $derived(
    data
      ? `Your week, wrapped, ${weekLabel(data.startsDaysAgo)}: ` +
          wrappedStats(data)
            .map((s) => `${s.value} ${s.label}`)
            .join(', ')
      : '',
  );

  async function copy() {
    note = '';
    try {
      if (!canvas || !ready) return;
      const blob = await canvasPng(canvas);
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
      note = 'Copied. Paste it anywhere.';
    } catch {
      note = "Couldn't copy the image. Use Save image instead.";
    }
  }

  async function save() {
    note = '';
    try {
      if (!canvas || !ready) return;
      const bytes = new Uint8Array(await (await canvasPng(canvas)).arrayBuffer());
      const name = await saveImage(bytes);
      if (name) note = `Saved as ${name}.`;
    } catch (e) {
      note = typeof e === 'string' ? e : "The image couldn't be saved. Try another folder.";
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="wrapped-h" onclose={onclose}>
  <div class="head">
    <h2 id="wrapped-h">Your week, wrapped</h2>
    <button type="button" class="x" aria-label="Close" onclick={() => dialog.close()}>
      <svg aria-hidden="true" width="12" height="12" viewBox="0 0 10 10"><path d="M1 1l8 8M9 1l-8 8" stroke="currentColor" stroke-width="1.4" /></svg>
    </button>
  </div>
  {#if failed}
    <p class="note">Last week couldn't be loaded. Try again later.</p>
  {:else}
    <canvas bind:this={canvas} aria-hidden="true" width="1080" height="1350"></canvas>
    <p class="sr">{summary}</p>
    {#if data && data.due === 0}
      <p class="note">No breaks were due last week, so there isn't much to show yet.</p>
    {:else if data}
      <p class="note">{minutesText(data.restMinutes)} of looking away last week. Made on this PC; nothing is uploaded.</p>
    {/if}
    <div class="actions">
      <button type="button" class="btn primary" onclick={copy} disabled={!ready}>Copy image</button>
      <button type="button" class="btn" onclick={save} disabled={!ready}>Save image</button>
      <span class="status" role="status">{note}</span>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    border: none;
    border-radius: 16px;
    padding: 20px 24px 24px;
    background: var(--win);
    color: var(--ink);
    box-shadow: var(--shadow);
    width: min(420px, 90vw);
  }
  dialog::backdrop {
    background: rgba(16, 24, 30, 0.45);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h2 {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
  }
  .x {
    width: 32px;
    height: 32px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .x:hover {
    background: var(--hover);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  canvas {
    display: block;
    margin-top: 14px;
    width: 100%;
    height: auto;
    aspect-ratio: 1080 / 1350;
    border-radius: 12px;
    background: #1d3447;
  }
  .note {
    margin: 12px 0 0;
    font-size: 13px;
    color: var(--muted);
    line-height: 1.45;
  }
  .actions {
    margin-top: 14px;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .status {
    font-size: 13px;
    color: var(--muted);
  }
  .btn {
    height: 32px;
    padding: 0 14px;
    border-radius: 8px;
    border: 1px solid var(--field-border);
    background: var(--field);
    color: var(--ink);
    font-size: 13px;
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
  .btn:disabled {
    opacity: 0.6;
    cursor: default;
  }
</style>
