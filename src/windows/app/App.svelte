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
      {#each pages as p (p.id)}
        <button type="button" class="nav" aria-current={page === p.id ? 'page' : undefined} onclick={() => (page = p.id)}>
          {#if p.id === 'today'}
            <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"
              ><circle cx="8" cy="8" r="5.5" fill="none" stroke="currentColor" stroke-width="1.4" /><circle
                cx="8"
                cy="8"
                r="2"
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
      {#if page === 'today'}<Today openSpecs={() => (page = 'specs')} />{:else if page === 'history'}<History />{:else if page === 'specs'}<SpecsPage />{:else}<Settings />{/if}
    </main>
  </div>
</div>
{/if}

<style>
  .window {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--win);
  }
  .titlebar {
    height: 40px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 6px 0 16px;
    background: var(--side);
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
    background: var(--active);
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
  }
  .seg button[aria-pressed='true'] {
    background: var(--win);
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
  }
  .wc:hover {
    background: var(--hover);
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  nav {
    width: 200px;
    flex: none;
    background: var(--side);
    padding: 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nav {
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
  }
  .nav:hover {
    background: var(--hover);
  }
  .nav[aria-current='page'] {
    background: var(--active);
    font-weight: 500;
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
</style>
