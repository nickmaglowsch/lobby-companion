<script lang="ts">
  // Tier list navegável: os campeões de uma lane (ou do ARAM) no elo escolhido, com a faixa e a ordem
  // do lolalytics. Clicar num campeão só mostra o build dele.
  import { onMount } from "svelte";
  import { api, championIcon, LANE_IDS, laneName, tiers, type TierEntry } from "$lib/api";
  import { app, type TierSort } from "$lib/app.svelte";
  import { compare, lower, num, pct, pts, t } from "$lib/i18n/index.svelte";
  import TopBar from "./parts/TopBar.svelte";

  /** Faixa do lolalytics: 1 = S+, 2 = S, 3 = S−, 4 = A+ … 15 = D−. */
  const letter = (e: TierEntry) => "SABCD"[Math.floor((e.tier - 1) / 3)] ?? "";
  const grade = (e: TierEntry) => letter(e) + (["+", "", "−"][(e.tier - 1) % 3] ?? "");

  const aram = $derived(app.tierLane === "aram");
  const list = $derived(app.tierList);
  const avg = $derived(list?.avgWr ?? 50);
  const COLUMNS: [TierSort, string][] = [
    ["rank", "#"], ["name", "scout.champion"], ["wr", "WR"], ["delta", "tiers.delta"], ["pr", "tiers.pick"], ["br", "tiers.ban"], ["pctLane", "tiers.inLane"], ["games", "tiers.games"],
  ];
  // No ARAM não há ban nem rota.
  const columns = $derived(COLUMNS.filter(([id]) => !aram || (id !== "br" && id !== "pctLane")));
  const head = (label: string) => (label.includes(".") ? t(label) : label);

  let box: HTMLElement;
  // De volta de um build: a lista continua onde estava.
  onMount(() => void (box.scrollTop = app.tierScroll));
  const rows = $derived.by(() => {
    const q = lower(app.tierFilter.trim());
    const out = (list?.entries ?? []).filter((e) => !q || lower(app.champName(e.id)).includes(q));
    const key = app.tierSort;
    const value = (e: TierEntry) => (key === "delta" ? e.wr : key === "name" ? 0 : e[key]);
    out.sort((a, b) => (key === "name" ? compare(app.champName(a.id), app.champName(b.id)) : value(a) - value(b)) || a.rank - b.rank);
    return app.tierDown ? out.reverse() : out;
  });

  /** Números começam do maior; posição e nome, do começo. */
  function sortBy(key: TierSort) {
    app.tierDown = app.tierSort === key ? !app.tierDown : key !== "rank" && key !== "name";
    app.tierSort = key;
    box.scrollTop = 0;
  }
  const tierLabel = (id: string) => tiers().find(([v]) => v === id)?.[1] ?? id;
  const open = (e: TierEntry) => app.openBuild(e.id);
</script>

<div class="tiers">
  <TopBar search={false} />
  <div class="bar">
    <div class="lanes" role="group">
      {#each [...LANE_IDS, "aram"] as l (l)}
        <button class:on={app.tierLane === l} aria-pressed={app.tierLane === l} onclick={() => { box.scrollTop = 0; app.setTierLane(l); }}>{l === "aram" ? t("mode.aram") : laneName(l)}</button>
      {/each}
    </div>
    <input placeholder={t("tiers.filter")} aria-label={t("tiers.filter")} bind:value={app.tierFilter} />
    <select value={aram ? "all" : app.tierElo} disabled={aram} title={t("settings.tier")} aria-label={t("settings.tier")} onchange={(e) => { box.scrollTop = 0; app.setTierElo(e.currentTarget.value); }}>
      {#each tiers() as [v, l] (v)}<option value={v}>{l}</option>{/each}
    </select>
  </div>
  <div class="scroll" class:busy={app.tierBusy && !!list} bind:this={box} onscroll={() => (app.tierScroll = box.scrollTop)}>
    {#if app.tierError}
      <div class="empty"><p class="down">{app.tierError}</p><button onclick={() => app.refreshTiers()}>{t("tiers.retry")}</button></div>
    {:else if !app.assets}
      <p class="muted empty">{t("tiers.noData")}</p>
    {:else if !list}
      <p class="muted empty">{t("common.calculating")}</p>
    {:else}
      <table>
        <thead>
          <tr>
            {#each columns as [id, label] (id)}
              <th class={id} aria-sort={app.tierSort === id ? (app.tierDown ? "descending" : "ascending") : "none"}>
                <button class:on={app.tierSort === id} onclick={() => sortBy(id)}>{head(label)}{app.tierSort === id ? (app.tierDown ? " ▾" : " ▴") : ""}</button>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each rows as e (e.id)}
            <tr onclick={() => open(e)} title={t("tiers.open")}>
              <td class="rank"><span class="muted">{e.rank}</span> <b class="g {letter(e)}" dir="ltr">{grade(e)}</b></td>
              <td class="name"><button onclick={(ev) => { ev.stopPropagation(); open(e); }}><img src={championIcon(e.id)} alt="" loading="lazy" /><span>{app.champName(e.id)}</span></button></td>
              <td>{pct(e.wr)}</td>
              <td class:up={e.wr >= avg + 1} class:down={e.wr <= avg - 1}>{pts(e.wr - avg, 1)}</td>
              <td>{pct(e.pr)}</td>
              {#if !aram}<td>{pct(e.br)}</td><td class="pctLane">{pct(e.pctLane)}</td>{/if}
              <td class="muted">{num(e.games)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if !rows.length}<p class="muted empty">{t("tiers.none")}</p>{/if}
    {/if}
  </div>
  <footer class="muted">
    {#if list && app.assets}
      <span>{t("tiers.average", { wr: pct(avg) })} · {t("tiers.source")}</span>
      {#if !aram && app.settings && app.tierElo !== app.settings.tier}<span class="note">{t("tiers.buildTier", { tier: tierLabel(app.settings.tier) })}</span>{/if}
      {#if list.warning}<span class="down">{list.warning}</span>{/if}
      <button class="link" onclick={() => api.openUrl(list!.pageUrl)}>lolalytics ↗</button>
    {/if}
  </footer>
</div>

<style>
  .tiers { height: 100vh; display: grid; grid-template-rows: auto auto minmax(0, 1fr) auto; overflow: hidden; }
  .bar { display: flex; gap: 8px; align-items: center; padding: 8px 12px; flex-wrap: wrap; }
  .lanes { display: flex; flex-wrap: wrap; gap: 2px; flex: 1; }
  .lanes button { border: none; background: none; color: var(--muted); font-size: 12px; padding: 3px 9px; border-radius: 12px; }
  .lanes .on { color: var(--gold); background: #1e282d; }
  input { width: 108px; background: var(--panel-2); color: var(--text); border: 1px solid var(--gold-dim); border-radius: 4px; padding: 3px 6px; font: inherit; font-size: 12px; }
  select { font-size: 12px; max-width: 128px; }
  .scroll { overflow: auto; margin: 0 12px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); scrollbar-gutter: stable; }
  /* Só escurece se a busca demora (a do cache é na hora). */
  .scroll > * { transition: opacity 0.15s; }
  .busy > * { opacity: 0.5; transition-delay: 0.2s; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; font-variant-numeric: tabular-nums; }
  th { position: sticky; top: 0; background: var(--panel-2); text-align: end; padding: 0; z-index: 1; }
  th button { font: inherit; font-size: 11px; color: var(--muted); background: none; border: none; width: 100%; padding: 5px 8px; text-align: inherit; white-space: nowrap; }
  th .on { color: var(--gold); }
  th.rank, th.name, td.rank, td.name { text-align: start; }
  td { text-align: end; padding: 2px 8px; border-top: 1px solid var(--line); white-space: nowrap; }
  tbody tr { cursor: pointer; }
  tbody tr:hover { background: #1e282d; }
  th.rank { width: 1%; }
  td.rank .muted { display: inline-block; min-width: 22px; }
  td.name button { font: inherit; color: inherit; background: none; border: none; padding: 0; display: flex; align-items: center; gap: 7px; max-width: 190px; }
  td.name span { overflow: hidden; text-overflow: ellipsis; }
  td.name img { width: 24px; height: 24px; border-radius: 4px; flex: none; }
  .g { display: inline-block; color: #a09b8c; }
  .g.S { color: #e5c76b; }
  .g.A { color: #2fbf71; }
  .g.B { color: #5cb8ff; }
  .g.D { color: #ff6b7d; }
  .empty { padding: 40px 24px; text-align: center; margin: 0; }
  .empty p { margin: 0 0 12px; }
  footer { display: flex; gap: 10px; align-items: center; padding: 6px 12px; font-size: 11px; min-height: 18px; }
  footer span { min-width: 0; }
  .note { color: var(--gold); display: inline-block; }
  .note::first-letter { text-transform: uppercase; }
  footer .link { margin-inline-start: auto; font-size: 11px; padding: 0 2px; white-space: nowrap; }
  /* Layout clássico (janela estreita): sem as colunas menos usadas. */
  @media (max-width: 640px) {
    th.games, th.delta, td:nth-child(4), td:last-child { display: none; }
    td, th button { padding-inline: 5px; }
    td.name button { max-width: 120px; }
    .lanes { flex-basis: 100%; }
    .lanes button { padding-inline: 7px; }
  }
  @media (max-width: 440px) {
    th.pctLane, td.pctLane { display: none; }
  }
</style>
