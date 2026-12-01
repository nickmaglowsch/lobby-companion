<script lang="ts">
  // Troca a métrica das sugestões (WPA ↔ WR) direto na seleção; grava nas configurações e o
  // backend recalcula bans e picks com o que já está em cache.
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { METRICS } from "$lib/metric";
</script>

{#if app.settings}
  <span class="toggle" role="group" aria-label={t("metric.toggleLabel")}>
    {#each METRICS as [v, label, help] (v)}
      <button class:on={app.metric === v} title={t(help)} aria-pressed={app.metric === v} onclick={() => app.setMetric(v)}>{label}</button>
    {/each}
  </span>
{/if}

<style>
  .toggle { display: inline-flex; vertical-align: middle; border: var(--bw) solid var(--card-border); border-radius: var(--r-sm); overflow: hidden; margin-left: 6px; }
  button { font: inherit; font-size: calc(10px * var(--fs)); font-weight: 600; letter-spacing: 0.03em; line-height: 1; padding: 3px 6px; border: none; border-radius: 0; background: none; color: var(--muted); cursor: pointer; }
  button + button { border-left: 1px solid var(--line); }
  button:hover { color: var(--gold); }
  button.on { background: var(--gold); color: var(--on-accent); }
</style>
