<script lang="ts">
  import { specsSvg, type Mood, type Outfit } from '../../../lib/specs';
  import '../../../lib/specs.css';

  let {
    mood,
    outfit,
    size = 64,
    nightcap = false,
    plantStage = 0,
    label,
  }: { mood: Mood; outfit?: Outfit; size?: number; nightcap?: boolean; plantStage?: number; label?: string } = $props();

  // Drawn from fixed shapes and the few values above; nothing here comes from the user.
  const svg = $derived(specsSvg({ mood, outfit, size, nightcap, plantStage, label }));
</script>

<span class="mascot">{@html svg}</span>

<style>
  .mascot {
    display: inline-flex;
    flex: none;
  }
</style>
