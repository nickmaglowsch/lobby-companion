<script lang="ts">
  // Escolha da build quando o campeão tem mais de uma: cada opção é um núcleo (`builtBootSet3`),
  // pelo estilo. O conjunto de itens, o lembrete do overlay e as posições na janela seguem a
  // escolhida; sem escolha, vale o núcleo mais jogado.
  import { pct, type CoreSet } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  /** `bare`: só os botões, sem rótulo nem o número (WR ou WPA, pela métrica) (a linha em volta põe o rótulo, layout em grade). */
  let { bare = false }: { bare?: boolean } = $props();

  const tip = (c: CoreSet) =>
    `${c.ids.map((id) => app.assets?.items[id]?.name ?? id).join(" › ")} · PR ${pct(c.combo.pr)} · ${t("common.games", { count: c.combo.n })}\n${t("coreChoice.tip")}`;
</script>

{#if app.coreOptions.length > 1}
  <div class="pick">
    {#if !bare}<span class="lc-label">{t("coreChoice.label")}</span>{/if}
    <div class="lc-seg" role="group" aria-label={t("coreChoice.label")}>
      {#each app.coreOptions as c (c.combo.ids.join())}
        <button aria-pressed={c === app.core} title={tip(c)} onclick={() => app.chooseCore(c)}>
          {app.coreName(c)}{#if !bare}&nbsp;<span class="score">{app.coreText(c.combo)}</span>{/if}
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .pick { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 4px 0; }
  .lc-seg { min-width: 0; }
  .score { font-weight: 400; color: var(--muted); font-variant-numeric: tabular-nums; }
</style>
