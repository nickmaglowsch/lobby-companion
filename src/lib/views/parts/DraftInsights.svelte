<script lang="ts">
  // Na seleção: plano de jogo da composição (em que fase cada time costuma ser mais forte, pelo WR por duração
  // do lolalytics) e o seu histórico contra cada inimigo como oponente de rota (só as suas partidas guardadas).
  // Os dados vêm de `app.gamePlan`/`app.matchups` (recalculados quando mudam os campeões).
  import { championIcon } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { pts, t } from "$lib/i18n/index.svelte";
  import { PHASES, phaseDiff, phaseScale, recordTone, tone, verdictKey } from "./insights";

  /** `compact`: só o essencial (layouts apertados). */
  let { compact = false }: { compact?: boolean } = $props();

  const p = $derived(app.gamePlan);
  const showPlan = $derived(!!app.settings?.gamePlan && (app.planBusy || app.planError || !!p));
  const top = $derived(phaseScale(p));
  const signedInt = (x: number) => pts(x, 0);
</script>

{#if showPlan || app.matchups.length}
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
  .plan, .history { display: grid; gap: 4px; min-width: 0; }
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
