<script lang="ts">
  // Anel de progresso (0 a 1) do tamanho do HUD, com o texto no meio.
  import type { Snippet } from "svelte";
  let { value, size, thick, color = "var(--hi, currentColor)", children }: { value: number; size: number; thick: number; color?: string; children?: Snippet } = $props();
  const r = $derived(50 - (thick / size) * 50);
  const len = $derived(2 * Math.PI * r);
</script>

<span class="ring" style="--s: {size}">
  <svg viewBox="0 0 100 100" aria-hidden="true">
    <circle cx="50" cy="50" {r} stroke="rgb(0 0 0 / 0.55)" stroke-width={(thick / size) * 100} />
    <circle cx="50" cy="50" {r} style:stroke={color} stroke-width={(thick / size) * 100} stroke-dasharray="{len * Math.min(1, Math.max(0, value))} {len}" />
  </svg>
  <span>{@render children?.()}</span>
</span>

<style>
  .ring { position: relative; display: grid; place-items: center; width: calc(var(--s) * 1px * var(--k)); height: calc(var(--s) * 1px * var(--k)); }
  svg { position: absolute; inset: 0; transform: rotate(-90deg); }
  circle { fill: none; stroke-linecap: round; }
  span span { position: relative; }
</style>
