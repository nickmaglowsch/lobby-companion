<script lang="ts">
  // Tier list navegável: os campeões de uma lane (ou do ARAM) no elo escolhido, com a faixa e a ordem
  // do lolalytics. Clicar num campeão só mostra o build dele.
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import { laneName, compare, num, pct, pts, t } from "$lib/i18n/index.svelte";
  import { championIcon } from "$lib/icons";
  import { LANE_IDS, tiers } from "$lib/options";
  import type { TierEntry } from "$lib/types";
  import { app, type TierSort } from "$lib/app.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import { matches } from "$lib/champSearch";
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
  const look = $derived(theme.t.tiers);
  const view = $derived(look.view as string);
  const columns = $derived(
    (look.columns as TierSort[]).filter((id) => !aram || (id !== "br" && id !== "pctLane")).map((id) => COLUMNS.find(([c]) => c === id)!),
  );
  const head = (label: string) => (label.includes(".") ? t(label) : label);

  let box: HTMLElement;
  // De volta de um build: a lista continua onde estava.
  onMount(() => void (box.scrollTop = app.tierScroll));
  const rows = $derived.by(() => {
    // A mesma busca da lupa (acentos, nome interno, iniciais e apelidos).
    const champ = (id: number) => app.assets?.champions[id] ?? { name: app.champName(id), alias: "" };
    const out = (list?.entries ?? []).filter((e) => matches(champ(e.id), app.tierFilter));
    const key = app.tierSort;
    const value = (e: TierEntry) => (key === "delta" ? e.wr : key === "name" ? 0 : e[key]);
    out.sort((a, b) => (key === "name" ? compare(app.champName(a.id), app.champName(b.id)) : value(a) - value(b)) || a.rank - b.rank);
    return app.tierDown ? out.reverse() : out;
  });

  /** Faixas por letra, na ordem da lista. */
  const groups = $derived([..."SABCD"].map((l) => [l, rows.filter((e) => letter(e) === l)] as const).filter(([, list]) => list.length));

  /** Números começam do maior; posição e nome, do começo. */
  function sortBy(key: TierSort) {
    app.tierDown = app.tierSort === key ? !app.tierDown : key !== "rank" && key !== "name";
    app.tierSort = key;
    box.scrollTop = 0;
  }
  const tierLabel = (id: string) => tiers().find(([v]) => v === id)?.[1] ?? id;
  const open = (e: TierEntry) => app.openBuild(e.id);
</script>

{#snippet mark(l: string, text: string)}<b class="g {l} {look.grade}" data-ui="tier-grade" dir="ltr">{text}</b>{/snippet}

<div class="tiers" data-ui="tiers">
  <TopBar search={false} />
  <div class="bar" data-ui="tiers-filters">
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
  <div class="scroll {view}" data-ui="tiers-list" class:busy={app.tierBusy && !!list} bind:this={box} onscroll={() => (app.tierScroll = box.scrollTop)}>
    {#if app.tierError}
      <div class="empty"><p class="down">{app.tierError}</p><button onclick={() => app.refreshTiers()}>{t("tiers.retry")}</button></div>
    {:else if !app.assets}
      <p class="muted empty">{t("tiers.noData")}</p>
    {:else if !list}
      <p class="muted empty">{t("common.calculating")}</p>
    {:else}
      {#if view === "cards" || view === "groups"}
        <!-- Cartões: todos juntos ou uma faixa por letra. -->
        {#each view === "groups" ? groups : [["", rows] as const] as [key, list] (key)}
          <div class="band {key}">
            {#if key}<div class="mark">{@render mark(key, key)}</div>{/if}
            <div class="tiles">
              {#each list as e (e.id)}
                <button class="tile {letter(e)}" onclick={() => open(e)} title="{t('tiers.open')} · {t('tiers.pick')} {pct(e.pr)}{aram ? '' : ` · ${t('tiers.ban')} ${pct(e.br)}`} · {t('tiers.games')} {num(e.games)}">
                  <img src={championIcon(e.id)} alt="" loading="lazy" />
                  <span class="nm">{app.champName(e.id)}</span>
                  <span class="wr" class:up={e.wr >= avg + 1} class:down={e.wr <= avg - 1}>{pct(e.wr)}</span>
                  {#if !key}{@render mark(letter(e), grade(e))}{/if}
                </button>
              {/each}
            </div>
          </div>
        {/each}
      {:else}
        <table class={view}>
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
                {#each columns as [id] (id)}
                  {#if id === "rank"}<td class="rank"><span class="muted">{e.rank}</span> {@render mark(letter(e), grade(e))}</td>
                  {:else if id === "name"}<td class="name"><button onclick={(ev) => { ev.stopPropagation(); open(e); }}><img src={championIcon(e.id)} alt="" loading="lazy" /><span>{app.champName(e.id)}</span></button></td>
                  {:else if id === "wr"}<td>{pct(e.wr)}</td>
                  {:else if id === "delta"}<td class="delta" class:up={e.wr >= avg + 1} class:down={e.wr <= avg - 1}>{pts(e.wr - avg, 1)}</td>
                  {:else if id === "pr"}<td>{pct(e.pr)}</td>
                  {:else if id === "br"}<td>{pct(e.br)}</td>
                  {:else if id === "pctLane"}<td class="pctLane">{pct(e.pctLane)}</td>
                  {:else}<td class="games muted">{num(e.games)}</td>{/if}
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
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
  .lanes button { border: none; background: none; color: var(--muted); font-size: var(--t-sm); padding: 4px 8px; border-radius: var(--r-pill); }
  .lanes .on { color: var(--gold); background: var(--active); }
  input { width: 108px; background: var(--panel-2); color: var(--text); border: 1px solid var(--gold-dim); border-radius: var(--r-sm); padding: 4px 6px; font: inherit; font-size: var(--t-sm); }
  select { font-size: var(--t-sm); max-width: 128px; }
  .scroll { overflow: auto; margin: 0 12px; border: var(--bw) solid var(--card-border); border-radius: var(--r-md); background: var(--panel); scrollbar-gutter: stable; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  /* Só escurece se a busca demora (a do cache é na hora). */
  .scroll > * { transition: opacity 0.15s; }
  .busy > * { opacity: 0.5; transition-delay: 0.2s; }
  table { width: 100%; border-collapse: collapse; font-size: var(--t-sm); font-variant-numeric: tabular-nums; }
  th { position: sticky; top: 0; background: var(--panel-2); text-align: end; padding: 0; z-index: 1; }
  th button { font: inherit; font-size: var(--t-xs); color: var(--muted); background: none; border: none; width: 100%; padding: 6px 8px; text-align: inherit; white-space: nowrap; }
  th .on { color: var(--gold); }
  th.rank, th.name, td.rank, td.name { text-align: start; }
  td { text-align: end; padding: 2px 8px; border-top: 1px solid var(--line); white-space: nowrap; }
  tbody tr { cursor: pointer; }
  tbody tr:hover { background: var(--active); }
  th.rank { width: 1%; }
  td.rank .muted { display: inline-block; min-width: 22px; }
  td.name button { font: inherit; color: inherit; background: none; border: none; padding: 0; display: flex; align-items: center; gap: 8px; max-width: 190px; }
  td.name span { overflow: hidden; text-overflow: ellipsis; }
  td.name img { width: var(--tier-icon); height: var(--tier-icon); border-radius: var(--r-icon); flex: none; }
  .g { display: inline-block; color: var(--tier-c); }
  .g.S { color: var(--tier-s); }
  .g.A { color: var(--tier-a); }
  .g.B { color: var(--ally); }
  .g.D { color: var(--tier-d); }
  .g.badge { background: color-mix(in srgb, currentColor 16%, transparent); border-radius: var(--r-sm); min-width: 26px; padding: 1px 4px; text-align: center; box-sizing: border-box; }
  .g.shield, .g.hex { min-width: 26px; padding: 4px 4px 8px; line-height: 1; text-align: center; box-sizing: border-box; font-size: var(--t-xs); color: var(--bg); background: var(--tier-c); clip-path: polygon(0 0, 100% 0, 100% 68%, 50% 100%, 0 68%); }
  .g.hex { padding: 6px 6px; clip-path: polygon(22% 0, 78% 0, 100% 50%, 78% 100%, 22% 100%, 0 50%); }
  .g.shield.S, .g.hex.S { background: var(--tier-s); color: var(--bg); }
  .g.shield.A, .g.hex.A { background: var(--tier-a); color: var(--bg); }
  .g.shield.B, .g.hex.B { background: var(--tier-b); color: var(--bg); }
  .g.shield.D, .g.hex.D { background: var(--tier-d); color: var(--bg); }
  .scroll.rows, .scroll.cards, .scroll.groups { border: none; background: none; }
  table.rows { border-collapse: separate; border-spacing: 0 calc(4px * var(--gap)); }
  table.rows td { border: none; background: var(--panel); padding-block: 6px; }
  table.rows td:first-child { border-start-start-radius: var(--r-md); border-end-start-radius: var(--r-md); }
  table.rows td:last-child { border-start-end-radius: var(--r-md); border-end-end-radius: var(--r-md); }
  table.rows tbody tr:hover td { background: var(--active); }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(calc(96px + var(--tier-icon)), 1fr)); gap: calc(6px * var(--gap)); }
  .tile { position: relative; display: grid; grid-template-columns: auto minmax(0, 1fr) auto; column-gap: 8px; align-items: center; text-align: start; padding: 6px 8px; font-size: var(--t-sm); line-height: 1.25; border: var(--bw) solid var(--card-border); border-radius: var(--r-md); background: var(--panel); background-image: var(--panel-image); box-shadow: var(--shadow); }
  .tile img { width: var(--tier-icon); height: var(--tier-icon); grid-row: 1 / 3; border-radius: var(--r-icon); }
  .tile .nm { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; align-self: end; }
  .tile .wr { grid-column: 2; align-self: start; font-variant-numeric: tabular-nums; }
  .tile .g { grid-column: 3; grid-row: 1 / 3; }
  .band.S { --t: var(--tier-s); }
  .band.A { --t: var(--tier-a); }
  .band.B { --t: var(--tier-b); }
  .band.C { --t: var(--tier-c); }
  .band.D { --t: var(--tier-d); }
  .groups .band { display: grid; grid-template-columns: 64px minmax(0, 1fr); gap: 6px; margin-bottom: calc(8px * var(--gap)); }
  .groups .mark { display: grid; justify-items: center; align-content: start; padding-top: 14px; border-radius: var(--r-md); background: linear-gradient(color-mix(in srgb, var(--t) 45%, var(--panel)), color-mix(in srgb, var(--t) 28%, var(--bg))); }
  .groups .mark .g { font-size: var(--t-xl); }
  .groups .mark .g.text, .groups .mark .g.badge { color: var(--text); }
  .groups .tiles { padding: 8px; border-radius: var(--r-md); background: color-mix(in srgb, var(--t) 9%, var(--panel)); border: var(--bw) solid color-mix(in srgb, var(--t) 14%, transparent); }
  .groups .tile { background: none; border-color: transparent; box-shadow: none; padding: 4px; }
  .groups .tile:hover { border-color: color-mix(in srgb, var(--t) 50%, transparent); }
  .groups .tile img { outline: 2px solid var(--t); outline-offset: -1px; }
  .empty { padding: 40px 24px; text-align: center; margin: 0; }
  .empty p { margin: 0 0 12px; }
  footer { display: flex; gap: 10px; align-items: center; padding: 6px 12px; font-size: var(--t-xs); min-height: 18px; }
  footer span { min-width: 0; }
  .note { color: var(--gold); display: inline-block; }
  .note::first-letter { text-transform: uppercase; }
  footer .link { margin-inline-start: auto; font-size: var(--t-xs); padding: 0 2px; white-space: nowrap; }
  /* Layout clássico (janela estreita): sem as colunas menos usadas. */
  @media (max-width: 640px) {
    th.games, th.delta, td.delta, td.games { display: none; }
    td, th button { padding-inline: 6px; }
    td.name button { max-width: 120px; }
    .lanes { flex-basis: 100%; }
    .lanes button { padding-inline: 8px; }
  }
  @media (max-width: 440px) {
    th.pctLane, td.pctLane { display: none; }
  }
</style>
