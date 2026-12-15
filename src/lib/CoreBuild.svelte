<script lang="ts">
  import { pct, num, t } from "./i18n/index.svelte";
  import { icon } from "./icons";
  import type { Build } from "./types";
  import { app } from "./app.svelte";
  import { comboWpa, pp } from "./metric";

  // Núcleo: os 3 primeiros itens (botas incluídas) na ordem de compra, com WR do conjunto. Com mais
  // de um, cada linha é uma build (pelo estilo) e o clique escolhe a que vai para o conjunto.
  let { build }: { build: Build } = $props();
  const assets = $derived(app.assets);

  const sets = $derived(app.coreOptions);
  const many = $derived(sets.length > 1);
  // WPA contra o núcleo típico (todos os núcleos guardados, pelo pick rate)
  const wpa = $derived(app.metric === "wpa" ? comboWpa(build.core, build.wr) : null);
  const scoreOf = (ids: string[]) => {
    const k = build.core.findIndex((c) => c.ids.join() === ids.join());
    return wpa && k >= 0 ? wpa[k] : undefined;
  };
</script>

{#if sets.length}
  <div class="core">
    <div class="label">{t("common.core")}</div>
    <div class="list">
      {#each sets as { combo, ids }, i (combo.ids.join())}
        {@const sc = scoreOf(combo.ids)}
        {@const on = sets[i] === app.core}
        <button class="row" class:on aria-pressed={many ? on : undefined} disabled={!many}
          title="{t('common.games', { count: combo.n })}{on ? ` · ${t('coreBuild.toItemSet')}` : ''}{many ? `\n${t('coreChoice.tip')}` : ''}"
          onclick={() => app.chooseCore(sets[i])}>
          {#if many}<span class="name">{app.coreName(sets[i])}</span>{/if}
          {#each ids as id, j (j)}
            {#if j > 0}<span class="arrow">›</span>{/if}
            <img src={icon(assets?.items[id]?.icon)} alt={assets?.items[id]?.name} title={assets?.items[id]?.name} />
          {/each}
          {#if sc !== undefined}
            <span class="wr" class:up={sc >= 0.5} class:down={sc <= -0.5} title="WR {pct(combo.wr)}">{t("metric.pointsPp", { value: pp(sc) })}</span>
          {:else}
            <span class="wr" class:up={combo.wr - build.wr >= 1} class:down={combo.wr - build.wr <= -1}>{pct(combo.wr)}</span>
          {/if}
          <span class="muted">{pct(combo.pr)} · {num(combo.n)}</span>
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .core { display: grid; grid-template-columns: 64px 1fr; gap: 8px; align-items: start; padding: 6px 0; border-top: 1px solid var(--line); }
  .label { color: var(--muted); font-size: var(--t-sm); padding-top: 6px; }
  .list { display: grid; gap: 4px; }
  .row { display: flex; align-items: center; gap: 4px; min-width: 0; font: inherit; font-variant-numeric: tabular-nums; font-size: var(--t-sm); color: inherit; text-align: start;
    padding: 2px 6px; border: var(--bw) solid transparent; border-radius: var(--r-sm); background: none; opacity: 0.7; cursor: pointer; }
  .row:hover:not(:disabled) { opacity: 1; }
  .row.on { opacity: 1; border-color: var(--card-border); background: var(--active); }
  .row:disabled { cursor: default; opacity: 1; padding: 0; }
  .name { min-width: 64px; font-size: var(--t-xs); font-weight: 600; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row.on .name { color: var(--gold); }
  img { width: 28px; height: 28px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); background: var(--panel-2); }
  .arrow { color: var(--muted); }
  .arrow:dir(rtl) { display: inline-block; transform: scaleX(-1); }
  .wr { margin-inline-start: 4px; font-size: var(--t-md); }
</style>
