<script lang="ts">
  import { applyTheme, resolveTheme, type Theme } from '../../lib/theme';
  import { isTauri } from '../../lib/env';
  import { windowAction } from '../../lib/platform';
  import { app, followSettings, loadSettings, save } from './store.svelte';
  import Today from './pages/Today.svelte';
  import History from './pages/History.svelte';
  import Settings from './pages/Settings.svelte';
  import Welcome from './pages/Welcome.svelte';
  import SpecsPage from './pages/Specs.svelte';

  type Page = 'today' | 'history' | 'specs' | 'settings';
  const pages: { id: Page; label: string }[] = [
    { id: 'today', label: 'Today' },
    { id: 'history', label: 'History' },
    { id: 'specs', label: 'Specs' },
    { id: 'settings', label: 'Settings' },
  ];

  const isPage = (p: unknown): p is Page => pages.some((x) => x.id === p);

  const media = window.matchMedia('(prefers-color-scheme: dark)');
  // The same page serves the first-run Welcome window (#welcome).
  const welcome = location.hash === '#welcome';
  // The tray opens the window on a page (#settings); "Today" otherwise.
  const requested = location.hash.slice(1);
  let page = $state<Page>(isPage(requested) ? requested : 'today');
  let systemDark = $state(media.matches);
  let now = $state(new Date());
  const theme = $derived<Theme>(
    resolveTheme(
      app.settings?.appearance ?? 'system',
      systemDark,
      now,
      app.settings?.nightStart ?? '19:00',
      app.settings?.nightEnd ?? '07:00',
    ),
  );

  $effect(() => applyTheme(theme));
  $effect(() => {
    void loadSettings();
    return followSettings();
  });
  $effect(() => {
    const onChange = (e: MediaQueryListEvent) => (systemDark = e.matches);
    media.addEventListener('change', onChange);
    return () => media.removeEventListener('change', onChange);
  });
  // Scheduled night hours: look at the clock once a minute.
  $effect(() => {
    if (app.settings?.appearance !== 'scheduled') return;
    now = new Date();
    const timer = setInterval(() => (now = new Date()), 60_000);
    return () => clearInterval(timer);
  });
  // The tray says which page to show: by event while open, and once more after loading.
  $effect(() => {
    if (!isTauri() || welcome) return;
    let stop: (() => void) | undefined;
    let cancelled = false;
    void (async () => {
      const [{ listen }, { invoke }] = await Promise.all([
        import('@tauri-apps/api/event'),
        import('@tauri-apps/api/core'),
      ]);
      const unlisten = await listen<string>('navigate', (e) => {
        if (isPage(e.payload)) page = e.payload;
      });
      if (cancelled) return unlisten();
      stop = unlisten;
      // A request made while this window was still loading would have missed the event.
      const pending = await invoke<string | null>('take_requested_page');
      if (!cancelled && isPage(pending)) page = pending;
    })();
    return () => {
      cancelled = true;
      stop?.();
    };
  });

  // The title-bar switch is the same setting as Appearance, so the reminder card follows it.
  const pick = (t: Theme) => void save({ appearance: t });
</script>

{#if welcome}
  <Welcome />
{:else}

<div class="window">
  <!-- The window breathes: a soft light behind everything, in the card's 8-second rhythm. -->
  <div class="aura breath" aria-hidden="true"></div>
  <header class="titlebar" data-tauri-drag-region>
    <span class="name" data-tauri-drag-region>Blink Assist</span>
    <div class="controls">
      <div class="seg" role="group" aria-label="Day or night">
        <button type="button" aria-pressed={theme === 'day'} onclick={() => pick('day')}>
          <svg aria-hidden="true" width="13" height="13" viewBox="0 0 14 14"
            ><circle cx="7" cy="7" r="2.6" fill="none" stroke="currentColor" stroke-width="1.4" /><path
              d="M7 1v1.6M7 11.4V13M1 7h1.6M11.4 7H13M2.8 2.8l1.1 1.1M10.1 10.1l1.1 1.1M2.8 11.2l1.1-1.1M10.1 3.9l1.1-1.1"
              stroke="currentColor"
              stroke-width="1.4"
              stroke-linecap="round"
            /></svg
          >Day
        </button>
        <button type="button" aria-pressed={theme === 'night'} onclick={() => pick('night')}>
          <svg aria-hidden="true" width="13" height="13" viewBox="0 0 14 14"
            ><path
              d="M11.8 8.6A5 5 0 0 1 5.4 2.2a5 5 0 1 0 6.4 6.4z"
              fill="none"
              stroke="currentColor"
              stroke-width="1.4"
              stroke-linejoin="round"
            /></svg
          >Night
        </button>
      </div>
      <button class="wc" type="button" aria-label="Minimise" onclick={() => windowAction('minimize')}>
        <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10"><path d="M1 5h8" stroke="currentColor" /></svg>
      </button>
      <button class="wc" type="button" aria-label="Close" onclick={() => windowAction('close')}>
        <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10"
          ><path d="M1 1l8 8M9 1l-8 8" stroke="currentColor" /></svg
        >
      </button>
    </div>
  </header>

  <div class="body">
    <nav aria-label="Sections">
      <!-- The marker under the current page, sliding from one to the next. -->
      <span class="marker breath at-{pages.findIndex((x) => x.id === page)}" aria-hidden="true"></span>
      {#each pages as p (p.id)}
        <button type="button" class="nav" aria-current={page === p.id ? 'page' : undefined} onclick={() => (page = p.id)}>
          {#if p.id === 'today'}
            <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"
              ><circle cx="8" cy="8" r="5.5" fill="none" stroke="currentColor" stroke-width="1.4" /><circle
                cx="8"
                cy="8"
                r="2"
                class="pulse breath"
                fill="var(--accent)"
              /></svg
            >
          {:else if p.id === 'history'}
            <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"
              ><rect x="2" y="9" width="2.6" height="5" rx="1" fill="currentColor" /><rect
                x="6.7"
                y="5"
                width="2.6"
                height="9"
                rx="1"
                fill="currentColor"
              /><rect x="11.4" y="2" width="2.6" height="12" rx="1" fill="currentColor" /></svg
            >
          {:else if p.id === 'specs'}
            <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"
              ><circle cx="4.6" cy="9" r="3" fill="none" stroke="currentColor" stroke-width="1.4" /><circle
                cx="11.4"
                cy="9"
                r="3"
                fill="none"
                stroke="currentColor"
                stroke-width="1.4"
              /><path d="M7.4 8.6q0.6-0.8 1.2 0" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg
            >
          {:else}
            <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"
              ><circle cx="8" cy="8" r="2.4" fill="none" stroke="currentColor" stroke-width="1.3" /><path
                d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4"
                stroke="currentColor"
                stroke-width="1.3"
                stroke-linecap="round"
              /></svg
            >
          {/if}
          {p.label}
        </button>
      {/each}
      <p class="local">Everything here is stored on this PC only.</p>
    </nav>

    <main>
      {#key page}
        <div class="page">
          {#if page === 'today'}<Today openSpecs={() => (page = 'specs')} />{:else if page === 'history'}<History />{:else if page === 'specs'}<SpecsPage />{:else}<Settings />{/if}
        </div>
      {/key}
    </main>
  </div>
</div>
{/if}

<style>
  .window {
    position: relative;
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--win);
    overflow: hidden;
    isolation: isolate;
  }
  /* Two soft hazes, cool at the top right and warm at the bottom left. They swell and fade
     with each breath and drift very slowly, so the window is never quite still. Only
     opacity and transform change, which the GPU does on its own. */
  .aura,
  .aura::after {
    position: absolute;
    pointer-events: none;
    z-index: -1;
    border-radius: 50%;
  }
  .aura {
    right: -22%;
    top: -30%;
    width: 85vw;
    height: 85vw;
    background: radial-gradient(closest-side, var(--aura-cool), transparent);
    animation:
      aura-breathe var(--breath) ease-in-out infinite,
      aura-drift 31s ease-in-out infinite alternate;
  }
  .aura::after {
    content: '';
    left: -95%;
    top: 85%;
    width: 80%;
    height: 80%;
    background: radial-gradient(closest-side, var(--aura-warm), transparent);
    animation: aura-breathe var(--breath) ease-in-out infinite reverse;
  }
  @keyframes aura-breathe {
    0%,
    100% {
      opacity: 0.3;
      scale: 0.86;
    }
    50% {
      opacity: 1;
      scale: 1.08;
    }
  }
  @keyframes aura-drift {
    to {
      translate: -14vw 12vh;
    }
  }
  @keyframes aura-fade {
    0%,
    100% {
      opacity: 0.3;
    }
    50% {
      opacity: 1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .aura {
      animation: aura-fade var(--breath) ease-in-out infinite;
    }
    .aura::after {
      animation: aura-fade var(--breath) ease-in-out infinite reverse;
    }
  }
  .titlebar {
    height: 40px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 6px 0 16px;
    background: color-mix(in srgb, var(--side) 70%, transparent);
    font-size: 12px;
    color: var(--muted);
    user-select: none;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .seg {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--active) 75%, transparent);
    box-shadow: inset 0 0 0 1px var(--glass-line);
  }
  .seg button {
    height: 24px;
    padding: 0 10px;
    border: none;
    border-radius: 6px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    background: transparent;
    color: var(--ink);
    cursor: pointer;
    transition:
      background-color 0.2s var(--ease-out),
      box-shadow 0.25s var(--ease-out);
  }
  .seg button:hover {
    background: var(--glass-hover);
  }
  .seg button[aria-pressed='true'] {
    background: var(--win);
    box-shadow: inset 0 1px 0 var(--glass-edge), 0 1px 3px rgba(23, 35, 43, 0.12);
  }
  .wc {
    width: 44px;
    height: 32px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition:
      background-color 0.18s var(--ease-out),
      color 0.18s var(--ease-out);
  }
  .wc:hover {
    background: var(--glass-hover);
    color: var(--ink);
  }
  .wc[aria-label='Close']:hover {
    background: #c42b1c;
    color: #fff;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  nav {
    position: relative;
    width: 200px;
    flex: none;
    background: color-mix(in srgb, var(--side) 70%, transparent);
    box-shadow: inset -1px 0 0 var(--glass-line);
    padding: 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nav {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 12px;
    border: none;
    border-radius: 8px;
    background: transparent;
    font-size: 14px;
    text-align: left;
    cursor: pointer;
    color: var(--muted);
    transition:
      background-color 0.18s var(--ease-out),
      color 0.18s var(--ease-out);
  }
  .nav svg {
    transition: transform 0.3s var(--ease-out);
  }
  .nav:hover {
    background: var(--glass-hover);
    color: var(--ink);
  }
  .nav:hover svg {
    transform: scale(1.08);
  }
  .nav:active svg {
    transform: scale(0.94);
  }
  .nav[aria-current='page'] {
    background: transparent;
    color: var(--ink);
    font-weight: 500;
  }
  /* A pane of glass under the current page. Rows are 36px with 2px between, from 8px down. */
  .marker {
    position: absolute;
    left: 12px;
    right: 12px;
    top: 8px;
    height: 36px;
    border-radius: 8px;
    background: var(--glass);
    box-shadow:
      inset 0 1px 0 var(--glass-edge),
      inset 0 0 0 1px var(--glass-line),
      0 4px 14px var(--glow);
    transition: translate 0.38s var(--ease-out);
  }
  /* The pane under the current page glows in and out with the breath. */
  .marker::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent), 0 0 18px color-mix(in srgb, var(--accent) 30%, transparent);
    animation: breathe var(--breath) ease-in-out infinite;
  }
  .marker.at-1 {
    translate: 0 38px;
  }
  .marker.at-2 {
    translate: 0 76px;
  }
  .marker.at-3 {
    translate: 0 114px;
  }
  .local {
    margin: auto 0 0;
    padding: 12px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
  }
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 32px 40px;
  }
  .page {
    animation: settle 0.42s var(--ease-out) both;
  }
  .pulse {
    animation: breathe var(--breath) ease-in-out infinite;
  }
</style>
