<script lang="ts">
  import type { Snippet } from 'svelte';
  import { roomItems } from '../../../lib/room';

  type Thing = 'lampOff' | 'lampOn' | 'plant' | 'poster' | 'window';
  interface Sticker {
    id: string;
    mark: string;
    title: string;
  }

  let {
    taken,
    night = false,
    stickers = [],
    fresh = null,
    onthing,
    children,
  }: {
    taken: number;
    night?: boolean;
    /** Earned badges, shown as stickers on the corkboard. */
    stickers?: Sticker[];
    /** A sticker that just arrived: it lands on the board. */
    fresh?: string | null;
    /** Something in the room was clicked. */
    onthing?: (t: Thing) => void;
    children: Snippet;
  } = $props();

  const has = $derived(roomItems(taken));
  let lampOn = $state(true);
  let watered = $state(0);

  function use(t: 'lamp' | 'plant' | 'poster' | 'window') {
    if (t === 'lamp') {
      lampOn = !lampOn;
      onthing?.(lampOn ? 'lampOn' : 'lampOff');
      return;
    }
    if (t === 'plant') watered++;
    onthing?.(t);
  }

  /** Clickable things take Enter and Space too. */
  function key(t: 'lamp' | 'plant' | 'poster' | 'window') {
    return (e: KeyboardEvent) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        use(t);
      }
    };
  }

  // Eight stickers to a row on the board: two rows hold all of them.
  const at = (i: number) => ({ x: 121.5 + (i % 8) * 11, y: 26 + Math.floor(i / 8) * 16 });
</script>

<div class="room" class:night>
  <svg viewBox="0 0 320 210" role="group" aria-label="Specs’ room" focusable="false">
    <rect class="wall" width="320" height="168" />
    <rect class="floor" y="168" width="320" height="42" />
    <rect class="skirting" y="164" width="320" height="4" />

    <g class="board" role="list" aria-label="Stickers">
      <rect class="cork" x="112" y="10" width="96" height="48" rx="4" />
      <circle class="pin" cx="118" cy="15" r="1.6" />
      <circle class="pin" cx="202" cy="15" r="1.6" />
      {#each stickers as st, i (st.id)}
        {@const p = at(i)}
        <g class="sticker s{i % 4}" class:fresh={st.id === fresh} role="listitem" aria-label={st.title}>
          <title>{st.title}</title>
          <circle cx={p.x} cy={p.y} r="5" />
          <text x={p.x} y={p.y + 2}>{st.mark}</text>
        </g>
      {/each}
    </g>

    {#if has.has('window')}
      <g class="window thing" role="button" tabindex="0" aria-label="Look out of the window" onclick={() => use('window')} onkeydown={key('window')}>
        <rect class="frame" x="18" y="22" width="80" height="64" rx="6" />
        <rect class="sky" x="23" y="27" width="70" height="54" rx="3" />
        {#if night}
          <circle class="moon" cx="76" cy="42" r="7" />
          <circle class="sky" cx="79" cy="40" r="6" />
          <circle class="star" cx="38" cy="38" r="1.2" />
          <circle class="star" cx="56" cy="50" r="1" />
        {:else}
          <circle class="sun" cx="74" cy="44" r="7" />
        {/if}
        <path class="hill far" d="M23 70 Q44 54 62 66 T93 62 V81 H23Z" />
        <path class="hill" d="M23 76 Q50 64 72 74 T93 72 V81 H23Z" />
        <rect class="bar" x="57" y="27" width="2" height="54" />
        <rect class="sill" x="14" y="86" width="88" height="5" rx="2" />
      </g>
    {/if}

    {#if has.has('shelf')}
      <g class="shelf">
        <rect class="wood" x="14" y="104" width="64" height="62" rx="3" />
        <rect class="back" x="18" y="108" width="56" height="25" />
        <rect class="back" x="18" y="137" width="56" height="25" />
        <rect class="b1" x="21" y="113" width="7" height="20" />
        <rect class="b2" x="29" y="116" width="6" height="17" />
        <rect class="b3" x="36" y="111" width="8" height="22" />
        <rect class="b2" x="46" y="118" width="14" height="5" transform="rotate(-8 53 120)" />
        <circle class="b1" cx="66" cy="128" r="5" />
        <rect class="b3" x="21" y="143" width="6" height="19" />
        <rect class="b1" x="28" y="146" width="7" height="16" />
        <rect class="b2" x="36" y="141" width="6" height="21" />
        <rect class="b3" x="58" y="150" width="12" height="12" rx="2" />
      </g>
    {/if}

    {#if has.has('poster')}
      <g class="poster thing" role="button" tabindex="0" aria-label="Read the eye chart" onclick={() => use('poster')} onkeydown={key('poster')}>
        <rect class="paper" x="224" y="20" width="46" height="62" rx="2" />
        <text x="247" y="42" font-size="15">E</text>
        <text x="247" y="56" font-size="9">F P</text>
        <text x="247" y="67" font-size="6">T O Z</text>
        <text x="247" y="75" font-size="4">L P E D</text>
      </g>
    {/if}

    {#if has.has('monstera')}
      <g class="monstera thing" role="button" tabindex="0" aria-label="Water the plant" onclick={() => use('plant')} onkeydown={key('plant')}>
        {#key watered}
          <g class="leaves" class:wiggle={watered > 0}>
            <path class="leaf" d="M262 150 C246 140 238 122 246 110 C256 116 262 132 262 150Z" />
            <path class="leaf" d="M264 150 C270 130 284 120 294 124 C292 138 280 148 264 150Z" />
            <path class="leaf" d="M263 150 C258 132 262 112 272 104 C278 116 272 136 263 150Z" />
          </g>
          {#if watered > 0}
            <g class="drops">
              <circle cx="256" cy="98" r="2" />
              <circle cx="266" cy="92" r="2" />
              <circle cx="276" cy="100" r="2" />
            </g>
          {/if}
        {/key}
        <path class="pot" d="M250 150 H276 L272 176 H254Z" />
      </g>
    {/if}

    {#if has.has('lamp')}
      <g class="lamp thing" class:off={!lampOn} role="button" tabindex="0" aria-label={lampOn ? 'Turn the lamp off' : 'Turn the lamp on'} onclick={() => use('lamp')} onkeydown={key('lamp')}>
        <circle class="glow" cx="300" cy="78" r="30" />
        <rect class="pole" x="299" y="86" width="2.5" height="92" />
        <ellipse class="pole" cx="300" cy="179" rx="9" ry="2.5" />
        <path class="shade" d="M288 86 L293 66 H307 L312 86Z" />
      </g>
    {/if}

    {#if has.has('rug')}
      <ellipse class="rug" cx="160" cy="190" rx="78" ry="12" />
      <ellipse class="rug-in" cx="160" cy="190" rx="60" ry="8" />
    {/if}
    {#if has.has('lamp') && !lampOn}<rect class="dim" width="320" height="210" />{/if}
  </svg>
  <div class="specs">{@render children()}</div>
</div>

<style>
  .room {
    position: relative;
    width: 320px;
    height: 210px;
    border-radius: 24px;
    overflow: hidden;
    flex: none;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .specs {
    position: absolute;
    left: 50%;
    bottom: 10px;
    transform: translateX(-50%);
    display: flex;
  }
  .wall {
    fill: var(--side);
  }
  .floor {
    fill: var(--track);
  }
  .skirting {
    fill: var(--seg);
  }
  .frame,
  .sill {
    fill: var(--win);
    stroke: var(--seg);
  }
  .sky {
    fill: #bcd9ec;
  }
  .night .sky {
    fill: #1f3247;
  }
  .sun {
    fill: var(--sun);
  }
  .moon {
    fill: #f3e7c6;
  }
  .star {
    fill: #f3e7c6;
  }
  .hill {
    fill: #7fae86;
  }
  .hill.far {
    fill: #a9c9a4;
  }
  .night .hill {
    fill: #2c4a3e;
  }
  .night .hill.far {
    fill: #36564b;
  }
  .bar {
    fill: var(--win);
  }
  .wood {
    fill: #b98a5e;
  }
  .back {
    fill: #8f6844;
  }
  .b1 {
    fill: #2f5b78;
  }
  .b2 {
    fill: #e9a65a;
  }
  .b3 {
    fill: #c96f5a;
  }
  .paper {
    fill: #fbfcfc;
    stroke: var(--seg);
  }
  .poster text {
    fill: #17232b;
    text-anchor: middle;
    font-weight: 700;
    font-family: Geist, 'Segoe UI', system-ui, sans-serif;
  }
  .leaf {
    fill: #4f8f6a;
  }
  .pot {
    fill: #d9825b;
  }
  .pole {
    fill: var(--muted);
  }
  .shade {
    fill: #f2d7af;
  }
  .glow {
    fill: #f6d79c;
    opacity: 0.25;
  }
  .night .glow {
    opacity: 0.45;
  }
  .thing {
    cursor: pointer;
  }
  .thing:focus {
    outline: none;
  }
  .thing:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .lamp.off .glow {
    opacity: 0;
  }
  .lamp.off .shade {
    fill: #cdb895;
  }
  .glow {
    transition: opacity 0.3s;
  }
  .dim {
    fill: #0c1620;
    opacity: 0.22;
    pointer-events: none;
  }
  .leaves {
    transform-box: fill-box;
    transform-origin: 50% 100%;
  }
  .leaves.wiggle {
    animation: wiggle 0.9s ease-in-out;
  }
  .drops circle {
    fill: #6fb3e0;
    animation: drop 0.7s ease-in both;
  }
  .drops circle:nth-child(2) {
    animation-delay: 0.12s;
  }
  .drops circle:nth-child(3) {
    animation-delay: 0.24s;
  }
  .cork {
    fill: #d8b48a;
    stroke: #b98a5e;
    stroke-width: 2;
  }
  .pin {
    fill: #e0645a;
  }
  .sticker circle {
    stroke: #fff;
    stroke-width: 1.2;
  }
  .sticker text {
    fill: #fff;
    font-size: 5.5px;
    font-weight: 700;
    text-anchor: middle;
    font-family: Geist, 'Segoe UI', system-ui, sans-serif;
  }
  .s0 circle {
    fill: #2f5b78;
  }
  .s1 circle {
    fill: #e9a65a;
  }
  .s2 circle {
    fill: #c96f5a;
  }
  .s3 circle {
    fill: #4f8f6a;
  }
  .sticker.fresh {
    transform-box: fill-box;
    transform-origin: center;
    animation: land 0.7s cubic-bezier(0.3, 1.5, 0.5, 1) 0.3s both;
  }
  @keyframes land {
    from {
      opacity: 0;
      transform: scale(3) rotate(-40deg);
    }
  }
  @keyframes wiggle {
    25% {
      transform: rotate(-5deg);
    }
    50% {
      transform: rotate(4deg);
    }
    75% {
      transform: rotate(-2deg);
    }
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-14px);
    }
    40% {
      opacity: 1;
    }
    to {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .leaves.wiggle,
    .drops circle,
    .sticker.fresh {
      animation: none;
    }
    .glow {
      transition: none;
    }
  }
  .rug {
    fill: #e9a65a;
    opacity: 0.55;
  }
  .rug-in {
    fill: none;
    stroke: #fbfcfc;
    stroke-width: 1.5;
    stroke-dasharray: 4 4;
    opacity: 0.7;
  }
</style>
