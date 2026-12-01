<script lang="ts">
  // Modo do build em tela. A sala do cliente escolhe sozinha; aqui dá para olhar outro modo.
  import type { GameMode } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  const MODES: GameMode[] = ["rift", "aram", "mayhem"];
</script>

{#if app.snap}
  <select value={app.mode} title={t("mode.label")} aria-label={t("mode.label")}
    onchange={(e) => app.setMode(e.currentTarget.value as GameMode)}>
    {#each MODES as m (m)}<option value={m}>{t(`mode.${m}`)}</option>{/each}
    {#if app.mode === "other"}<option value="other" disabled>{t("mode.other")}</option>{/if}
  </select>
{/if}

<style>
  select { font-size: calc(12px * var(--fs)); padding: 2px 4px; max-width: 132px; min-width: 0; text-overflow: ellipsis; color: var(--gold); }
</style>
