<script lang="ts">
  /** A number that counts up to its value when it first shows, and to each new value after.
   * Jumps straight there when the system asks for less motion. */
  let { value, ms = 700 }: { value: number; ms?: number } = $props();

  let shown = $state(0);
  let from = 0;

  $effect(() => {
    const to = value;
    const still = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (still || to === from) {
      shown = from = to;
      return;
    }
    const start = from;
    const t0 = performance.now();
    let frame = 0;
    const step = (t: number) => {
      const k = Math.min(1, (t - t0) / ms);
      // Ease out: quick at first, settling at the end.
      shown = Math.round(start + (to - start) * (1 - (1 - k) ** 3));
      if (k < 1) frame = requestAnimationFrame(step);
      else from = to;
    };
    frame = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(frame);
      from = shown;
    };
  });
</script>

{shown.toLocaleString()}
