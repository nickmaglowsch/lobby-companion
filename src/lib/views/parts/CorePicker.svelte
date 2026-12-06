<script lang="ts">
  // Escolha da build quando o campeão tem mais de uma: cada opção é um núcleo (`builtBootSet3`),
  // pelo estilo. O conjunto de itens, o lembrete do overlay e as posições na janela seguem a
  // escolhida; sem escolha, vale o núcleo mais jogado.
  import { icon, pct, type CoreSet } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  /** `bare`: só os botões, sem rótulo nem PR (a linha em volta põe o rótulo, layout em grade). */
  let { bare = false }: { bare?: boolean } = $props();

  const tip = (c: CoreSet) =>
    `${c.ids.map((id) => app.assets?.items[id]?.name ?? id).join(" › ")} · ${t("common.games", { count: c.combo.n })}\n${t("coreChoice.tip")}`;
</script>

{#if app.canChooseCore}
  <div class="pick" class:bare>
    {#if !bare}<span class="lc-label">{t("coreChoice.label")}</span>{/if}
    <div class="lc-seg" role="group" aria-label={t("coreChoice.label")}>
      {#each app.coreOptions as c (c.combo.ids.join())}
        {@const mark = app.coreMark(c)}
        <button aria-pressed={c === app.core} title={tip(c)} onclick={() => app.chooseCore(c)}>
          {app.coreName(c)}{#if mark}<img class="mark" src={icon(app.assets?.items[mark]?.icon)} alt={app.assets?.items[mark]?.name ?? ""} />{/if}{#if !bare}&nbsp;<span class="pr">{pct(c.combo.pr)}</span>{/if}
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .pick { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 4px 0; }
  .lc-seg { min-width: 0; }
  .bare .lc-seg { flex: 1; }
  .mark { width: 18px; height: 18px; margin-inline-start: 4px; vertical-align: -4px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .pr { font-weight: 400; color: var(--muted); font-variant-numeric: tabular-nums; }
</style>
