<script lang="ts">
  // Sugestões de pick compactas. Clicar mostra o build e, antes de travar, marca o campeão no cliente
  // (sem travar).
  import { pct, laneName, t } from "$lib/i18n/index.svelte";
  import { championIcon } from "$lib/icons";
  import type { PickPart, PickSuggestion } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { signed } from "./fmt";
  import { gainText, pickExplain } from "$lib/metric";
  import { addsKey, orderParts } from "$lib/pickParts";

  let { variant = "rows", max = 5 }: { variant?: "rows" | "detailed" | "cards"; max?: number } = $props();
  const advice = $derived(app.snap?.picks ?? null);
  const list = $derived((advice?.suggestions ?? []).slice(0, max));
  const partText = (p: PickPart) =>
    t(p.kind === "counter" ? "pickList.partCounter" : "pickList.partSynergy", {
      delta: signed(p.delta), name: app.champName(p.championId), lane: laneName(p.lane), wr: pct(p.wr), count: p.n,
    });
  const why = (s: PickSuggestion) =>
    [
      ...(app.snap?.canPick ? [t("pickList.select", { name: app.champName(s.championId) }), ""] : []),
      t("metric.total", { value: gainText(advice?.metric, signed(s.total)) }),
      t("pickList.base", { delta: signed(s.base), wr: pct(s.wr), count: s.games }),
      ...orderParts(s.parts, advice?.lane).map(partText),
      ...(addsKey(s.adds) ? [t(addsKey(s.adds)!)] : []),
      "",
      pickExplain(advice?.metric),
    ].join("\n");
  const best = (s: PickSuggestion) => [...s.parts].sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta))[0];
  const pick = (id: number) => app.pick(id, advice?.lane ?? null);
  const mine = (id: number) => !!app.snap?.inChampSelect && app.snap.myChampion === id;
</script>

{#if advice?.loading && !list.length}
  <p class="muted small">{t("common.calculating")}</p>
{:else if !list.length}
  <p class="muted small">{advice?.note ?? t("pickList.none")}</p>
{:else}
  {#if advice?.blind}<p class="muted small blind">{t("pickSuggest.blind")}</p>{/if}
  {#if variant === "cards"}
  <div class="cards">
    {#each list as s, i (s.championId)}
      <button class="card" data-ui="pick-card" class:top={i === 0} class:mine={mine(s.championId)} aria-pressed={mine(s.championId)} onclick={() => pick(s.championId)} title={why(s)}>
        <img src={championIcon(s.championId)} alt="" />
        <b>{mine(s.championId) ? "✓ " : ""}{app.champName(s.championId)}</b>
        <span class="score" class:up={s.total >= 0} class:down={s.total < 0}>{signed(s.total)}</span>
        <span class="muted small">{pct(s.wr)}{s.mastery !== null ? ` · ${t("pickList.mastery", { k: Math.round(s.mastery / 1000) })}` : ""}</span>
        {#if addsKey(s.adds)}<span class="chip">{t(addsKey(s.adds)!)}</span>{/if}
        <span class="parts">
          {#each orderParts(s.parts, advice?.lane).slice(0, 3) as p, j (j)}
            <span class:up={p.delta > 0} class:down={p.delta < 0}><img src={championIcon(p.championId)} alt="" />{signed(p.delta)}</span>
          {/each}
        </span>
      </button>
    {/each}
  </div>
  {:else}
  {#each list as s (s.championId)}
    {@const b = best(s)}
    <button class="row" data-ui="pick-card" class:mine={mine(s.championId)} aria-pressed={mine(s.championId)} onclick={() => pick(s.championId)} title={why(s)}>
      <img src={championIcon(s.championId)} alt="" />
      <span class="txt">
        <span><b>{mine(s.championId) ? "✓ " : ""}{app.champName(s.championId)}</b> <span class:up={s.total >= 0} class:down={s.total < 0}>{signed(s.total)}</span>
          {#if variant === "detailed"}<span class="muted small">{pct(s.wr)}</span>{/if}
          {#if addsKey(s.adds)}<span class="chip">{t(addsKey(s.adds)!)}</span>{/if}</span>
        {#if variant === "detailed"}
          <span class="parts inline">
            {#each orderParts(s.parts, advice?.lane).slice(0, 3) as p, j (j)}
              <span class:up={p.delta > 0} class:down={p.delta < 0}><img src={championIcon(p.championId)} alt="" />{signed(p.delta)}</span>
            {/each}
          </span>
        {:else if b}
          <span class="muted small">{t(b.kind === "counter" ? "pickList.bestCounter" : "pickList.bestSynergy", { name: app.champName(b.championId), delta: signed(b.delta) })}</span>
        {/if}
      </span>
    </button>
  {/each}
  {/if}
{/if}

<style>
  button { font: inherit; color: inherit; cursor: pointer; }
  .row { display: flex; gap: 8px; align-items: center; width: 100%; padding: 4px 0; border: none; background: none; text-align: start; border-radius: 0; }
  .row > img { width: 32px; height: 32px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .row:hover > img { border-color: var(--gold); }
  .txt { display: grid; line-height: 1.25; font-size: var(--t-md); }
  .cards { display: grid; grid-template-columns: repeat(5, 1fr); gap: 8px; }
  .card { display: grid; justify-items: center; align-content: start; gap: 6px; padding: 14px 8px; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); text-align: center; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .card:hover { border-color: var(--gold-dim); }
  .card.top { border-color: var(--gold); }
  .card.mine { border-color: var(--good); box-shadow: 0 0 0 1px var(--good); }
  .row.mine > img { border-color: var(--good); box-shadow: 0 0 0 1px var(--good); }
  .card > img { width: 58px; height: 58px; border-radius: var(--r-icon); }
  .score { font-size: var(--t-xl); font-weight: 600; }
  .parts { display: grid; gap: 2px; font-size: var(--t-xs); margin-top: 4px; }
  .parts.inline { display: flex; gap: 8px; margin: 0; }
  .parts span { display: flex; align-items: center; gap: 4px; justify-content: center; }
  .parts img { width: 14px; height: 14px; border-radius: 2px; }
  .small { font-size: var(--t-xs); }
  .chip { font-size: var(--t-xs); padding: 1px 6px; border: 1px solid var(--gold-dim); border-radius: var(--r-pill); color: var(--gold); white-space: nowrap; }
  .blind { margin-bottom: 4px; }
  p { margin: 0; }
</style>
