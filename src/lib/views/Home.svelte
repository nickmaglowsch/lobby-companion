<script lang="ts">
  // Tela inicial: elo da solo e da flex ao longo do tempo, você contra o próximo elo e o histórico.
  import { api } from "$lib/api";
  import { championIcon, icon } from "$lib/icons";
  import type { Ladder } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { num, pct, pts, t } from "$lib/i18n/index.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import LineChart from "./parts/LineChart.svelte";
  import GapBars from "./parts/GapBars.svelte";
  import MatchRow from "./parts/MatchRow.svelte";
  import TeamList from "./parts/TeamList.svelte";
  import Medal from "./parts/Medal.svelte";
  import { achName, goalText, medalName, pillarName } from "./parts/progress";
  import { date, day, dayName, HOME_HABITS, habitName, habitText, kda, rankName, session, STREAK_MIN, textWidth, tierName } from "./parts/profile";
  import { QUEUES, gaps, rankAxis, seasonList, seasonPoints, tierColor } from "./parts/seasons";
  import { knownRule, nextRule, ruleRecord, ruleText } from "./parts/focus";
  import { lastPlayed, stopHit, stopText } from "./parts/stopRule";

  const LADDERS: Ladder[] = ["solo", "flex"];
  const home = $derived(app.home);
  // Evolução como no Blitz: um ponto por ranqueada (o aviso de PdL que o app guarda no fim de cada
  // uma) junto com o elo lido do cliente e os registros do OP.GG, só da temporada atual. Um ponto por
  // partida ou registro, igualmente espaçados; muito tempo sem registro vira um trecho tracejado.
  const history = $derived(home ? seasonPoints(home, app.ladder, seasonList(home)[0]) : []);
  const now = (l: Ladder) => home?.ranks[l]?.at(-1)?.rank;
  const axis = $derived(rankAxis(history.length ? history.map((p) => p.points) : [0]));
  const points = $derived(history.map((p, i) => ({ x: i, y: p.points })));
  // Cada bolinha na cor do elo daquele ponto.
  const dots = $derived(history.map((p) => tierColor(p.rank.tier)));
  // O espaço dos nomes do eixo é o do maior deles (antes, 62 px fixos empurravam o gráfico).
  const left = $derived(Math.max(24, textWidth(axis.ticks.map((x) => x.label), 10) + 10));
  const tip = (i: number) => {
    const p = history[i];
    const head = p.delta === null ? "" : `${p.champion ? app.champName(p.champion) + " " : ""}${t("home.lp", { n: pts(p.delta, 0) })} · `;
    return `${head}${rankName(p.rank)} · ${t("home.lp", { n: num(p.rank.lp) })} · ${day(p.t)}${p.client ? "" : " · OP.GG"}`;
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
  // O que se repete nas últimas partidas (os pontos da análise contados partida a partida).
  const habits = $derived((home?.recurring ?? []).slice(0, HOME_HABITS));
  // Foco: as metas e a última medalha (a tela de progresso tem o resto).
  const progress = $derived(app.progress);
  const lastMedal = $derived(progress?.achievements.filter((a) => a.unlocked).toSorted((a, b) => b.unlocked! - a.unlocked!)[0]);
  // A sessão de agora (atravessa a meia-noite), refeita a cada minuto para sumir 60 min depois da última.
  let clock = $state(Date.now());
  $effect(() => {
    const id = setInterval(() => (clock = Date.now()), 60_000);
    return () => clearInterval(id);
  });
  const current = $derived(session(home?.games ?? [], clock));
  // A regra de parada que o jogador escolheu: só uma linha, nunca impede de jogar.
  const stop = $derived(stopHit(app.settings?.stopRule, current, new Date(clock)));
  const stopGame = $derived(stop && current ? lastPlayed(current) : null);
  // Um foco para a próxima partida (a regra ativa, a mesma da seleção). Na partida, a dela fica junto dos times.
  const rule = $derived(knownRule(app.snap?.liveRule) ? null : nextRule(home?.rule));
  const ruleKept = $derived(rule ? ruleRecord("ownPlan.ruleRecord", rule.games, rule.kept) : null);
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

{#snippet nextRuleCard()}
  <!-- Um foco só para a próxima partida: a regra ativa (a mesma da seleção) e em quantas ela foi cumprida. -->
  {#if rule}
    <div class="card next" data-ui="next-rule" title={t("ownPlan.ruleTip")}>
      <span class="lc-label">{t("home.nextRule")}</span>
      <p class="rule-text">{ruleText(rule.rule)}</p>
      {#if ruleKept}<span class="muted small">{ruleKept}</span>{/if}
    </div>
  {/if}
{/snippet}

<div class="home" data-ui="home">
  <TopBar />
  {#if !home}
    <p class="muted empty">{t("home.empty")}</p>
  {:else}
    <main class:right={look.side === "right"}>
      <section class="side">
        {#if app.snap?.lineup || knownRule(app.snap?.liveRule)}
          <!-- Partida em andamento: a regra desta partida e os dois times, com o OP.GG de quem o jogo mostra. -->
          <div class="card">
            <h2>{t("team.title")} <button class="link small" onclick={() => (app.screen = "live")}>{t("nav.build")} ›</button></h2>
            <TeamList />
          </div>
        {/if}
        {#if rule && !(look.sections as string[]).includes("ranks")}{@render nextRuleCard()}{/if}
        {#each look.sections as string[] as part (part)}
        {#if part === "profile"}
        <div class="me" data-ui="home-profile">
          <img src={icon(`/lol-game-data/assets/v1/profile-icons/${home.icon}.jpg`)} alt="" />
          <div class="who"><b>{home.name}</b> <span class="muted">#{home.tag}</span><div class="muted small">{t("home.level", { n: num(home.level) })}</div></div>
          <button class="refresh" title={t("home.refresh")} aria-label={t("home.refresh")} disabled={busy || !(app.snap?.connected || app.settings?.overlay.opgg)} onclick={refresh}>⟳</button>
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
        {#if rule}{@render nextRuleCard()}{/if}
        {:else if part === "progress"}
        {#if progress?.games}
        <div class="card focus" data-ui="home-progress">
          <div class="evo-head">
            <h2>{t("progress.focus")} <span class="muted small streak" title={t("progress.streakTip")}><i class="up">▲</i> {progress.streak} {t("progress.streakShort")}</span></h2>
            <button class="open" onclick={() => app.openProgress()}>{t("progress.open")} ›</button>
          </div>
          {#each progress.focus as g (g.pillar)}
            {@const last = g.tries.slice(-5)}
            <div class="goal" title={pillarName(g.pillar)}>
              <span class="gt">{goalText(g.metric, g.target, g.lowerBetter)}</span>
              <span class="dots" aria-label={t("progress.tries", { hit: last.filter((x) => x.hit).length, n: last.length })}>
                {#each Array.from({ length: 5 }, (_, i) => last[i]) as x, i (i)}<i class:hit={x?.hit} class:miss={x && !x.hit}></i>{/each}
              </span>
            </div>
          {:else}<p class="muted small">{t("progress.noFocus")}</p>{/each}
          {#if lastMedal}
            <div class="medal muted small"><Medal medal={lastMedal.medal} size={18} /><span>{achName(lastMedal.id)} · {medalName(lastMedal.medal)}</span></div>
          {/if}
        </div>
        {/if}
        {:else if part === "evolution"}
        <div class="card" data-ui="home-evolution">
          <div class="evo-head">
            <h2>{t("home.evolution")} <span class="muted small">{t(`scout.${app.ladder}`)}</span></h2>
            <button class="open" onclick={() => app.openRank()}>{t("elo.open")} ›</button>
          </div>
          {#if history.length}
            <!-- Clicar no gráfico também abre a tela do elo (o botão acima é o caminho pelo teclado). -->
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="go" onclick={() => app.openRank()}>
              <LineChart area={look.chart === "area"} {points} ticks={axis.ticks} {dots} {xTicks} dashed={gaps(history)} min={axis.low} max={axis.high} height={150} {left} label={t("home.evolution")}
                {tip} />
            </div>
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
          {#if habits.length}
            <div class="habits">
              {#each habits as h (h.id)}
                <div class="habit" title="{habitName(h.id)} · {habitText(h)}"><i class="down">▼</i><b>{habitName(h.id)}</b><span class="muted">{habitText(h)}</span></div>
              {/each}
            </div>
          {/if}
        </div>
        {/if}
        {/each}
      </section>
      <section class="list" data-ui="home-history">
        <!-- Reserva o mesmo vão da barra de rolagem da lista: o título, o resumo e as partidas terminam na mesma linha. -->
        <div class="top">
        <div class="head">
          <h2>{t("home.history")}</h2>
          <div class="filters lc-seg" role="group" aria-label={t("home.history")}>
            {#each ["all", ...LADDERS] as f (f)}
              <button class:on={filter === f} aria-pressed={filter === f} onclick={() => (filter = f as typeof filter)}>{f === "all" ? t("home.all") : t(`scout.${f}`)}</button>
            {/each}
          </div>
        </div>
        {#if recent.length && look.summary}
          <!-- Faixa de números (`.lc-stats`) das 20 últimas, com os campeões mais jogados à direita. -->
          <div class="summary lc-card" data-ui="home-summary">
            <div class="lc-stats">
              <div><b class:up={wins * 2 > recent.length} class:down={wins * 2 < recent.length}>{pct((wins / recent.length) * 100)}</b><span>{t("home.record", { wins, losses: recent.length - wins })}</span></div>
              <div><b>{kda(sum((g) => g.kills), sum((g) => g.deaths), sum((g) => g.assists))}</b><span>KDA</span></div>
            </div>
            <div class="champs">
              {#each champs as [id, c] (id)}
                <span title="{app.champName(id)}: {t('home.record', { wins: c.wins, losses: c.n - c.wins })}"><img src={championIcon(id)} alt={app.champName(id)} /><span class="small">{Math.round((c.wins / c.n) * 100)}%</span></span>
              {/each}
            </div>
          </div>
        {/if}
        {#if current}
          <div class="day session"><b>{t("home.session")}</b><span>{t("home.record", { wins: current.wins, losses: current.losses })}</span>
            {#if current.lp !== null}<span class="lp" class:up={current.lp > 0} class:down={current.lp < 0}>{pts(current.lp, 0)} {t("home.lpShort")}</span>{/if}</div>
          {#if stop}
            <!-- A regra de parada do jogador (configurações): só lembra; a sugestão de pausa sai para não repetir. -->
            <div class="muted small pause stop" data-ui="stop-rule">
              <span title={stopText(stop)}>{stopText(stop)}</span>
              {#if stopGame}<button class="link" onclick={() => app.openMatch(stopGame.id)}>{t("home.stopReview")} ›</button>{/if}
            </div>
          {:else if current.streak >= STREAK_MIN}<p class="muted small pause">{t("home.lossStreak", { n: current.streak })}</p>{/if}
        {/if}
        </div>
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
  .ladders.hero button { padding: 12px; gap: 2px; }
  .ladders.hero .rank { font-size: var(--t-2xl); line-height: 1.15; }
  .side { display: grid; align-content: start; gap: calc(10px * var(--gap)); overflow-y: auto; }
  .me { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .me img { width: 40px; height: 40px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .who { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
  .refresh { width: 28px; height: 28px; padding: 0; }
  .ladders { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .ladders button { display: grid; gap: 1px; text-align: start; padding: 8px 12px; border-color: var(--card-border); border-radius: var(--r-md); align-content: start; }
  .ladders .on { border-color: var(--gold); background: var(--active); }
  .card { background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 10px 12px; min-width: 0; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .card p { margin: 6px 0 0; }
  h2 { margin: 0 0 8px; font-size: calc(var(--t-sm) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); display: flex; gap: 6px; align-items: baseline; }
  h2 .small { text-transform: none; letter-spacing: 0; font-weight: normal; }
  .evo-head { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; }
  .open { border: none; background: none; color: var(--muted); font-size: var(--t-xs); padding: 0 2px; white-space: nowrap; }
  .open:hover { color: var(--gold); }
  .go { cursor: pointer; }
  .focus { display: grid; gap: 6px; }
  .focus h2 { margin: 0; }
  .streak { white-space: nowrap; }
  .streak i { font-style: normal; font-size: var(--t-2xs); }
  .goal { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-width: 0; font-size: var(--t-sm); }
  .gt { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .dots { display: flex; gap: 3px; flex: none; }
  .dots i { width: 10px; height: 10px; border-radius: 3px; border: 1px dashed var(--line); box-sizing: border-box; }
  .dots i.hit { background: var(--good); border: none; box-shadow: 0 0 5px color-mix(in srgb, var(--good) 45%, transparent); }
  .dots i.miss { background: color-mix(in srgb, var(--bad) 55%, transparent); border: none; }
  .medal { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .medal span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: var(--t-xs); }
  .habits { display: grid; gap: 6px; margin-top: 8px; padding-top: 8px; border-top: 1px solid var(--line); }
  .habit { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 0 6px; font-size: var(--t-sm); line-height: 1.35; }
  .habit i { grid-row: span 2; font-style: normal; font-size: var(--t-2xs); line-height: 2; }
  .habit b, .habit span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .habit b { font-weight: 600; }
  .habit span { font-size: var(--t-xs); }
  .list { display: flex; flex-direction: column; gap: calc(8px * var(--gap)); }
  .top { display: grid; gap: calc(8px * var(--gap)); overflow: hidden; scrollbar-gutter: stable; padding-inline-end: 4px; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  .head h2 { margin: 0; }
  .summary { display: flex; gap: 12px; align-items: center; padding: 8px 12px 8px 0; }
  .summary .lc-stats { flex: none; grid-auto-columns: minmax(72px, auto); }
  .summary .champs { display: flex; gap: 12px; margin-inline-start: auto; }
  .champs span { display: grid; justify-items: center; }
  .champs span { gap: 2px; }
  .champs img { width: 26px; height: 26px; border-radius: 50%; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; display: grid; grid-template-columns: minmax(0, 1fr); gap: calc(4px * var(--gap)); align-content: start; padding-inline-end: 4px; scrollbar-gutter: stable; }
  .day { display: flex; gap: 8px; align-items: baseline; padding: 8px 2px 2px; font-size: var(--t-xs); color: var(--muted); font-variant-numeric: tabular-nums; }
  .day:first-child { padding-top: 0; }
  .day b { color: var(--text); font-size: var(--t-sm); }
  .day b::first-letter { text-transform: uppercase; }
  .day em { font-style: normal; }
  .day .lp { margin-inline-start: auto; font-weight: 600; }
  .session { padding: 0 2px; }
  .pause { margin: 0; padding-inline: 2px; }
  .stop { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
  .stop span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .stop button { flex: none; font-size: var(--t-xs); padding: 0; white-space: nowrap; }
  .next { display: grid; gap: 4px; }
  .next .rule-text { margin: 0; padding-inline-start: 8px; border-inline-start: 2px solid var(--gold); font-size: var(--t-sm); font-weight: 600; line-height: 1.35;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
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
