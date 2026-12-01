<script lang="ts">
  // ARAM: o seu campeão e os do banco. Clicar só mostra o build (a troca é no cliente).
  // ARAM comum: WR do ARAM, do maior para o menor; Desordem: combos de cartas (não há WR na base).
  import { api, championIcon, pct, type BenchOption } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  let { variant = "rows", max = 12 }: { variant?: "rows" | "cards"; max?: number } = $props();
  const bench = $derived(app.snap?.bench ?? null);
  const list = $derived((bench?.options ?? []).slice(0, max));
  const value = (o: BenchOption) =>
    o.wr !== null ? pct(o.wr) : app.mode === "mayhem" ? `${o.strong ? "★ " : ""}${t("cards.combos")}: ${o.combos}` : "";
  const tip = (o: BenchOption) =>
    [
      app.champName(o.championId) + (o.mine ? ` (${t("common.you")})` : ""),
      o.wr !== null ? `${pct(o.wr)} · ${t("common.games", { count: o.games })}` : "",
      o.strong ? t("cards.tagStrong") : "",
      t("bench.hint"),
    ].filter(Boolean).join("\n");
</script>

{#if bench?.loading && !list.length}
  <p class="muted small">{t("common.calculating")}</p>
{:else if !list.length}
  <p class="muted small">{bench?.note ?? t("bench.none")}</p>
{:else}
  <div class={variant} data-ui="bench">
    {#each list as o, i (o.championId)}
      <button class="o" class:top={i === 0 && o.wr !== null} class:mine={o.mine} class:shown={o.championId === app.snap?.championId}
        title={tip(o)} onclick={() => app.lookup(o.championId, null)}>
        <img src={championIcon(o.championId)} alt="" />
        <span class="nm">{app.champName(o.championId)}{#if o.mine}<span class="muted">{" · "}{t("common.you")}</span>{/if}</span>
        <span class="v" class:up={o.wr !== null && o.wr >= 51} class:down={o.wr !== null && o.wr <= 49} class:muted={o.wr === null}>{value(o)}</span>
      </button>
    {/each}
  </div>
  {#if bench?.note}<p class="muted small">{bench.note}</p>{/if}
  {#if variant === "cards"}
    <p class="muted small hint">{t("bench.hint")}
      {#if bench?.pageUrl}<button class="link" onclick={() => api.openUrl(bench!.pageUrl!)}>lolalytics ↗</button>{/if}</p>
  {/if}
{/if}

<style>
  p { margin: 0; }
  .small { font-size: calc(11px * var(--fs)); }
  .hint { margin-top: 8px; }
  .link { font-size: calc(11px * var(--fs)); padding: 0 2px; }
  .o { font: inherit; color: inherit; cursor: pointer; min-width: 0; }
  .v { font-variant-numeric: tabular-nums; font-size: calc(12px * var(--fs)); }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: calc(13px * var(--fs)); }
  .rows { display: grid; gap: 1px; }
  .rows .o { display: grid; grid-template-columns: 26px 1fr auto; gap: 6px; align-items: center; text-align: start; padding: 2px 4px; border: 1px solid transparent; background: none; }
  .rows img { width: 26px; height: 26px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .rows .mine img, .cards .mine img { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold); }
  .o.shown, .rows .o:hover { border-color: var(--gold-dim); }
  .cards { display: grid; grid-template-columns: repeat(6, 1fr); gap: 8px; }
  .cards .o { display: grid; justify-items: center; gap: 4px; padding: 8px 4px; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .cards .nm { max-width: 100%; }
  .cards img { width: 52px; height: 52px; border-radius: var(--r-icon); border: 1px solid transparent; }
  .cards .top { border-color: var(--gold); }
</style>
