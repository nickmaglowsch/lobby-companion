<script lang="ts">
  // Confronto (aba do layout Abas): os inimigos visíveis em botões, busca e lane, e o resumo do WR e
  // do WPA contra o escolhido. Nos outros layouts, o inimigo é a última opção da escolha da build
  // (`CorePicker`).
  import { pct, laneName, t } from "$lib/i18n/index.svelte";
  import { championIcon } from "$lib/icons";
  import { LANE_IDS } from "$lib/options";
  import { app } from "$lib/app.svelte";
  import { matchupWpa, pp } from "$lib/metric";

  let { size = 40 }: { size?: number } = $props();
  let text = $state("");
  const b = $derived(app.build);
  const id = `vs-${Math.random().toString(36).slice(2, 8)}`;
  const chosen = $derived(app.snap?.vsChampionId || null);
  // WPA do confronto: a chance contra ele (amostra pequena conta menos) menos o seu WR geral.
  const wpa = $derived(b?.vs ? matchupWpa(b.vs.usualWr, b.wr, b.n) : null);
  const tip = $derived(b?.vs ? `${t("vsPicker.wpaTip")}\n${t("vsPicker.buildVs", { name: app.champName(b.vs.championId) })} (${laneName(b.vs.lane)}) ${t("vsPicker.vsRest", { base: pct(b.vs.usualWr), count: b.n })}` : "");
</script>

{#snippet numbers()}
  {#if b?.vs && wpa !== null}
    <span class="nums" title={tip}>
      <b class:up={wpa >= 0.5} class:down={wpa <= -0.5}>{t("metric.pointsPp", { value: pp(wpa) })}</b><i>WPA</i>
      <b class:up={b.wr - b.vs.usualWr >= 1} class:down={b.wr - b.vs.usualWr <= -1}>{pct(b.wr)}</b><i>WR</i>
    </span>
  {/if}
{/snippet}

<div class="vs" style="--s: {size}px">
  <div class="icons">
    {#each app.snap?.enemyPicks ?? [] as e (e)}
      <button class="pick" class:on={e === chosen} onclick={() => app.chooseVs(e === chosen ? null : e)}
        title={e === chosen ? t("vsPicker.backToGeneral") : t("vsPicker.buildVs", { name: app.champName(e) })}>
        <img src={championIcon(e)} alt={app.champName(e)} />
        <span>{app.champName(e)}</span>
      </button>
    {/each}
  </div>
  <form onsubmit={(e) => { e.preventDefault(); const c = app.findChampion(text); if (c) { app.chooseVs(c.id); text = ""; } }}>
    <input list={id} placeholder={t("vsPicker.otherChampion")} bind:value={text} disabled={!app.assets} />
    <datalist {id}>{#each app.champions as c (c.id)}<option value={c.name}></option>{/each}</datalist>
    <select value={app.vsLane ?? ""} onchange={(e) => app.changeVsLane(e.currentTarget.value)} title={t("vsPicker.laneTip")}>
      {#each LANE_IDS as v (v)}<option value={v}>{laneName(v)}</option>{/each}
    </select>
  </form>
  {#if b?.vs}
    {@const head = t("vsPicker.vsHead", { lane: laneName(b.vs.lane) }).split("{name}")}
    <!-- O nome fica em negrito: o texto traduzido é cortado no "{name}". -->
    <p class="line">
      <span>{head[0]}<b>{app.champName(b.vs.championId)}</b>{head.slice(1).join("")}</span>
      {@render numbers()}
      <span class="muted">{t("vsPicker.vsRest", { base: pct(b.vs.usualWr), count: b.n })}</span>
      <button class="link" onclick={() => app.chooseVs(null)}>{t("vsPicker.general")}</button>
    </p>
  {:else}
    <p class="muted small">{t("vsPicker.hint")}</p>
  {/if}
</div>

<style>
  .vs { display: grid; gap: 6px; }
  .icons { display: flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .pick { display: grid; justify-items: center; gap: 2px; padding: 6px; width: 76px; line-height: 1.2; border: 1px solid var(--gold-dim); background: var(--panel); border-radius: var(--r-sm); }
  .pick img { width: var(--s); height: var(--s); border-radius: var(--r-icon); }
  .pick.on { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold); }
  .pick span { font-size: var(--t-xs); }
  form { display: flex; gap: 6px; }
  form input { flex: 1; min-width: 0; }
  .line { margin: 0; font-size: var(--t-sm); display: flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .small { font-size: var(--t-xs); }
  .link { font-size: var(--t-xs); padding: 0 4px; }
  .nums { display: inline-flex; align-items: baseline; gap: 2px; font-size: var(--t-sm); font-variant-numeric: tabular-nums; white-space: nowrap; }
  .nums i { font-style: normal; font-size: var(--t-2xs); color: var(--muted); }
  .nums i:not(:last-child) { margin-inline-end: 4px; }
</style>
