<script lang="ts">
  // Fim de partida (e qualquer partida do histórico): o que dava para melhorar, os números contra o
  // próximo elo, o oponente e a sua média, a linha do tempo e o placar (só campeões).
  import { api, championIcon, icon, laneName, type Review, type ReviewMetric } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { query } from "$lib/env";
  import { theme } from "$lib/theme/theme.svelte";
  import { fixed, num, pct, pts, t } from "$lib/i18n/index.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import LineChart from "./parts/LineChart.svelte";
  import { ago, at, clock, kda, objectiveList, objectiveName, queueName, rankName, statName, statValue, tierName, tipText, zoneName } from "./parts/profile";

  type Tab = "summary" | "timeline" | "scoreboard";
  // No navegador, `?aba=timeline` ou `?aba=scoreboard` abre direto nela (prints do site).
  let tab = $state<Tab | null>(query.get("aba") as Tab | null);
  const r = $derived(app.review);
  const tabs = $derived((theme.t.match.tabs as Tab[]).filter((x) => r?.rift || x !== "timeline"));
  const shown = $derived<Tab>(tab && tabs.includes(tab) ? tab : tabs[0]);
  const look = $derived(theme.t.match);
  const me = $derived(r?.rows.find((x) => x.me));

  // ----- gráfico -----
  type Chart = "win" | "team" | "lane";
  let chart = $state<Chart>("win");
  const charts = $derived<Chart[]>(r?.points.some((p) => p.laneGold !== null) ? ["win", "team", "lane"] : ["win", "team"]);
  const pick = $derived<Chart>(charts.includes(chart) ? chart : "win");
  const value = (p: Review["points"][number]) => (pick === "win" ? (p.win ?? 0.5) * 100 : pick === "team" ? p.teamGold : (p.laneGold ?? 0));
  const points = $derived((r?.points ?? []).map((p) => ({ x: p.t, y: value(p) })));
  const limit = $derived(pick === "win" ? 100 : Math.max(1000, ...points.map((p) => Math.abs(p.y))) * 1.1);
  const step = $derived(limit > 12000 ? 10000 : limit > 6000 ? 5000 : limit > 2500 ? 2000 : 1000);
  const ticks = $derived(
    pick === "win"
      ? [0, 50, 100].map((y) => ({ y, label: `${y}%` }))
      : [-1, 0, 1].map((s) => ({ y: s * step, label: s ? `${s > 0 ? "+" : "−"}${step / 1000}k` : "0" })),
  );
  const xTicks = $derived.by(() => {
    const end = r?.points.at(-1)?.t ?? 0;
    const out = [];
    for (let m = 5; m * 60000 < end - 60000; m += 5) out.push({ x: m * 60000, label: `${m}` });
    return out;
  });
  const marks = $derived((r?.marks ?? []).map((m) => ({ x: m.t, good: m.ally, label: `${at(m.t)} ${objectiveName(m.kind)} · ${t(m.ally ? "review.ally" : "review.enemy")}` })));
  const tip = (i: number) => `${at(points[i].x)} · ${pick === "win" ? pct(points[i].y) : pts(Math.round(points[i].y), 0)}`;

  const sides = $derived(r ? ([[r.mine, true], [r.theirs, false]] as const) : []);
  const cell = (m: ReviewMetric, v: number | null) => (v === null ? "—" : statValue(m.id, v));
  const arrow = (m: ReviewMetric) => (m.verdict === "good" ? "▲" : m.verdict === "bad" ? "▼" : "");
  const maxDamage = $derived(Math.max(1, ...(r?.rows ?? []).map((x) => x.damage)));
</script>

<div class="match" data-ui="match">
  <TopBar />
  {#if !r}
    <p class="muted empty">{app.reviewError ?? t("review.loading")}</p>
  {:else}
    <header class="hero {look.hero}" class:win={r.win} data-ui="match-hero">
      <img src={championIcon(r.champion)} alt={app.champName(r.champion)} />
      <div class="res">
        <b class={r.win ? "up" : "down"}>{t(r.win ? "result.win" : "result.loss")}</b>
        {#if r.lp}<span class="lp">{pts(r.lp.delta, 0)} {t("home.lpShort")} · {rankName(r.lp)} {t("home.lp", { n: num(r.lp.lp) })}</span>{/if}
        <div class="muted small">{app.champName(r.champion)}{r.lane ? ` · ${laneName(r.lane)}` : ""} · {queueName(r.queue)} · {clock(r.duration)} · {ago(r.created)}</div>
      </div>
      {#if me}<div class="kda"><b dir="ltr">{me.kills} / <span class="down">{me.deaths}</span> / {me.assists}</b><span class="muted small">{kda(me.kills, me.deaths, me.assists)} KDA</span></div>{/if}
      {#if r.opponent}<div class="foe"><span class="muted small">{t("review.vs")}</span><img src={championIcon(r.opponent)} alt={app.champName(r.opponent)} title={app.champName(r.opponent)} /></div>{/if}
    </header>
    <div class="tabs {look.tabStyle}" role="tablist" data-ui="match-tabs">
      {#each tabs as x (x)}<button role="tab" aria-selected={shown === x} class:on={shown === x} onclick={() => (tab = x)}>{t(`review.${x}`)}</button>{/each}
    </div>

    {#if shown === "summary"}
      <main class="summary" class:mirror={look.mirror}>
        <section>
          <h2>{t("review.improve")}</h2>
          {#each r.tips as x (x.id)}
            {@const [title, hint] = tipText(r, x, false)}
            <div class="tip bad {look.tips}" data-ui="match-tip"><b>{title}</b>{#if hint}<span class="muted">{hint}</span>{/if}</div>
          {:else}<p class="muted small">{t(r.metrics.some((m) => m.verdict) ? "review.nothing" : "review.noBase")}</p>{/each}
        </section>
        <section>
          <table data-ui="match-table">
            <thead><tr><th></th><th>{t("review.you")}</th>
              {#if r.reference}<th class="ref">{tierName(r.reference.tier)}</th>{/if}
              {#if r.opponent}<th><img src={championIcon(r.opponent)} alt={t("review.opponent")} title={t("review.opponent")} /></th>{/if}
              {#if r.usualGames}<th title={t("review.usualTip", { n: r.usualGames })}>{t("review.usual")}</th>{/if}</tr></thead>
            <tbody>
              {#each r.metrics as m (m.id)}
                <tr>
                  <td class="muted nm" title={statName(m.id)}>{statName(m.id)}</td>
                  <td class="mine" class:up={m.verdict === "good"} class:down={m.verdict === "bad"}>{cell(m, m.mine)} <span class="arrow">{arrow(m)}</span></td>
                  {#if r.reference}<td>{cell(m, m.reference)}</td>{/if}
                  {#if r.opponent}<td>{cell(m, m.opponent)}</td>{/if}
                  {#if r.usualGames}<td>{cell(m, m.usual)}</td>{/if}
                </tr>
              {/each}
            </tbody>
          </table>
          <p class="muted small note">
            {#if r.reference}
              {t("review.refNote", { tier: tierName(r.reference.tier), champ: app.champName(r.champion), games: num(r.reference.averages.n) })}
              <button class="link" onclick={() => api.openUrl(r.reference!.pageUrl)}>lolalytics ↗</button>
            {:else if r.rift}{t("review.noRef")}{/if}
          </p>
          {#if r.highlights.length}
            <h2 class="gap">{t("review.good")}</h2>
            {#each r.highlights as x (x.id)}
              {@const [title] = tipText(r, x, true)}
              <div class="tip good {look.tips}" data-ui="match-tip"><b>{title}</b></div>
            {/each}
          {/if}
        </section>
      </main>
    {:else if shown === "timeline"}
      <main class="timeline">
        <div class="filters" role="group">
          {#each charts as c (c)}<button class:on={pick === c} aria-pressed={pick === c} onclick={() => (chart = c)}>{t(`review.chart.${c}`)}</button>{/each}
        </div>
        {#if points.length}
          <LineChart area={look.chart === "area"} {points} {ticks} {xTicks} {marks} {tip} min={pick === "win" ? 0 : -limit} max={limit} base={pick === "win" ? 50 : 0} height={150} label={t(`review.chart.${pick}`)} />
        {/if}
        <div class="cols">
          <section>
            <h2>{t("review.swings")}</h2>
            {#each r.swings as s (s.from)}
              <div class="tip" class:good={s.after > s.before} class:bad={s.after < s.before}>
                <b>{at(s.from)}–{at(s.to)} · {pct(s.before * 100)} → {pct(s.after * 100)}</b>
                <span class="muted">{t("review.swingKills", { kills: s.kills, deaths: s.deaths })}{#if s.taken.length}{" · "}<span class="up">{objectiveList(s.taken)}</span>{/if}{#if s.lost.length}{" · "}<span class="down">{objectiveList(s.lost)}</span>{/if}{#if s.died}{" · "}{t("review.swingDied")}{/if}</span>
              </div>
            {:else}<p class="muted small">{t("review.noSwings")}</p>{/each}
          </section>
          <section>
            <h2>{t("review.deaths")}</h2>
            {#each r.deaths as d (d.t)}
              <div class="death">
                <b>{at(d.t)}</b>
                <span>{zoneName(d.zone)}
                  {#if d.killers.length}{#each d.killers as c, i (i)}<img src={championIcon(c)} alt={app.champName(c)} title={app.champName(c)} />{/each}{:else}<span class="muted">· {t("review.executed")}</span>{/if}
                  <span class="muted">· {t("review.allies", { n: d.allies })}</span>
                  {#if d.caught}<em class="down">{t("review.caught")}</em>{/if}
                  {#if d.lost}<em class="down">→ {objectiveName(d.lost)}</em>{/if}</span>
              </div>
            {:else}<p class="muted small">{t("review.noDeaths")}</p>{/each}
          </section>
        </div>
        <p class="muted small note">{t("review.estimate")}</p>
      </main>
    {:else}
      <main class="board">
        {#each sides as [side, ally] (ally)}
          <div class="team" data-ui="match-team">
            <h2><span class={ally ? "up" : "down"}>{t(ally ? "review.ally" : "review.enemy")}</span>
              <span class="muted small">{t("review.kills", { n: side.kills })} · {fixed(side.gold / 1000, 1)}k
                {#if r.rift}{#each [["tower", side.towers], ["dragon", side.dragons], ["baron", side.barons], ["herald", side.heralds], ["grubs", side.grubs]] as [k, n] (k)}{#if n}{" · "}{t(`objective.${k}`)} {n}{/if}{/each}{/if}</span></h2>
            {#each r.rows.filter((x) => x.ally === ally) as x (x.champion)}
              <div class="prow" class:me={x.me}>
                <img src={championIcon(x.champion)} alt="" />
                <span class="nm">{app.champName(x.champion)}<span class="muted small lvl">{x.level}</span></span>
                <span class="n">{x.kills}/{x.deaths}/{x.assists}</span>
                <span class="n">{x.cs} <span class="muted">CS</span></span>
                <span class="n">{fixed(x.gold / 1000, 1)}k</span>
                <span class="dmg" title="{statName('damageTotal')}: {num(x.damage)}"><i style="width: {(x.damage / maxDamage) * 100}%"></i><span>{fixed(x.damage / 1000, 1)}k</span></span>
                <span class="n" title={statName("visionTotal")}>{#if r.rift}{x.vision}{/if}</span>
                <span class="items">{#each x.items as id, i (i)}{#if id && app.assets?.items[id]}<img src={icon(app.assets.items[id].icon)} alt={app.assets.items[id].name} title={app.assets.items[id].name} />{:else}<i></i>{/if}{/each}</span>
              </div>
            {/each}
          </div>
        {/each}
      </main>
    {/if}
  {/if}
</div>

<style>
  .match { height: 100vh; display: grid; grid-template-rows: auto auto auto minmax(0, 1fr); overflow: hidden; }
  .hero { display: flex; align-items: center; gap: 12px; padding: 8px 16px; background: linear-gradient(90deg, color-mix(in srgb, var(--bad) 14%, transparent), transparent 60%); }
  .hero.win { background: linear-gradient(90deg, color-mix(in srgb, var(--good) 14%, transparent), transparent 60%); }
  .hero > img { width: 46px; height: 46px; border-radius: var(--r-icon); border: 2px solid var(--bad); }
  .hero.win > img { border-color: var(--good); }
  .res { flex: 1; min-width: 0; }
  .res b { font-size: calc(17px * var(--fs)); }
  .lp { margin-inline-start: 8px; font-size: calc(13px * var(--fs)); }
  .kda { display: grid; justify-items: end; font-variant-numeric: tabular-nums; }
  .kda b { font-size: calc(16px * var(--fs)); }
  .foe { display: flex; align-items: center; gap: 6px; }
  .foe img { width: 32px; height: 32px; border-radius: var(--r-icon); }
  .tabs, .filters { display: flex; gap: 2px; }
  .tabs { padding: 0 14px; border-bottom: 1px solid var(--line); }
  .tabs button, .filters button { border: none; background: none; color: var(--muted); padding: 5px 12px; border-radius: 0; }
  .tabs .on { color: var(--gold); box-shadow: inset 0 -2px 0 var(--gold); }
  .filters button { font-size: calc(12px * var(--fs)); padding: 2px 10px; border-radius: var(--r-pill); }
  .filters .on { color: var(--gold); background: var(--active); }
  main { min-height: 0; overflow-y: auto; padding: 12px 16px; }
  h2 { margin: 0 0 6px; font-size: calc(12px * var(--fs) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); display: flex; gap: 8px; align-items: baseline; }
  h2 .small { text-transform: none; letter-spacing: 0; font-weight: normal; }
  h2.gap { margin-top: 12px; }
  .small { font-size: calc(11px * var(--fs)); }
  .summary { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.05fr); gap: 18px; align-content: start; }
  .tip { display: grid; padding: 5px 9px; margin-bottom: 5px; background: var(--panel); border-radius: var(--r-sm); border-inline-start: 3px solid var(--muted); font-size: calc(12px * var(--fs)); line-height: 1.35; }
  .tip b { font-weight: 600; }
  .tip.bad { border-inline-start-color: var(--bad); }
  .tip.good { border-inline-start-color: var(--good); }
  table { width: 100%; border-collapse: collapse; font-size: calc(12px * var(--fs)); font-variant-numeric: tabular-nums; }
  th { font-weight: normal; font-size: calc(11px * var(--fs)); color: var(--muted); text-align: end; padding: 0 0 4px 6px; }
  th.ref { color: var(--gold); }
  th img { width: 18px; height: 18px; border-radius: var(--r-icon); vertical-align: middle; }
  td { text-align: end; padding: 3px 0 3px 6px; border-top: 1px solid var(--line); white-space: nowrap; }
  td.nm { text-align: start; padding-inline-start: 0; max-width: 130px; overflow: hidden; text-overflow: ellipsis; }
  .mine { font-weight: 600; }
  .arrow { font-size: calc(8px * var(--fs)); display: inline-block; width: 8px; }
  .note { margin: 8px 0 0; }
  .timeline { display: grid; gap: 8px; align-content: start; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; }
  .death { display: grid; grid-template-columns: 38px 1fr; gap: 4px; padding: 3px 0; font-size: calc(12px * var(--fs)); border-top: 1px solid var(--line); font-variant-numeric: tabular-nums; }
  .death img { width: 16px; height: 16px; border-radius: var(--r-icon); vertical-align: -3px; margin-inline-start: 2px; }
  .death em { font-style: normal; margin-inline-start: 4px; }
  .board { display: grid; gap: 12px; align-content: start; }
  .prow { display: grid; grid-template-columns: 26px minmax(80px, 1fr) 66px 58px 44px minmax(60px, 110px) 26px auto; gap: 8px; align-items: center; padding: 2px 6px; font-size: calc(12px * var(--fs)); border-top: 1px solid var(--line); }
  .prow.me { background: var(--active); }
  .prow > img { width: 26px; height: 26px; border-radius: var(--r-icon); }
  .prow .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lvl { margin-inline-start: 5px; }
  .n { text-align: end; font-variant-numeric: tabular-nums; }
  .dmg { position: relative; height: 16px; background: var(--panel-2); border-radius: 2px; overflow: hidden; }
  .dmg i { position: absolute; inset-block: 0; inset-inline-start: 0; background: var(--gold-dim); }
  .dmg span { position: relative; font-size: calc(11px * var(--fs)); padding-inline-start: 5px; }
  .items { display: flex; gap: 2px; }
  .items img, .items i { width: 18px; height: 18px; border-radius: var(--r-icon); background: var(--panel-2); }
  .empty { padding: 60px 24px; text-align: center; }
  .hero.banner { padding: 22px 20px; }
  .hero.banner > img { width: 72px; height: 72px; }
  .hero.banner .res b { font-size: calc(26px * var(--fs)); }
  .hero.card { margin: 10px 12px 4px; border: var(--bw) solid var(--card-border); border-radius: var(--r-md); background-color: var(--panel); box-shadow: var(--shadow); }
  .tabs.pill, .tabs.block { border: none; padding: 8px 14px 2px; gap: 4px; }
  .tabs.pill button { border-radius: var(--r-pill); }
  .tabs.pill .on { background: var(--active); box-shadow: none; }
  .tabs.block button { background: var(--panel); border-radius: var(--r-sm); }
  .tabs.block .on { background: var(--gold); color: var(--on-accent); box-shadow: none; }
  .summary.mirror { grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); }
  .mirror section:first-child { order: 1; }
  .tip.card { border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 8px 12px; }
  .tip.card.bad b { color: var(--bad); }
  .tip.card.good b { color: var(--good); }
  .tip.plain { background: none; border: none; border-top: 1px solid var(--line); border-radius: 0; padding-inline: 0; margin: 0; }
  /* Layout clássico (janela estreita): uma coluna. */
  @media (max-width: 640px) {
    .summary, .summary.mirror, .cols { grid-template-columns: minmax(0, 1fr); }
    .prow { grid-template-columns: 24px minmax(50px, 1fr) 60px 54px 40px 60px; }
    .prow .items, .prow .n:nth-of-type(6) { display: none; }
    .foe { display: none; }
  }
</style>
