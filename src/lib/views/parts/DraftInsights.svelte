<script lang="ts">
  // Na seleção: plano de jogo da composição (em que fase cada time costuma ser mais forte, pelo WR por duração
  // do lolalytics), o "Seu plano" (o que as suas partidas dizem: hábitos viram regra, quando e onde você morre) e
  // o seu histórico contra cada inimigo como oponente de rota (só as suas partidas guardadas).
  // Os dados vêm de `app.gamePlan`/`app.historyPlan`/`app.matchups` (recalculados quando mudam os campeões).
  import { championIcon } from "$lib/icons";
  import { app } from "$lib/app.svelte";
  import { laneName, pts, t } from "$lib/i18n/index.svelte";
  import { OWN_PLAN_MIN, PHASES, activeRule, ownPlanLines, phaseDiff, phaseScale, recordTone, tone, verdictKey } from "./insights";
  import { clock, zoneName } from "./profile";
  import { phaseName, ruleRecord, ruleText, tagHint } from "./focus";

  /** `compact`: só o essencial (layouts apertados). */
  let { compact = false }: { compact?: boolean } = $props();

  const p = $derived(app.gamePlan);
  const showPlan = $derived(!!app.settings?.gamePlan && (app.planBusy || app.planError || !!p));
  const top = $derived(phaseScale(p));
  const signedInt = (x: number) => pts(x, 0);

  const own = $derived(app.settings?.ownPlan ? app.historyPlan : null);
  const ownLines = $derived(own ? ownPlanLines(own, compact) : []);
  /** A regra para a próxima partida (a mesma da inicial e do overlay), em destaque no topo do bloco. */
  const ownRule = $derived(own ? activeRule(own) : null);
  /** Embaixo dela: em quantas foi cumprida e, se veio de um hábito, em quantas partidas ele apareceu. */
  const ownRuleWhy = $derived.by(() => {
    if (!ownRule) return "";
    const kept = ruleRecord("ownPlan.ruleRecord", ownRule.games, ownRule.kept);
    const h = ownRule.habit;
    const habit = h && !compact ? t("ownPlan.habit", { habit: habitName(h.id), games: h.games, total: h.total }) : null;
    return [kept, habit].filter(Boolean).join(" · ");
  });
  const ownChamp = $derived(own?.champion?.games ? own.champion : null);
  const habitName = (id: string) => t(`home.habit.${id}`);
</script>

{#if showPlan || own || app.matchups.length}
  <div class="insights" class:compact data-ui="draft-insights">
    {#if showPlan}
      <div class="plan">
        <div class="head">
          <span class="lc-label">{t("plan.title")}</span>
          {#if app.planBusy}<span class="muted small">{t("common.calculating")}</span>{/if}
        </div>
        {#if p && p.allyCount && p.enemyCount}
          <!-- Com poucos campeões, só os números e o aviso de preliminar (sem conselho). -->
          <p class="verdict" class:muted={p.preliminary} title={t("plan.tip")}>{t(verdictKey(p))}</p>
          {#if !compact}
            <div class="phases" title={t("plan.tip")}>
              {#each PHASES as ph, i (ph)}
                {@const d = phaseDiff(p, i)}
                <span class="ph">{t(`plan.${ph}`)}</span>
                <span class="track">
                  {#if d !== null}<i class={d >= 0 ? "ally" : "enemy"} style:width="{(Math.abs(d) / top) * 50}%" style:inset-inline-start={d >= 0 ? "50%" : `${50 - (Math.abs(d) / top) * 50}%`}></i>{/if}
                </span>
                <b class="n {tone(d)}">{d === null ? "—" : pts(d, 1)}</b>
              {/each}
            </div>
          {/if}
          <span class="muted small">{t("plan.frontline", { ally: p.allyTanks, enemy: p.enemyTanks })} · {t("plan.counted", { ally: p.allyCount, enemy: p.enemyCount })}</span>
        {:else if app.planError}
          <span class="bad small">{t("plan.error")}</span>
        {:else if !app.planBusy}
          <span class="muted small">{t("plan.noData")}</span>
        {/if}
      </div>
    {/if}
    {#if own}
      <div class="own" data-ui="own-plan" title={t("ownPlan.tip")}>
        <span class="lc-label">{t("ownPlan.title")}</span>
        {#if ownRule}
          <div class="rule active" data-ui="own-rule" title={t("ownPlan.ruleTip")}>
            <span class="small key">{t("ownPlan.yourRule")}</span>
            <p>{ruleText(ownRule.rule)}</p>
            {#if ownRuleWhy}<span class="muted small why" title={ownRuleWhy}>{ownRuleWhy}</span>{/if}
          </div>
        {/if}
        {#if own.games < OWN_PLAN_MIN}
          <span class="muted small">{t("ownPlan.few", { n: OWN_PLAN_MIN })}</span>
        {:else if !ownLines.length}
          <span class="muted small">{t("ownPlan.clean")}</span>
        {/if}
        {#each ownLines as l (l.kind === "rule" || l.kind === "fixed" ? `${l.kind}:${l.habit.id}` : l.kind)}
          {#if l.kind === "rule"}
            <div class="rule">
              <p>{t(`ownPlan.rule.${l.habit.id}`)}</p>
              <span class="muted small">{t("ownPlan.habit", { habit: habitName(l.habit.id), games: l.habit.games, total: l.habit.total })}</span>
            </div>
          {:else if l.kind === "fixed"}
            <div class="rule" title={t("ownPlan.fixedHint")}>
              <span class="small up">✓ {t("ownPlan.fixed", { habit: habitName(l.habit.id) })}</span>
              {#if !compact}<span class="muted small">{t("ownPlan.fixedHint")}</span>{/if}
            </div>
          {:else if l.kind === "risk"}
            <span class="small">{t("ownPlan.risk", { deaths: l.deaths, early: l.early, from: clock(l.from), to: clock(l.to) })}</span>
          {:else if l.kind === "hotspot"}
            <span class="small">{t("ownPlan.hotspot", { zone: zoneName(l.key), n: l.n, total: l.total })}</span>
          {:else if l.kind === "tag"}
            <div class="rule" title={tagHint(l.key)}>
              <span class="small">{t("ownPlan.tag", { tag: t(`review.tag.${l.key}`), n: l.n, total: l.total })}</span>
              {#if !compact && l.key !== ownRule?.rule}<span class="muted small">{ruleText(l.key)}</span>{/if}
            </div>
          {:else if l.kind === "lost"}
            <span class="small">{t("ownPlan.lostPhase", { phase: phaseName(l.key), n: l.n, total: l.total })}</span>
          {:else}
            <span class="small">{t("ownPlan.cause", { kind: t(`review.kind.${l.key}`), n: l.n, total: l.total })}</span>
          {/if}
        {/each}
        {#if ownChamp}
          {@const label = t(own.lane ? "ownPlan.champLane" : "ownPlan.champAny", { champ: app.champName(ownChamp.id) })}
          <div class="row champ">
            <img src={championIcon(ownChamp.id)} alt="" />
            <span class="name" title={label}>{label}</span>
            <span class="rec {recordTone(ownChamp)}">{t("home.record", { wins: ownChamp.wins, losses: ownChamp.games - ownChamp.wins })}</span>
          </div>
        {/if}
        {#if !compact && own.games >= OWN_PLAN_MIN}
          <span class="muted small">{t("ownPlan.basis", { games: own.games })}{own.lane ? ` · ${laneName(own.lane)}` : ""}</span>
        {/if}
      </div>
    {/if}
    {#if app.matchups.length}
      <div class="history">
        <span class="lc-label">{t("matchups.title")}</span>
        {#each app.matchups as m (m.championId)}
          <div class="row" title={m.sameChampion ? t("matchups.same", { n: m.sameChampion }) : ""}>
            <img src={championIcon(m.championId)} alt="" />
            <span class="name">{app.champName(m.championId)}</span>
            <span class="rec {recordTone(m)}">{t("home.record", { wins: m.wins, losses: m.games - m.wins })}</span>
            {#if !compact}
              <span class="n {tone(m.csDiff10 === null ? null : m.csDiff10 / 5)}" title={t("matchups.cs10")}>{m.csDiff10 === null ? "—" : `${signedInt(m.csDiff10)} CS`}</span>
              <span class="n {tone(m.goldDiff15 === null ? null : m.goldDiff15 / 300)}" title={t("matchups.gold15")}>{m.goldDiff15 === null ? "—" : signedInt(m.goldDiff15)}</span>
            {/if}
          </div>
        {/each}
        {#if !compact}<span class="muted small">{t("matchups.tip")}</span>{/if}
      </div>
    {:else if app.matchupsAsked && showPlan && !compact}
      <span class="muted small">{t("matchups.none")}</span>
    {/if}
  </div>
{/if}

<style>
  .insights { display: grid; gap: 10px; min-width: 0; }
  .plan, .own, .history { display: grid; gap: 4px; min-width: 0; }
  .rule { display: grid; gap: 2px; min-width: 0; }
  .rule p { margin: 0; font-size: var(--t-sm); line-height: 1.35; }
  /* A regra ativa: a primeira coisa do bloco, com a borda do que está escolhido. */
  .rule.active { padding-inline-start: 8px; border-inline-start: 2px solid var(--gold); }
  .rule.active p { font-weight: 600; }
  .rule .key { color: var(--gold); font-weight: 600; }
  .rule .why { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .own > .small { line-height: 1.35; }
  .row.champ { grid-template-columns: 18px minmax(0, 1fr) auto; }
  .head { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; }
  .verdict { margin: 0; font-size: var(--t-sm); line-height: 1.35; }
  .phases { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 2px 8px; font-size: var(--t-xs); }
  .ph { color: var(--muted); white-space: nowrap; }
  .track { position: relative; height: 6px; border-radius: var(--r-sm); background: color-mix(in srgb, var(--text) 9%, transparent); }
  .track::after { content: ""; position: absolute; inset-block: -2px; inset-inline-start: 50%; width: 1px; background: var(--muted); opacity: 0.6; }
  .track i { position: absolute; top: 0; height: 100%; border-radius: var(--r-sm); }
  .track i.ally { background: linear-gradient(90deg, color-mix(in srgb, var(--ally) 55%, transparent), var(--ally)); }
  .track i.enemy { background: linear-gradient(270deg, color-mix(in srgb, var(--enemy) 55%, transparent), var(--enemy)); }
  /* Da direita para a esquerda (árabe) a barra cresce para o outro lado: o degradê vira junto. */
  :global([dir="rtl"]) .track i.ally { background: linear-gradient(270deg, color-mix(in srgb, var(--ally) 55%, transparent), var(--ally)); }
  :global([dir="rtl"]) .track i.enemy { background: linear-gradient(90deg, color-mix(in srgb, var(--enemy) 55%, transparent), var(--enemy)); }
  .n { font-variant-numeric: tabular-nums; text-align: end; white-space: nowrap; }
  .row { display: grid; grid-template-columns: 18px minmax(0, 1fr) auto auto auto; align-items: center; gap: 8px; font-size: var(--t-xs); }
  .compact .row { grid-template-columns: 18px minmax(0, 1fr) auto; }
  .row img { width: 18px; height: 18px; border-radius: var(--r-icon); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rec { font-weight: 600; white-space: nowrap; }
  .up { color: var(--good); }
  .down, .bad { color: var(--bad); }
  .small { font-size: var(--t-xs); }
  .muted { color: var(--muted); }
</style>
