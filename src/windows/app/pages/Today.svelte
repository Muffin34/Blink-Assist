<script lang="ts">
  import { getHistory, getProgress, getToday, type DaySummary, type Progress, type TodaySummary } from '../../../lib/api';
  import { DEFAULT_OUTFIT, isNightcapHour, plantStage, specsSvg } from '../../../lib/specs';
  import '../../../lib/specs.css';
  import CountUp from '../components/CountUp.svelte';
  import { onlyUnlocked } from '../../../lib/progress';
  import { greeting } from '../../../lib/app-voice';
  import { beaten, cheer, readSeen, recordLine, settle, writeSeen } from '../../../lib/records';
  import Mascot from '../components/Mascot.svelte';
  import Flame from '../components/Flame.svelte';
  import WrappedDialog from '../components/WrappedDialog.svelte';

  let { openSpecs }: { openSpecs?: () => void } = $props();
  let progress = $state<Progress | null>(null);
  let showWrapped = $state(false);
  import { formatDuration, plural } from '../../../lib/format';
  import { thisWeek, weekday } from '../../../lib/days';
  import { hourLabel, timelineRange } from '../../../lib/timeline';
  import { app } from '../store.svelte';

  let today = $state<TodaySummary | null>(null);
  let week = $state<DaySummary[] | null>(null);
  let failed = $state(false);
  let now = $state(new Date());
  let width = $state(0);
  let weekWidth = $state(0);

  const load = () => {
    now = new Date();
    Promise.all([getToday(), getHistory(7), getProgress()]).then(
      ([t, w, p]) => {
        today = t;
        week = w;
        progress = p;
        failed = false;
      },
      () => (failed = true),
    );
  };

  // Fresh numbers every half minute while the window is open; nothing runs once it closes.
  $effect(() => {
    load();
    const timer = setInterval(load, 30_000);
    return () => clearInterval(timer);
  });

  const streakDays = $derived(progress?.streak.current ?? 0);
  const voice = $derived(app.settings?.voice ?? 'bestie');
  const outfit = $derived(
    onlyUnlocked(app.settings?.outfit ?? DEFAULT_OUTFIT, progress?.streak.best ?? 0, new Set(progress?.badges ?? [])),
  );
  const line = $derived(
    today
      ? greeting(voice, {
          hour: now.getHours(),
          taken: today.breaksTaken,
          due: today.breaksDue,
          streak: streakDays,
          fresh: (progress?.totalTaken ?? 0) === 0 && today.breaksDue === 0,
        })
      : '',
  );
  const happy = $derived(!!today && today.breaksDue >= 3 && today.breaksTaken === today.breaksDue);
  // The weekly recap is announced from Sunday evening through Monday; the Specs page has it
  // any day.
  const recapTime = $derived(now.getDay() === 1 || (now.getDay() === 0 && now.getHours() >= 18));

  // A record beaten since the last one cheered. The first look only notes where they stand.
  const store = (() => {
    try {
      return localStorage;
    } catch {
      return null;
    }
  })();
  let seen = $state(readSeen(store));
  $effect(() => {
    if (!progress) return;
    const next = seen ? settle(seen, progress.records, now) : { ...progress.records, quiet: {} };
    if (next !== seen) {
      seen = next;
      writeSeen(store, next);
    }
  });
  const record = $derived(progress && seen ? beaten(seen, progress.records, now)[0] : undefined);
  function cheered() {
    if (!progress) return;
    seen = cheer(progress.records, now);
    writeSeen(store, seen);
  }
  // Specs stands on the timeline at "now". Drawn from fixed shapes and the outfit only.
  const tiny = $derived(specsSvg({ mood: 'hello', outfit, size: 30, nightcap: isNightcapHour(now.getHours()) }));
  const date = $derived(now.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' }));
  const nowMin = $derived(now.getHours() * 60 + now.getMinutes());

  // Timeline geometry, in pixels.
  const PAD = 14;
  const TRACK_Y = 44;
  const TRACK_H = 24;
  const range = $derived(today ? timelineRange(today.spans, today.breaks, nowMin) : { from: 480, to: 1080, step: 60 });
  const x = (m: number) => PAD + ((m - range.from) / (range.to - range.from)) * Math.max(0, width - 2 * PAD);
  const hours = $derived.by(() => {
    const out: number[] = [];
    for (let m = range.from; m <= range.to; m += range.step) out.push(m);
    return out;
  });

  const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
  const todayIndex = $derived(weekday(now));
  const shares = $derived(week ? thisWeek(week, now) : []);
  const BAR_H = 96;
  const colW = $derived(weekWidth / 7);
  const barW = $derived(Math.min(36, Math.max(10, colW * 0.5)));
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

  {#if today}
    <div class="hello breath">
      <Mascot
        mood={record ? 'done' : happy ? 'proud' : 'hello'}
        {outfit}
        size={64}
        nightcap={isNightcapHour(now.getHours())}
        plantStage={plantStage(streakDays)}
      />
      {#if record && progress}
        <p class="bubble record" role="status">{recordLine(voice, record, progress.records)}</p>
        <button type="button" class="wrapped-btn" onclick={cheered}>Nice!</button>
      {:else}
        <p class="bubble">{line}</p>
      {/if}
      {#if recapTime && openSpecs}
        <button type="button" class="wrapped-btn" onclick={() => (showWrapped = true)}>
          Your week, wrapped
        </button>
      {/if}
    </div>
  {/if}

  {#if failed}
    <p class="empty">Today's numbers couldn't be loaded. Close this window and open it again from the tray.</p>
  {:else if today}
    <div class="timeline" bind:clientWidth={width}>
      {#if width > 0}
        <svg
          width={width}
          height="112"
          viewBox="0 0 {width} 112"
          role="img"
          aria-label="Screen time and breaks today: {today.breaksTaken} of {today.breaksDue} breaks taken"
        >
          <rect class="track" x={PAD} y={TRACK_Y} width={Math.max(0, width - 2 * PAD)} height={TRACK_H} rx={TRACK_H / 2} />
          {#each today.spans as [a, b], i (i)}
            <rect
              class="seg"
              x={x(a)}
              y={TRACK_Y}
              width={Math.max(TRACK_H / 2, x(b) - x(a))}
              height={TRACK_H}
              rx={TRACK_H / 2}
            />
          {/each}
          {#each today.breaks as b, i (i)}
            <circle
              class="dot {b.outcome}"
              cx={x(b.minute)}
              cy={TRACK_Y + TRACK_H / 2}
              r={b.outcome === 'taken' ? 6.5 : 5.5}
            />
          {/each}
          {#if nowMin >= range.from && nowMin <= range.to}
            {@const nx = x(nowMin)}
            {@const right = nx > width - 60}
            <line class="now breath" x1={nx} x2={nx} y1={TRACK_Y - 6} y2={TRACK_Y + TRACK_H + 8} />
            <g class="now-specs" transform="translate({nx - 15} {TRACK_Y - 35})">{@html tiny}</g>
            <text class="now-label" x={right ? nx - 18 : nx + 18} y={TRACK_Y - 14} text-anchor={right ? 'end' : 'start'}>Now</text>
          {/if}
          {#each hours as h (h)}
            <text class="hour" x={x(h)} y="104" text-anchor="middle">{hourLabel(h)}</text>
          {/each}
        </svg>
      {/if}
      <ul class="legend" aria-label="Legend">
        <li><svg aria-hidden="true" width="12" height="12"><rect class="seg" width="12" height="12" rx="3" /></svg>Screen time</li>
        <li><svg aria-hidden="true" width="12" height="12"><circle class="dot taken" cx="6" cy="6" r="5" /></svg>Break taken</li>
        <li><svg aria-hidden="true" width="12" height="12"><circle class="dot snoozed" cx="6" cy="6" r="4.5" /></svg>Snoozed</li>
        <li><svg aria-hidden="true" width="12" height="12"><circle class="dot skipped" cx="6" cy="6" r="4.5" /></svg>Skipped</li>
        {#if today.breaks.some((b) => b.outcome === 'missed')}
          <li>
            <svg aria-hidden="true" width="12" height="12"><circle class="dot missed" cx="6" cy="6" r="4.5" /></svg>Missed,
            card ignored
          </li>
        {/if}
      </ul>
    </div>

    {#if today.breaksDue === 0}
      <p class="empty">
        No breaks yet today. After {app.settings?.intervalMin ?? 20} minutes at the screen, your first reminder appears
        and shows up here.
      </p>
    {:else}
      <dl class="stats">
        <div><dt>breaks taken</dt><dd><CountUp value={today.breaksTaken} /> of {today.breaksDue}</dd></div>
        <div><dt>screen time</dt><dd>{formatDuration(today.screenMinutes)}</dd></div>
        <div><dt>longest stretch without a break</dt><dd>{formatDuration(today.longestStretchMinutes)}</dd></div>
        <div>
          <dt>streak of good days</dt>
          <dd class="streak">
            <Flame lit={streakDays > 0} bandaged={progress?.streak.bandaged ?? false} />
            {plural(streakDays, 'day')}
          </dd>
        </div>
      </dl>
    {/if}

    <h2 id="week-h">This week</h2>
    <p class="note">Share of reminders you took each day. Above three in four is a good day for your eyes.</p>
    <div class="week" bind:clientWidth={weekWidth}>
      {#if weekWidth > 0}
        <svg width={weekWidth} height={BAR_H + 44} viewBox="0 0 {weekWidth} {BAR_H + 44}" role="img" aria-labelledby="week-h">
          {#each days as d, i (d)}
            {@const s = shares[i] ?? null}
            {@const cx = colW * i + colW / 2}
            {@const h = s == null ? 0 : Math.max(4, (s / 100) * BAR_H)}
            <g class="col">
              <rect class="bar-bg" x={cx - barW / 2} y="18" width={barW} height={BAR_H} rx="6" />
              {#if s != null}
                <rect class="bar" class:today={i === todayIndex} class:breath={i === todayIndex} x={cx - barW / 2} y={18 + BAR_H - h} width={barW} height={h} rx="6" />
              {/if}
              <text class="pct" x={cx} y="12" text-anchor="middle">{s == null ? (i > todayIndex ? '' : '–') : `${s}%`}</text>
              <text class="day" class:today={i === todayIndex} x={cx} y={BAR_H + 38} text-anchor="middle">{d}</text>
            </g>
          {/each}
        </svg>
      {/if}
    </div>
  {/if}
</section>

{#if showWrapped}<WrappedDialog onclose={() => (showWrapped = false)} />{/if}

<style>
  .hello {
    position: relative;
    margin-top: 20px;
    display: flex;
    align-items: center;
    gap: 14px;
  }
  /* A soft light behind Specs that breathes with the window. */
  .hello::before {
    content: '';
    position: absolute;
    left: -26px;
    top: 50%;
    width: 120px;
    height: 120px;
    margin-top: -60px;
    border-radius: 50%;
    background: radial-gradient(closest-side, var(--aura-cool), transparent);
    z-index: -1;
    animation: halo var(--breath) ease-in-out infinite;
    pointer-events: none;
  }
  @keyframes halo {
    0%,
    100% {
      opacity: 0.3;
      scale: 0.8;
    }
    50% {
      opacity: 1;
      scale: 1.1;
    }
  }
  .bubble {
    position: relative;
    margin: 0;
    padding: 10px 14px;
    border-radius: 14px;
    background: color-mix(in srgb, var(--side) 78%, transparent);
    box-shadow: inset 0 1px 0 var(--glass-edge), inset 0 0 0 1px var(--glass-line);
    -webkit-backdrop-filter: blur(12px);
    backdrop-filter: blur(12px);
    font-size: 14px;
    line-height: 1.4;
    max-width: 52ch;
  }
  .bubble::before {
    content: '';
    position: absolute;
    left: -6px;
    top: 50%;
    width: 12px;
    height: 12px;
    margin-top: -6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--side) 78%, transparent);
    box-shadow: inset 1px -1px 0 var(--glass-line);
    transform: rotate(45deg);
  }
  .bubble.record {
    font-weight: 600;
  }
  .wrapped-btn {
    margin-left: auto;
    height: 32px;
    padding: 0 14px;
    border-radius: 999px;
    border: none;
    background: var(--sun);
    color: #3b2508;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.45);
    transition:
      box-shadow 0.25s var(--ease-out),
      transform 0.12s var(--ease-out);
  }
  .wrapped-btn:hover {
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.55), 0 6px 20px rgba(233, 166, 90, 0.45);
  }
  .wrapped-btn:active {
    transform: scale(0.97);
  }
  .streak {
    display: flex;
    align-items: center;
    gap: 6px;
  }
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
  h2 {
    margin: 40px 0 0;
    font-size: 16px;
    font-weight: 600;
  }
  .sub,
  .next,
  .note {
    margin: 4px 0 0;
    font-size: 14px;
    color: var(--muted);
  }
  .note {
    font-size: 13px;
    max-width: 60ch;
  }
  .next strong {
    color: var(--ink);
    font-weight: 600;
  }
  .empty {
    margin: 24px 0 0;
    max-width: 60ch;
    font-size: 14px;
    line-height: 1.5;
    color: var(--muted);
  }
  .timeline {
    margin-top: 28px;
  }
  .timeline svg,
  .week svg {
    display: block;
    overflow: visible;
  }
  .track {
    fill: var(--track);
  }
  .seg {
    fill: var(--seg);
  }
  .dot.taken {
    fill: var(--sun);
    stroke: var(--win);
    stroke-width: 2;
  }
  .dot.snoozed,
  .dot.skipped,
  .dot.missed {
    fill: var(--win);
    stroke-width: 2;
  }
  .dot.snoozed {
    stroke: var(--accent);
  }
  .dot.skipped,
  .dot.missed {
    stroke: var(--faint);
  }
  .dot.missed {
    stroke-dasharray: 2 2;
  }
  .now {
    stroke: var(--accent);
    stroke-width: 2;
    stroke-linecap: round;
    animation: breathe var(--breath) ease-in-out infinite;
  }
  .now-specs {
    pointer-events: none;
  }
  .now-label {
    fill: var(--accent);
    font-size: 11px;
    font-weight: 600;
  }
  .hour {
    fill: var(--muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .legend {
    margin: 8px 0 0;
    padding: 0 14px;
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
    font-size: 12px;
    color: var(--muted);
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .legend svg {
    overflow: visible;
  }
  .stats {
    margin: 28px 0 0;
    padding: 24px 0;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 24px;
  }
  .stats div {
    display: flex;
    flex-direction: column-reverse;
    justify-content: flex-end;
  }
  dd {
    margin: 0;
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
  .week {
    margin-top: 20px;
    max-width: 560px;
  }
  .bar-bg {
    fill: var(--track);
  }
  .bar {
    fill: var(--bar);
    transform-box: fill-box;
    transform-origin: 50% 100%;
    animation: grow 0.6s cubic-bezier(0.2, 0.8, 0.2, 1) both;
  }
  /* The week's bars grow in one after another, Monday first. */
  .col:nth-child(2) .bar { animation-delay: 0.05s; }
  .col:nth-child(3) .bar { animation-delay: 0.1s; }
  .col:nth-child(4) .bar { animation-delay: 0.15s; }
  .col:nth-child(5) .bar { animation-delay: 0.2s; }
  .col:nth-child(6) .bar { animation-delay: 0.25s; }
  .col:nth-child(7) .bar { animation-delay: 0.3s; }
  @keyframes grow {
    from {
      transform: scaleY(0);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .bar {
      animation: none;
    }
    .bar.today {
      animation: bar-breathe var(--breath) ease-in-out infinite;
    }
    .hello::before {
      animation: breathe var(--breath) ease-in-out infinite;
    }
  }
  .bar.today {
    fill: var(--accent);
    animation:
      grow 0.6s cubic-bezier(0.2, 0.8, 0.2, 1) both,
      bar-breathe var(--breath) ease-in-out 0.9s infinite;
  }
  @keyframes bar-breathe {
    50% {
      opacity: 0.72;
    }
  }
  .pct {
    fill: var(--muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .day {
    fill: var(--muted);
    font-size: 12px;
  }
  .day.today {
    fill: var(--ink);
    font-weight: 600;
  }
</style>
