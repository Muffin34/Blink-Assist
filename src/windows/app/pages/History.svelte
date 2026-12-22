<script lang="ts">
  import { exportCsv, getHistory, type DaySummary } from '../../../lib/api';
  import { formatDuration } from '../../../lib/format';
  import { averages, calendar } from '../../../lib/days';

  const WEEKS = 5;
  let days = $state<DaySummary[] | null>(null);
  let failed = $state(false);
  let exportNote = $state('');
  let exporting = $state(false);
  const today = new Date();

  $effect(() => {
    // Enough days to fill five weeks back to a Monday.
    getHistory(WEEKS * 7).then(
      (d) => (days = d),
      () => (failed = true),
    );
  });

  const cells = $derived(days ? calendar(days, today, WEEKS) : []);
  const avg = $derived(averages(cells));
  const first = $derived(cells[0]?.date);
  const long = (d: Date) => d.toLocaleDateString(undefined, { day: 'numeric', month: 'long' });
  const weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
  const hasAny = $derived(cells.some((c) => c.day && (c.day.due > 0 || c.day.screenMinutes > 0)));

  function label(c: (typeof cells)[number]): string {
    const when = c.date.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' });
    if (!c.day) return `${when}: still to come`;
    if (c.share == null) return c.day.screenMinutes > 0 ? `${when}: no breaks came due` : `${when}: no screen time`;
    return `${when}: ${c.share}% of breaks taken, ${c.day.taken} of ${c.day.due}`;
  }

  async function save() {
    exporting = true;
    exportNote = '';
    try {
      const name = await exportCsv();
      if (name) exportNote = `Saved as ${name}.`;
    } catch (e) {
      exportNote = typeof e === 'string' ? e : 'The file could not be saved. Try another folder.';
    } finally {
      exporting = false;
    }
  }
</script>

<section aria-labelledby="history-h">
  <h1 id="history-h">History</h1>
  {#if first}
    <p class="sub">{long(first)} to {long(today)}. Each day shows the share of breaks you took.</p>
  {/if}

  {#if failed}
    <p class="empty">Your history couldn't be loaded. Close this window and open it again from the tray.</p>
  {:else if days}
    <div class="layout">
      <div>
        <div class="grid" role="list" aria-label="Last five weeks">
          {#each weekdays as w (w)}<span class="wd" aria-hidden="true">{w}</span>{/each}
          {#each cells as c (c.date.getTime())}
            <div
              role="listitem"
              class="cell t{c.tier}"
              class:future={!c.day}
              class:none={c.day && c.share == null && c.day.screenMinutes === 0}
              class:quiet={c.day && c.share == null && c.day.screenMinutes > 0}
              class:today={c.today}
              class:breath={c.today}
              aria-label={label(c)}
            >
              <span class="num">{c.date.getDate()}</span>
              {#if c.share != null}<span class="pct">{c.share}%</span>{/if}
            </div>
          {/each}
        </div>
        <ul class="legend" aria-label="Legend">
          <li><span class="key t1"></span>Under half</li>
          <li><span class="key t2"></span>Half or more</li>
          <li><span class="key t3"></span>Three in four or more</li>
          <li><span class="key quiet"></span>No breaks due</li>
          <li><span class="key none"></span>No screen time</li>
        </ul>
      </div>

      <aside aria-label="Summary">
        {#if hasAny}
          <dl>
            <div>
              <dt>breaks taken, on average</dt>
              <dd>{avg.share == null ? '–' : `${avg.share}%`}</dd>
            </div>
            <div>
              <dt>screen time a day, on average</dt>
              <dd>{avg.screenMinutes == null ? '–' : formatDuration(avg.screenMinutes)}</dd>
            </div>
            {#if avg.best}
              <div>
                <dt>best day</dt>
                <dd>{avg.best.date.toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' })}, {avg.best.share}%</dd>
              </div>
            {/if}
          </dl>
        {:else}
          <p class="empty small">
            Nothing here yet. Each day you use your PC fills in a square, so the pattern shows up within a week.
          </p>
        {/if}
        <button type="button" class="btn" onclick={save} disabled={exporting}>Save as CSV</button>
        <p class="note" role="status">{exportNote}</p>
      </aside>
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
  .empty {
    margin: 32px 0 0;
    max-width: 60ch;
    font-size: 14px;
    line-height: 1.5;
    color: var(--muted);
  }
  .empty.small {
    margin: 0 0 16px;
    font-size: 13px;
  }
  .layout {
    margin-top: 28px;
    display: flex;
    flex-wrap: wrap;
    gap: 32px 40px;
    align-items: flex-start;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, 56px);
    gap: 6px;
  }
  .wd {
    font-size: 12px;
    color: var(--muted);
    text-align: center;
    padding-bottom: 2px;
  }
  .cell {
    height: 56px;
    border-radius: 10px;
    padding: 7px 8px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background: var(--track);
    font-variant-numeric: tabular-nums;
  }
  .num {
    font-size: 12px;
    color: var(--muted);
  }
  .pct {
    font-size: 13px;
    font-weight: 600;
    align-self: flex-end;
  }
  .t1 {
    background: var(--h1);
  }
  .t2 {
    background: var(--h2);
  }
  .t3 {
    background: var(--h3);
  }
  .t3 .num,
  .t3 .pct {
    color: var(--h3-ink);
  }
  .t1 .num,
  .t2 .num {
    color: var(--ink);
  }
  .cell.none {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--field-border);
  }
  .cell.quiet,
  .key.quiet {
    background: var(--track);
  }
  .cell.future {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line);
    opacity: 0.55;
  }
  .cell.today {
    position: relative;
    box-shadow: 0 0 0 2px var(--win), 0 0 0 4px var(--ink);
  }
  .cell.today::after {
    content: '';
    position: absolute;
    inset: -8px;
    border-radius: 14px;
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 45%, transparent);
    animation: breathe var(--breath) ease-in-out infinite;
    pointer-events: none;
  }
  .legend {
    margin: 16px 0 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 12px;
    color: var(--muted);
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .key {
    width: 12px;
    height: 12px;
    border-radius: 3px;
  }
  .key.none {
    box-shadow: inset 0 0 0 1px var(--field-border);
  }
  aside {
    min-width: 200px;
    flex: 1;
    padding-top: 22px;
    max-width: 280px;
  }
  dl {
    margin: 0 0 24px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  dl div {
    display: flex;
    flex-direction: column-reverse;
  }
  dd {
    margin: 0;
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  dt {
    margin-top: 2px;
    font-size: 13px;
    color: var(--muted);
  }
  .btn {
    height: 34px;
  }
  .note {
    margin: 8px 0 0;
    min-height: 1.4em;
    font-size: 12px;
    color: var(--muted);
  }
</style>
