<script lang="ts">
  // Medalha de uma conquista: hexágono na cor do degrau (bronze, prata, ouro); sem medalha, só o contorno.
  import type { Medal } from "$lib/types";
  import { MEDAL_COLOR } from "./progress";

  let { medal, size = 32, glow = false }: { medal: Medal; size?: number; glow?: boolean } = $props();
  const c = $derived(MEDAL_COLOR[medal]);
  const uid = $props.id();
</script>

<svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true" class:glow style:--c={c}>
  <defs>
    <linearGradient id="m{uid}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color={c} stop-opacity={medal ? 1 : 0.18} />
      <stop offset="1" stop-color={c} stop-opacity={medal ? 0.55 : 0.08} />
    </linearGradient>
  </defs>
  <path d="M16 2.5 27.7 9.25v13.5L16 29.5 4.3 22.75V9.25Z" fill="url(#m{uid})" stroke={c} stroke-width="1.5" stroke-opacity={medal ? 1 : 0.5} />
  {#if medal}
    <!-- Uma, duas ou três estrelas pelo degrau. -->
    {#each Array.from({ length: medal }, (_, i) => i) as i (i)}
      {@const x = 16 + (i - (medal - 1) / 2) * 7}
      <path transform="translate({x} 16.5) scale({medal === 1 ? 0.9 : 0.62})" d="M0-7 2.06-2.84 6.66-2.16 3.33 1.08 4.11 5.66 0 3.5-4.11 5.66-3.33 1.08-6.66-2.16-2.06-2.84Z" fill="var(--bg)" fill-opacity="0.85" />
    {/each}
  {:else}
    <path d="M12.5 15v-2.2a3.5 3.5 0 0 1 7 0V15m-8 0h9v6.5h-9Z" fill="none" stroke={c} stroke-width="1.5" stroke-linejoin="round" opacity="0.7" />
  {/if}
</svg>

<style>
  svg { flex: none; display: block; }
  .glow { filter: drop-shadow(0 0 6px color-mix(in srgb, var(--c) 55%, transparent)); }
</style>
