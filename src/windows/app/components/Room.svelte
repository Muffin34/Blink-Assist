<script lang="ts">
  import type { Snippet } from 'svelte';
  import { roomItems } from '../../../lib/room';

  let { taken, night = false, children }: { taken: number; night?: boolean; children: Snippet } = $props();

  const has = $derived(roomItems(taken));
</script>

<div class="room" class:night>
  <svg viewBox="0 0 320 210" aria-hidden="true" focusable="false">
    <rect class="wall" width="320" height="168" />
    <rect class="floor" y="168" width="320" height="42" />
    <rect class="skirting" y="164" width="320" height="4" />

    {#if has.has('window')}
      <g class="window">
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
      <g class="poster">
        <rect class="paper" x="224" y="20" width="46" height="62" rx="2" />
        <text x="247" y="42" font-size="15">E</text>
        <text x="247" y="56" font-size="9">F P</text>
        <text x="247" y="67" font-size="6">T O Z</text>
        <text x="247" y="75" font-size="4">L P E D</text>
      </g>
    {/if}

    {#if has.has('monstera')}
      <g class="monstera">
        <path class="leaf" d="M262 150 C246 140 238 122 246 110 C256 116 262 132 262 150Z" />
        <path class="leaf" d="M264 150 C270 130 284 120 294 124 C292 138 280 148 264 150Z" />
        <path class="leaf" d="M263 150 C258 132 262 112 272 104 C278 116 272 136 263 150Z" />
        <path class="pot" d="M250 150 H276 L272 176 H254Z" />
      </g>
    {/if}

    {#if has.has('lamp')}
      <g class="lamp">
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
