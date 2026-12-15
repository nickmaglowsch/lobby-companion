<script lang="ts">
  // Fim de partida (e qualquer partida do histórico): os seus números em cartões contra um elo à
  // escolha, o oponente ou a sua média, com o gráfico minuto a minuto do cartão escolhido, o que dava
  // para melhorar, o placar, as estatísticas e os gráficos dos dez campeões e a linha do tempo.
  import { api } from "$lib/api";
  import { laneName, num, pct, pts, t } from "$lib/i18n/index.svelte";
  import { championIcon, championSplash } from "$lib/icons";
  import type { Review, ReviewDeath, ReviewTip, SeriesId } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { query } from "$lib/env";
  import { theme } from "$lib/theme/theme.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import LineChart from "./parts/LineChart.svelte";
  import { minuteTicks, niceStep } from "./parts/chart";
  import PlayersChart from "./parts/PlayersChart.svelte";
  import Scoreboard from "./parts/Scoreboard.svelte";
  import StatsTable from "./parts/StatsTable.svelte";
  import SummaryCards from "./parts/SummaryCards.svelte";
  import MatchProgress from "./parts/MatchProgress.svelte";
  import DeathMap from "./parts/DeathMap.svelte";
  import DeathTags from "./parts/DeathTags.svelte";
  import { focusView, lostPhaseText, ruleOfGame, ruleRecord, ruleText } from "./parts/focus";
  import { missedView, replayView, swingAt, timelineMarks } from "./parts/replay";
  import { ago, at, chanceText, clock, DEATH_TIPS, deathKindName, goldText, habitFor, habitText, kda, lossParts, objectiveList, queueName, rankName, statName, statValue, tierName, tipText, zoneName } from "./parts/profile";

  type Tab = "progress" | "summary" | "scoreboard" | "stats" | "graphs" | "timeline";
  /** "performance" era a aba do desempenho, hoje dentro do resumo: temas antigos ainda a listam. */
  const tabOf = (x: string | null) => (x === "performance" ? "summary" : x) as Tab | null;
  // No navegador, `?aba=timeline` (ou outra) abre direto nela (prints do site).
  let tab = $state<Tab | null>(tabOf(query.get("aba")));
  const r = $derived(app.review);
  const tabs = $derived(
    [...new Set((theme.t.match.tabs as string[]).map(tabOf))].filter((x): x is Tab => !!x && (x === "timeline" || x === "progress" ? !!r?.rift : x === "graphs" ? !!r?.points.length : true)),
  );
  const shown = $derived<Tab>(tab && tabs.includes(tab) ? tab : tabs[0]);
  const look = $derived(theme.t.match);
  const me = $derived(r?.rows.find((x) => x.me));
  // Destaques curtos no topo: só o que é um número seu ("58% Part. em abates").
  const badges = $derived((r?.highlights ?? []).filter((x) => ["cs", "damage", "kp", "vision"].includes(x.id)).slice(0, 2));
  const bans = $derived(r ? [r.mine.bans, r.theirs.bans] : []);
  // A partida no OP.GG, onde estão os dez jogadores (o link fica guardado no perfil).
  let opgg = $state<{ id: number; url: string | null } | null>(null);
  const reviewId = $derived(r?.id ?? 0);
  $effect(() => {
    const id = reviewId;
    if (!id || opgg?.id === id) return;
    opgg = { id, url: null };
    api.matchOpgg(id).then((url) => opgg?.id === id && (opgg = { id, url })).catch(() => {});
  });

  // ----- mortes: o custo de cada uma e o mapa -----
  /** A morte escolhida no mapa ou na lista; sem escolha, a que mais mexeu na chance de vitória. */
  let chosenDeath = $state<number | null>(null);
  const deaths = $derived(r?.deaths ?? []);
  const shownDeath = $derived(
    deaths.find((d) => d.t === chosenDeath) ?? deaths.reduce<ReviewDeath | null>((a, b) => (!a || b.chance < a.chance ? b : a), null),
  );
  const deathsGold = $derived(deaths.reduce((n, d) => n + d.loss.total, 0));
  /** A morte de um ponto que fala de uma só (para o detalhe embaixo dele). */
  const tipDeath = (x: ReviewTip) => (DEATH_TIPS.includes(x.id) && x.times.length === 1 ? deaths.find((d) => d.t === x.times[0]) : undefined);
  /** O ponto em destaque com a regra para a próxima partida (null: sem pontos a melhorar). */
  const focus = $derived(r ? focusView(r) : null);
  /** A regra que você levou para esta partida, a fase em que ela foi perdida e se é boa para rever. */
  const rule = $derived(r ? ruleOfGame(r) : null);
  const ruleLine = $derived(rule ? ruleRecord("review.ruleRecord", rule.games, rule.keptGames) : null);
  const lost = $derived(r ? lostPhaseText(r) : null);
  const close = $derived(!!r?.rift && !!r.close);
  function openDeath(x: ReviewTip) {
    chosenDeath = x.times[0] ?? null;
    tab = "timeline";
  }

  // ----- gráficos dos dez campeões -----
  let series = $state<SeriesId>("gold");
  const seriesIds = $derived<SeriesId[]>(r?.rift ? ["gold", "cs", "level"] : ["gold", "level"]);

  // ----- gráfico da linha do tempo -----
  /** Passo do eixo do ouro (só o de cima e o de baixo aparecem). */
  const GOLD_STEPS = [{ step: 1000, upTo: 2500 }, { step: 2000, upTo: 6000 }, { step: 5000, upTo: 12000 }];
  type Chart = "win" | "team" | "lane";
  let chart = $state<Chart>("win");
  const charts = $derived<Chart[]>(r?.points.some((p) => p.laneGold !== null) ? ["win", "team", "lane"] : ["win", "team"]);
  const pick = $derived<Chart>(charts.includes(chart) ? chart : "win");
  const value = (p: Review["points"][number]) => (pick === "win" ? (p.win ?? 0.5) * 100 : pick === "team" ? p.teamGold : (p.laneGold ?? 0));
  const points = $derived((r?.points ?? []).map((p) => ({ x: p.t, y: value(p) })));
  const limit = $derived(pick === "win" ? 100 : Math.max(1000, ...points.map((p) => Math.abs(p.y))) * 1.1);
  const step = $derived(niceStep(limit, GOLD_STEPS, 10000));
  const ticks = $derived(
    pick === "win"
      ? [0, 50, 100].map((y) => ({ y, label: `${y}%` }))
      : [-1, 0, 1].map((s) => ({ y: s * step, label: s ? `${s > 0 ? "+" : "−"}${step / 1000}k` : "0" })),
  );
  const xTicks = $derived(minuteTicks(r?.points.at(-1)?.t ?? 0, { unit: 60000, margin: 60000 }).map((m) => ({ x: m * 60000, label: `${m}` })));
  const marks = $derived(r ? timelineMarks(r) : []);
  const tip = (i: number) => `${at(points[i].x)} · ${pick === "win" ? pct(points[i].y) : pts(Math.round(points[i].y), 0)}`;

  // ----- para rever no replay e o que foi sem você -----
  const moments = $derived(r ? replayView(r) : []);
  const missed = $derived(r ? missedView(r) : []);
  /** O momento escolhido (linha no gráfico, a morte na lista e a virada dele), só da partida aberta. */
  let moment = $state<{ id: number; t: number } | null>(null);
  const pinned = $derived(moment && moment.id === r?.id ? moment.t : null);
  const pinnedSwing = $derived(pinned === null ? null : swingAt(r?.swings ?? [], pinned));
  function goTo(ms: number) {
    if (!r) return;
    moment = { id: r.id, t: ms };
    if (deaths.some((d) => d.t === ms)) chosenDeath = ms;
  }
</script>

{#snippet cost(x: ReviewTip)}
  {#if x.gold !== null || x.chance !== null}
    <span class="cost" class:up={(x.chance ?? x.gold ?? 0) > 0} title={t("review.costNote")}>
      <!-- A diferença de ouro na rota já é o título. -->
      {#if x.gold !== null && x.id !== "laneGold"}<b>{goldText(x.gold)}</b>{/if}
      {#if x.chance !== null}<small>{chanceText(x.chance)}</small>{/if}
    </span>
  {/if}
{/snippet}

<div class="match" data-ui="match">
  <TopBar />
  {#if !r}
    <p class="muted empty">{app.reviewError ?? t("review.loading")}</p>
  {:else}
    <header class="hero {look.hero}" class:win={r.win} data-ui="match-hero">
      {#if look.splash}<i class="art" style="background-image: url({championSplash(r.champion)})"></i>{/if}
      <span class="champ"><img src={championIcon(r.champion)} alt={app.champName(r.champion)} />{#if me}<i>{me.level}</i>{/if}</span>
      <div class="res">
        <div class="line"><b class={r.win ? "up" : "down"}>{t(r.win ? "result.win" : "result.loss")}</b>
          {#if r.lp}<span class="lp" class:up={r.lp.delta > 0} class:down={r.lp.delta < 0} title="{rankName(r.lp)} {t('home.lp', { n: num(r.lp.lp) })}">{pts(r.lp.delta, 0)} {t("home.lpShort")}</span>{/if}
          {#each badges as x (x.id)}<span class="badge">{statValue(x.id, x.value)} <small>{statName(x.id)}</small></span>{/each}</div>
        <div class="muted small">{[app.champName(r.champion), r.lane && laneName(r.lane), queueName(r.queue), clock(r.duration), ago(r.created)].filter(Boolean).join(" · ")}</div>
      </div>
      {#if me}<div class="kda"><b dir="ltr">{me.kills} / <span class="down">{me.deaths}</span> / {me.assists}</b><span class="small">{kda(me.kills, me.deaths, me.assists)} KDA</span></div>{/if}
      {#if r.opponent}<div class="foe"><span class="small">{t("review.vs")}</span><img src={championIcon(r.opponent)} alt={app.champName(r.opponent)} title={app.champName(r.opponent)} /></div>{/if}
      {#if opgg?.id === r.id && opgg.url}<button class="opgg" title={t("review.opggTip")} onclick={() => api.openUrl(opgg!.url!)}>OP.GG ↗</button>{/if}
    </header>
    <div class="tabs {look.tabStyle}" role="tablist" data-ui="match-tabs">
      {#each tabs as x (x)}<button role="tab" aria-selected={shown === x} class:on={shown === x} onclick={() => (tab = x)}>{t(`review.${x}`)}</button>{/each}
      {#if bans.some((b) => b.length)}
        <span class="bans">
          {#each bans as list, i (i)}<span class={i ? "enemy" : "ally"}>{#each list as c, k (k)}<img src={championIcon(c)} alt={app.champName(c)} title="{t('review.bans')}: {app.champName(c)}" />{/each}</span>{/each}
        </span>
      {/if}
    </div>

    {#if shown === "progress"}
      <main><MatchProgress id={app.matchId} /></main>
    {:else if shown === "summary"}
      <main class="summary">
        {#if rule}
          <!-- A regra que você levou para a partida: a revisão confere a regra, não o resultado. -->
          <section class="focus rule lc-card" class:kept={rule.kept} data-ui="match-rule" title={t("review.ruleTip")}>
            <div>
              <span class="lc-label">{t("review.ruleTitle")}</span>
              <p>{ruleText(rule.rule)}</p>
              {#if ruleLine}<span class="muted small why">{ruleLine}</span>{/if}
            </div>
            <b class="verdict" class:up={rule.kept} class:down={!rule.kept}>{rule.kept ? "✓" : "✗"} {t(rule.kept ? "review.ruleKept" : "review.ruleBroken")}</b>
          </section>
        {/if}
        {#if focus}
          <section class="focus lc-card" data-ui="match-focus">
            <div>
              <span class="lc-label">{t("review.focus")}</span>
              <p>{ruleText(focus.rule)}</p>
              {#if focus.why.length}<span class="muted small why" title={focus.why.join(" · ")}>{focus.why.join(" · ")}</span>{/if}
            </div>
            {#if focus.tip}{@render cost(focus.tip)}{/if}
          </section>
        {/if}
        {#if lost || close}
          <div class="lost" data-ui="match-lost">
            {#if lost}<span class="lc-label">{t("review.lostTitle")}</span><span class="what" title={lost}>{lost}</span>{/if}
            {#if close}<span class="seal" title={t("review.closeTip")}>{t("review.close")}</span>{/if}
          </div>
        {/if}
        <SummaryCards {r} splash={look.splash as boolean} format={look.cards as string} art={look.cardArt as string} />
        <div class="cols" class:mirror={look.mirror}>
          <section>
            <h2>{t("review.improve")}</h2>
            {#each r.tips as x (x.id)}
              {@const [title, hint] = tipText(r, x, false)}
              {@const d = tipDeath(x)}
              {@const habit = habitFor(r.recurring, x.id)}
              <div class="tip bad {look.tips}" data-ui="match-tip"><i>▼</i><div><b>{title}</b>{#if hint}<span class="muted">{hint}</span>{/if}
                <!-- O mesmo ponto em outras partidas recentes: é hábito, não uma partida ruim. -->
                {#if habit}<span class="loss">{habitText(habit)}</span>{/if}
                {#if d}<span class="loss">{[d.kind !== "executed" && x.id !== "costlyDeath" ? deathKindName(d.kind) : "", ...lossParts(d)].filter(Boolean).join(" · ")}</span><DeathTags death={d} />{/if}
                {#if r.rift && DEATH_TIPS.includes(x.id) && x.times.length}<button class="link more" onclick={() => openDeath(x)}>{t("review.onMap")}</button>{/if}
              </div>{@render cost(x)}</div>
            {:else}<p class="muted small">{t(r.metrics.some((m) => m.verdict) ? "review.nothing" : "review.noBase")}</p>{/each}
          </section>
          <section>
            {#if r.highlights.length}
              <h2>{t("review.good")}</h2>
              {#each r.highlights as x (x.id)}
                {@const [title] = tipText(r, x, true)}
                <div class="tip good {look.tips}" data-ui="match-tip"><i>▲</i><div><b>{title}</b></div>{@render cost(x)}</div>
              {/each}
            {/if}
            <p class="muted small note">
              {#if r.reference}
                {t("review.refNote", { tier: tierName(r.reference.tier), champ: app.champName(r.champion), games: num(r.reference.averages.n) })}
                <button class="link" onclick={() => api.openUrl(r.reference!.pageUrl)}>lolalytics ↗</button>
              {:else if r.rift}{t("review.noRef")}{/if}
            </p>
          </section>
        </div>
      </main>
    {:else if shown === "stats"}
      <main><StatsTable {r} /></main>
    {:else if shown === "graphs"}
      <main class="graphs">
        <div class="filters" role="group">
          {#each seriesIds as s (s)}<button class:on={series === s} aria-pressed={series === s} onclick={() => (series = s)}>{t(`stat.${s}Total`)}</button>{/each}
        </div>
        <div class="panel"><PlayersChart {r} id={seriesIds.includes(series) ? series : "gold"} /></div>
      </main>
    {:else if shown === "timeline"}
      <main class="timeline">
        <div class="filters" role="group">
          {#each charts as c (c)}<button class:on={pick === c} aria-pressed={pick === c} onclick={() => (chart = c)}>{t(`review.chart.${c}`)}</button>{/each}
        </div>
        {#if points.length}
          <div class="panel"><LineChart area={look.chart === "area"} {points} {ticks} {xTicks} {marks} {tip} cursor={pinned} min={pick === "win" ? 0 : -limit} max={limit} base={pick === "win" ? 50 : 0} height={150} label={t(`review.chart.${pick}`)} /></div>
        {/if}
        {#if moments.length}
          <section class="replay lc-card" data-ui="match-replay">
            <div class="head">
              <span class="lc-label" title={t("review.replayTip")}>{t("review.replay")}</span>
              {#if close}<span class="seal" title={t("review.closeTip")}>{t("review.close")}</span>{/if}
            </div>
            {#each moments as m (m.t)}
              <button class="moment" class:on={pinned === m.t} aria-pressed={pinned === m.t} onclick={() => goTo(m.t)}>
                <b>{at(m.t)}</b>
                <span class="what" title={m.detail ? `${m.text} · ${m.detail}` : m.text}>{m.text}</span>
                <small>{m.detail}</small>
              </button>
            {/each}
          </section>
        {/if}
        <div class="cols">
          <section>
            <h2>{t("review.swings")}</h2>
            {#each r.swings as s (s.from)}
              <div class="tip {look.tips}" class:on={pinnedSwing === s} class:good={s.after > s.before} class:bad={s.after < s.before}><i>{s.after > s.before ? "▲" : "▼"}</i><div>
                <b>{at(s.from)}–{at(s.to)} · {pct(s.before * 100)} → {pct(s.after * 100)}</b>
                <span class="muted">{t("review.swingKills", { kills: s.kills, deaths: s.deaths })}{#if s.taken.length}{" · "}<span class="up">{objectiveList(s.taken)}</span>{/if}{#if s.lost.length}{" · "}<span class="down">{objectiveList(s.lost)}</span>{/if}{#if s.died}{" · "}{t("review.swingDied")}{/if}</span>
              </div></div>
            {:else}<p class="muted small">{t("review.noSwings")}</p>{/each}
            {#if missed.length}
              <h2 class="after" title={t("review.missedTip")}>{t("review.missed")}</h2>
              <div class="list" data-ui="match-missed">
                {#each missed as x (`${x.kind}${x.t}`)}
                  <button class="moment" class:on={pinned === x.t} aria-pressed={pinned === x.t} title="{x.text} · {x.where}" onclick={() => goTo(x.t)}>
                    <b>{at(x.t)}</b>
                    <span class="what">{x.text}</span>
                    <small>{x.where}</small>
                  </button>
                {/each}
              </div>
            {/if}
          </section>
          <section>
            <h2>{t("review.deaths")}</h2>
            {#if deaths.length}
              <p class="muted small sum" title={t("review.costNote")}>{t("review.deathsCost", { n: deaths.length, gold: num(deathsGold) })}</p>
              <div class="deaths">
                <DeathMap {deaths} blue={r.blue} selected={shownDeath?.t ?? null} onpick={(x) => (chosenDeath = x)} />
                <div class="list">
                  {#each deaths as d (d.t)}
                    {@const on = shownDeath?.t === d.t}
                    <button class="death" class:on aria-pressed={on} onclick={() => (chosenDeath = d.t)}>
                      <b>{at(d.t)}</b>
                      <span class="what" title={deathKindName(d.kind)}>{deathKindName(d.kind)}</span>
                      <span class="cost" title="{goldText(-d.loss.total)} · {chanceText(d.chance)}"><b>{pts(-d.loss.total, 0)}</b><small>{pts(d.chance * 100, 1)}%</small></span>
                      {#if on}
                        <span class="loss">
                          {#each d.killers as c, i (i)}<img src={championIcon(c)} alt={app.champName(c)} title={app.champName(c)} />{/each}
                          {[zoneName(d.zone), ...lossParts(d), t("review.allies", { n: d.allies })].join(" · ")}
                        </span>
                        <span class="why"><DeathTags death={d} /></span>
                      {/if}
                    </button>
                  {/each}
                </div>
              </div>
            {:else}<p class="muted small">{t("review.noDeaths")}</p>{/if}
          </section>
        </div>
        <p class="muted small note">{t("review.estimate")}</p>
      </main>
    {:else}
      <main class="board"><Scoreboard {r} /></main>
    {/if}
  {/if}
</div>

<style>
  .match { height: 100vh; display: grid; grid-template-rows: auto auto auto minmax(0, 1fr); grid-template-columns: minmax(0, 1fr); overflow: hidden; }
  .hero { position: relative; isolation: isolate; overflow: hidden; display: flex; align-items: center; gap: 14px; padding: 12px 16px; --c: var(--bad); background: linear-gradient(90deg, color-mix(in srgb, var(--c) 18%, transparent), transparent 62%); }
  .hero.win { --c: var(--good); }
  .art { position: absolute; z-index: -1; inset-block: 0; inset-inline-end: 0; width: min(62%, 620px); background: 50% 22% / cover no-repeat; opacity: 0.42; mask-image: linear-gradient(90deg, transparent, #000 55%, rgb(0 0 0 / 0.5)); }
  :global([dir="rtl"]) .art { mask-image: linear-gradient(270deg, transparent, #000 55%, rgb(0 0 0 / 0.5)); }
  /* Fundo claro: a arte escura pesa mais e o texto fica em cima dela. */
  @container style(--scheme: light) { .art { opacity: 0.26; } }
  .champ { position: relative; flex: none; }
  .champ img { display: block; width: 52px; height: 52px; box-sizing: border-box; border-radius: calc(var(--r-icon) + 4px); border: 2px solid var(--c); box-shadow: 0 0 14px color-mix(in srgb, var(--c) 45%, transparent); }
  .champ i { position: absolute; bottom: -5px; left: 50%; transform: translateX(-50%); padding: 0 6px; border-radius: 8px; background: var(--bg); font: 600 var(--t-2xs)/1.4 var(--font); }
  .res { flex: 1; min-width: 0; display: grid; gap: 1px; }
  .line { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .line > b { font-size: var(--t-xl); line-height: 1.2; }
  .res .small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lp, .badge { font-size: var(--t-xs); font-weight: 600; padding: 1px 8px; border-radius: var(--r-pill); background: color-mix(in srgb, var(--bg) 70%, transparent); border: 1px solid var(--line); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .badge { color: var(--gold); border-color: var(--gold-dim); }
  .badge small { color: var(--text); font-size: inherit; font-weight: 400; }
  /* Em cima da arte: o contorno da cor do fundo segura a leitura em qualquer tema. */
  .kda, .foe { text-shadow: 0 1px 6px var(--bg), 0 0 2px var(--bg); }
  .kda { display: grid; justify-items: end; font-variant-numeric: tabular-nums; }
  .kda b { font-size: var(--t-xl); line-height: 1.2; }
  .foe { display: flex; align-items: center; gap: 8px; }
  .foe img { width: 36px; height: 36px; border-radius: 50%; border: 2px solid var(--enemy); box-sizing: border-box; }
  .opgg { flex: none; font-size: var(--t-xs); font-weight: 600; padding: 3px 10px; border-radius: var(--r-pill); background: color-mix(in srgb, var(--bg) 70%, transparent); border: 1px solid var(--line); color: var(--text); white-space: nowrap; }
  .opgg:hover { border-color: var(--gold-dim); color: var(--gold); }
  .tabs, .filters { display: flex; gap: 2px; align-items: center; }
  .tabs { padding: 0 14px; border-bottom: 1px solid var(--line); }
  .tabs button, .filters button { border: none; background: none; color: var(--muted); padding: 8px 10px; border-radius: 0; white-space: nowrap; }
  .tabs button { font-weight: 600; font-size: var(--t-md); }
  .tabs .on { color: var(--gold); box-shadow: inset 0 -2px 0 var(--gold); }
  .tabs.underline .on { color: var(--text); background: radial-gradient(60% 24px at 50% 100%, color-mix(in srgb, var(--gold) 16%, transparent), transparent); }
  .filters button { font-size: var(--t-sm); padding: 2px 10px; border-radius: var(--r-pill); }
  .filters .on { color: var(--gold); background: var(--active); }
  .bans { display: flex; gap: 8px; margin-inline-start: auto; flex: none; }
  .bans span { display: flex; gap: 1px; }
  .bans img { width: 18px; height: 20px; object-fit: cover; filter: grayscale(0.55); box-sizing: border-box; border-bottom: 2px solid var(--enemy); border-radius: 3px; }
  .bans .ally img { border-color: var(--ally); }
  main { min-height: 0; overflow-y: auto; padding: 10px 16px 14px; }
  h2 { margin: 0 0 6px; font-size: calc(var(--t-sm) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); }
  .small { font-size: var(--t-xs); }
  .summary, .timeline { display: grid; gap: calc(10px * var(--gap)); align-content: start; }
  .graphs { display: grid; grid-template-rows: auto minmax(0, 1fr); gap: 8px; }
  .graphs .panel { display: grid; padding: 10px 12px 8px; backdrop-filter: var(--backdrop); }
  /* Linhas pelo conteúdo: time com `overflow: hidden` encolhia e cortava a 5ª linha em vez de o painel rolar. */
  .board { display: grid; gap: 8px; align-content: start; grid-auto-rows: max-content; padding-bottom: 10px; }
  .panel { min-width: 0; padding: 6px 8px; background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: var(--shadow); }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; }
  .cols.mirror section:first-child { order: 1; }
  .tip { --c: var(--muted); display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 8px; padding: 6px 10px; margin-bottom: 6px; background: linear-gradient(90deg, color-mix(in srgb, var(--c) 10%, transparent), transparent 60%), var(--panel); border-radius: var(--r-sm); border-inline-start: 3px solid var(--c); font-size: var(--t-sm); line-height: 1.35; }
  .tip > div { display: grid; min-width: 0; }
  .tip > i { color: var(--c); font-size: var(--t-2xs); line-height: 2; font-style: normal; }
  .tip b { font-weight: 600; }
  .tip.bad { --c: var(--bad); }
  .tip.good { --c: var(--good); }
  .tip.card { border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 8px 12px; }
  .tip.card.bad b { color: var(--bad); }
  .tip.card.good b { color: var(--good); }
  .tip.plain { background: none; border: none; border-top: 1px solid var(--line); border-radius: 0; padding-inline: 0; margin: 0; }
  .note { margin: 8px 0 0; }
  /* Custo (ouro e chance): coluna à direita, números alinhados. */
  .cost { display: grid; justify-items: end; align-content: start; white-space: nowrap; font-variant-numeric: tabular-nums; color: var(--bad); }
  .cost.up { color: var(--good); }
  .cost b { font-weight: 600; }
  .cost small { font-size: var(--t-xs); color: var(--muted); }
  .loss { font-size: var(--t-xs); color: var(--muted); }
  .tip .more { justify-self: start; font-size: var(--t-xs); padding: 0; margin-top: 2px; }
  .sum { margin: 0 0 6px; }
  .deaths { display: grid; grid-template-columns: minmax(0, 112px) minmax(0, 1fr); gap: 10px; align-items: start; }
  .list { display: grid; min-width: 0; }
  .death, .moment { display: grid; grid-template-columns: 36px minmax(0, 1fr) auto; gap: 2px 6px; align-items: center; padding: 4px 6px; font: inherit; font-size: var(--t-sm); text-align: start; color: var(--text); background: none; border: none; border-top: 1px solid var(--line); border-radius: 0; font-variant-numeric: tabular-nums; cursor: pointer; }
  .death:hover, .moment:hover { background: var(--hover, color-mix(in srgb, var(--text) 5%, transparent)); }
  .death.on, .moment.on { background: var(--active); }
  .death .what, .moment .what { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .death .cost small { font-size: var(--t-2xs); }
  .death .loss { grid-column: 2 / -1; white-space: normal; }
  .death .why { grid-column: 2 / -1; }
  .tip :global([data-ui="death-tags"]) { margin-top: 2px; }
  /* O foco: uma regra só, em destaque, antes dos cartões. */
  .focus { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 12px; padding: 10px 12px; border-inline-start: 3px solid var(--gold); }
  .focus > div { display: grid; gap: 2px; min-width: 0; }
  .focus p { margin: 0; font-size: var(--t-base); font-weight: 600; line-height: 1.35; }
  .focus .why { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* A regra desta partida: cumpriu (verde) ou não (vermelho), com a marca e o texto (a cor não é a única pista). */
  .rule { border-inline-start-color: var(--bad); }
  .rule.kept { border-inline-start-color: var(--good); }
  .rule .verdict { align-self: start; white-space: nowrap; font-size: var(--t-sm); }
  /* Onde a partida foi perdida e o selo "boa para rever": uma linha só, sem cartão. */
  .lost { display: flex; align-items: baseline; gap: 8px; min-width: 0; font-size: var(--t-sm); }
  .lost .what { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .lost .lc-label { flex: none; }
  .seal { flex: none; margin-inline-start: auto; font-size: var(--t-xs); font-weight: 600; padding: 1px 8px; border-radius: var(--r-pill); color: var(--gold); border: 1px solid var(--gold-dim); white-space: nowrap; }
  /* Para rever no replay: lista como a das mortes, o detalhe à direita. */
  .replay { display: grid; padding: 8px 12px; }
  .replay .head { display: flex; align-items: center; gap: 8px; margin-bottom: 4px; }
  .replay .moment:first-of-type { border-top: none; }
  .moment small { color: var(--muted); font-size: var(--t-xs); white-space: nowrap; }
  .after { margin-top: 12px; }
  .tip.on { box-shadow: 0 0 0 1px var(--gold-dim); }
  .death img { width: 16px; height: 16px; border-radius: var(--r-icon); vertical-align: -3px; margin-inline-end: 2px; }
  .empty { padding: 60px 24px; text-align: center; }
  .hero.banner { padding: 22px 20px; }
  .hero.banner .champ img { width: 72px; height: 72px; }
  .hero.banner .line > b { font-size: var(--t-2xl); }
  .hero.card { margin: 10px 12px 4px; border: var(--bw) solid var(--card-border); border-radius: var(--r-md); background-color: var(--panel); box-shadow: var(--shadow); }
  .tabs.pill, .tabs.block { border: none; padding: 8px 14px 2px; gap: 4px; }
  .tabs.pill button { border-radius: var(--r-pill); }
  .tabs.pill .on { background: var(--active); box-shadow: none; }
  .tabs.block button { background: var(--panel); border-radius: var(--r-sm); }
  .tabs.block .on { background: var(--gold); color: var(--on-accent); box-shadow: none; }
  /* Janela pequena: um destaque no topo (o resto está em "O que foi bem"). */
  @media (max-width: 860px) { .badge + .badge { display: none; } .tabs button { padding-inline: 8px; } }
  /* Os bans também estão no placar: na janela padrão as abas ficam com a linha toda. */
  @media (max-width: 800px) { .tabs .bans { display: none; } }
  /* Layout clássico (janela estreita): uma coluna. */
  @media (max-width: 640px) {
    .cols { grid-template-columns: minmax(0, 1fr); }
    .tabs { overflow-x: auto; }
    .badge, .bans, .foe { display: none; }
  }
</style>
