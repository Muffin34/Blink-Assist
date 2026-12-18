<script lang="ts">
  import { getToday, type TodaySummary } from '../../../lib/api';
  import { formatDuration } from '../../../lib/format';

  let today = $state<TodaySummary | null>(null);
  let failed = $state(false);

  $effect(() => {
    getToday().then(
      (t) => (today = t),
      () => (failed = true),
    );
  });

  const date = new Date().toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' });
</script>

<section aria-labelledby="today-h">
  <div class="head">
    <div>
      <h1 id="today-h">Today</h1>
      <p class="sub">{date}, so far</p>
    </div>
    {#if today?.nextBreakInMinutes != null}
      <p class="next">Next break in <strong>{formatDuration(today.nextBreakInMinutes)}</strong></p>
    {/if}
  </div>

  {#if failed}
    <p class="empty">Today's numbers couldn't be loaded. Close this window and open it again from the tray.</p>
  {:else if today && today.breaksDue === 0}
    <p class="empty">No breaks yet today. After 20 minutes at the screen, your first reminder appears and shows up here.</p>
  {:else if today}
    <dl class="stats">
      <div><dt>breaks taken</dt><dd>{today.breaksTaken} of {today.breaksDue}</dd></div>
      <div><dt>screen time</dt><dd>{formatDuration(today.screenMinutes)}</dd></div>
      <div><dt>longest stretch without a break</dt><dd>{formatDuration(today.longestStretchMinutes)}</dd></div>
    </dl>
  {/if}
</section>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 24px;
  }
  h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .sub,
  .next {
    margin: 4px 0 0;
    font-size: 14px;
    color: var(--muted);
  }
  .next strong {
    color: var(--ink);
    font-weight: 600;
  }
  .empty {
    margin: 32px 0 0;
    max-width: 60ch;
    font-size: 14px;
    line-height: 1.5;
    color: var(--muted);
  }
  .stats {
    margin: 32px 0 0;
    padding: 24px 0;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 24px;
  }
  .stats div {
    display: flex;
    flex-direction: column-reverse;
  }
  dd {
    margin: 0;
    font-size: 30px;
    font-weight: 600;
    letter-spacing: -0.025em;
    font-variant-numeric: tabular-nums;
  }
  dt {
    margin-top: 4px;
    font-size: 13px;
    color: var(--muted);
  }
</style>
