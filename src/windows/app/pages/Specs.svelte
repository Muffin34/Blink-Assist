<script lang="ts">
  import { getProgress, type Progress } from '../../../lib/api';
  import { recordRows } from '../../../lib/records';
  import { BADGES, ITEMS, nextUnlock, onlyUnlocked, toggleItem, wearing, type Item } from '../../../lib/progress';
  import { DEFAULT_OUTFIT, isNightcapHour, plantStage, type Outfit } from '../../../lib/specs';
  import Mascot from '../components/Mascot.svelte';
  import Flame from '../components/Flame.svelte';
  import Room from '../components/Room.svelte';
  import { nextRoomItem } from '../../../lib/room';
  import WrappedDialog from '../components/WrappedDialog.svelte';
  import { app, save } from '../store.svelte';

  let progress = $state<Progress | null>(null);
  let failed = $state(false);
  let error = $state('');
  let showWrapped = $state(false);

  $effect(() => {
    getProgress().then(
      (p) => (progress = p),
      () => (failed = true),
    );
  });

  const earned = $derived(new Set(progress?.badges ?? []));
  const best = $derived(progress?.streak.best ?? 0);
  const current = $derived(progress?.streak.current ?? 0);
  const outfit = $derived(onlyUnlocked(app.settings?.outfit ?? DEFAULT_OUTFIT, best, earned));
  const next = $derived(nextUnlock(best));
  const hour = new Date().getHours();
  const nextDecor = $derived(nextRoomItem(progress?.totalTaken ?? 0));

  async function put(item: Item) {
    error = '';
    const err = await save({ outfit: toggleItem(outfit, item.id) });
    if (err) error = err;
  }

  /** How each item looks on its tile: Specs wearing only that item. */
  function preview(item: Item): { outfit: Outfit; nightcap: boolean } {
    return { outfit: toggleItem(DEFAULT_OUTFIT, item.id), nightcap: item.id.startsWith('cap:') };
  }
</script>

<section aria-labelledby="specs-h">
  <div class="head">
    <div>
      <h1 id="specs-h">Specs</h1>
      <p class="sub">Your eye-break buddy. Keep a streak going and he gets new things to wear.</p>
    </div>
    <button type="button" class="btn" onclick={() => (showWrapped = true)}>Your week, wrapped</button>
  </div>

  {#if failed}
    <p class="empty">Your streak couldn't be loaded. Close this window and open it again from the tray.</p>
  {:else if progress}
    <div class="hero">
      <div class="stage">
        <Room taken={progress.totalTaken} night={isNightcapHour(hour)}>
          <Mascot
            mood={current > 0 ? 'proud' : 'hello'}
            {outfit}
            size={150}
            nightcap={isNightcapHour(hour)}
            plantStage={plantStage(current)}
            label="Specs in his room, wearing your picks"
          />
        </Room>
      </div>
      <dl class="stats">
        <div>
          <dt>current streak</dt>
          <dd>
            <Flame lit={current > 0} bandaged={progress.streak.bandaged} />
            {current} {current === 1 ? 'day' : 'days'}
          </dd>
        </div>
        <div><dt>longest streak</dt><dd>{best} {best === 1 ? 'day' : 'days'}</dd></div>
        <div><dt>breaks taken</dt><dd>{progress.totalTaken.toLocaleString()}</dd></div>
      </dl>
      <p class="rule">
        A good day is three in four breaks taken. Days with fewer than 3 breaks don't count either way, and one rough day
        a week is forgiven{progress.streak.bandaged ? ' (used this week, hence the bandage)' : ''}.
        {#if next}<br /><strong>{next.days - best} more {next.days - best === 1 ? 'day' : 'days'}</strong> on your best streak unlocks
          {next.label}.{/if}
        <br />{#if nextDecor}<strong>{nextDecor.left} more {nextDecor.left === 1 ? 'break' : 'breaks'}</strong> brings {nextDecor.item.label}
          into his room.{:else}His room is all done. Cozy.{/if}
      </p>
    </div>

    <h2 id="records-h">Personal records</h2>
    <dl class="records" aria-labelledby="records-h">
      {#each recordRows(progress.records) as r (r.label)}
        <div><dt>{r.label}</dt><dd>{r.value}</dd></div>
      {/each}
    </dl>

    <h2 id="wardrobe-h">Wardrobe</h2>
    <ul class="items" aria-labelledby="wardrobe-h">
      {#each ITEMS as item (item.id)}
        {@const open = item.unlocked(best, earned)}
        {@const p = preview(item)}
        <li>
          <button
            type="button"
            class="item"
            aria-pressed={open ? wearing(outfit, item.id) : undefined}
            disabled={!open}
            onclick={() => put(item)}
          >
            <span class="thumb" class:locked={!open}><Mascot mood="hello" outfit={p.outfit} nightcap={p.nightcap} plantStage={3} size={56} /></span>
            <span class="name">{item.label}</span>
            <small>{open ? (wearing(outfit, item.id) ? 'Wearing' : 'Tap to wear') : `Needs ${item.needs.charAt(0).toLowerCase()}${item.needs.slice(1)}`}</small>
          </button>
        </li>
      {/each}
    </ul>
    {#if error}<p class="error" role="status">{error}</p>{/if}

    <h2 id="badges-h">Badges <span class="count">{earned.size} of {BADGES.length}</span></h2>
    <ul class="badges" aria-labelledby="badges-h">
      {#each BADGES as b (b.id)}
        {@const got = earned.has(b.id)}
        <li class:got>
          <span class="medal" aria-hidden="true">{b.mark}</span>
          <span class="text">
            <span class="name">{b.title}</span>
            <small>{got ? b.how : `Locked: ${b.how.charAt(0).toLowerCase()}${b.how.slice(1)}`}</small>
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

{#if showWrapped}<WrappedDialog onclose={() => (showWrapped = false)} />{/if}

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 24px;
  }
  h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  h2 {
    margin: 36px 0 0;
    font-size: 16px;
    font-weight: 600;
  }
  .count {
    margin-left: 6px;
    font-size: 13px;
    font-weight: 400;
    color: var(--muted);
  }
  .sub,
  .empty {
    margin: 4px 0 0;
    font-size: 14px;
    color: var(--muted);
    max-width: 60ch;
  }
  .hero {
    margin-top: 24px;
    display: grid;
    grid-template-columns: auto 1fr;
    grid-template-rows: auto auto;
    gap: 8px 32px;
    align-items: center;
  }
  .stage {
    grid-row: span 2;
  }
  .records {
    margin: 12px 0 0;
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  .records div {
    display: flex;
    flex-direction: column-reverse;
    min-width: 140px;
    padding: 12px 16px;
    border-radius: 14px;
    background: var(--side);
  }
  .records dd {
    font-size: 20px;
  }
  .stats {
    margin: 0;
    display: flex;
    gap: 36px;
    flex-wrap: wrap;
  }
  .stats div {
    display: flex;
    flex-direction: column-reverse;
  }
  dd {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.025em;
    font-variant-numeric: tabular-nums;
  }
  dt {
    margin-top: 4px;
    font-size: 13px;
    color: var(--muted);
  }
  .rule {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--muted);
    max-width: 62ch;
    align-self: start;
  }
  .rule strong {
    color: var(--ink);
    font-weight: 600;
  }
  .items,
  .badges {
    margin: 14px 0 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 10px;
  }
  .items {
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
  }
  .item {
    width: 100%;
    height: 100%;
    padding: 12px 10px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--win);
    color: var(--ink);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    text-align: center;
    cursor: pointer;
  }
  .item:hover:not(:disabled) {
    background: var(--hover);
  }
  .item[aria-pressed='true'] {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .item:disabled {
    cursor: default;
  }
  .thumb.locked {
    filter: grayscale(1);
    opacity: 0.45;
  }
  .name {
    font-size: 13px;
    font-weight: 500;
  }
  small {
    font-size: 12px;
    color: var(--muted);
    line-height: 1.35;
  }
  .badges {
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  }
  .badges li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--side);
  }
  .medal {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    font-weight: 700;
    background: var(--track);
    color: var(--faint);
    border: 2px dashed var(--seg);
  }
  .got .medal {
    background: var(--sun);
    color: #3b2508;
    border: 3px solid #fff3d6;
    box-shadow: 0 0 0 2px var(--sun);
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .badges li:not(.got) .name {
    color: var(--muted);
  }
  .error {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--danger);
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
    white-space: nowrap;
  }
  .btn:hover {
    background: var(--hover);
  }
</style>
