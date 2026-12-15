<script lang="ts">
  // Cartão "Sugestão de pick". Clicar mostra o build do campeão e, antes de travar, marca ele no
  // cliente, sem travar (`app.pick`). A janela só importa sozinha o build do campeão que você
  // mesmo escolheu ou declarou (`may_apply`).
  import { api } from "./api";
  import { pct, pts, laneName, t } from "./i18n/index.svelte";
  import { championIcon } from "./icons";
  import type { Assets, PickAdvice, PickPart, SynergyAdvice } from "./types";
  import Synergy from "./Synergy.svelte";
  import MetricToggle from "./views/parts/MetricToggle.svelte";
  import { gainText, pickExplain } from "./metric";
  import { addsKey, orderParts } from "./pickParts";

  let { advice, synergy, assets, locked, canPick, mine, onPick }: {
    advice: PickAdvice | null;
    synergy: SynergyAdvice | null;
    assets: Assets | null;
    locked: boolean;
    canPick: boolean;
    /** O seu campeão agora (0 = nenhum). */
    mine: number;
    onPick: (championId: number, lane: string | null) => void;
  } = $props();

  const name = (id: number) => assets?.champions[id]?.name ?? `#${id}`;
  const partText = (p: PickPart) =>
    t(p.kind === "counter" ? "pickSuggest.partCounter" : "pickSuggest.partSynergy", {
      name: name(p.championId),
      lane: laneName(p.lane),
    });
  // Depois de travar, a lista fica recolhida (o que importa passa a ser a sinergia).
  let open = $state(false);
  const showList = $derived(!locked || open);
</script>

<section class="card">
  <div class="card-head">
    <h2>{t("pickSuggest.title")}</h2>
    <MetricToggle />
    {#if advice?.loading}<span class="muted small">{t("common.calculating")}</span>{/if}
    {#if locked && advice?.suggestions.length}
      <button class="link small" onclick={() => (open = !open)}>{open ? t("pickSuggest.hide") : t("pickSuggest.show")}</button>
    {/if}
  </div>
  {#if advice?.lane}
    <div class="muted small">
      {laneName(advice.lane)} · {advice.pool === "tier" ? t("pickSuggest.poolTier") : t("pickSuggest.poolMastery")}
      {#if advice.enemies.length || advice.allies.length}
        · {t("pickSuggest.against")}
        {#each advice.enemies as id (id)}<img class="mini" src={championIcon(id)} alt={name(id)} title={name(id)} />{/each}
        {#if advice.allies.length}
          · {t("pickSuggest.with")}
          {#each advice.allies as a (a.championId)}<img class="mini" src={championIcon(a.championId)} alt={name(a.championId)} title={name(a.championId)} />{/each}
        {/if}
      {/if}
    </div>
  {/if}
  {#if showList}
    {#if advice?.blind && advice.suggestions.length}<p class="muted small">{t("pickSuggest.blind")}</p>{/if}
    {#each advice?.suggestions ?? [] as s (s.championId)}
      {@const tag = addsKey(s.adds)}
      <button class="pick" data-ui="pick-card" onclick={() => onPick(s.championId, advice?.lane ?? null)} title={t(canPick ? "pickList.select" : "pickSuggest.viewBuild", { name: name(s.championId) })} class:mine={mine === s.championId} aria-pressed={mine === s.championId}>
        <img class="pick-icon" src={championIcon(s.championId)} alt={name(s.championId)} />
        <div class="body">
          <div>
            <b>{mine === s.championId ? "✓ " : ""}{name(s.championId)}</b>
            <span class="total" class:up={s.total >= 0} class:down={s.total < 0}>{gainText(advice?.metric, pts(s.total))}</span>
            {#if s.mastery !== null}<span class="muted small">· {t("pickSuggest.mastery", { points: s.mastery })}</span>{/if}
            {#if tag}<span class="chip">{t(tag)}</span>{/if}
          </div>
          <div class="part muted small">{t("pickSuggest.base", { base: pts(s.base), wr: pct(s.wr), count: s.games })}</div>
          <!-- O confronto da sua lane sempre aparece (primeiro); o resto pelo tamanho. -->
          {#each orderParts(s.parts, advice?.lane).slice(0, 4) as p (p.kind + p.championId)}
            <div class="part muted small">
              <span class:up={p.delta >= 0.5} class:down={p.delta <= -0.5}>{pts(p.delta)}</span>
              {partText(p)} · {pct(p.wr)} · {t("common.games", { count: p.n })}
            </div>
          {/each}
        </div>
      </button>
    {/each}
  {/if}
  {#if advice?.note}<p class="muted small">{advice.note}</p>{/if}
  {#if showList && advice?.suggestions.length}
    <p class="muted small">
      {pickExplain(advice.metric)}
      {#if advice.pageUrl}<button class="link small" onclick={() => api.openUrl(advice!.pageUrl!)}>{t("pickSuggest.tierListLink")}</button>{/if}
    </p>
  {/if}
  {#if synergy}<Synergy {synergy} {assets} />{/if}
</section>

<style>
  .card { background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 10px; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .card-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  h2 { margin: 0 0 6px; font-size: calc(var(--t-base) * var(--hs)); color: var(--h-color); font-family: var(--font-head); }
  .small { font-size: var(--t-sm); }
  p { margin: 6px 0 0; }
  .mini { width: 18px; height: 18px; border-radius: var(--r-icon); vertical-align: middle; border: var(--ibw) solid var(--gold-dim); }
  .pick { display: grid; grid-template-columns: 36px 1fr; gap: 8px; align-items: start; width: 100%; text-align: start; padding: 6px 0; margin: 0;
    border: none; border-top: 1px solid var(--line); border-radius: 0; background: none; color: inherit; font: inherit; cursor: pointer; }
  .pick:hover .pick-icon { border-color: var(--gold); }
  .pick-icon { width: 36px; height: 36px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .pick.mine .pick-icon { border-color: var(--good); box-shadow: 0 0 0 1px var(--good); }
  .body { display: grid; gap: 1px; }
  .total { font-size: var(--t-sm); font-variant-numeric: tabular-nums; }
  .part { font-variant-numeric: tabular-nums; }
  .chip { font-size: var(--t-xs); padding: 1px 6px; border: 1px solid var(--gold-dim); border-radius: var(--r-pill); color: var(--gold); white-space: nowrap; }
  button.link { border: none; background: none; color: var(--gold); cursor: pointer; padding: 0 4px; font: inherit; }
</style>
