<script lang="ts">
  // ARAM: o seu campeão e os do banco. Clicar só mostra o build (a troca é no cliente).
  // ARAM comum: WR do ARAM, do maior para o menor, e a diferença para o seu; Desordem: combos de
  // cartas (não há WR na base). `compact`: só os ícones e os números (o nome fica na dica).
  import { api } from "$lib/api";
  import { pct, pts, t } from "$lib/i18n/index.svelte";
  import { championIcon } from "$lib/icons";
  import type { BenchOption } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { benchDiff, diffTone } from "./bench";

  let { variant = "rows", max = 12 }: { variant?: "rows" | "cards" | "compact"; max?: number } = $props();
  const bench = $derived(app.snap?.bench ?? null);
  const all = $derived(bench?.options ?? []);
  const list = $derived(all.slice(0, max));
  const value = (o: BenchOption) =>
    o.wr !== null ? pct(o.wr)
    : app.mode !== "mayhem" ? ""
    : variant === "compact" ? `${o.strong ? "★ " : ""}${o.combos}`
    : `${o.strong ? "★ " : ""}${t("cards.combos")}: ${o.combos}`;
  const diffText = (d: number) => t("bench.diff", { d: pts(d, 1) });
  const tip = (o: BenchOption, d: number | null) =>
    [
      app.champName(o.championId) + (o.mine ? ` (${t("common.you")})` : ""),
      o.wr !== null ? `${pct(o.wr)} · ${t("common.games", { count: o.games })}` : "",
      d !== null ? diffText(d) : "",
      app.mode === "mayhem" && o.wr === null ? `${t("cards.combos")}: ${o.combos}` : "",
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
      {@const d = benchDiff(o, all)}
      {@const tone = diffTone(d)}
      <button class="o" class:top={i === 0 && o.wr !== null} class:mine={o.mine} class:shown={o.championId === app.snap?.championId}
        title={tip(o, d)} aria-label={variant === "compact" ? app.champName(o.championId) : undefined} onclick={() => app.lookup(o.championId, null)}>
        <img src={championIcon(o.championId)} alt="" />
        {#if variant !== "compact"}<span class="nm">{app.champName(o.championId)}{#if o.mine}<span class="muted">{" · "}{t("common.you")}</span>{/if}</span>{/if}
        <span class="v"><span class:up={o.wr !== null && o.wr >= 51} class:down={o.wr !== null && o.wr <= 49} class:muted={o.wr === null}>{value(o)}</span>{#if d !== null}<span class="d" class:up={tone === "up"} class:down={tone === "down"} class:muted={!tone}>{pts(d, 1)}</span>{/if}</span>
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
  .small { font-size: var(--t-xs); }
  .hint { margin-top: 8px; }
  .link { font-size: var(--t-xs); padding: 0 2px; }
  .o { font: inherit; color: inherit; cursor: pointer; min-width: 0; }
  .v { font-variant-numeric: tabular-nums; font-size: var(--t-sm); display: inline-flex; gap: 6px; align-items: baseline; white-space: nowrap; }
  .d { font-size: var(--t-xs); }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-md); }
  .rows { display: grid; gap: 1px; }
  .rows .o { display: grid; grid-template-columns: 26px 1fr auto; gap: 6px; align-items: center; text-align: start; padding: 2px 4px; border: 1px solid transparent; background: none; }
  .rows img { width: 26px; height: 26px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .rows .mine img, .cards .mine img, .compact .mine img { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold); }
  .o.shown, .rows .o:hover, .compact .o:hover { border-color: var(--gold-dim); }
  .cards { display: grid; grid-template-columns: repeat(6, 1fr); gap: 8px; }
  .cards .o { display: grid; justify-items: center; gap: 4px; padding: 8px 4px; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .cards .nm { max-width: 100%; }
  .cards img { width: 52px; height: 52px; border-radius: var(--r-icon); border: 1px solid transparent; }
  .cards .top { border-color: var(--gold); }
  /* Compacto (coluna do build no layout por fase): ícone e números, o nome na dica. */
  .compact { display: grid; grid-template-columns: repeat(auto-fill, minmax(52px, 1fr)); gap: 4px; }
  .compact .o { display: grid; justify-items: center; gap: 2px; padding: 4px 2px; background: none; border: 1px solid transparent; border-radius: var(--r-sm); }
  .compact img { width: 30px; height: 30px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .compact .v { flex-direction: column; align-items: center; gap: 0; font-size: var(--t-xs); line-height: 1.25; max-width: 100%; }
  .compact .d { font-size: var(--t-2xs); }
</style>
