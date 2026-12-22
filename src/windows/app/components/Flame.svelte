<script lang="ts">
  /** The streak flame: grey when there is no streak, with a bandage when the week's free miss kept it alive. */
  let { lit, bandaged = false, size = 24 }: { lit: boolean; bandaged?: boolean; size?: number } = $props();
</script>

<svg class="flame" class:lit width={size} height={size} viewBox="0 0 24 24" role="img" aria-label={bandaged ? 'Streak, kept by this week\u2019s free miss' : lit ? 'Streak' : 'No streak yet'}>
  <path
    class="outer"
    d="M12 2.5c1 3.2 5.8 5.6 5.8 11a5.8 5.8 0 0 1-11.6 0c0-2.6 1.3-4.3 2.6-5.4.1 1.6.8 2.8 1.9 3.3C10.3 8.6 10.6 5.2 12 2.5z"
  />
  <path class="inner" d="M12 12.2c1.4 1.4 2.6 2.4 2.6 4a2.6 2.6 0 0 1-5.2 0c0-1.5 1.2-2.6 2.6-4z" />
  {#if bandaged}
    <g transform="rotate(-30 12 15)">
      <rect x="6.5" y="13" width="11" height="4.2" rx="2.1" fill="#f3d9b5" stroke="#b98c57" stroke-width="0.8" />
      <circle cx="10.6" cy="15.1" r="0.55" fill="#b98c57" />
      <circle cx="13.4" cy="15.1" r="0.55" fill="#b98c57" />
    </g>
  {/if}
</svg>

<style>
  .flame {
    flex: none;
  }
  .outer {
    fill: var(--seg);
  }
  .inner {
    fill: var(--track);
  }
  .lit .outer {
    fill: #f08a3c;
    transform-box: fill-box;
    transform-origin: 50% 100%;
    animation: flicker 2.2s ease-in-out infinite;
  }
  .lit .inner {
    transform-box: fill-box;
    transform-origin: 50% 100%;
    animation: flicker 1.5s ease-in-out infinite reverse;
  }
  @keyframes flicker {
    0%,
    100% {
      transform: scale(1, 1) skewX(0deg);
    }
    30% {
      transform: scale(0.97, 1.05) skewX(-2deg);
    }
    60% {
      transform: scale(1.02, 0.97) skewX(1.5deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .lit .outer,
    .lit .inner {
      animation: none;
    }
  }
  .lit .inner {
    fill: #ffd27a;
  }
</style>
