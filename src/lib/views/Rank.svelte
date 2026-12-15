<script lang="ts">
  // Tela do elo (clique na evolução da inicial): a temporada inteira no eixo do tempo e as passadas,
  // na solo ou na flex. Os pontos são os elos lidos do cliente, o PdL de cada ranqueada e, com o OP.GG
  // ligado, os registros dele (inclusive o fim e o pico das temporadas passadas).
  import { championIcon } from "$lib/icons";
  import type { Ladder, Rank } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { fixed, laneName, num, pct, pts, t } from "$lib/i18n/index.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import LineChart from "./parts/LineChart.svelte";
  import { championPool, date, day, fullDate, POOL_COLOR, POOL_MIN, rankName, rankPoints, textWidth, type PoolStats } from "./parts/profile";
  import { QUEUES, gaps, ladderShare, monthTicks, rankAxis, seasonList, seasonName, seasonPeak, seasonPoints, tierColor, type EloRank, type Season } from "./parts/seasons";

  const LADDERS: Ladder[] = ["solo", "flex"];
  const DAY = 86_400_000;
  const home = $derived(app.home);
  const list = $derived(home ? seasonList(home) : []);
  let chosen = $state<string | null>(null);
  const season = $derived(list.find((s) => s.key === chosen) ?? list[0]);

  /** Fim (ou o elo de agora) e pico de uma temporada na fila. */
  function summary(s: Season, ladder: Ladder) {
    if (!home) return null;
    if (s.client) {
      const end = s.client.lastEnd[ladder];
      const peak = s.client.lastPeak[ladder];
      return { points: [], end: end ? { ...end, lp: 0 } : null, endLp: false, peak: peak ? { rank: { ...peak, lp: 0 }, lp: false, t: null } : null };
    }
    const points = seasonPoints(home, ladder, s);
    const end = points.at(-1)?.rank ?? null;
    return { points, end, endLp: true, peak: seasonPeak(points, s.current ? home.season?.peak?.[ladder] : undefined) };
  }
  const rows = $derived(list.map((s) => ({ s, sum: summary(s, app.ladder) })));
  const sum = $derived(season ? summary(season, app.ladder) : null);
  const points = $derived(sum?.points ?? []);

  // Eixo do tempo: a temporada inteira (do fim da anterior até o fim desta, ou hoje).
  const now = Date.now();
  const domain = $derived.by((): [number, number] | null => {
    if (!season || !points.length) return null;
    let from = season.from ?? points[0].t;
    let to = season.to ?? now;
    from = Math.min(from, points[0].t);
    to = Math.max(to, points.at(-1)!.t);
    if (to - from < 14 * DAY) [from, to] = [from - 7 * DAY, to + 7 * DAY];
    return [from, to];
  });
  // O gráfico ocupa a altura que sobra na janela (medida no espaço dele, não no conteúdo).
  let plotHeight = $state(0);
  // Uma divisão por linha enquanto couber (uma a cada ~40 px).
  const axis = $derived(rankAxis(points.length ? points.map((p) => p.points) : [0], Math.max(4, Math.floor(plotHeight / 40))));
  // No tempo (a temporada inteira, os meses sem registro tracejados) ou um ponto por registro.
  let byRecord = $state(false);
  const chartPoints = $derived(points.map((p, i) => ({ x: byRecord ? i : p.t, y: p.points })));
  const dots = $derived(points.map((p) => tierColor(p.rank.tier)));
  const xTicks = $derived.by(() => {
    if (!byRecord) return domain ? monthTicks(domain[0], domain[1]) : [];
    const n = points.length;
    if (n < 2) return [];
    const at = n > 6 ? [0, Math.round((n - 1) / 3), Math.round(((n - 1) * 2) / 3), n - 1] : [0, n - 1];
    return at.map((i) => ({ x: i, label: date(points[i].t) }));
  });
  const tip = (i: number) => {
    const p = points[i];
    const head = p.delta === null ? "" : `${p.champion ? app.champName(p.champion) + " " : ""}${t("home.lp", { n: pts(p.delta, 0) })} · `;
    return `${head}${rankName(p.rank)} · ${t("home.lp", { n: num(p.rank.lp) })} · ${day(p.t)}${p.client ? "" : " · OP.GG"}`;
  };

  // Partidas: as do cliente na atual; nas passadas, as ranqueadas guardadas pelo app.
  const record = $derived.by(() => {
    if (!home || !season) return null;
    if (season.current) {
      const r = home.ranks[app.ladder]?.findLast((p) => p.rank.wins + p.rank.losses > 0)?.rank;
      return r ? { wins: r.wins, losses: r.losses } : null;
    }
    if (season.client) return null;
    const queue = app.ladder === "solo" ? 420 : 440;
    const games = (home.lpGames ?? []).filter((g) => g.queue === queue && (season.from === null || g.t > season.from) && (season.to === null || g.t <= season.to));
    return games.length ? { wins: games.filter((g) => g.win).length, losses: games.filter((g) => !g.win).length } : null;
  });
  const range = $derived.by(() => {
    if (!season || season.client) return "";
    if (season.current) {
      const since = season.from !== null ? t("elo.since", { date: fullDate(season.from) }) : "";
      const ends = home?.season?.end && home.season.end > now ? t("elo.endsOn", { date: fullDate(home.season.end) }) : "";
      return [since, ends].filter(Boolean).join(" · ");
    }
    return season.to !== null ? t("elo.endedOn", { date: fullDate(season.to) }) : "";
  });
  const opgg = $derived(!!home?.seasons?.some((s) => s.id > 0));
  const fromOpgg = $derived(points.some((p) => !p.client));
  const firstApp = $derived(points.find((p) => p.client)?.t ?? null);
  const show = (r: EloRank | null, lp: boolean) => (r ? `${rankName(r)}${lp ? ` · ${t("home.lp", { n: num(r.lp) })}` : ""}` : "—");
  const left = $derived(Math.max(24, textWidth(axis.ticks.map((x) => x.label), 10) + 10));
  const color = (r: { tier: string } | null | undefined) => (r ? tierColor(r.tier) : "var(--muted)");
  const fill = (r: Rank | EloRank) => ladderShare(rankPoints(r));

  // Seus campeões na fila: as ranqueadas guardadas pelo app, dentro da temporada escolhida quando se
  // sabem as datas dela (a passada só do cliente não tem). Você contra a sua média, nada de nota.
  // A passada que só o cliente conta não tem datas: sem elas, as partidas guardadas são de agora.
  // Temporada encerrada sem campeão com partidas suficientes: o bloco some ("jogue 3" não cabe nela).
  const pool = $derived.by(() => {
    if (!home || !season || season.client) return null;
    const p = championPool(home.games, QUEUES[app.ladder], season.from, season.to);
    return season.current || p.rows.length ? p : null;
  });
  const arrow = (tone: string) => (tone === "up" ? "▲ " : tone === "down" ? "▼ " : "");
</script>

{#snippet poolCells(p: PoolStats, tone: Record<string, string> | null)}
  <span class="n" title={t("home.record", { wins: p.wins, losses: p.losses })}>{num(p.games)} <small class="muted">{p.wins}–{p.losses}</small></span>
  <span class="n {tone?.wr ?? ''}">{arrow(tone?.wr ?? "")}{pct(p.wr * 100)}</span>
  <span class="n {tone?.kda ?? ''}">{arrow(tone?.kda ?? "")}{fixed(p.kda, 2)}</span>
  <span class="n {tone?.csMin ?? ''}">{arrow(tone?.csMin ?? "")}{fixed(p.csMin, 1)}</span>
  <span class="n">{p.lp === null ? "—" : pts(p.lp, 0)}</span>
{/snippet}

<div class="page" data-ui="rank">
  <TopBar />
  {#if !home}
    <p class="muted empty">{t("home.empty")}</p>
  {:else}
    <main>
      <section class="seasons" data-ui="rank-seasons">
        <div class="head">
          <button class="back" onclick={() => app.goHome()}>‹ {t("nav.home")}</button>
          <div class="filters" role="group" aria-label={t("elo.queue")}>
            {#each LADDERS as l (l)}
              <button class:on={app.ladder === l} aria-pressed={app.ladder === l} onclick={() => app.setLadder(l)}>{t(`scout.${l}`)}</button>
            {/each}
          </div>
        </div>
        <ul>
          {#each rows as { s, sum: r } (s.key)}
            <li>
              <button class:on={s.key === season?.key} aria-current={s.key === season?.key ? "true" : undefined} onclick={() => (chosen = s.key)}>
                <span class="name">{seasonName(s)}{#if s.current}<em>{t("elo.current")}</em>{/if}</span>
                <b class="tier" style:color={color(r?.end)}>{r?.end ? rankName(r.end) : "—"}</b>
                <span class="bar" aria-hidden="true">
                  {#if r?.end}<i style:width="{fill(r.end) * 100}%" style:background={color(r.end)}></i>{/if}
                  {#if r?.peak}<i class="peak" style:inset-inline-start="{fill(r.peak.rank) * 100}%" title={t("elo.peak")}></i>{/if}
                </span>
              </button>
            </li>
          {/each}
        </ul>
        {#if !opgg}<p class="muted small hint">{t("elo.opggHint")}</p>{/if}
      </section>

      {#if season && sum}
        <section class="detail" data-ui="rank-chart">
          <h2>{t("elo.season", { name: seasonName(season) })} <span class="muted small">{t(`scout.${app.ladder}`)}{range ? ` · ${range}` : ""}</span></h2>
          <div class="tiles">
            <div class="tile">
              <span class="muted small">{season.current ? t("elo.now") : t("elo.final")}</span>
              <b style:color={color(sum.end)}>{sum.end ? rankName(sum.end) : season.current ? t("home.unranked") : "—"}</b>
              {#if sum.end && sum.endLp}<span class="small">{t("home.lp", { n: num(sum.end.lp) })}</span>{/if}
            </div>
            <div class="tile">
              <span class="muted small">{t("elo.peak")}</span>
              <b style:color={color(sum.peak?.rank)}>{sum.peak ? rankName(sum.peak.rank) : "—"}</b>
              {#if sum.peak}<span class="small">{sum.peak.lp ? t("home.lp", { n: num(sum.peak.rank.lp) }) : ""}{sum.peak.lp && sum.peak.t ? " · " : ""}{sum.peak.t ? date(sum.peak.t) : ""}</span>{/if}
            </div>
            {#if record}
              <div class="tile">
                <span class="muted small">{t("elo.games")}</span>
                <b>{t("home.record", { wins: record.wins, losses: record.losses })}</b>
                <span class="small">{pct((record.wins / Math.max(1, record.wins + record.losses)) * 100)}</span>
              </div>
            {/if}
            {#if points.length}
              <div class="tile">
                <span class="muted small">{t("elo.points")}</span>
                <b>{num(points.length)}</b>
                <span class="small">{date(points[0].t)} – {date(points.at(-1)!.t)}</span>
              </div>
            {/if}
          </div>
          <div class="card chart">
            {#if points.length > 1}
              <div class="axis" role="group" aria-label={t("elo.axis")}>
                <button class:on={!byRecord} aria-pressed={!byRecord} onclick={() => (byRecord = false)}>{t("elo.byTime")}</button>
                <button class:on={byRecord} aria-pressed={byRecord} onclick={() => (byRecord = true)}>{t("elo.byRecord")}</button>
              </div>
            {/if}
            {#if points.length && domain}
              <div class="plot" bind:clientHeight={plotHeight}>
                <LineChart points={chartPoints} ticks={axis.ticks} {dots} {xTicks} domain={byRecord ? null : domain} dashed={gaps(points)} min={axis.low} max={axis.high}
                  height={Math.max(180, plotHeight)} {left} area={false} label={t("elo.season", { name: seasonName(season) })} {tip} />
              </div>
            {:else}
              <p class="muted small none">{season.client ? t("elo.clientOnly") : t("elo.noData")}</p>
            {/if}
          </div>
          {#if points.length}
            <p class="muted small note">
              {firstApp ? t("elo.sourceApp", { date: date(firstApp).replace(/\.$/, "") }) : ""}
              {fromOpgg ? t("elo.sourceOpgg") : ""}
              {points.length > 1 && gaps(points).some(Boolean) ? t("elo.dashed") : ""}
            </p>
          {/if}
          {#if opgg}<p class="credit small muted" data-lc-safe>OP.GG</p>{/if}
          {#if pool}
            <div class="card pool">
              <span class="lc-label">{t("elo.pool")}</span>
              {#if pool.rows.length}
                <!-- Cabeçalho e total reservam o vão da barra da lista: as colunas ficam alinhadas. -->
                <div class="prow phead muted"><span>{t("scout.champion")}</span><span class="n">{t("elo.games")}</span><span class="n">WR</span><span class="n">KDA</span><span class="n">{t("stat.cs")}</span><span class="n">{t("home.lpShort")}</span></div>
                <div class="prows">
                  {#each pool.rows as p (`${p.champion}:${p.lane}`)}
                    {@const name = `${app.champName(p.champion)} · ${laneName(p.lane)}`}
                    <div class="prow"><span class="who" title={name}><img src={championIcon(p.champion)} alt="" /><span>{app.champName(p.champion)} <small class="muted">{laneName(p.lane)}</small></span></span>{@render poolCells(p, p.tone)}</div>
                  {/each}
                </div>
                <div class="prow ptotal"><span class="who">{t("home.all")}</span>{@render poolCells(pool.all, null)}</div>
                <p class="muted small">{t("elo.poolNote", { min: POOL_MIN, color: POOL_COLOR })}</p>
              {:else}
                <p class="muted small">{t("elo.poolEmpty", { min: POOL_MIN })}</p>
              {/if}
            </div>
          {/if}
        </section>
      {/if}
    </main>
  {/if}
</div>

<style>
  .page { height: 100vh; display: grid; grid-template-rows: auto minmax(0, 1fr); overflow: hidden; }
  main { display: grid; grid-template-columns: 196px minmax(0, 1fr); gap: calc(12px * var(--gap)); padding: 10px 12px; min-height: 0; }
  section { min-height: 0; min-width: 0; }
  .seasons { display: flex; flex-direction: column; gap: 8px; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  .back { border: none; background: none; color: var(--muted); padding: 2px 4px; font-size: var(--t-sm); }
  .back:hover { color: var(--text); }
  .filters { display: flex; gap: 2px; }
  .filters button { border: none; background: none; color: var(--muted); font-size: var(--t-sm); padding: 2px 10px; border-radius: var(--r-pill); }
  .filters .on { color: var(--gold); background: var(--active); }
  ul { list-style: none; margin: 0; padding: 0 4px 0 0; display: grid; gap: 4px; overflow-y: auto; min-height: 0; scrollbar-gutter: stable; }
  li button { width: 100%; display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 2px 8px; align-items: baseline; text-align: start; padding: 6px 10px 8px; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); }
  li button.on { border-color: var(--gold); background: var(--active); }
  .name { font-size: var(--t-sm); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .name em { font-style: normal; color: var(--gold); font-size: var(--t-2xs); margin-inline-start: 6px; text-transform: uppercase; letter-spacing: 0.04em; }
  .tier { font-size: var(--t-sm); white-space: nowrap; }
  .bar { grid-column: 1 / -1; position: relative; height: 4px; border-radius: 2px; background: var(--line); margin-top: 4px; }
  .bar i { position: absolute; inset-block: 0; inset-inline-start: 0; border-radius: 2px; }
  .bar .peak { width: 2px; inset-block: -2px; background: var(--text); opacity: 0.7; transform: translateX(-1px); }
  .hint { margin: 2px 2px 0; }
  /* Janela baixa (720×636): o gráfico fica com a altura mínima e a coluna rola até "Seus campeões". */
  .detail { display: flex; flex-direction: column; gap: 8px; overflow-y: auto; scrollbar-gutter: stable; }
  h2 { margin: 0; font-size: calc(var(--t-sm) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); display: flex; flex-wrap: wrap; gap: 4px 8px; align-items: baseline; }
  h2 .small { text-transform: none; letter-spacing: 0; font-weight: normal; }
  .tiles { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 8px; }
  .tile { display: grid; gap: 1px; align-content: start; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 8px 10px; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); padding-block: 6px; }
  .tile b { font-size: var(--t-md); line-height: 1.25; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .chart { flex: 1 1 0; min-height: 220px; display: flex; flex-direction: column; }
  /* Base 0 e sem altura mínima: o tamanho vem do espaço livre, nunca do próprio gráfico. */
  .plot { flex: 1 1 0; min-height: 0; overflow: hidden; }
  .card { background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 6px 10px 6px; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .none { margin: auto 0; padding: 12px; text-align: center; }
  .axis { display: flex; justify-content: flex-end; gap: 2px; margin-bottom: 2px; }
  .axis button { border: none; background: none; color: var(--muted); font-size: var(--t-xs); padding: 1px 8px; border-radius: var(--r-pill); }
  .axis .on { color: var(--gold); background: var(--active); }
  .note { margin: 0; line-height: 1.45; }
  /* Crédito (`data-lc-safe`; o que se herda é fixado em `+page.svelte`): cor e fonte fixas, sem `var()` do tema. */
  p.credit { margin: 0; text-align: end; font: 400 max(11px, var(--t-xs)) / 1.4 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif; color: #898d94; }
  .small { font-size: var(--t-xs); }
  /* Seus campeões: até 5 linhas à vista; além disso a lista rola dentro do cartão. */
  .pool { flex: none; display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; }
  .pool p { margin: 2px 0 0; }
  .prows { max-height: 150px; overflow-y: auto; scrollbar-gutter: stable; display: grid; align-content: start; }
  .prow { display: grid; grid-template-columns: minmax(0, 1fr) 64px 48px 44px 48px 44px; gap: 6px; align-items: center; font-size: var(--t-sm); padding-block: 2px; }
  .phead, .ptotal { overflow: hidden; scrollbar-gutter: stable; }
  .phead { font-size: var(--t-2xs); }
  .ptotal { border-top: 1px solid var(--line); padding-top: 4px; font-weight: 600; }
  .prow > span { min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .n { text-align: end; font-variant-numeric: tabular-nums; }
  .n small { font-size: var(--t-2xs); }
  .who { display: flex; align-items: center; gap: 6px; }
  .who > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .who small { font-size: var(--t-xs); }
  .who img { width: 26px; height: 26px; border-radius: var(--r-icon); flex: none; }
  .empty { padding: 60px 24px; text-align: center; }
  @media (max-width: 640px) {
    .page { overflow-y: auto; height: auto; min-height: 100vh; }
    main { grid-template-columns: minmax(0, 1fr); }
    ul, .detail { overflow: visible; }
    .chart { flex: none; }
    .plot { flex: none; height: 260px; }
  }
</style>
