<script lang="ts">
  // Tela inicial: elo da solo e da flex ao longo do tempo, você contra o próximo elo e o histórico.
  import { api, championIcon, icon, type Ladder } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { num, pct, pts, t } from "$lib/i18n/index.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import LineChart from "./parts/LineChart.svelte";
  import GapBars from "./parts/GapBars.svelte";
  import MatchRow from "./parts/MatchRow.svelte";
  import TeamList from "./parts/TeamList.svelte";
  import { date, day, dayName, kda, pointsShort, pointsTier, rankName, rankPoints, textWidth, tierName } from "./parts/profile";

  const LADDERS: Ladder[] = ["solo", "flex"];
  const home = $derived(app.home);
  const QUEUES: Record<Ladder, number> = { solo: 420, flex: 440 };
  // Evolução como no Blitz: um ponto por ranqueada (o aviso de PdL que o app guarda no fim de cada
  // uma) junto com o elo lido do cliente e os registros do OP.GG, na ordem do tempo. Elos iguais
  // seguidos viram um ponto (fica o da partida, que tem o ganho).
  type Point = { t: number; rank: { tier: string; division: number; lp: number }; points: number; delta: number | null; champion: number | null };
  const history = $derived.by(() => {
    const queue = QUEUES[app.ladder];
    const all: Point[] = [
      ...(home?.ranks[app.ladder] ?? []).map((p) => ({ t: p.t, rank: p.rank, points: p.points, delta: null, champion: null })),
      ...(home?.games ?? []).filter((g) => g.queue === queue && g.lp && !g.remake && g.lp.tier).map((g) => ({
        t: g.created + g.duration * 1000, rank: g.lp!, points: rankPoints(g.lp!), delta: g.lp!.delta, champion: g.champion,
      })),
    ].sort((a, b) => a.t - b.t);
    const out: Point[] = [];
    for (const p of all) {
      const last = out.at(-1);
      if (last && last.points === p.points && last.rank.tier === p.rank.tier) {
        if (p.delta !== null && last.delta === null) out[out.length - 1] = p;
      } else out.push(p);
    }
    return out;
  });
  const now = (l: Ladder) => home?.ranks[l]?.at(-1)?.rank;
  const values = $derived(history.map((p) => p.points));
  // Eixo em divisões inteiras, com folga dos dois lados; o nome curto na cor do elo (E2, P4…).
  const low = $derived(Math.floor((Math.min(...values) - 15) / 100) * 100);
  const high = $derived(Math.ceil((Math.max(...values) + 15) / 100) * 100);
  const ticks = $derived.by(() => {
    const step = Math.max(100, Math.ceil((high - low) / 400) * 100);
    const out = [];
    for (let y = low; y <= high; y += step) out.push({ y, label: pointsShort(y), color: `var(--rank-${pointsTier(y).toLowerCase()}, var(--muted))` });
    return out;
  });
  // Um ponto por partida ou registro, igualmente espaçados (dias sem jogar não viram uma reta comprida).
  const points = $derived(history.map((p, i) => ({ x: i, y: p.points })));
  // Cada bolinha na cor do elo daquele ponto.
  const dots = $derived(history.map((p) => `var(--rank-${p.rank.tier.toLowerCase()}, var(--rank-iron))`));
  const tip = (i: number) => {
    const p = history[i];
    const head = p.delta === null ? "" : `${p.champion ? app.champName(p.champion) + " " : ""}${t("home.lp", { n: pts(p.delta, 0) })} · `;
    return `${head}${rankName(p.rank)} · ${t("home.lp", { n: num(p.rank.lp) })} · ${day(p.t)}`;
  };
  const xTicks = $derived.by(() => {
    const n = history.length;
    if (n < 2) return [];
    const at = n > 6 ? [0, Math.round((n - 1) / 2), n - 1] : [0, n - 1];
    return at.map((i) => ({ x: i, label: date(history[i].t) }));
  });

  let filter = $state<"all" | Ladder>("all");
  const games = $derived((home?.games ?? []).filter((g) => filter === "all" || g.queue === QUEUES[filter]));
  const recent = $derived(games.filter((g) => !g.remake).slice(0, 20));
  const sum = (f: (g: (typeof recent)[number]) => number) => recent.reduce((a, g) => a + f(g), 0);
  const wins = $derived(recent.filter((g) => g.win).length);
  const champs = $derived.by(() => {
    const by = new Map<number, { n: number; wins: number }>();
    for (const g of recent) {
      const c = by.get(g.champion) ?? { n: 0, wins: 0 };
      by.set(g.champion, { n: c.n + 1, wins: c.wins + (g.win ? 1 : 0) });
    }
    return [...by].sort((a, b) => b[1].n - a[1].n).slice(0, 4);
  });
  const look = $derived(theme.t.home);
  let shown = $state(30);
  // Partidas por dia, com o saldo de cada um (as refeitas aparecem mas não contam).
  const groups = $derived.by(() => {
    const out: { name: string; games: typeof games }[] = [];
    for (const g of games.slice(0, shown)) {
      const name = dayName(g.created);
      if (out.at(-1)?.name === name) out.at(-1)!.games.push(g);
      else out.push({ name, games: [g] });
    }
    return out.map((x) => {
      const played = x.games.filter((g) => !g.remake);
      const n = (f: (g: (typeof games)[number]) => number) => played.reduce((a, g) => a + f(g), 0);
      const lp = played.filter((g) => g.lp);
      return { ...x, n: played.length, wins: played.filter((g) => g.win).length, kda: kda(n((g) => g.kills), n((g) => g.deaths), n((g) => g.assists)), lp: lp.length ? lp.reduce((a, g) => a + g.lp!.delta, 0) : null };
    });
  });
  let busy = $state(false);
  async function refresh() {
    busy = true;
    await api.refreshHome().catch(() => {});
    busy = false;
  }
</script>

<div class="home" data-ui="home">
  <TopBar />
  {#if !home}
    <p class="muted empty">{t("home.empty")}</p>
  {:else}
    <main class:right={look.side === "right"}>
      <section class="side">
        {#if app.snap?.lineup}
          <!-- Partida em andamento: os dois times, com o OP.GG de quem o jogo mostra. -->
          <div class="card">
            <h2>{t("team.title")} <button class="link small" onclick={() => (app.screen = "live")}>{t("nav.build")} ›</button></h2>
            <TeamList />
          </div>
        {/if}
        {#each look.sections as string[] as part (part)}
        {#if part === "profile"}
        <div class="me" data-ui="home-profile">
          <img src={icon(`/lol-game-data/assets/v1/profile-icons/${home.icon}.jpg`)} alt="" />
          <div class="who"><b>{home.name}</b> <span class="muted">#{home.tag}</span><div class="muted small">{t("home.level", { n: num(home.level) })}</div></div>
          <button class="refresh" title={t("home.refresh")} aria-label={t("home.refresh")} disabled={busy || !app.snap?.connected} onclick={refresh}>⟳</button>
        </div>
        {:else if part === "ranks"}
        <div class="ladders {look.ranks}" data-ui="home-ranks">
          {#each LADDERS as l (l)}
            {@const r = now(l)}
            <button class:on={app.ladder === l} aria-pressed={app.ladder === l} onclick={() => app.setLadder(l)}>
              <span class="muted small">{t(`scout.${l}`)}</span>
              {#if r}
                <b class="rank {r.tier.toLowerCase()}">{rankName(r)}</b>
                <span class="small">{t("home.lp", { n: num(r.lp) })}</span>
                <span class="muted small">{t("home.record", { wins: r.wins, losses: r.losses })} · {pct((r.wins / Math.max(1, r.wins + r.losses)) * 100)}</span>
              {:else}
                <b class="rank">{t("home.unranked")}</b>
              {/if}
            </button>
          {/each}
        </div>
        {:else if part === "evolution"}
        <div class="card" data-ui="home-evolution">
          <h2>{t("home.evolution")} <span class="muted small">{t(`scout.${app.ladder}`)}</span></h2>
          {#if history.length}
            <LineChart area={look.chart === "area"} {points} {ticks} {dots} {xTicks} min={low} max={high} height={126} left={Math.max(62, textWidth(ticks.map((x) => x.label), 10) + 8)} label={t("home.evolution")}
              {tip} />
          {/if}
          {#if history.length < 2}<p class="muted small">{t("home.evolutionEmpty")}</p>{/if}
        </div>
        {:else}
        <div class="card" data-ui="home-versus">
          <h2>{t("home.vsTier", { tier: app.compare?.tier ? tierName(app.compare.tier) : "…" })}
            {#if app.compareBusy}<span class="muted small">{t("common.calculating")}</span>{/if}</h2>
          {#if app.compareError}<p class="small down">{app.compareError}</p>
          {:else if app.compare?.gaps.length}
            <GapBars gaps={app.compare.gaps} />
            <p class="muted small" title={t("home.vsTierTip")}>{t("home.vsTierInfo", { n: app.compare.used })}</p>
          {:else if app.compare}<p class="muted small">{t("home.vsTierFew")}</p>{/if}
        </div>
        {/if}
        {/each}
      </section>
      <section class="list" data-ui="home-history">
        <div class="head">
          <h2>{t("home.history")}</h2>
          <div class="filters" role="group">
            {#each ["all", ...LADDERS] as f (f)}
              <button class:on={filter === f} aria-pressed={filter === f} onclick={() => (filter = f as typeof filter)}>{f === "all" ? t("home.all") : t(`scout.${f}`)}</button>
            {/each}
          </div>
        </div>
        {#if recent.length && look.summary}
          <div class="summary" data-ui="home-summary">
            <div><b>{t("home.record", { wins, losses: recent.length - wins })}</b><span class="muted small">{pct((wins / recent.length) * 100)}</span></div>
            <div><b>{kda(sum((g) => g.kills), sum((g) => g.deaths), sum((g) => g.assists))}</b><span class="muted small">KDA</span></div>
            <div class="champs">
              {#each champs as [id, c] (id)}
                <span title="{app.champName(id)}: {t('home.record', { wins: c.wins, losses: c.n - c.wins })}"><img src={championIcon(id)} alt={app.champName(id)} /><span class="small">{Math.round((c.wins / c.n) * 100)}%</span></span>
              {/each}
            </div>
          </div>
        {/if}
        <div class="scroll">
          {#each groups as d (d.games[0].id)}
            <div class="day"><b>{d.name}</b>{#if d.n}<span>{t("home.record", { wins: d.wins, losses: d.n - d.wins })} <em class:up={d.wins * 2 > d.n} class:down={d.wins * 2 < d.n}>({Math.round((d.wins / d.n) * 100)}%)</em> · {d.kda} KDA</span>{/if}
              {#if d.lp !== null}<span class="lp" class:up={d.lp > 0} class:down={d.lp < 0}>{pts(d.lp, 0)} {t("home.lpShort")}</span>{/if}</div>
            {#each d.games as g (g.id)}<MatchRow {g} look={look.rows as string} />{/each}
          {:else}<p class="muted small">{t("home.noGames")}</p>{/each}
          {#if games.length > shown}<button onclick={() => (shown += 30)}>{t("home.more")}</button>{/if}
        </div>
      </section>
    </main>
  {/if}
</div>

<style>
  .home { height: 100vh; display: grid; grid-template-rows: auto minmax(0, 1fr); overflow: hidden; }
  main { display: grid; grid-template-columns: var(--home-side) minmax(0, 1fr); gap: calc(14px * var(--gap)); padding: 12px; min-height: 0; }
  main.right { grid-template-columns: minmax(0, 1fr) var(--home-side); }
  main.right .side { order: 1; }
  section { min-height: 0; min-width: 0; }
  .ladders.stack, .ladders.hero { grid-template-columns: minmax(0, 1fr); }
  .ladders.hero button { padding: 12px 14px; gap: 2px; }
  .ladders.hero .rank { font-size: var(--t-2xl); line-height: 1.15; }
  .side { display: grid; align-content: start; gap: calc(10px * var(--gap)); overflow-y: auto; }
  .me { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .me img { width: 40px; height: 40px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .who { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
  .refresh { width: 28px; height: 28px; padding: 0; }
  .ladders { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .ladders button { display: grid; text-align: start; padding: 6px 8px; border-color: var(--line); align-content: start; }
  .ladders .on { border-color: var(--gold); background: var(--active); }
  .card { background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 8px 10px; min-width: 0; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .card p { margin: 6px 0 0; }
  h2 { margin: 0 0 6px; font-size: calc(var(--t-sm) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); display: flex; gap: 6px; align-items: baseline; }
  h2 .small { text-transform: none; letter-spacing: 0; font-weight: normal; }
  .small { font-size: var(--t-xs); }
  .list { display: flex; flex-direction: column; gap: calc(8px * var(--gap)); }
  .head { display: flex; justify-content: space-between; align-items: center; }
  .head h2 { margin: 0; }
  .filters { display: flex; gap: 2px; }
  .filters button { border: none; background: none; color: var(--muted); font-size: var(--t-sm); padding: 2px 10px; border-radius: var(--r-pill); }
  .filters .on { color: var(--gold); background: var(--active); }
  .summary { display: flex; gap: 18px; align-items: center; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 6px 10px; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .summary > div { display: grid; }
  .summary .champs { display: flex; gap: 10px; margin-inline-start: auto; }
  .champs span { display: grid; justify-items: center; }
  .champs img { width: 24px; height: 24px; border-radius: 50%; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; display: grid; gap: calc(4px * var(--gap)); align-content: start; padding-inline-end: 4px; scrollbar-gutter: stable; }
  .day { display: flex; gap: 8px; align-items: baseline; padding: 6px 2px 0; font-size: var(--t-xs); color: var(--muted); font-variant-numeric: tabular-nums; }
  .day:first-child { padding-top: 0; }
  .day b { color: var(--text); font-size: var(--t-sm); }
  .day b::first-letter { text-transform: uppercase; }
  .day em { font-style: normal; }
  .day .lp { margin-inline-start: auto; font-weight: 600; }
  .empty { padding: 60px 24px; text-align: center; }
  .rank { color: var(--rank-iron); }
  .rank.bronze { color: var(--rank-bronze); }
  .rank.silver { color: var(--rank-silver); }
  .rank.gold { color: var(--rank-gold); }
  .rank.platinum { color: var(--rank-platinum); }
  .rank.emerald { color: var(--rank-emerald); }
  .rank.diamond { color: var(--rank-diamond); }
  .rank.master { color: var(--rank-master); }
  .rank.grandmaster { color: var(--rank-grandmaster); }
  .rank.challenger { color: var(--rank-challenger); }
  /* Layout clássico (janela estreita): uma coluna com rolagem. */
  @media (max-width: 640px) {
    .home { overflow-y: auto; height: auto; min-height: 100vh; }
    main, main.right { grid-template-columns: minmax(0, 1fr); }
    main.right .side { order: 0; }
    .side, .scroll { overflow: visible; }
  }
</style>
